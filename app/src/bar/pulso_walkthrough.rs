//! Spanish walkthrough fixture. Uses native controls, a generated picture and synthetic levels.
use super::*;
use crate::bar::{draw, paint, skin};
use State::*;
#[test]
#[ignore = "requires Direct2D with WARP"]
fn pulso_controls_preview() -> Result<()> {
    let cfg = crate::config::Config {
        theme: "dark".into(),
        accent: "#f1ad75".into(),
        color_source: "custom".into(),
        ..Default::default()
    };
    let skin = skin::skin(&cfg, &Default::default(), 12);
    let cfg = crate::config::MediaTools {
        pulso: true,
        estudio: true,
        fast: true,
        qhd: true,
        mic: true,
        ..Default::default()
    };
    let lang = words("es");
    let look = draw::Look {
        skin: &skin,
        size: 54.,
        gap: 6.,
        edge: "bottom",
        over: false,
        pressed: false,
        focus: false,
        dots: false,
        launching: false,
        end: false,
        goes: false,
        still: true,
        find: &|_| None,
    };
    let mut frame = Pixels {
        width: 328,
        height: 184,
        data: vec![],
    };
    for y in 0..184i32 {
        for x in 0..328i32 {
            let sun = (x - 210).pow(2) + (y - 79).pow(2) < 34 * 34;
            let rgb = if y > 129 + (x as f32 * 0.033).sin().mul_add(22., 0.) as i32 {
                [39, 27, 59]
            } else if y > 98 + (x as f32 * 0.044).cos().mul_add(15., 0.) as i32 {
                [103, 61, 103]
            } else if sun {
                [255, 216, 149]
            } else {
                [73 + y as u8, 63 + y as u8 / 2, 147]
            };
            frame.data.extend([rgb[2], rgb[1], rgb[0], 255]);
        }
    }
    for (step, (state, title, description, focus, elapsed, take)) in [
        (
            Idle,
            "Entra en Pulso",
            "Pulsa el capibara del dock. El círculo rojo ofrece pantalla o ventana.",
            "PREPARE",
            0,
            1,
        ),
        (
            Idle,
            "Mueve los mandos",
            "Con dos pantallas, la flecha lleva los controles al otro monitor.",
            "MOVE",
            0,
            1,
        ),
        (
            Recording,
            "Comprueba la toma",
            "Al grabar la pantalla principal verás la imagen y los niveles de audio.",
            "PAUSE",
            8,
            1,
        ),
        (
            Paused,
            "Pausa y reanuda",
            "El triángulo continúa el mismo vídeo sin incluir la pausa.",
            "RESUME",
            8,
            1,
        ),
        (
            Recording,
            "Corta cuando quieras",
            "Las tijeras guardan la toma actual y preparan la siguiente.",
            "CUT",
            14,
            1,
        ),
        (
            Ready,
            "Empieza otra toma",
            "El contador vuelve a cero. Pulsa el triángulo para iniciar la toma 002.",
            "RESUME",
            0,
            2,
        ),
        (
            Recording,
            "Termina la sesión",
            "El cuadrado rojo guarda la última toma y devuelve el dock a tus apps.",
            "STOP",
            6,
            2,
        ),
        (
            Idle,
            "Abre Estudio",
            "Entra de nuevo en Pulso. Pulsa la claqueta y abre la línea de tiempo.",
            "EDITOR",
            0,
            1,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut tiles = vec![];
        studio::layout_controls(&mut tiles, lang, &cfg, state, true, Some(step >= 2));
        let selected = tiles
            .iter()
            .position(|t| t.id == format!(":pulso:{focus}"))
            .unwrap();
        let data = paint::snapshot(1280, 720, |pen| {
            let light = ([247, 247, 249], 1.);
            let warm = ([250, 196, 137], 1.);
            pen.glyph("pulso-pulso", [62., 42., 52., 52.], warm)?;
            pen.words(
                "Pulso   /   Booki",
                [126., 42., 330., 52.],
                Type::new(25., 600),
                light,
            )?;
            pen.words(
                &format!("0{}   /   08", step + 1),
                [1100., 42., 140., 52.],
                Type::new(20., 500),
                warm,
            )?;
            pen.words(
                title,
                [60., 99., 1160., 68.],
                Type::new(46., 600).centered(),
                light,
            )?;
            pen.words(
                description,
                [30., 171., 1220., 42.],
                Type::new(25., 400).centered(),
                ([199, 201, 212], 1.),
            )?;
            if state == Recording {
                studio::PEAKS[0].store(11800, Ordering::Relaxed);
                studio::PEAKS[1].store(4600, Ordering::Relaxed);
            }
            if step >= 2 {
                pen.moved([284., 242.], 2., |p| {
                    Panel {
                        skin: &skin,
                        cfg: &cfg,
                        lang,
                        elapsed,
                        take,
                        state,
                        frame: (state == Recording).then_some(&frame),
                    }
                    .paint(p)
                })?;
            } else {
                pen.glyph(
                    if step == 0 {
                        "pulso-pulso"
                    } else {
                        "pulso-monitor"
                    },
                    [545., 269., 190., 190.],
                    warm,
                )?;
            }
            let w = tiles.len() as f32 * 60. + 18.;
            let left = 640. - w;
            pen.plate(
                [left, 526., w * 2., 144.],
                Corner::Soft(43.),
                ([34, 35, 41], 1.),
            )?;
            pen.line(
                [left, 526., w * 2., 144.],
                Corner::Soft(43.),
                1.,
                ([80, 81, 87], 1.),
            )?;
            for (i, tile) in tiles.iter().enumerate() {
                let x = left + 15. + i as f32 * 120.;
                pen.moved([x, 528.], 2., |p| draw::tile(p, tile, 54., &look))?;
                if selected == i {
                    pen.line([x + 13., 541., 114., 114.], Corner::Soft(26.), 3., warm)?;
                }
            }
            for n in 0..8 {
                pen.plate(
                    [485. + n as f32 * 40., 692., 30., 4.],
                    Corner::Round(2.),
                    if n == step { warm } else { ([68, 69, 75], 1.) },
                )?;
            }
            Ok(())
        })?;
        image::save_buffer(
            std::env::temp_dir().join(format!("pulso-step-{step}.png")),
            &data,
            1280,
            720,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
    Ok(())
}

#[test]
#[ignore = "synthetic settings in the pinned Windows preview build"]
fn pulso_settings_preview() -> Result<()> {
    use crate::bar::prefs;
    let cfg = crate::config::Config {
        theme: "dark".into(),
        surface_style: "solid".into(),
        material_strength: 100,
        color_source: "custom".into(),
        accent: "#efaf79".into(),
        media_tools: crate::config::MediaTools {
            pulso: true,
            estudio: true,
            mic: true,
            qhd: true,
            fast: true,
            encoder: "auto".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut skin = skin::skin(&cfg, &Default::default(), 12);
    skin.fill = ([32; 3], 1.);
    let now = serde_json::to_value(cfg).unwrap();
    let mut prefs = prefs::Prefs {
        page: "pulso",
        ..Default::default()
    };
    prefs.facts.tools = Some(vec![prefs::tools::Tool {
        id: "ffmpeg".into(),
        installed: true,
        ..Default::default()
    }]);
    for i in 0..2 {
        prefs.facts.screens.push(prefs::Screen {
            index: i,
            name: format!("Monitor {}", i + 1),
            size: [2560, 1440],
            primary: i == 0,
        });
    }
    for (step, page, down) in [
        (8, "pulso", false),
        (9, "pulso", true),
        (10, "estudio", false),
    ] {
        prefs.page = page;
        let sheet = prefs::tests::drawn(&prefs, &now, 1120., "es");
        let scroll = if down { sheet.beyond() } else { 0. };
        settings_png(&sheet, scroll, &skin, &format!("pulso-step-{step}.png"))?;
    }
    Ok(())
}

fn settings_png(
    sheet: &crate::bar::sheet::Sheet,
    scroll: f32,
    skin: &skin::Skin,
    name: &str,
) -> Result<()> {
    use crate::bar::parts;
    let data = paint::snapshot(1120, 760, |pen| {
        pen.plate([0., 0., 1120., 760.], Corner::Round(0.), skin.fill)?;
        let mood = parts::Mood {
            skin,
            find: &|_| None,
            over: false,
            pressed: false,
            focus: false,
            grow: 0.,
            turn: 1.,
            slides: None,
            field: None,
            hint: &sheet.hint,
            caret: false,
            shift: 0.,
            nested: None,
        };
        for cell in &sheet.cells {
            let at = sheet.seen(cell, scroll);
            if cell.fixed {
                parts::cell(pen, cell, at, &mood)?;
            } else if at[1] + at[3] > sheet.view[0] && at[1] < 760. {
                pen.clipped([0., sheet.view[0], 1120., sheet.view[1]], |p| {
                    parts::cell(p, cell, at, &mood)
                })?;
            }
        }
        Ok(())
    })?;
    image::save_buffer(
        std::env::temp_dir().join(name),
        &data,
        1120,
        760,
        image::ColorType::Rgba8,
    )
    .unwrap();
    Ok(())
}

#[test]
#[ignore = "hosted Windows with pinned diagnostic and no NVIDIA SDKs"]
fn pulse_pinned_worker_is_isolated() -> Result<()> {
    use crate::{bar::prefs, pulse};
    assert_eq!(
        std::env::var("RUNNER_ENVIRONMENT").as_deref(),
        Ok("github-hosted")
    );
    assert!(crate::media_update::pulse_worker().is_some());
    assert_eq!(pulse::run("START"), pulse::Outcome::Failed);
    assert_eq!(pulse::run("prepare"), pulse::Outcome::Failed);
    let route = pulse::run("audio");
    assert!(matches!(
        route,
        pulse::Outcome::CableMissing | pulse::Outcome::CableUnknown
    ));
    pulse::RESULTS.lock().unwrap()[3] = Some(route);
    assert!(matches!(pulse::run("mic"), pulse::Outcome::Passed(_)));
    for effect in ["afx", "green", "blur"] {
        let result = pulse::run(effect);
        assert_eq!(result, pulse::Outcome::Missing);
        pulse::RESULTS.lock().unwrap()[pulse::index(effect).unwrap()] = Some(result);
    }
    let cfg = crate::config::Config {
        theme: "dark".into(),
        surface_style: "solid".into(),
        media_tools: crate::config::MediaTools {
            pulse: true,
            ..Default::default()
        },
        ..Default::default()
    };
    // Start the verified executable through the real dock entry point. Never
    // activate its camera, microphone or output buttons on the hosted machine.
    {
        use std::sync::atomic::Ordering;
        use std::time::{Duration, Instant};
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindowVisible};
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(pulse::preview(cfg.media_tools.clone(), move || {
            let _ = tx.send(());
        }));
        assert!(!pulse::preview(cfg.media_tools.clone(), || {}));
        let start = Instant::now();
        let visible = loop {
            if let Ok(hwnd) = unsafe { FindWindowW(windows::core::w!("BookiPulseLive"), None) } {
                if unsafe { IsWindowVisible(hwnd) }.as_bool() {
                    use windows::Win32::UI::WindowsAndMessaging::{
                        IsIconic, ShowWindow, SW_MINIMIZE,
                    };
                    unsafe {
                        let _ = ShowWindow(hwnd, SW_MINIMIZE);
                    }
                    assert!(pulse::show_panel());
                    let until = Instant::now() + Duration::from_secs(3);
                    while Instant::now() < until && unsafe { IsIconic(hwnd) }.as_bool() {
                        std::thread::sleep(Duration::from_millis(30));
                    }
                    break !unsafe { IsIconic(hwnd) }.as_bool();
                }
            }
            if start.elapsed() > Duration::from_secs(25) || !pulse::PANEL.load(Ordering::Acquire) {
                break false;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        pulse::STOP.store(true, Ordering::Release);
        rx.recv_timeout(Duration::from_secs(8))
            .expect("the dock must stop Pulse");
        assert!(visible && !pulse::PANEL.load(Ordering::Acquire));
        assert!(!pulse::RUNNING.load(Ordering::Acquire));
        assert!(pulse::RESULTS.lock().unwrap()[8].is_none());
    }
    let mut skin = skin::skin(&cfg, &Default::default(), 12);
    skin.fill = ([32; 3], 1.);
    let now = serde_json::to_value(cfg).unwrap();
    let prefs = prefs::Prefs {
        page: "pulso",
        ..Default::default()
    };
    let sheet = prefs::tests::drawn(&prefs, &now, 1120., "es");
    settings_png(&sheet, 0., &skin, "pulse-settings.png")?;
    // A layout fixture only. Never install an audio device on a hosted runner.
    pulse::RESULTS.lock().unwrap()[3] = Some(pulse::Outcome::CableReady(true));
    let mut prefs = prefs;
    prefs.open.insert("pulse-advanced");
    prefs.facts.endpoints = vec![("3".into(), "a".repeat(64), "USB Microphone".into())];
    let fixture = prefs::tests::drawn(&prefs, &now, 1120., "es");
    settings_png(&fixture, fixture.beyond(), &skin, "pulse-audio-layout.png")?;
    prefs.open.remove("pulse-advanced");
    pulse::RESULTS.lock().unwrap()[0] = Some(pulse::Outcome::Passed(180));
    pulse::RESULTS.lock().unwrap()[4] = Some(pulse::Outcome::Meter(7812));
    *pulse::PEAK_INPUT.lock().unwrap() = "a".repeat(64);
    let ready = prefs::tests::drawn(&prefs, &now, 1120., "es");
    settings_png(&ready, 0., &skin, "pulse-voice-layout.png")?;
    // Verify the fixed package against the live vendor source and reuse the cache.
    let archive = crate::media_update::prepare_cable().expect("verified driver package");
    assert_eq!(
        crate::media_update::prepare_cable().as_ref(),
        Some(&archive)
    );
    Ok(())
}
