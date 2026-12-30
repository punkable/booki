//! Protocol 2 is deliberately separate from the old recorder and editor.
//! A preview build accepts only the worker pinned at compile time.
pub(crate) const PREVIEW: bool = option_env!("BOOKI_PULSE_SHA256").is_some();

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Passed(u64),
    Missing,
    Failed,
    CableMissing,
    CableReady(bool),
    CableDefault,
    CableReview,
    CableUnknown,
    NoEngine,
    Downloaded,
    DownloadFailed,
}
pub(crate) fn index(effect: &str) -> Option<usize> {
    match effect {
        "mic" => Some(0),
        "green" => Some(1),
        "blur" => Some(2),
        "audio" | "cable-mic" | "cable-send" | "cable-extra" | "cable-list" | "prepare" => Some(3),
        _ => None,
    }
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
#[cfg(any(windows, test))]
fn plan(ok: bool, text: &str) -> Outcome {
    use Outcome::*;
    if !ok {
        return CableUnknown;
    }
    let lines: Vec<_> = text.lines().collect();
    match lines.as_slice() {
        ["CABLE_ROUTE ABSENT", "ADAPTERS 0 PLAYBACK 0 RECORDING 0", "AFX PRESENT"] => CableMissing,
        ["CABLE_ROUTE ABSENT", "ADAPTERS 0 PLAYBACK 0 RECORDING 0", "AFX MISSING"] => NoEngine,
        ["CABLE_ROUTE READY", counts, "AFX PRESENT" | "AFX MISSING"] => match *counts {
            "ADAPTERS 1 PLAYBACK 2 RECORDING 1" => CableReady(true),
            "ADAPTERS 1 PLAYBACK 1 RECORDING 1" => CableReady(false),
            _ => CableUnknown,
        },
        ["CABLE_ROUTE DEFAULT", _, _] => CableDefault,
        ["CABLE_ROUTE REVIEW", _, _] => CableReview,
        _ => CableUnknown,
    }
}
pub(crate) static RESULTS: std::sync::Mutex<[Option<Outcome>; 4]> =
    std::sync::Mutex::new([None; 4]);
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
        let slot = index(effect)?;
        if effect == "prepare" {
            let may_download = matches!(RESULTS.lock().ok()?[0], Some(Outcome::Passed(_)));
            if !may_download {
                return None;
            }
            let current = run("audio");
            if current != Outcome::CableMissing {
                return Some(current);
            }
            return Some(if crate::media_update::prepare_cable().is_some() {
                Outcome::Downloaded
            } else {
                Outcome::DownloadFailed
            });
        }
        let args: &[&str] = match effect {
            "audio" => &["--audio-plan"],
            "cable-mic" => &["--cable-settings", "mic"],
            "cable-send" => &["--cable-settings", "send"],
            "cable-extra" => &["--cable-settings", "extra"],
            "cable-list" => &["--cable-settings", "list"],
            _ => &["--probe", effect],
        };
        let path = crate::media_update::pulse_worker()?;
        let mut task = Command::new(&path)
            .args(args)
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
                    if effect == "audio" {
                        return Some(plan(status.success(), &out));
                    }
                    if slot == 3 {
                        return Some(if status.success() && out.trim() == "OPENED" {
                            run("audio")
                        } else {
                            Outcome::CableUnknown
                        });
                    }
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
    fn no_download_on_missing_engine_ambiguous_or_stale_report() {
        let absent = "CABLE_ROUTE ABSENT\nADAPTERS 0 PLAYBACK 0 RECORDING 0\nAFX PRESENT";
        assert_eq!(plan(true, absent), Outcome::CableMissing);
        assert_eq!(
            plan(true, &absent.replace("PRESENT", "MISSING")),
            Outcome::NoEngine
        );
        assert_eq!(
            plan(true, &absent.replace("ADAPTERS 0", "ADAPTERS 1")),
            Outcome::CableUnknown
        );
        assert_eq!(plan(false, absent), Outcome::CableUnknown);
        assert_eq!(
            plan(
                true,
                "CABLE_ROUTE READY\nADAPTERS 1 PLAYBACK 2 RECORDING 1\nAFX PRESENT"
            ),
            Outcome::CableReady(true)
        );
        assert_eq!(index("install"), None);
        assert_eq!(index("cable-file"), None);
    }
    #[test]
    fn old_media_preferences_do_not_enable_pulse() {
        let tools: crate::config::MediaTools =
            serde_json::from_str(r#"{"pulso":true,"estudio":true,"mic":true}"#).unwrap();
        assert!(!tools.pulse);
        assert!(tools.pulso && tools.estudio && tools.mic);
    }
}
