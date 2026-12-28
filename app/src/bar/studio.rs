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
static STATUS: AtomicU8 = AtomicU8::new(0);
static NORMAL: AtomicBool = AtomicBool::new(false);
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
            Failed => "pulso.failed",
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
    state().active() && !NORMAL.load(Ordering::Relaxed)
}
pub(super) fn controls(tiles: &mut Vec<Tile>, words: &Words) {
    let current = state();
    if !current.active() {
        return;
    }
    let normal = NORMAL.load(Ordering::Relaxed);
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
            detail: words.get(current.label()).into(),
            running: 0,
            waiting: false,
            count: 0,
        })
    };
    if !normal {
        for (id, key, glyph) in [
            ("PAUSE", "pulso.pause", "pause"),
            ("RESUME", "pulso.resume", "play"),
            ("CUT", "pulso.cut", "check"),
            ("STOP", "pulso.stop", "power"),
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
    add(
        "SWAP",
        if normal { current.label() } else { "tab.dock" },
        if normal { "camera" } else { "grid" },
        current == Recording,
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
#[cfg(windows)]
mod worker {
    use super::super::{
        prefs_stage::{know, Fact},
        screen::{tell, Tell},
    };
    use super::*;
    use crate::{config, host, plugins};
    use sha2::{Digest, Sha256};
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
        // Preview builds embed the exact hashes of their two sibling binaries.
        // Never resolve a worker from PATH, an imported profile or a project.
        let (name, expected) = if editor {
            ("booki-estudio.exe", option_env!("BOOKI_ESTUDIO_SHA256")?)
        } else {
            ("booki-pulso.exe", option_env!("BOOKI_PULSO_SHA256")?)
        };
        let dir = std::env::current_exe().ok()?.parent()?.join("media");
        let path = dir.join(name);
        let mut hash = Sha256::new();
        std::io::copy(&mut std::fs::File::open(&path).ok()?, &mut hash).ok()?;
        if !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(expected) {
            return None;
        }

        let mut cmd = Command::new(path);
        cmd.creation_flags(0x08000000)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Some(cmd)
    }
    fn program(editor: bool) -> Option<Command> {
        let mut cmd = binary(editor)?;
        let ffmpeg = plugins::own_executable(plugins::find("ffmpeg")?)?;
        if !editor {
            cmd.arg("--primary");
        }
        cmd.arg(ffmpeg);
        Some(cmd)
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
    fn record(opts: config::MediaTools) -> Option<State> {
        let mut cmd = program(false)?;
        endpoints(&mut cmd, &opts);
        let folder = if opts.folder.is_empty() {
            dirs::video_dir()?.join("Booki")
        } else {
            PathBuf::from(opts.folder)
        };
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
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        *INPUT.lock().ok()? = child.stdin.take();
        let mut saved = None;
        for line in BufReader::new(child.stdout.take()?)
            .lines()
            .map_while(Result::ok)
        {
            match line.as_str() {
                "RECORDING" => change(Recording),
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
                _ => break,
            }
        }
        INPUT.lock().ok()?.take();
        if saved.is_none() {
            let _ = child.kill();
        }
        if child.wait().ok()?.success() {
            saved
        } else {
            None
        }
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
    pub(in crate::bar) fn dispatch(action: &str, opts: config::MediaTools) {
        let current = state();
        match action {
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
            "START" if opts.pulso && !current.active() && !TESTING.load(Ordering::Acquire) => {
                NORMAL.store(false, Ordering::Relaxed);
                change(Starting);
                thread::spawn(move || change(record(opts).unwrap_or(Failed)));
            }
            "SWAP" if current.active() => {
                NORMAL.fetch_xor(true, Ordering::Relaxed);
                tell(Tell::Studio);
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
pub(super) use worker::{devices, dispatch};

#[cfg(test)]
mod tests {
    use super::*;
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
