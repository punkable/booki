//! Running a tool: its output, line by line, with a time limit and a way to stop.
use super::*;

/// Run a tool with a time limit. For callers that only want its output.
pub(crate) fn capture(program: &Path, args: &[&str], seconds: u64) -> Result<String, String> {
    capture_lines(program, args, seconds, None)
}

/// A tool's exit code, appended to an error so callers can tell failures
/// apart without reading a message that changes with Windows' language.
pub(super) fn failed_with(error: &str, code: u32) -> bool {
    error.ends_with(&format!("[exit 0x{code:08X}]"))
}

/// Like `capture`, and hands each stdout line to `on_line` as it arrives.
pub(super) type LineSink = Box<dyn FnMut(&str) + Send>;

pub(super) fn capture_lines(
    program: &Path,
    args: &[&str],
    seconds: u64,
    on_line: Option<LineSink>,
) -> Result<String, String> {
    capture_cancellable(program, args, seconds, on_line, None)
}

/// What a tool printed. The old ones of Windows (`netsh`) write in the letters
/// of its console, where "Café" is not UTF-8.
fn text_of(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|error| {
        // Cut in the middle of its last letter, for being long: the rest is well.
        let cut = error.utf8_error().error_len().is_none();
        let well = error.utf8_error().valid_up_to();
        let mut bytes = error.into_bytes();
        if cut && well > 0 {
            bytes.truncate(well);
            return String::from_utf8_lossy(&bytes).into_owned();
        }
        #[cfg(windows)]
        {
            use windows::Win32::Globalization::{
                MultiByteToWideChar, CP_OEMCP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS,
            };
            let how = MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0);
            let mut wide = vec![0u16; bytes.len()];
            let long = unsafe { MultiByteToWideChar(CP_OEMCP, how, &bytes, Some(&mut wide)) };
            if long > 0 {
                return String::from_utf16_lossy(&wide[..long as usize]);
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

pub(super) fn capture_cancellable(
    program: &Path,
    args: &[&str],
    seconds: u64,
    on_line: Option<LineSink>,
    cancelled: Option<&AtomicBool>,
) -> Result<String, String> {
    if cancelled.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err("download cancelled".into());
    }
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // yt-dlp and gallery-dl are Python: piped, they print in the ANSI code
        // page, which garbled non-English titles and folder names (a user
        // folder with an accent in its name) and broke "Show in folder".
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("no output pipe")?;
    let stderr = child.stderr.take().ok_or("no error pipe")?;
    fn drain(mut stream: impl Read, mut on_line: Option<LineSink>) -> String {
        let mut kept = Vec::new();
        let mut line = Vec::new();
        let mut buffer = [0u8; 8192];
        while let Ok(n) = stream.read(&mut buffer) {
            if n == 0 {
                break;
            }
            if let Some(sink) = on_line.as_mut() {
                for &byte in &buffer[..n] {
                    if byte == b'\n' || byte == b'\r' {
                        if !line.is_empty() {
                            sink(&String::from_utf8_lossy(&line));
                            line.clear();
                        }
                    } else if line.len() < 4096 {
                        line.push(byte);
                    }
                }
            }
            let retain = n.min((256 * 1024usize).saturating_sub(kept.len()));
            kept.extend_from_slice(&buffer[..retain]);
        }
        text_of(kept)
    }
    let out = std::thread::spawn(move || drain(stdout, on_line));
    let err = std::thread::spawn(move || drain(stderr, None));
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        let stopping = cancelled.is_some_and(|flag| flag.load(Ordering::Relaxed));
        if stopping || started.elapsed() > Duration::from_secs(seconds) {
            // yt-dlp may have started ffmpeg: end the whole tree, not one process.
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let _ = Command::new("taskkill")
                    .args(["/T", "/F", "/PID", &child.id().to_string()])
                    .creation_flags(0x08000000)
                    .status();
            }
            let _ = child.kill();
            let _ = child.wait();
            return Err(if stopping {
                "download cancelled"
            } else {
                "the tool took too long; try again"
            }
            .into());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let output = out.join().unwrap_or_default();
    let error = err.join().unwrap_or_default();
    if status.success() {
        Ok(output)
    } else {
        let message = if !error.trim().is_empty() {
            error
        } else if !output.trim().is_empty() {
            // Some tools (winget) explain a non-zero exit on stdout.
            output
        } else {
            "the tool failed".into()
        };
        Err(match status.code() {
            Some(code) => format!("{} [exit 0x{:08X}]", message.trim_end(), code as u32),
            None => message,
        })
    }
}
