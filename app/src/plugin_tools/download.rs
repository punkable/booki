//! Downloads: one at a time, with their progress told as they go.
use super::*;

pub(super) type ActiveDownload = Option<(String, Arc<AtomicBool>)>;

pub(super) static ACTIVE_DOWNLOAD: Mutex<ActiveDownload> = Mutex::new(None);

pub(super) struct DownloadGuard(String);

impl Drop for DownloadGuard {
    fn drop(&mut self) {
        let mut active = ACTIVE_DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner());
        if active.as_ref().is_some_and(|(id, _)| id == &self.0) {
            *active = None;
        }
    }
}
pub fn plugin_cancel_download(id: String) -> bool {
    let active = ACTIVE_DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, flag)) = active.as_ref().filter(|(job, _)| job == &id) {
        flag.store(true, Ordering::Relaxed);
        return true;
    }
    false
}

/// Something is being saved, or a program put in place.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn at_work() -> bool {
    let saves = ACTIVE_DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner());
    saves.is_some() || super::winget::updates_now()
}

/// Progress of the one running download, sent to the dock as it happens.
#[derive(Clone, Default, Debug)]
pub(crate) struct DownloadEvent {
    pub id: String,
    pub state: Goes,
    /// Below zero when it is not known.
    pub percent: f64,
    pub title: String,
    pub path: String,
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) enum Goes {
    #[default]
    Begins,
    On,
    Done,
    Failed,
    Stopped,
}
impl DownloadEvent {
    pub(crate) fn runs(&self) -> bool {
        matches!(self.state, Goes::Begins | Goes::On)
    }
    /// How much of it is here (0–99), if that is known.
    pub(crate) fn part(&self) -> Option<f32> {
        (self.percent >= 0.0).then(|| self.percent.round().min(99.0) as f32)
    }
}

/// The percentage in a `--progress-template` line such as
/// "booki:  42.3%|Title"; None for any other output.
pub(super) fn progress_line(line: &str) -> Option<(f64, String)> {
    let rest = line.strip_prefix("booki:")?;
    let (percent, title) = rest.split_once('|').unwrap_or((rest, ""));
    let value = percent
        .trim()
        .trim_end_matches('%')
        .trim()
        .parse::<f64>()
        .ok()?;
    Some((value.clamp(0.0, 100.0), title.trim().to_string()))
}

/// Download a page's video (or only its audio) with yt-dlp into the chosen
/// folder, or Downloads. Progress arrives as `plugin-download` events; the
/// result is the saved file's path.
pub async fn plugin_download(
    url: String,
    directory: Option<String>,
    format: Option<String>,
    job_id: Option<String>,
    quality: Option<String>,
) -> Result<String, String> {
    let parsed = url.parse::<ureq::http::Uri>().map_err(|_| "invalid link")?;
    if !matches!(parsed.scheme_str(), Some("http" | "https"))
        || parsed.host().is_none()
        || url.len() > 8192
    {
        return Err("use an HTTP or HTTPS link".into());
    }
    let folder = match directory.filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d),
        None => dirs::download_dir().ok_or("choose an existing download folder")?,
    };
    if !folder.is_absolute() || !folder.is_dir() {
        return Err("choose an existing download folder".into());
    }
    let format = format.unwrap_or_else(|| "video".into());
    let quality = quality.unwrap_or_else(|| "best".into());
    if !matches!(quality.as_str(), "best" | "1080" | "720") {
        return Err("unsupported video quality".into());
    }
    let id = job_id
        .filter(|id| id.len() <= 100)
        .unwrap_or_else(|| "legacy-download".into());
    let cancelled = Arc::new(AtomicBool::new(false));
    {
        let mut active = ACTIVE_DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner());
        if active.is_some() {
            return Err("a download is already running".into());
        }
        *active = Some((id.clone(), cancelled.clone()));
    }
    let guard = DownloadGuard(id.clone());
    util::blocking(move || {
        let _guard = guard;
        let emit: Emit = {
            std::sync::Arc::new(move |state, percent, title, path| {
                let id = id.clone();
                crate::bar::hear(crate::bar::News::Download(DownloadEvent {
                    id,
                    state,
                    percent,
                    title,
                    path,
                }));
            })
        };
        emit(Goes::Begins, 0.0, String::new(), String::new());
        let result = match format.as_str() {
            "file" => direct_file(&url, &folder, &emit, &cancelled),
            "gallery" => gallery(&url, &folder, &emit, &cancelled),
            _ => media(
                &url,
                &folder,
                format == "audio",
                &quality,
                &emit,
                &cancelled,
            ),
        };
        match result {
            Ok(path) => {
                emit(Goes::Done, 100.0, String::new(), path.clone());
                Ok(path)
            }
            Err(error) => {
                // Stopping it is a choice, not a failure.
                let state = if cancelled.load(Ordering::Relaxed) {
                    Goes::Stopped
                } else {
                    Goes::Failed
                };
                emit(state, 0.0, String::new(), String::new());
                Err(error)
            }
        }
    })
    .await?
}

pub(super) type Emit = std::sync::Arc<dyn Fn(Goes, f64, String, String) + Send + Sync>;

/// The last printed path in a tool's output (the file it saved).
pub(super) fn last_path(output: &str) -> String {
    output
        .lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with("booki:"))
        .unwrap_or("")
        .to_string()
}

/// Video or audio with yt-dlp. With FFmpeg alongside, the best video and
/// audio streams are merged into an MP4 and audio becomes an MP3; without
/// it, the best single file is kept.
pub(super) fn media(
    url: &str,
    folder: &Path,
    audio: bool,
    quality: &str,
    emit: &Emit,
    cancelled: &AtomicBool,
) -> Result<String, String> {
    let ffmpeg_dir = plugins::find("ffmpeg")
        .and_then(plugins::executable)
        .and_then(|p| p.parent().map(|d| d.to_string_lossy().into_owned()));
    let mut args: Vec<String> = [
        "--ignore-config",
        "--no-playlist",
        "--no-overwrites",
        "--restrict-filenames",
        "--newline",
        "--encoding",
        "utf-8",
        // --print implies --quiet, which hides the progress lines the card follows.
        "--progress",
        "--progress-template",
        "download:booki:%(progress._percent_str)s|%(info.title)s",
        "--print",
        "after_move:filepath",
        "--socket-timeout",
        "20",
    ]
    .map(String::from)
    .to_vec();
    let choice: &[&str] = match (&ffmpeg_dir, audio) {
        (Some(_), true) => &["-f", "bestaudio/best", "-x", "--audio-format", "mp3"],
        (Some(_), false) => &[
            "-f",
            "bv*[ext=mp4]+ba[ext=m4a]/bv*+ba/b",
            "--merge-output-format",
            "mp4",
        ],
        (None, true) => &["-f", "bestaudio[ext=m4a]/bestaudio"],
        (None, false) => &["-f", "best[ext=mp4]/best"],
    };
    if let Some(dir) = &ffmpeg_dir {
        args.extend(["--ffmpeg-location".to_string(), dir.clone()]);
    }
    let mut choice: Vec<String> = choice.iter().map(|s| s.to_string()).collect();
    if !audio && quality != "best" {
        choice[1] = if ffmpeg_dir.is_some() {
            format!("bv*[height<={quality}][ext=mp4]+ba[ext=m4a]/bv*[height<={quality}]+ba/b[height<={quality}]")
        } else {
            format!("best[height<={quality}][ext=mp4]/best[height<={quality}]")
        };
    }
    args.extend(choice);
    args.extend([
        "-P".into(),
        folder.to_string_lossy().into_owned(),
        // Audio extraction may reuse and delete an existing video with the
        // same default filename. Give it its own intermediate/output stem so
        // requesting audio never removes a video the person already saved.
        "-o".into(),
        if audio {
            "%(title).180B-[%(id)s]-audio.%(ext)s".into()
        } else {
            "%(title).180B-[%(id)s].%(ext)s".into()
        },
        "--".into(),
        url.into(),
    ]);
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    let sink = emit.clone();
    let mut last = -1.0f64;
    let output = capture_cancellable(
        &executable("yt-dlp")?,
        &argv,
        1800,
        Some(Box::new(move |line: &str| {
            if let Some((percent, title)) = progress_line(line) {
                // One event per whole percent is plenty for a ring.
                if percent.floor() != last.floor() || percent >= 100.0 {
                    last = percent;
                    sink(Goes::On, percent, title, String::new());
                }
            }
        })),
        Some(cancelled),
    )?;
    Ok(last_path(&output))
}

/// Image galleries and posts with gallery-dl, one file at a time; the count
/// of saved files cannot be converted to a known total percentage.
pub(super) fn gallery(
    url: &str,
    folder: &Path,
    emit: &Emit,
    cancelled: &AtomicBool,
) -> Result<String, String> {
    let target = folder.to_string_lossy().into_owned();
    let sink = emit.clone();
    let output = capture_cancellable(
        &executable("gallery-dl")?,
        &["--config-ignore", "--no-input", "-D", &target, "--", url],
        1800,
        Some(Box::new(move |line: &str| {
            let path = line.trim().trim_start_matches("# ");
            if Path::new(path).is_absolute() {
                let shown = Path::new(path)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                sink(Goes::On, -1.0, shown, String::new());
            }
        })),
        Some(cancelled),
    )?;
    let last = last_path(&output);
    let last = last.trim_start_matches("# ").to_string();
    Ok(if last.is_empty() { target } else { last })
}

pub(super) fn reserved_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit())
}

/// A direct link to a file (a PDF, an archive, an image…), fetched by Booki
/// itself with the same bounds as plugin downloads.
pub(super) fn direct_file(
    url: &str,
    folder: &Path,
    emit: &Emit,
    cancelled: &AtomicBool,
) -> Result<String, String> {
    if cancelled.load(Ordering::Relaxed) {
        return Err("download cancelled".into());
    }
    let name = url
        .split(['?', '#'])
        .next()
        .and_then(|u| u.rsplit('/').next())
        .map(|n| {
            util::percent_decoded(n)
                .chars()
                .filter(|c| c.is_alphanumeric() || "._- ".contains(*c))
                .collect::<String>()
        })
        // Windows trims trailing dots and spaces, and device names (CON,
        // NUL, COM1…) are not files: neither may become the name.
        .map(|n| n.trim_end_matches(['.', ' ']).to_string())
        .filter(|n| !n.is_empty() && !n.starts_with('.') && !reserved_name(n))
        .unwrap_or_else(|| "download".into());
    let mut path = folder.join(&name);
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (name.clone(), String::new()),
    };
    let mut n = 1;
    while path.exists() {
        path = folder.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    let agent = crate::reach::agent(
        ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            // A whole-body budget, not a stall check: a minute failed every large
            // file. Four hours still frees the download turn from a dead server.
            .timeout_global(Some(Duration::from_secs(4 * 3600)))
            .build(),
    );
    let mut response = agent
        .get(url)
        .header("User-Agent", "Booki")
        .call()
        .map_err(|_| "download failed".to_string())?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    const LIMIT: u64 = 4 * 1024 * 1024 * 1024;
    // A suffix, not a new extension, and never over an existing file.
    let partial = PathBuf::from(format!("{}.booki-part", path.to_string_lossy()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&partial)
        .map_err(|e| e.to_string())?;
    let mut reader = response.body_mut().as_reader();
    let mut buffer = vec![0u8; 256 * 1024];
    let (mut done, mut last) = (0u64, -1i64);
    let copied: Result<(), String> = (|| loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err("download cancelled".into());
        }
        let n = reader
            .read(&mut buffer)
            .map_err(|_| "download interrupted".to_string())?;
        if cancelled.load(Ordering::Relaxed) {
            return Err("download cancelled".into());
        }
        if n == 0 {
            return Ok(());
        }
        done += n as u64;
        if done > LIMIT {
            return Err("download too large".into());
        }
        std::io::Write::write_all(&mut file, &buffer[..n]).map_err(|e| e.to_string())?;
        if let Some(percent) = (done * 100).checked_div(total) {
            let percent = (percent as i64).min(99);
            if percent != last {
                last = percent;
                emit(Goes::On, percent as f64, name.clone(), String::new());
            }
        }
    })();
    drop(file);
    if let Err(error) = copied {
        let _ = std::fs::remove_file(&partial);
        return Err(error);
    }
    crate::snapshot::replace(&partial, &path).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}
