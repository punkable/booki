use super::super::sheet::{Act, Kind};
use super::super::studio::{state, State, EXPORTING};
use super::{build::Build, Pref};
use std::sync::atomic::Ordering;

fn call(what: &'static str, id: &str) -> Act {
    Act::Pref(Pref::Do(what, id.into()))
}

pub(super) fn switches(to: &mut Build) {
    if crate::pulse::PREVIEW {
        to.open();
        to.toggle("mediaTools.pulse", false, "Pulse", to.t("pulse.info"));
        if to.on("mediaTools.pulse", false) {
            to.leads("Pulse", to.t("pulse.lab"), "pulso");
        }
        to.end("");
        return;
    }
    to.open();
    if !state().active() {
        to.toggle("mediaTools.pulso", false, "Pulso", to.t("widget.pulsoDesc"));
    }
    if !EXPORTING.load(Ordering::Relaxed) {
        to.toggle("mediaTools.estudio", false, "Estudio", to.t("pulso.edit"));
    }
    if to.on("mediaTools.pulso", false) {
        to.leads("Pulso", "", "pulso");
    }
    if to.on("mediaTools.estudio", false) {
        to.leads("Estudio", "", "estudio");
    }
    to.end("");
}

fn encoder(to: &mut Build) {
    let now = to.text("mediaTools.encoder", "");
    let all = [
        ("", "H.264 · CPU"),
        ("auto", "H.264 · GPU → CPU"),
        ("hevc", "H.265 / HEVC · GPU"),
        ("av1", "AV1 · GPU"),
        ("nvidia", "H.264 · NVIDIA NVENC"),
        ("intel", "H.264 · Intel Quick Sync"),
        ("amd", "H.264 · AMD AMF"),
    ]
    .map(|(id, label)| (id.into(), label.to_string()))
    .to_vec();
    to.choose(
        super::build::Choice {
            path: "mediaTools.encoder",
            now: now.into(),
            all,
        },
        to.t("pulso.encoder"),
        to.t("pulso.fallback"),
    );
}
fn devices(to: &mut Build, mic: bool) {
    let (kind, path, loss, label) = if mic {
        (
            "mic",
            "mediaTools.input",
            "mediaTools.micLoss",
            "pulso.input",
        )
    } else {
        (
            "pc",
            "mediaTools.output",
            "mediaTools.pcLoss",
            "pulso.output",
        )
    };
    let mut all = vec![("".into(), to.t("pulso.default").into())];
    all.extend(
        to.state
            .facts
            .endpoints
            .iter()
            .filter(|(dir, ..)| dir == kind)
            .map(|(_, id, name)| (serde_json::Value::String(id.clone()), name.clone())),
    );
    let now = serde_json::Value::String(to.text(path, "").into());
    if !all.iter().any(|(id, _)| *id == now) {
        all.push((now.clone(), to.t("pulso.lost").into()));
    }
    to.choose(super::build::Choice { path, now, all }, to.t(label), "");
    let value = to.text(loss, if mic { "default" } else { "retry" });
    let all = [
        ("default", "pulso.default"),
        ("retry", "pulso.retry"),
        ("stop", "pulso.stop"),
    ]
    .map(|(id, key)| (id.into(), to.t(key).into()))
    .to_vec();
    to.choose(
        super::build::Choice {
            path: loss,
            now: value.into(),
            all,
        },
        to.t("pulso.loss"),
        "",
    );
}
fn meters(to: &mut Build) {
    for mic in [false, true] {
        if mic && !to.on("mediaTools.mic", false) {
            continue;
        }
        let peak = to.state.facts.levels[usize::from(mic)];
        let db = if peak == 0 {
            "−∞".into()
        } else {
            format!("{:.0}", 20. * (peak as f32 / 32768.).log10())
        };
        let blocks = ((peak as f32 / 32768.).sqrt() * 16.).round().min(16.) as usize;
        let line = format!(
            "{}   {}{}   {} dBFS",
            if mic { to.t("pulso.input") } else { "PC" },
            "▰".repeat(blocks),
            "▱".repeat(16 - blocks),
            db
        );
        to.notice(if peak > 31000 { 2 } else { 0 }, &line, None);
    }
}
fn pin(to: &mut Build, widget: &str) {
    if !to.now["pinned"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|p| p["widget"] == widget)
    {
        to.button(
            (to.words.widget(widget), ""),
            to.t("plugins.addDock"),
            Kind::Plain,
            call("media-pin", widget),
        );
    }
}
fn button(to: &mut Build, key: &str, cmd: &str) {
    let glyph = match cmd {
        "START" => "pulso-grabar",
        "WINDOW" => "app",
        "EXPORT" | "APPLY" => "pulso-exportar",
        "PAUSE" => "pulso-pausa",
        "RESUME" => "pulso-reanudar",
        "CUT" => "pulso-cortar",
        "STOP" => "pulso-detener",
        _ => "",
    };
    let label = to.t(key);
    let [x, y, w, _] = to.row(52.);
    let at = [x + 12., y + 9., w - 24., 34.];
    let look = super::super::sheet::Look::Button {
        glyph,
        kind: if cmd == "STOP" {
            Kind::Danger
        } else if matches!(cmd, "CUT" | "DISCARD" | "WINDOW") {
            Kind::Plain
        } else {
            Kind::Primary
        },
    };
    to.push(
        super::super::sheet::Cell::new(at, look, label)
            .says(label)
            .does(call("media-command", cmd)),
    );
}
fn diagnostic(to: &mut Build) {
    use crate::pulse::{Outcome, RESULTS, RUNNING};
    to.title("pulso-pulso", "Pulse", to.t("pulse.info"));
    if !to.on("mediaTools.pulse", false) {
        to.open();
        to.leads(to.t("plugins.title"), "", "plugins");
        to.end("");
        return;
    }
    to.notice(0, to.t("pulse.synthetic"), None);
    let results = *RESULTS.lock().unwrap_or_else(|e| e.into_inner());
    let route = results[3];
    let hint = match route {
        None => "pulse.inspect",
        Some(Outcome::CableMissing) => "pulse.absent",
        Some(Outcome::NoEngine) => "pulse.afx",
        Some(Outcome::CableReady(_)) => "pulse.ready",
        Some(Outcome::CableReview) => "pulse.review",
        Some(Outcome::CableDefault) => "pulse.default",
        Some(Outcome::Downloaded) => "pulse.staged",
        Some(Outcome::DownloadFailed) => "perr.verify",
        _ => "pulse.unknown",
    };
    to.open();
    to.button(
        ("VB-CABLE", to.t(hint)),
        to.t("plugins.review"),
        Kind::Plain,
        call("pulse-test", "audio"),
    );
    if let Some(Outcome::CableReady(extra)) = route {
        for (name, subtitle, command) in [
            ("CABLE Output", "pulse.renameMic", "cable-mic"),
            ("CABLE Input", "pulse.renameSend", "cable-send"),
            ("CABLE In 16 Ch", "pulse.disableExtra", "cable-extra"),
        ] {
            if extra || command != "cable-extra" {
                to.button(
                    (name, to.t(subtitle)),
                    to.t("appNotice.open"),
                    Kind::Plain,
                    call("pulse-test", command),
                );
            }
        }
    }
    if matches!(
        route,
        Some(Outcome::CableReview | Outcome::CableDefault | Outcome::CableReady(false))
    ) {
        to.button(
            (to.t("pulse.devices"), ""),
            to.t("appNotice.open"),
            Kind::Plain,
            call("pulse-test", "cable-list"),
        );
    }
    if matches!(route, Some(Outcome::CableMissing | Outcome::DownloadFailed))
        && matches!(results[0], Some(Outcome::Passed(_)))
    {
        to.button(
            ("VB-CABLE · 1,3 MB", to.t("pulse.pack")),
            to.t("pulse.prepare"),
            Kind::Plain,
            call("pulse-test", "prepare"),
        );
    }
    to.end("");
    if matches!(
        route,
        Some(
            Outcome::NoEngine
                | Outcome::CableMissing
                | Outcome::Downloaded
                | Outcome::DownloadFailed
        )
    ) {
        to.notice(0, to.t("pulse.impact"), None);
    }
    to.open();
    for (name, title, format) in [
        ("mic", "pulse.voice", "NVIDIA Audio Effects · 48 kHz"),
        ("green", "pulse.green", "NVIDIA Video Effects · 720p"),
        ("blur", "pulse.blur", "NVIDIA Video Effects · 720p"),
    ] {
        let i = crate::pulse::index(name).unwrap();
        let hint = match results[i] {
            None => format.to_owned(),
            Some(Outcome::Passed(mib)) => format!("{} · RAM {mib} MiB", to.t("pulse.passed")),
            Some(Outcome::Missing) => to.t("pulse.missing").to_owned(),
            Some(_) => to.t("pulse.failed").to_owned(),
        };
        to.button(
            (to.t(title), &hint),
            to.t(if RUNNING.load(Ordering::Acquire) {
                "pulso.wait"
            } else {
                "pulso.try"
            }),
            Kind::Plain,
            call("pulse-test", name),
        );
    }
    to.end("");
    to.open();
    pin(to, "pulso");
    to.end("");
}
pub(super) fn page(to: &mut Build) {
    if crate::pulse::PREVIEW {
        return diagnostic(to);
    }
    let editor = to.state.page == "estudio";
    let (title, hint) = if editor {
        ("Estudio", "pulso.edit")
    } else {
        ("Pulso", "widget.pulsoDesc")
    };
    let installed = crate::media_update::status(editor);
    to.title(
        if editor {
            "pulso-estudio"
        } else {
            "pulso-pulso"
        },
        title,
        to.t(hint),
    );
    let active = state();
    if !to.on(
        if editor {
            "mediaTools.estudio"
        } else {
            "mediaTools.pulso"
        },
        false,
    ) && (editor || !active.active())
    {
        to.open();
        to.leads(to.t("plugins.title"), "", "plugins");
        to.end("");
        return;
    }
    if !active.active() && !EXPORTING.load(Ordering::Acquire) {
        to.open();
        if crate::media_update::busy() {
            to.notice(0, to.t("pulso.wait"), None);
        } else {
            let label = installed
                .version
                .as_ref()
                .map_or_else(|| title.to_string(), |v| format!("{title}  ·  {v}"));
            to.button(
                (&label, to.t("media.hint")),
                to.t(if installed.version.is_some() {
                    "media.update"
                } else {
                    "media.install"
                }),
                Kind::Plain,
                call(
                    "media-command",
                    if editor {
                        "UPDATE-ESTUDIO"
                    } else {
                        "UPDATE-PULSO"
                    },
                ),
            );
            if installed.rollback {
                to.button(
                    (to.t("media.previous"), ""),
                    to.t("media.restore"),
                    Kind::Plain,
                    call(
                        "media-command",
                        if editor { "BACK-ESTUDIO" } else { "BACK-PULSO" },
                    ),
                );
            }
        }
        to.end("");
    }
    if installed.version.is_none() {
        return;
    }
    if (editor || !active.active())
        && !to
            .state
            .facts
            .tools
            .iter()
            .flatten()
            .any(|t| t.id == "ffmpeg" && t.installed)
    {
        to.open();
        to.leads("FFmpeg", to.t("pulso.needs"), "plugins");
        to.end("");
        return;
    }
    if editor {
        if EXPORTING.load(Ordering::Acquire) {
            to.notice(0, to.t("pulso.wait"), None);
            return;
        }
        if !to.on("mediaTools.hideGuide", false) {
            to.notice(0, to.t("pulso.guide"), None);
        }
        to.open();
        to.button(
            (to.t("pulso.timeline"), "MP4 · MOV · MKV · WEBM"),
            to.t("pulso.openEditor"),
            Kind::Primary,
            call("media-command", "TIMELINE"),
        );
        pin(to, "pulso");
        encoder(to);
        let now = to.text("mediaTools.autosave", "");
        let all = [
            ("", "60 s"),
            ("15", "15 s"),
            ("120", "2 min"),
            ("300", "5 min"),
            ("off", to.t("pulso.noSave")),
        ]
        .map(|(id, label)| (id.into(), label.to_string()))
        .to_vec();
        to.choose(
            super::build::Choice {
                path: "mediaTools.autosave",
                now: now.into(),
                all,
            },
            to.t("pulso.autoSave"),
            to.t("pulso.nextEditor"),
        );
        to.toggle("mediaTools.hideGuide", false, to.t("pulso.hideGuide"), "");
        to.toggle("mediaTools.vertical", false, "9:16", "16:9");
        if to.on("mediaTools.vertical", false) {
            to.toggle(
                "mediaTools.crop",
                false,
                to.t("pulso.crop"),
                to.t("pulso.blur"),
            );
        }
        to.toggle("mediaTools.exportQhd", false, "1440p · QHD", "1080p");
        let review = super::super::studio::REVIEW
            .lock()
            .ok()
            .and_then(|r| r.clone());
        if let Some(r) = review {
            to.end("");
            to.notice(
                0,
                &r.source.file_name().unwrap_or_default().to_string_lossy(),
                None,
            );
            if r.cuts.is_empty() {
                to.notice(0, to.t("pulso.empty"), None);
            }
            to.open();
            button(to, "pulso.discard", "DISCARD");
            if !r.cuts.is_empty() {
                let confirm = to.state.armed == Some("opencode-pauses");
                to.button(
                    ("OpenCode", to.t("pulso.numeric")),
                    to.t(if confirm {
                        "pulso.send"
                    } else {
                        "pulso.suggest"
                    }),
                    Kind::Primary,
                    call("media-command", "ADVISE"),
                );
                if r.selected.contains(&true) {
                    button(to, "pulso.apply", "APPLY");
                }
                let stamp =
                    |ms: u64| format!("{:02}:{:02}.{:03}", ms / 60000, ms / 1000 % 60, ms % 1000);
                for (i, (&(a, b), on)) in r.cuts.iter().zip(r.selected).enumerate() {
                    let label = format!("{} – {}", stamp(a), stamp(b));
                    to.button(
                        (&label, ""),
                        to.t(if on { "pulso.remove" } else { "pulso.keep" }),
                        Kind::Primary,
                        call("media-command", &format!("SKIP:{i}")),
                    );
                }
            }
            to.end("");
            return;
        }
        to.button(
            (to.t("pulso.pauses"), "≥ 1.5 s · ± 250 ms"),
            to.t("pulso.scan"),
            Kind::Primary,
            call("media-command", "ANALYZE"),
        );
        let effect = to.text("mediaTools.transition", "none");
        let all = [
            ("none", "pulso.single"),
            ("fade", "pulso.fade"),
            ("dissolve", "pulso.dissolve"),
            ("slide", "pulso.slide"),
        ]
        .map(|(id, key)| (id.into(), to.t(key).into()))
        .to_vec();
        to.choose(
            super::build::Choice {
                path: "mediaTools.transition",
                now: effect.into(),
                all,
            },
            to.t("pulso.transition"),
            "",
        );
        if effect != "none" {
            to.segments(
                "mediaTools.duration",
                to.text("mediaTools.duration", "400"),
                (to.t("pulso.duration"), "30 fps"),
                &[("200", "0.2 s"), ("400", "0.4 s"), ("800", "0.8 s")],
            );
        } else {
            to.toggle(
                "mediaTools.overlay",
                false,
                to.t("pulso.overlay"),
                "PNG · JPG · MP4 · MOV",
            );
            to.toggle(
                "mediaTools.music",
                false,
                to.t("pulso.music"),
                "WAV · MP3 · M4A · FLAC · OGG",
            );
        }
        to.toggle("mediaTools.quiet", false, to.t("pulso.quiet"), "");
        to.end("");
        to.open();
        button(to, "pulso.export", "EXPORT");
        to.end("");
        return;
    }
    if super::super::studio::TESTING.load(Ordering::Acquire) {
        to.notice(0, to.t("pulso.testing"), None);
        meters(to);
        return;
    }
    if active.active() && super::super::studio::PRACTICE.load(Ordering::Acquire) {
        to.notice(0, to.t("pulso.demoLive"), None);
    } else if active == State::Recording && !to.on("mediaTools.silent", false) {
        meters(to);
    }
    if active != State::Idle {
        to.notice(
            if active == State::Failed { 3 } else { 0 },
            to.t(active.label()),
            None,
        );
    }
    to.open();
    if !active.active() {
        button(
            to,
            if to.state.armed == Some("media-command") {
                "pulso.confirm"
            } else {
                "pulso.start"
            },
            "START",
        );
        button(to, "pulso.window", "WINDOW");
        to.end("");
        to.notice(0, to.t("pulso.warn"), None);
        to.open();
        to.button(
            (to.t("pulso.practice"), to.t("pulso.demoInfo")),
            to.t("pulso.try"),
            Kind::Plain,
            call("media-command", "PRACTICE"),
        );
        if active == State::Saved && to.on("mediaTools.estudio", false) {
            to.button(
                (to.t("pulso.takes"), "MP4"),
                to.t("pulso.openEditor"),
                Kind::Primary,
                call("media-command", "TAKES"),
            );
        }
        to.end("");
        to.open();
        to.toggle(
            "captureVisible",
            false,
            to.t("gen.captureVisible"),
            to.t("gen.captureVisibleHint"),
        );
        if to.state.facts.screens.len() > 1 {
            to.toggle(
                "mediaTools.noPreview",
                false,
                to.t("pulso.noPreview"),
                to.t("pulso.moveHelp"),
            );
        }
        encoder(to);
        to.toggle("mediaTools.fast", false, "60 fps", "30 fps");
        to.toggle("mediaTools.qhd", false, "1440p · QHD", "1080p");
        to.toggle("mediaTools.silent", false, to.t("pulso.silent"), "");
        if !to.on("mediaTools.silent", false) {
            to.section("pulso-audio", "Audio");
            devices(to, false);
            to.toggle("mediaTools.mic", false, to.t("pulso.mic"), "WASAPI");
            if to.on("mediaTools.mic", false) {
                devices(to, true);
            }
            for (key, id) in [
                ("pulso.refresh", "DEVICES"),
                ("pulso.levels", "LEVELS"),
                ("pulso.listen", "LISTEN"),
            ] {
                to.button(
                    (to.t(key), ""),
                    if id == "DEVICES" { "↻" } else { "4 s" },
                    Kind::Plain,
                    call("media-command", id),
                );
            }
        }
        to.section("folder", to.t("pulso.folder"));
        to.toggle(
            "mediaTools.monthly",
            false,
            to.t("pulso.monthly"),
            "YYYY-MM / …",
        );
        let folder = to.text("mediaTools.folder", "");
        let folder = if folder.is_empty() {
            "Videos / Booki"
        } else {
            folder
        };
        to.button(
            (to.t("pulso.folder"), folder),
            "…",
            Kind::Plain,
            call("media-folder", ""),
        );
        pin(to, "pulso");
    } else {
        for (action, key) in [
            ("PAUSE", "pulso.pause"),
            (
                "RESUME",
                if active == State::Ready {
                    "pulso.next"
                } else {
                    "pulso.resume"
                },
            ),
            ("CUT", "pulso.cut"),
            ("STOP", "pulso.stop"),
        ] {
            if active.accepts(action) {
                button(to, key, action)
            }
        }
    }
    to.end("");
}
