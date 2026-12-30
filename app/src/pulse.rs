//! Protocol 2 is deliberately separate from the old recorder and editor.
//! A preview build accepts only the worker pinned at compile time.
pub(crate) const PREVIEW: bool = option_env!("BOOKI_PULSE_SHA256").is_some();

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Passed(u64),
    Missing,
    Failed,
}
pub(crate) fn index(effect: &str) -> Option<usize> {
    ["mic", "green", "blur"].iter().position(|&s| s == effect)
}
#[cfg(any(windows, test))]
fn parse(ok: bool, stdout: &str) -> Outcome {
    if !ok {
        return if stdout.lines().last() == Some("ERROR MISSING") {
            Outcome::Missing
        } else {
            Outcome::Failed
        };
    }
    if stdout.lines().last() != Some("OK") {
        return Outcome::Failed;
    }
    for line in stdout.lines() {
        let fields = line.split_ascii_whitespace().collect::<Vec<_>>();
        if let ["ACTIVE", "PRIVATE_KIB", private, "WORKING_KIB", working, "PEAK_WORKING_KIB", peak] =
            fields.as_slice()
        {
            if let (Ok(_), Ok(n), Ok(_)) = (
                private.parse::<u64>(),
                working.parse::<u64>(),
                peak.parse::<u64>(),
            ) {
                return Outcome::Passed(n.div_ceil(1024));
            }
        }
    }
    Outcome::Failed
}
pub(crate) static RESULTS: std::sync::Mutex<[Option<Outcome>; 3]> =
    std::sync::Mutex::new([None; 3]);
pub(crate) static RUNNING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
pub(crate) fn run(effect: &str) -> Outcome {
    use std::{
        io::Read,
        os::windows::process::CommandExt,
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let attempt = || -> Option<Outcome> {
        index(effect)?;
        let path = crate::media_update::pulse_worker()?;
        let mut task = Command::new(&path)
            .args(["--probe", effect])
            .current_dir(path.parent()?)
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let begin = Instant::now();
        loop {
            match task.try_wait() {
                Ok(Some(status)) => {
                    let mut out = String::new();
                    task.stdout
                        .take()?
                        .take(1024)
                        .read_to_string(&mut out)
                        .ok()?;
                    return Some(parse(status.success(), &out));
                }
                Ok(None) if begin.elapsed() < Duration::from_secs(45) => {
                    std::thread::sleep(Duration::from_millis(50))
                }
                _ => {
                    let _ = task.kill();
                    let _ = task.wait();
                    return None;
                }
            }
        }
    };
    attempt().unwrap_or(Outcome::Failed)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_response_exposes_only_a_number_or_a_closed_code() {
        let line = "ACTIVE PRIVATE_KIB 2100 WORKING_KIB 8193 PEAK_WORKING_KIB 9012\nOK\n";
        assert_eq!(parse(true, line), Outcome::Passed(9));
        assert_eq!(parse(false, line), Outcome::Failed);
        assert_eq!(parse(false, "ERROR MISSING\n"), Outcome::Missing);
        assert_eq!(parse(true, "PRIVATE DATA\nOK"), Outcome::Failed);
        assert_eq!(index("START"), None);
        assert_eq!(index("EDITOR"), None);
    }
    #[test]
    fn old_media_preferences_do_not_enable_pulse() {
        let tools: crate::config::MediaTools =
            serde_json::from_str(r#"{"pulso":true,"estudio":true,"mic":true}"#).unwrap();
        assert!(!tools.pulse);
        assert!(tools.pulso && tools.estudio && tools.mic);
    }
}
