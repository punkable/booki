use super::super::sheet::{Act, Kind};
use super::super::studio::{state, State, EXPORTING};
use super::{build::Build, Pref};
use std::sync::atomic::Ordering;

fn call(what: &'static str, id: &str) -> Act {
    Act::Pref(Pref::Do(what, id.into()))
}

pub(super) fn switches(to: &mut Build) {
    if crate::pulse::AVAILABLE {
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
fn camera_model(to: &mut Build) {
    let models = to.state.facts.camera_models.as_deref();
    let detail = match models {
        None => to.t("pulse.usbHint").to_owned(),
        Some([]) => to.t("pulse.usbNone").to_owned(),
        Some(ids) => ids.join("  ·  "),
    };
    to.open();
    to.button(
        (to.t("pulse.usb"), &detail),
        to.t("pulse.identify"),
        Kind::Plain,
        call("pulse-camera", "usb"),
    );
    to.end("");
}

fn pulse_settings(to: &mut Build) {
    use super::build::Choice;
    use crate::media_update::voice_pack;
    use crate::pulse::{Outcome::*, PEAK_INPUT, RESULTS, RUNNING, TESTING, VOICE};
    to.title("pulso-pulso", "Pulse", to.t("pulse.welcome"));
    let enabled = to.on("mediaTools.pulse", false);
    to.open();
    to.toggle("mediaTools.pulse", false, "Pulse", to.t("pulse.info"));
    to.end("");
    if !enabled {
        camera_model(to);
        return;
    }
    let r = *RESULTS.lock().unwrap_or_else(|e| e.into_inner());
    let busy = RUNNING.load(Ordering::Acquire);
    let installed = voice_pack::READY.load(Ordering::Acquire);
    let advanced = matches!(
        to.text("mediaTools.pulseDenoise", "light"),
        "balanced" | "strong"
    );
    let active = VOICE.load(Ordering::Acquire);
    let action = |id| call("pulse-test", id);
    let opts = &to.state.facts.endpoints;
    let input = to.text("mediaTools.pulseInput", "");
    let resolved = crate::pulse::resolve_input(opts, input);
    let source = resolved.map_or_else(
        || to.t("pulso.lost").to_string(),
        |(_, label)| format!("{label}  ·  {}", to.t("pulse.prefer")),
    );
    let mut all = vec![
        ("".into(), to.t("pulso.default").to_owned()),
        ("communications".into(), to.t("pulse.comms").to_owned()),
    ];
    all.extend(
        opts.iter()
            .map(|(_, id, name)| (serde_json::Value::String(id.clone()), name.clone())),
    );
    let now = serde_json::Value::String(input.into());
    let missing = resolved.is_none();
    if !all.iter().any(|(v, _)| *v == now) {
        all.push((now.clone(), to.t("pulso.lost").into()));
    }
    let loading = voice_pack::LIGHT_LOADING.load(Ordering::Acquire);
    if crate::pulse::PANEL.load(Ordering::Acquire) {
        to.open();
        to.button(
            (
                "Pulse",
                to.t(if loading {
                    "pulse.loading"
                } else {
                    "pulse.cameraWait"
                }),
            ),
            to.t("pulse.openPanel"),
            Kind::Primary,
            action("show"),
        );
        to.button(
            (to.t("pulse.closePanel"), ""),
            to.t("pulso.stop"),
            Kind::Danger,
            action("stop"),
        );
        to.end("");
        return;
    }
    if !active {
        let retry = !loading && !advanced && voice_pack::LIGHT_FAILED.load(Ordering::Acquire);
        to.open();
        to.button(
            (
                to.t("pulse.lab"),
                if loading && !advanced {
                    to.t("pulse.loading")
                } else if retry {
                    to.t("pulse.connection")
                } else if r[8] == Some(Failed) {
                    to.t("pulse.failed")
                } else {
                    ""
                },
            ),
            to.t(if retry {
                "pulse.retry"
            } else {
                "pulse.openPanel"
            }),
            Kind::Primary,
            action(if retry { "refresh" } else { "preview" }),
        );
        to.end("");
    }
    camera_model(to);
    to.section("pulso-audio", to.t("pulse.input"));
    if active {
        let live = if r[6] == Some(Live) {
            "pulse.live"
        } else {
            "pulso.wait"
        };
        to.button(
            (to.t(live), to.t("pulse.share")),
            to.t("pulso.stop"),
            Kind::Danger,
            action("stop"),
        );
    } else {
        to.choose(
            Choice {
                path: "mediaTools.pulseInput",
                now,
                all,
            },
            to.t("pulse.source"),
            &source,
        );
        let status = if TESTING.load(Ordering::Acquire) {
            to.t("pulse.speak").into()
        } else if missing {
            to.t("pulso.lost").into()
        } else if resolved
            .is_some_and(|(id, _)| *PEAK_INPUT.lock().unwrap_or_else(|e| e.into_inner()) == id)
        {
            match r[4] {
                Some(Meter(0)) => to.t("pulse.silent").to_owned(),
                Some(Meter(peak)) => format!(
                    "{:.1} dBFS  ·  {}",
                    20. * (peak as f32 / 32768.).log10(),
                    to.t(if peak >= 32000 {
                        "pulse.clip"
                    } else if peak < 330 {
                        "pulse.low"
                    } else {
                        "pulse.heard"
                    })
                ),
                Some(_) => to.t("pulse.meterError").into(),
                None => to.t("pulse.meterNote").into(),
            }
        } else {
            to.t("pulse.meterNote").into()
        };
        to.button(
            (to.t("pulse.level"), &status),
            to.t(if busy {
                "pulso.wait"
            } else if missing {
                "pulse.refresh"
            } else {
                "pulse.test"
            }),
            Kind::Plain,
            action(if missing { "refresh" } else { "meter" }),
        );
        if installed {
            let all = [
                ("light", "pulse.light"),
                ("balanced", "pulse.normal"),
                ("strong", "pulse.strong"),
            ]
            .map(|(id, key)| (id.into(), to.t(key).to_owned()))
            .to_vec();
            to.choose(
                Choice {
                    path: "mediaTools.pulseDenoise",
                    now: to.text("mediaTools.pulseDenoise", "light").into(),
                    all,
                },
                to.t("pulse.voice"),
                to.t("pulse.voiceHint"),
            );
        } else {
            to.button(
                (
                    to.t("pulse.voice"),
                    to.t(if advanced {
                        "pulse.needPack"
                    } else {
                        "pulse.lightHint"
                    }),
                ),
                to.t(if voice_pack::BUSY.load(Ordering::Acquire) {
                    "pulso.wait"
                } else {
                    "pulse.getPack"
                }),
                Kind::Plain,
                action("voice-download"),
            );
            if advanced {
                to.button(
                    (to.t("pulse.light"), ""),
                    to.t("pulse.useLight"),
                    Kind::Plain,
                    action("voice-light"),
                );
            }
        }
        if voice_pack::FAILED.load(Ordering::Acquire) {
            to.notice(0, to.t("pulse.packFailed"), None);
        }
    }
    to.end("");
    if !active {
        to.section("shield", to.t("pulse.connect"));
        {
            let ready = matches!(r[3], Some(CableReady(_)));
            let cable = matches!(r[3], Some(CableMissing | Downloaded))
                && !crate::pulse::CABLE_RESTART.load(Ordering::Acquire);
            let confirm = to.state.armed == Some("install-cable");
            let (hint, key, cmd) = if ready {
                ("pulse.outputHint", "pulse.properties", "cable-mic")
            } else if r[3].is_none() || matches!(r[3], Some(CableUnknown | Failed)) {
                ("pulse.inspect", "pulse.detectCable", "audio")
            } else if !cable && matches!(r[3], Some(CableMissing | Downloaded)) {
                ("pulse.restart", "pulse.detectCable", "audio")
            } else if cable {
                (
                    "pulse.pack",
                    if confirm {
                        "pulse.confirm"
                    } else {
                        "pulse.addCable"
                    },
                    "install-cable",
                )
            } else {
                (
                    match r[3] {
                        Some(CableDefault) => "pulse.default",
                        Some(CableReview) => "pulse.review",
                        Some(CableUnknown) => "pulse.unknown",
                        _ => "pulse.inspect",
                    },
                    "pulse.devices",
                    "cable-list",
                )
            };
            to.button(
                (to.t("pulse.output"), to.t(hint)),
                to.t(if busy { "pulso.wait" } else { key }),
                Kind::Plain,
                action(cmd),
            );
            if cable && confirm {
                to.notice(0, to.t("pulse.impact"), None);
            }
            if ready && !missing {
                let armed = to.state.armed == Some("start-voice");
                let detail = if armed {
                    "pulse.share"
                } else if r[6] == Some(Failed) {
                    "pulse.meterError"
                } else {
                    "pulse.directHint"
                };
                to.button(
                    (to.t("pulse.direct"), to.t(detail)),
                    to.t(if armed {
                        "pulse.confirm"
                    } else {
                        "pulse.enable"
                    }),
                    Kind::Primary,
                    action("start"),
                );
            }
        }
        to.end("");
        if let Some(result) = r[5] {
            let key = match result {
                Restart => "pulse.restart",
                Cancelled => "pulse.cancelled",
                Unsupported => "pulse.unsupported",
                Recheck => "pulse.recheck",
                DownloadFailed => "perr.verify",
                Failed => "pulse.failed",
                _ => "pulse.setupError",
            };
            to.notice(0, to.t(key), None);
        }
        if to.fold(
            "pulse-advanced",
            to.t("pulse.audioTools"),
            to.t("pulse.expert"),
        ) {
            to.button(
                (to.t("pulse.source"), ""),
                to.t("pulse.refresh"),
                Kind::Plain,
                action("refresh"),
            );
            if !installed {
                to.button(
                    (to.t("pulse.voicePack"), to.t("pulse.offlinePack")),
                    to.t("pulse.importPack"),
                    Kind::Plain,
                    action("voice-import"),
                );
            } else if !advanced {
                to.button(
                    (to.t("pulse.voicePack"), to.t("pulse.removeHint")),
                    to.t(if to.state.armed == Some("voice-remove") {
                        "pulse.confirm"
                    } else {
                        "pulse.removePack"
                    }),
                    Kind::Danger,
                    action("voice-remove"),
                );
            } else {
                to.notice(0, to.t("pulse.switchHint"), None);
            }
            let install = r[7] == Some(Missing);
            let confirmed = to.state.armed == Some("install-voice");
            let hint = if confirmed {
                "pulse.afxUac"
            } else {
                match r[7] {
                    Some(Missing) => "pulse.afx",
                    Some(Passed(_)) => "pulse.passed",
                    Some(_) => "pulse.failed",
                    None => "pulse.afx",
                }
            };
            to.button(
                ("NVIDIA Audio Effects", to.t(hint)),
                to.t(if confirmed {
                    "pulse.confirm"
                } else if install {
                    "pulse.install"
                } else {
                    "pulse.detectAfx"
                }),
                Kind::Plain,
                action(if install { "install-voice" } else { "afx" }),
            );
            let hint = match r[3] {
                Some(CableReady(_)) => "pulse.ready",
                Some(CableReview) => "pulse.review",
                Some(CableDefault) => "pulse.default",
                Some(CableUnknown) => "pulse.unknown",
                Some(CableMissing) => "pulse.absent",
                _ => "pulse.inspect",
            };
            to.button(
                ("VB-CABLE", to.t(hint)),
                to.t("pulse.detectCable"),
                Kind::Plain,
                action("audio"),
            );
            if let Some(CableReady(extra)) = r[3] {
                for (name, subtitle, cmd) in [
                    ("CABLE Output", "pulse.renameMic", "cable-mic"),
                    ("CABLE Input", "pulse.renameSend", "cable-send"),
                    ("CABLE In 16 Ch", "pulse.disableExtra", "cable-extra"),
                ] {
                    if extra || cmd != "cable-extra" {
                        to.button(
                            (name, to.t(subtitle)),
                            to.t("appNotice.open"),
                            Kind::Plain,
                            action(cmd),
                        );
                    }
                }
            }
            to.button(
                (to.t("pulse.devices"), ""),
                to.t("appNotice.open"),
                Kind::Plain,
                action("cable-list"),
            );
        }
        to.end("");
    }
    to.open();
    pin(to, "pulso");
    to.end("");
}
pub(super) fn page(to: &mut Build) {
    if crate::pulse::AVAILABLE {
        return pulse_settings(to);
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
