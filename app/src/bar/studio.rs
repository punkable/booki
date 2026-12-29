//! Booki owns the dock, command routing and presentation. Workers only see
//! explicit commands over their inherited pipes, never the settings file.
use super::layout::Length;
use super::tiles::{Face, Tile};
use super::words::Words;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(super) enum State {
    Idle,
    Starting,
    Recording,
    Paused,
    Ready,
    Saving,
    Saved,
    Failed,
    Interrupted,
}
use State::*;
static FAILURE: std::sync::Mutex<&'static str> = std::sync::Mutex::new("pulso.startError");

// The worker can only select a translated message. Never display process output.
fn failure_key(line: &str, started: bool) -> &'static str {
    match line {
        "ERROR FOLDER" if started => "pulso.saveError",
        "ERROR FOLDER" => "pulso.destination",
        "ERROR DISPLAY" => "pulso.displayError",
        "ERROR WINDOW" => "pulso.interrupted",
        "ERROR AUDIO" => "pulso.audioError",
        "ERROR ENCODER" => "pulso.encodeError",
        "ERROR FFMPEG" => "pulso.needs",
        "ERROR SAVE" => "pulso.saveError",
        _ if started => "pulso.saveError",
        _ => "pulso.startError",
    }
}
static STATUS: AtomicU8 = AtomicU8::new(0);
pub(super) static WINDOW_CAPTURE: AtomicBool = AtomicBool::new(false);
pub(super) static PRACTICE: AtomicBool = AtomicBool::new(false);
static MODE: AtomicBool = AtomicBool::new(false);
pub(super) static TESTING: AtomicBool = AtomicBool::new(false);
pub(super) static EXPORTING: AtomicBool = AtomicBool::new(false);
pub(super) fn state() -> State {
    [
        Idle,
        Starting,
        Recording,
        Paused,
        Ready,
        Saving,
        Saved,
        Failed,
        Interrupted,
    ][STATUS.load(Ordering::Acquire) as usize]
}
impl State {
    pub(super) fn glyph(self) -> &'static str {
        match self {
            Recording => "pulso-record",
            Paused => "pulso-pausa",
            _ => "pulso-pulso",
        }
    }
    pub(super) fn active(self) -> bool {
        matches!(self, Starting | Recording | Paused | Saving | Ready)
    }
    pub(super) fn label(self) -> &'static str {
        match self {
            Idle => "w.pulso",
            Starting | Saving => "pulso.wait",
            Recording => "pulso.live",
            Paused => "pulso.paused",
            Ready => "pulso.next",
            Saved => "pulso.saved",
            Failed => *FAILURE.lock().unwrap_or_else(|e| e.into_inner()),
            Interrupted if WINDOW_CAPTURE.load(Ordering::Acquire) => "pulso.interrupted",
            Interrupted => "pulso.lost",
        }
    }
    pub(super) fn accepts(self, action: &str) -> bool {
        match action {
            "PAUSE" => self == Recording,
            "RESUME" => matches!(self, Paused | Ready),
            "CUT" => matches!(self, Recording | Paused),
            "STOP" => matches!(self, Recording | Paused | Ready),
            _ => false,
        }
    }
}
pub(super) fn panel() -> bool {
    MODE.load(Ordering::Relaxed)
}
#[derive(Default)]
pub(super) struct Timing {
    pub elapsed: std::time::Duration,
    pub since: Option<std::time::Instant>,
    pub take: u32,
}
impl Timing {
    fn update(&mut self, next: State, now: std::time::Instant) {
        if let Some(t) = self.since.take() {
            self.elapsed += now.saturating_duration_since(t);
        }
        match next {
            Starting => {
                *self = Self {
                    take: 1,
                    ..Default::default()
                }
            }
            Recording => self.since = Some(now),
            Ready => {
                self.take += 1;
                self.elapsed = Default::default();
            }
            _ => {}
        }
    }
}
pub(super) static TIMING: std::sync::LazyLock<std::sync::Mutex<Timing>> =
    std::sync::LazyLock::new(Default::default);
pub(super) static PEAKS: [std::sync::atomic::AtomicU16; 2] =
    [const { std::sync::atomic::AtomicU16::new(0) }; 2];

pub(super) fn controls(
    tiles: &mut Vec<Tile>,
    words: &Words,
    opts: &crate::config::MediaTools,
    secondary: Option<bool>,
) {
    let current = state();
    if !current.active() && !opts.pulso && !opts.estudio {
        MODE.store(false, Ordering::Relaxed);
        return;
    }
    layout_controls(tiles, words, opts, current, panel(), secondary);
}
pub(super) fn layout_controls(
    tiles: &mut Vec<Tile>,
    words: &Words,
    opts: &crate::config::MediaTools,
    current: State,
    mode: bool,
    secondary: Option<bool>,
) {
    let normal = !mode;
    if normal {
        if !current.active() {
            return;
        }
        // A pinned widget already returns to the controls. Only add a fallback when absent.
        if tiles
            .iter()
            .any(|tile| matches!(&tile.face, Face::Card(c) if c.glyph==current.glyph()))
        {
            return;
        }
    }
    if !normal {
        tiles.clear()
    }
    let mut add = |id: &str, key: &str, glyph, lit| {
        tiles.push(Tile {
            id: format!(":pulso:{id}"),
            length: Length::Icon,
            face: Face::Action {
                glyph,
                lit,
                plate: true,
                cover: None,
            },
            name: words.get(key).into(),
            detail: words
                .get(match id {
                    "CUT" => "pulso.cutHelp",
                    "PAUSE" => "pulso.pauseHelp",
                    "STOP" => "pulso.stopHelp",
                    "MOVE" => "pulso.moveHelp",
                    "PREPARE" => "pulso.prepareHelp",
                    "EDITOR" => "pulso.edit",
                    "SWAP" if mode => "pulso.swapHelp",
                    _ => current.label(),
                })
                .into(),
            running: 0,
            waiting: false,
            count: 0,
        })
    };
    if mode && !current.active() {
        if opts.pulso {
            add("PREPARE", "pulso.prepare", "pulso-record", false);
        }
        if opts.estudio {
            add("EDITOR", "pulso.editor", "pulso-timeline", false);
        }
    }
    if mode && current.active() {
        for (id, key, glyph) in [
            ("PAUSE", "pulso.pause", "pulso-pausa"),
            ("RESUME", "pulso.resume", "pulso-reanudar"),
            ("CUT", "pulso.cut", "pulso-cortar"),
            ("STOP", "pulso.stop", "pulso-detener"),
        ] {
            if current.accepts(id) {
                add(
                    id,
                    if id == "RESUME" && current == Ready {
                        "pulso.next"
                    } else {
                        key
                    },
                    glyph,
                    id == "STOP",
                )
            }
        }
    }
    if let (true, Some(away)) = (mode, secondary) {
        if away {
            add("MOVE", "pulso.back", "pulso-return", false);
        } else {
            add("MOVE", "pulso.move", "pulso-monitor", false);
        }
    }
    add(
        "SWAP",
        if normal { current.label() } else { "tab.dock" },
        if normal { current.glyph() } else { "dock" },
        false,
    );
}

#[derive(Clone)]
pub(super) struct Review {
    pub source: std::path::PathBuf,
    #[cfg(windows)]
    stamp: (u64, std::time::SystemTime),
    pub cuts: Vec<(u64, u64)>,
    pub selected: Vec<bool>,
}
pub(super) static REVIEW: std::sync::Mutex<Option<Review>> = std::sync::Mutex::new(None);
pub(super) static LOCAL_TAKES: AtomicBool = AtomicBool::new(false);

fn recording_dirs(custom: &str) -> (Option<std::path::PathBuf>, Option<std::path::PathBuf>) {
    if !custom.is_empty() {
        return (Some(custom.into()), None);
    }
    let primary = dirs::video_dir().map(|dir| dir.join(env!("BOOKI_DATA")));
    // Outside the installation and caches. Never silently change a custom destination.
    let local = dirs::home_dir().map(|dir| dir.join(format!("{} Recordings", env!("BOOKI_DATA"))));
    (primary, local)
}

fn writable(path: &std::path::Path) -> bool {
    use std::io::Write;
    if !path.is_absolute() || std::fs::create_dir_all(path).is_err() {
        return false;
    }
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let test = path.join(format!(".pulso-{}-{unique}.tmp", std::process::id()));
    let Ok(mut file) = std::fs::File::create_new(&test) else {
        return false;
    };
    let ok = file.write_all(&[0]).is_ok();
    drop(file);
    std::fs::remove_file(test).is_ok() && ok
}

fn choose_destination(
    primary: Option<&std::path::Path>,
    local: Option<&std::path::Path>,
) -> Result<(std::path::PathBuf, bool), &'static str> {
    if let Some(folder) = primary.filter(|p| writable(p)) {
        return Ok((folder.into(), false));
    }
    local
        .filter(|p| writable(p))
        .map(|p| (p.into(), true))
        .ok_or("pulso.destination")
}

#[cfg(windows)]
mod worker {
    use super::super::{
        prefs_stage::{know, Fact},
        screen::{tell, Tell},
    };
    use super::*;
    use crate::{config, host, plugins};

    use std::{
        io::{BufRead, BufReader, Write},
        os::windows::process::CommandExt,
        path::PathBuf,
        process::{Command, Stdio},
        sync::Mutex,
        thread,
    };
    static INPUT: Mutex<Option<std::process::ChildStdin>> = Mutex::new(None);
    fn change(next: State) {
        TIMING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .update(next, std::time::Instant::now());
        for peak in &PEAKS {
            peak.store(0, Ordering::Relaxed);
        }
        if matches!(next, Saved | Interrupted) {
            MODE.store(false, Ordering::Relaxed);
        }
        STATUS.store(next as u8, Ordering::Release);
        tell(Tell::Studio);
    }
    fn notice(ok: bool) {
        know(Fact::Told(
            if ok { 0 } else { 3 },
            if ok { "pulso.saved" } else { "pulso.failed" },
        ));
    }
    fn binary(editor: bool) -> Option<Command> {
        let path = crate::media_update::executable(editor)?;
        let dir = path.parent()?.to_path_buf();
        let mut cmd = Command::new(path);
        cmd.env_remove("BOOKI_MEDIA_ALPHA");
        if cfg!(booki_alpha) {
            cmd.env("BOOKI_MEDIA_ALPHA", "1");
        }
        cmd.creation_flags(0x08000000)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Some(cmd)
    }
    pub(in crate::bar) fn appearance(skin: &crate::bar::skin::Skin, animate: bool) {
        let [r, g, b] = skin.mark;
        let [fr, fg, fb] = skin.fill.0;
        *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = format!(
            "{r},{g},{b},{fr},{fg},{fb},{},{},{}",
            skin.radius.round() as i32,
            skin.fill.1,
            animate as u8
        );
    }
    static LOOK: Mutex<String> = Mutex::new(String::new());
    fn program(editor: bool) -> Option<Command> {
        prepare(editor).ok()
    }
    fn prepare(editor: bool) -> Result<Command, &'static str> {
        let mut cmd = binary(editor).ok_or("pulso.worker")?;
        cmd.env(
            "PULSO_LOOK",
            LOOK.lock().unwrap_or_else(|e| e.into_inner()).as_str(),
        );
        let ffmpeg = plugins::find("ffmpeg")
            .and_then(plugins::own_executable)
            .ok_or("pulso.needs")?;
        if !editor {
            cmd.arg(if PRACTICE.load(Ordering::Acquire) {
                "--practice"
            } else if WINDOW_CAPTURE.load(Ordering::Acquire) {
                "--window"
            } else {
                "--primary"
            });
        }
        cmd.arg(ffmpeg);
        Ok(cmd)
    }
    pub(in crate::bar) fn devices() {
        thread::spawn(|| {
            let Some(mut cmd) = binary(false) else { return };
            let Ok(out) = cmd.arg("--devices").stdout(Stdio::piped()).output() else {
                return;
            };
            let rows = String::from_utf8_lossy(&out.stdout)
                .lines()
                .filter_map(|s| {
                    let mut fields = s.splitn(3, '\t');
                    Some((
                        fields.next()?.into(),
                        fields.next()?.into(),
                        fields.next()?.into(),
                    ))
                })
                .collect();
            know(Fact::Endpoints(rows));
        });
    }
    fn endpoints(cmd: &mut Command, opts: &config::MediaTools) {
        cmd.env("PULSO_INPUT", &opts.input)
            .env("PULSO_OUTPUT", &opts.output)
            .env(
                "PULSO_MIC_LOSS",
                if opts.mic_loss.is_empty() {
                    "default"
                } else {
                    &opts.mic_loss
                },
            )
            .env(
                "PULSO_PC_LOSS",
                if opts.pc_loss.is_empty() {
                    "retry"
                } else {
                    &opts.pc_loss
                },
            );
    }
    fn level(s: &str) {
        if let Some((source, raw)) = s.split_once(' ') {
            if let Ok(peak) = raw.parse::<u16>() {
                PEAKS[usize::from(source == "mic")].fetch_max(peak, Ordering::Relaxed);
                know(Fact::Levels(source == "mic", peak))
            }
        }
    }
    fn test_audio(opts: config::MediaTools, listen: bool) -> Option<()> {
        let mut cmd = binary(false)?;
        endpoints(&mut cmd, &opts);
        let mut child = cmd
            .arg(if listen { "--listen" } else { "--levels" })
            .arg(if opts.mic { "mix" } else { "pc" })
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        for line in BufReader::new(child.stdout.take()?)
            .lines()
            .map_while(Result::ok)
        {
            if let Some(val) = line.strip_prefix("LEVEL ") {
                level(val)
            }
            if line.starts_with("LOST ") {
                know(Fact::Told(3, "pulso.lost"))
            }
        }
        child.wait().ok()?.success().then_some(())
    }
    fn record(opts: config::MediaTools) -> Result<State, &'static str> {
        let (primary, local) = recording_dirs(&opts.folder);
        let (folder, fallback) = choose_destination(primary.as_deref(), local.as_deref())?;
        let result = record_at(&opts, folder, fallback);
        // No new picker and no replay after a frame was acknowledged.
        if result == Err("pulso.destination")
            && !fallback
            && !WINDOW_CAPTURE.load(Ordering::Acquire)
        {
            if let Some(other) = local.filter(|p| writable(p)) {
                return record_at(&opts, other, true);
            }
        }
        result
    }
    fn record_at(
        opts: &config::MediaTools,
        folder: PathBuf,
        fallback: bool,
    ) -> Result<State, &'static str> {
        let mut cmd = prepare(false)?;
        cmd.env("PULSO_ENCODER", &opts.encoder)
            .env("PULSO_STATUS_V1", "1");
        endpoints(&mut cmd, opts);
        let mut child = cmd
            .arg(folder)
            .args([
                if opts.fast { "60" } else { "30" },
                if opts.qhd { "1440" } else { "1080" },
                if opts.silent {
                    "silent"
                } else if opts.mic {
                    "mix"
                } else {
                    "pc"
                },
            ])
            .args(opts.monthly.then_some("--monthly"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| "pulso.worker")?;
        *INPUT.lock().unwrap_or_else(|e| e.into_inner()) = child.stdin.take();
        let mut saved = None;
        let mut started = false;
        let mut failure = None;
        for line in BufReader::new(child.stdout.take().ok_or("pulso.worker")?)
            .lines()
            .map_while(Result::ok)
        {
            match line.as_str() {
                "CANCELLED" => {
                    saved = Some(Idle);
                    break;
                }
                "RECORDING" => {
                    if !started {
                        LOCAL_TAKES.store(fallback, Ordering::Release);
                        if fallback {
                            super::super::desk::pulso_notice("pulso.localTakes");
                        }
                    }
                    started = true;
                    change(Recording);
                }
                "CPU" => super::super::desk::pulso_notice("pulso.cpuFallback"),
                "PAUSED" => change(Paused),
                "READY" => change(Ready),
                s if s.starts_with("LEVEL ") => level(&s[6..]),
                s if s.starts_with("LOST ") || s.starts_with("RESTORED ") => {
                    let key = if s.starts_with("LOST ") {
                        "pulso.lost"
                    } else {
                        "pulso.restored"
                    };
                    know(Fact::Told(2, key));
                    super::super::desk::fail(key);
                }
                "INTERRUPTED" => {
                    saved = Some(Interrupted);
                    break;
                }
                "SAVED" => {
                    saved = Some(Saved);
                    break;
                }
                _ => {
                    failure = Some(failure_key(&line, started));
                    break;
                }
            }
        }
        INPUT.lock().unwrap_or_else(|e| e.into_inner()).take();
        if saved.is_none() {
            let _ = child.kill();
        }
        let success = child.wait().is_ok_and(|s| s.success());
        saved
            .filter(|_| success)
            .ok_or_else(|| failure.unwrap_or_else(|| failure_key("", started)))
    }
    fn stamp(path: &std::path::Path) -> Option<(u64, std::time::SystemTime)> {
        let meta = path.metadata().ok()?;
        Some((meta.len(), meta.modified().ok()?))
    }
    fn analyze(input: PathBuf) -> Option<Review> {
        let initial = stamp(&input)?;
        let out = program(true)?
            .arg(&input)
            .args(["1500", "analyze"])
            .stdout(Stdio::piped())
            .output()
            .ok()?;
        if !out.status.success() || stamp(&input)? != initial {
            return None;
        }
        let mut cuts = Vec::new();
        for line in std::str::from_utf8(&out.stdout).ok()?.lines() {
            let (a, b) = line.split_once('-')?;
            let (a, b) = (a.parse::<u64>().ok()?, b.parse::<u64>().ok()?);
            if cuts.len() >= 48 || a >= b || cuts.last().is_some_and(|&(_, end)| a < end) {
                return None;
            }
            cuts.push((a, b));
        }
        Some(Review {
            source: input,
            stamp: initial,
            selected: vec![true; cuts.len()],
            cuts,
        })
    }
    fn review(action: &str) -> Option<()> {
        let new = if action == "ANALYZE" {
            let Some(path) = host::pick(
                false,
                "Estudio",
                Some(("Video", &["mp4", "mkv", "mov", "webm"])),
            ) else {
                return Some(());
            };
            analyze(path)?
        } else {
            let mut r = REVIEW.lock().ok()?.clone()?;
            r.selected = crate::assistant::studio::suggest(&r.cuts)?;
            r
        };
        *REVIEW.lock().ok()? = Some(new);
        Some(())
    }
    fn export(mut opts: config::MediaTools, apply: bool) -> Option<bool> {
        let mut cmd = program(true)?;
        cmd.env("PULSO_ENCODER", &opts.encoder);
        let mut removal = None;
        let input = if apply {
            let Some(r) = REVIEW.lock().ok()?.clone() else {
                return Some(false);
            };
            opts.transition.clear();
            opts.music = false;
            opts.overlay = false;
            let spans = r
                .cuts
                .iter()
                .zip(r.selected)
                .filter(|(_, on)| *on)
                .map(|((a, b), _)| format!("{a}-{b}"))
                .collect::<Vec<_>>();
            if spans.is_empty() {
                return Some(false);
            }
            removal = Some((r.stamp, spans.join(",")));
            r.source
        } else {
            host::pick(
                false,
                "Estudio",
                Some(("Video", &["mp4", "mkv", "mov", "webm"])),
            )?
        };
        let joining = matches!(opts.transition.as_str(), "fade" | "slide" | "dissolve");
        let second = if joining {
            Some(host::pick(
                false,
                "Estudio · 2",
                Some(("Video", &["mp4", "mkv", "mov", "webm"])),
            )?)
        } else {
            None
        };
        let overlay = if opts.overlay && !joining {
            Some(host::pick(
                false,
                "Overlay",
                Some(("Image / Video", &["png", "jpg", "mp4", "mov"])),
            )?)
        } else {
            None
        };
        let music = if opts.music && !joining {
            let music = host::pick(
                false,
                "Estudio · Audio",
                Some(("Audio", &["wav", "mp3", "m4a", "flac", "ogg"])),
            )?;
            Some(music)
        } else {
            None
        };
        let output = host::save("Booki.mp4", Some(("MP4", &["mp4"])))?;
        if output.exists() {
            return Some(false);
        }
        cmd.arg(&input).arg(output).args([
            if opts.vertical {
                if opts.crop {
                    "crop"
                } else {
                    "vertical"
                }
            } else {
                "horizontal"
            },
            if opts.export_qhd { "1440" } else { "1080" },
        ]);
        if let Some((initial, cuts)) = removal {
            if stamp(&input) != Some(initial) {
                return Some(false);
            }
            cmd.arg("--remove").arg(cuts);
        }
        if let Some(clip) = second {
            let ms = match opts.duration.as_str() {
                "200" => "200",
                "800" => "800",
                _ => "400",
            };
            cmd.arg("--next").arg(clip).args([
                "--transition",
                &opts.transition,
                "--duration-ms",
                ms,
            ]);
        }
        if let Some(path) = overlay {
            cmd.arg("--overlay").arg(path);
        }
        if let Some(path) = music {
            cmd.arg("--music").arg(path);
        }
        Some(cmd.status().is_ok_and(|s| s.success()))
    }
    pub(in crate::bar) fn sync_installed() {
        thread::spawn(|| {
            let mut updated = false;
            let mut failed = false;
            for editor in [false, true] {
                let mut retries = 0;
                loop {
                    let cfg = config::snapshot();
                    let opts = &cfg.media_tools;
                    if opts.manual_updates || !(if editor { opts.estudio } else { opts.pulso }) {
                        break;
                    }
                    if state().active()
                        || TESTING.load(Ordering::Acquire)
                        || EXPORTING.load(Ordering::Acquire)
                        || crate::media_update::busy()
                    {
                        thread::sleep(std::time::Duration::from_secs(5));
                        continue;
                    }
                    match crate::media_update::sync_installed(editor, opts) {
                        Ok(changed) => updated |= changed,
                        Err("media.busy") => continue,
                        Err("media.network") if retries == 0 => {
                            retries += 1;
                            thread::sleep(std::time::Duration::from_secs(30));
                            continue;
                        }
                        Err(_) => failed = true,
                    }
                    tell(Tell::Studio);
                    break;
                }
            }
            if failed {
                super::super::desk::fail("media.autoFailed");
            } else if updated {
                super::super::desk::pulso_notice("media.autoDone");
            }
        });
    }
    pub(in crate::bar) fn dispatch(action: &str, opts: config::MediaTools) {
        let current = state();
        match action {
            "UPDATE-PULSO" | "UPDATE-ESTUDIO" | "BACK-PULSO" | "BACK-ESTUDIO" => {
                let editor = action.ends_with("ESTUDIO");
                if current.active()
                    || TESTING.load(Ordering::Acquire)
                    || EXPORTING.load(Ordering::Acquire)
                {
                    know(Fact::Told(0, "media.busy"));
                    return;
                }
                crate::media_update::start(editor, action.starts_with("BACK-"), |ok, key| {
                    know(Fact::Told(if ok { 1 } else { 3 }, key));
                    tell(Tell::Studio);
                });
                tell(Tell::Studio);
            }
            "CHECK-DEST" if opts.pulso && !current.active() => {
                thread::spawn(move || {
                    let (primary, local) = recording_dirs(&opts.folder);
                    let (level, key) =
                        match choose_destination(primary.as_deref(), local.as_deref()) {
                            Ok((_, false)) => (1, "pulso.writable"),
                            Ok((_, true)) => (2, "pulso.willUseLocal"),
                            Err(key) => (3, key),
                        };
                    know(Fact::Told(level, key));
                });
            }
            "OPEN-TAKES" if opts.pulso => {
                thread::spawn(move || {
                    let (primary, local) = recording_dirs(&opts.folder);
                    let path = if opts.folder.is_empty() && LOCAL_TAKES.load(Ordering::Acquire) {
                        local
                    } else {
                        primary.filter(|p| p.is_dir()).or(local)
                    };
                    let ok = path
                        .filter(|p| p.is_absolute() && p.is_dir())
                        .is_some_and(|p| crate::apps::launch(&p.to_string_lossy(), &[]).is_ok());
                    if !ok {
                        super::super::desk::fail("pulso.destination");
                    }
                });
            }
            "DEVICES" => devices(),
            "LEVELS" | "LISTEN"
                if opts.pulso
                    && !opts.silent
                    && !current.active()
                    && !TESTING.swap(true, Ordering::AcqRel) =>
            {
                let listen = action == "LISTEN";
                tell(Tell::Studio);
                thread::spawn(move || {
                    let ok = test_audio(opts, listen).is_some();
                    TESTING.store(false, Ordering::Release);
                    if !ok {
                        know(Fact::Told(3, "pulso.failed"))
                    }
                    tell(Tell::Studio);
                });
            }
            "START" | "WINDOW" | "PRACTICE" if opts.pulso && !current.active() => {
                if TESTING.load(Ordering::Acquire)
                    || (crate::media_update::busy()
                        && crate::media_update::status(false).version.is_none())
                {
                    super::super::desk::pulso_notice("media.busy");
                    return;
                }
                PRACTICE.store(action == "PRACTICE", Ordering::Release);
                MODE.store(true, Ordering::Relaxed);
                WINDOW_CAPTURE.store(action == "WINDOW", Ordering::Release);
                change(Starting);
                thread::spawn(move || match record(opts) {
                    Ok(next) => change(next),
                    Err(key) => {
                        *FAILURE.lock().unwrap_or_else(|e| e.into_inner()) = key;
                        change(Failed);
                        super::super::desk::fail(key);
                    }
                });
            }
            "SWAP" if current.active() || opts.pulso || opts.estudio => {
                MODE.fetch_xor(true, Ordering::Relaxed);
                tell(Tell::Studio);
            }
            "TIMELINE" | "TAKES" if opts.estudio => {
                let show_takes = action == "TAKES";
                static OPEN: AtomicBool = AtomicBool::new(false);
                if OPEN.swap(true, Ordering::AcqRel) {
                    return;
                }
                thread::spawn(move || {
                    let ok = program(true)
                        .and_then(|mut cmd| {
                            let (primary, local) = recording_dirs(&opts.folder);
                            cmd.env_remove("PULSO_LIBRARY")
                                .env_remove("PULSO_LIBRARY_ALT");
                            let (library, other) = if primary.is_none()
                                || (local.is_some() && LOCAL_TAKES.load(Ordering::Acquire))
                            {
                                (local, primary)
                            } else {
                                (primary, local)
                            };
                            if let Some(path) = other {
                                cmd.env("PULSO_LIBRARY_ALT", path);
                            }
                            for (key, exe) in [
                                ("PULSO_DOCK_BYTES", std::env::current_exe().ok()),
                                ("PULSO_WORKER_BYTES", crate::media_update::executable(false)),
                            ] {
                                cmd.env_remove(key);
                                if let Some(size) =
                                    exe.and_then(|p| p.metadata().ok()).map(|m| m.len())
                                {
                                    cmd.env(key, size.to_string());
                                }
                            }
                            cmd.env("PULSO_SHOW_TAKES", if show_takes { "1" } else { "0" });
                            if let Some(path) = library {
                                cmd.env("PULSO_LIBRARY", path);
                            }
                            cmd.env("PULSO_ENCODER", &opts.encoder)
                                .env("PULSO_AUTOSAVE", &opts.autosave)
                                .args([
                                    "--timeline",
                                    if opts.vertical {
                                        if opts.crop {
                                            "crop"
                                        } else {
                                            "vertical"
                                        }
                                    } else {
                                        "horizontal"
                                    },
                                    if opts.export_qhd { "1440" } else { "1080" },
                                ]);
                            crate::assistant::speech::launch(&mut cmd).ok()
                        })
                        .is_some_and(|s| s.success());
                    OPEN.store(false, Ordering::Release);
                    if !ok {
                        notice(false);
                    }
                    tell(Tell::Studio);
                });
            }
            "DISCARD" if opts.estudio && !EXPORTING.load(Ordering::Acquire) => {
                REVIEW.lock().unwrap_or_else(|e| e.into_inner()).take();
                tell(Tell::Studio);
            }
            id if opts.estudio && id.starts_with("SKIP:") && !EXPORTING.load(Ordering::Acquire) => {
                if let Some(slot) = REVIEW
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .as_mut()
                    .and_then(|r| r.selected.get_mut(id[5..].parse::<usize>().ok()?))
                {
                    *slot = !*slot;
                }
                tell(Tell::Studio);
            }
            "ANALYZE" | "ADVISE" if opts.estudio && !EXPORTING.swap(true, Ordering::AcqRel) => {
                let task = action.to_owned();
                tell(Tell::Studio);
                thread::spawn(move || {
                    if review(&task).is_none() {
                        notice(false)
                    }
                    EXPORTING.store(false, Ordering::Release);
                    tell(Tell::Studio);
                });
            }
            "EXPORT" | "APPLY" if opts.estudio && !EXPORTING.swap(true, Ordering::AcqRel) => {
                let apply = action == "APPLY";
                tell(Tell::Studio);
                thread::spawn(move || {
                    let audible = !opts.quiet;
                    let outcome = export(opts, apply);
                    EXPORTING.store(false, Ordering::Release);
                    if let Some(ok) = outcome {
                        notice(ok);
                        if audible && !state().active() && !TESTING.load(Ordering::Acquire) {
                            if let Some(mut cmd) = binary(true) {
                                let _ = cmd
                                    .args(["--cue", if ok { "ready" } else { "error" }])
                                    .status();
                            }
                        }
                    }
                    tell(Tell::Studio);
                });
            }
            action if current.accepts(action) => {
                // Only one short fixed command can be outstanding at a time.
                let mut guard = INPUT.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(input) = guard.as_mut() {
                    change(Saving);
                    if writeln!(input, "{action}").is_err() {
                        guard.take();
                    }
                }
            }
            _ => {}
        }
    }
}
#[cfg(windows)]
pub(super) use worker::{appearance, devices, dispatch, sync_installed};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_widget_switches_modes_without_starting_a_capture() {
        let words = super::super::words::words("es");
        let mut opts = crate::config::MediaTools {
            pulso: true,
            estudio: true,
            ..Default::default()
        };
        let commands = |state, mode, opts: &crate::config::MediaTools| {
            let mut tiles = Vec::new();
            layout_controls(&mut tiles, words, opts, state, mode, None);
            tiles
                .into_iter()
                .map(|t| {
                    let Face::Action { glyph, .. } = t.face else {
                        panic!()
                    };
                    assert!(super::super::words::glyph(glyph).is_some());
                    t.id.trim_start_matches(":pulso:").to_string()
                })
                .collect::<Vec<_>>()
        };
        assert!(commands(Idle, false, &opts).is_empty());
        assert_eq!(commands(Idle, true, &opts), ["PREPARE", "EDITOR", "SWAP"]);
        assert_eq!(
            commands(Recording, true, &opts),
            ["PAUSE", "CUT", "STOP", "SWAP"]
        );
        assert_eq!(
            commands(Paused, true, &opts),
            ["RESUME", "CUT", "STOP", "SWAP"]
        );
        assert_eq!(commands(Ready, true, &opts), ["RESUME", "STOP", "SWAP"]);
        assert_eq!(commands(Recording, false, &opts), ["SWAP"]);
        opts.pulso = false;
        assert_eq!(commands(Idle, true, &opts), ["EDITOR", "SWAP"]);
        opts.pulso = true;
        opts.estudio = false;
        assert_eq!(commands(Idle, true, &opts), ["PREPARE", "SWAP"]);
    }
    #[test]
    fn moving_controls_does_not_change_recording_time() {
        let now = std::time::Instant::now();
        let mut t = Timing::default();
        let at = |s| now + std::time::Duration::from_secs(s);
        for (state, s) in [
            (Starting, 0),
            (Recording, 1),
            (Saving, 4),
            (Paused, 5),
            (Recording, 10),
            (Saving, 14),
        ] {
            t.update(state, at(s));
        }
        assert_eq!(t.elapsed.as_secs(), 7);
        t.update(Ready, at(15));
        assert_eq!(t.take, 2);
        assert!(t.elapsed.is_zero());
        let words = super::super::words::words("es");
        for (display, icon) in [
            (None, None),
            (Some(false), Some("pulso-monitor")),
            (Some(true), Some("pulso-return")),
        ] {
            let mut tiles = vec![];
            layout_controls(
                &mut tiles,
                words,
                &Default::default(),
                Recording,
                true,
                display,
            );
            let found = tiles.iter().find_map(|t| match t.face {
                Face::Action { glyph, .. } if t.id == ":pulso:MOVE" => Some(glyph),
                _ => None,
            });
            assert_eq!(found, icon);
        }
    }
    #[test]
    fn dock_states_have_their_own_scalable_marks() {
        let marks = [
            Idle.glyph(),
            Recording.glyph(),
            Paused.glyph(),
            "pulso-estudio",
            "pulso-timeline",
        ];
        for (i, name) in marks.iter().enumerate() {
            let svg = super::super::words::glyph(name).unwrap();
            let (root, _) = svg.split_once('>').unwrap();
            assert!(
                root.contains("viewBox=")
                    && !root.contains(" width=")
                    && !root.contains(" height="),
                "{name}"
            );
            for prior in &marks[..i] {
                assert_ne!(Some(svg), super::super::words::glyph(prior));
            }
        }
    }
    #[test]
    fn missing_or_blocked_video_directory_recovers_only_for_the_default() {
        let dir = std::env::temp_dir().join(format!("pulso-folder-test-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let blocked = dir.join("blocked");
        let local = dir.join("local");
        std::fs::write(&blocked, b"intact").unwrap();
        assert_eq!(
            choose_destination(Some(&blocked), Some(&local)),
            Ok((local.clone(), true))
        );
        assert_eq!(
            choose_destination(None, Some(&local)),
            Ok((local.clone(), true))
        );
        assert_eq!(
            choose_destination(Some(&local), None),
            Ok((local.clone(), false))
        );
        assert_eq!(
            choose_destination(Some(&blocked), None),
            Err("pulso.destination")
        );
        assert_eq!(failure_key("ERROR FOLDER", true), "pulso.saveError");
        assert!(recording_dirs("custom").1.is_none());
        assert_eq!(std::fs::read(&blocked).unwrap(), b"intact");
        std::fs::remove_file(blocked).unwrap();
        std::fs::remove_dir(local).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn errors_are_specific_and_never_echo_process_output() {
        assert_eq!(failure_key("ERROR", false), "pulso.startError");
        assert_eq!(failure_key("ERROR", true), "pulso.saveError");
        assert_eq!(failure_key("ERROR AUDIO", false), "pulso.audioError");
        assert_eq!(failure_key("ERROR DISPLAY", false), "pulso.displayError");
        assert_eq!(failure_key("ERROR FOLDER", false), "pulso.destination");
        assert_eq!(failure_key("ERROR private path", false), "pulso.startError");
    }
    #[test]
    fn cuts_wait_for_a_new_take() {
        assert!(!Idle.accepts("RESUME"));
        assert!(Paused.accepts("CUT"));
        assert!(!Ready.accepts("CUT"));
        assert!(Ready.accepts("RESUME"));
        assert!(!Saving.accepts("PAUSE"));
        assert!(!Recording.accepts("RESUME"));
    }
}

#[cfg(all(test, windows))]
#[test]
#[ignore = "disposable Windows runner only"]
fn dock_public_capture_011() {
    use std::time::{Duration, Instant};
    assert_eq!(
        std::env::var("RUNNER_ENVIRONMENT").as_deref(),
        Ok("github-hosted")
    );
    assert_eq!(env!("BOOKI_DATA"), "Booki");
    crate::media_update::install_pulso_for_ci();
    let tool = crate::plugins::find("ffmpeg").unwrap();
    assert!(crate::plugins::own_executable(tool).is_none());
    crate::plugins::install(tool).expect("catalog install");
    let probe = crate::plugins::own_executable(tool)
        .unwrap()
        .with_file_name("ffprobe.exe");
    let wait = |wanted| {
        let start = Instant::now();
        while state() != wanted {
            assert!(
                (state() != Failed || wanted == Failed)
                    && start.elapsed() < Duration::from_secs(50),
                "state {:?} code {}",
                state(),
                state().label()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let blocked = dirs::video_dir().unwrap().join("Booki");
    std::fs::create_dir_all(blocked.parent().unwrap()).unwrap();
    std::fs::File::create_new(&blocked).unwrap();
    let custom = crate::config::MediaTools {
        pulso: true,
        folder: blocked.to_string_lossy().into_owned(),
        ..Default::default()
    };
    dispatch("START", custom);
    wait(Failed);
    assert_eq!(state().label(), "pulso.destination");
    assert!(!dirs::home_dir().unwrap().join("Booki Recordings").exists());
    super::menu::tests::recovery_image("pulso-folder.png", super::sheet::Act::ChooseTakes).unwrap();
    for (action, silent) in [("PRACTICE", true), ("START", true), ("START", false)] {
        let opts = crate::config::MediaTools {
            pulso: true,
            silent,
            ..Default::default()
        };
        let root = dirs::home_dir().unwrap().join("Booki Recordings");
        assert!(!root.exists());
        println!("Starting {action} with silent={silent}");
        dispatch(action, opts.clone());
        wait(Recording);
        std::thread::sleep(Duration::from_secs(2));
        dispatch("STOP", opts);
        wait(Saved);
        assert!(LOCAL_TAKES.load(Ordering::Acquire));
        if !silent {
            super::menu::tests::recovery_image("pulso-saved.png", super::sheet::Act::OpenTakes)
                .unwrap();
        }
        let sessions = std::fs::read_dir(&root).unwrap().collect::<Vec<_>>();
        assert_eq!(sessions.len(), 1);
        let session = sessions[0].as_ref().unwrap().path();
        let files = std::fs::read_dir(&session).unwrap().collect::<Vec<_>>();
        assert_eq!(files.len(), 1);
        let file = files[0].as_ref().unwrap().path();
        assert_eq!(file.extension().and_then(|x| x.to_str()), Some("mp4"));
        let info = std::process::Command::new(&probe)
            .args(["-v", "quiet", "-show_streams", "-of", "json"])
            .arg(&file)
            .output()
            .unwrap();
        let data: serde_json::Value = serde_json::from_slice(&info.stdout).unwrap();
        let streams = data["streams"].as_array().unwrap();
        assert!(streams
            .iter()
            .any(|v| v["codec_type"] == "video" && v["height"] == 1080));
        assert_eq!(
            streams.iter().any(|v| v["codec_type"] == "audio"),
            !silent || action == "PRACTICE"
        );
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(session).unwrap();
        std::fs::remove_dir(root).unwrap();
        println!("Verified {action} with silent={silent} using installed public components");
    }
    assert!(blocked.is_file());
    std::fs::remove_file(blocked).unwrap();
}
