//! Temporary Pulso display. No screen names, preferences or images are written to disk.
use super::{
    hint::Hint,
    paint::{Corner, Pixels, Type},
    screen::Stage,
    studio::{self, State},
    words::words,
};
use crate::{
    dock_window::{self, Display},
    native_text, win,
};
use std::{
    sync::{
        atomic::Ordering,
        mpsc::{self, Receiver, SyncSender},
    },
    time::{Duration, Instant},
};
use windows::{
    core::Result,
    Win32::{
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::{
            DestroyWindow, SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW,
        },
    },
};
use windows_numerics::Vector2;

#[derive(Default)]
pub(super) struct Monitor {
    pub location: Option<bool>,
    pub due: Option<Instant>,
    floating: Option<Hint>,
    canvas: Option<(
        windows::UI::Composition::CompositionDrawingSurface,
        [f32; 2],
    )>,
    place: Option<[i32; 4]>,
    sampler: Option<Sampler>,
    source: [u32; 2],
    next_check: Option<Instant>,
}
impl Monitor {
    pub fn destination(&mut self) -> Option<Display> {
        if !studio::panel() {
            if !studio::state().active() {
                self.location = None;
            }
            return None;
        }
        let all = dock_window::displays();
        let Some(primary) = all.iter().find(|m| m.primary) else {
            self.location = None;
            return None;
        };
        self.source = primary.size;
        let other = all.iter().find(|m| !m.primary && m.at != primary.at);
        let Some(second) = other else {
            self.location = None;
            return Some(primary.clone());
        };
        let away = *self.location.get_or_insert_with(|| {
            dock_window::pick_monitor().is_some_and(|m| m.name == second.name)
        });
        Some(if away { second } else { primary }.clone())
    }
    pub fn close(&mut self) {
        self.canvas = None;
        self.place = None;
        self.sampler = None;
        if let Some(window) = self.floating.take() {
            let _ = unsafe { DestroyWindow(window.window()) };
        }
        self.due = None;
    }
}
impl Stage {
    pub(super) fn move_monitor(&mut self) {
        if let Some(on) = self.monitor.location.as_mut() {
            *on = !*on;
            self.hint.hide();
            self.over = None;
            self.near = false;
            self.monitor.close();
            self.refresh();
            if self.out {
                self.slide(true);
            }
        }
    }
    pub(super) fn sync_monitor(&mut self) {
        let now = Instant::now();
        if !studio::panel() {
            self.monitor.close();
            return;
        }
        if self.monitor.next_check.is_none_or(|t| t <= now) {
            self.monitor.next_check = Some(now + Duration::from_secs(1));
            let before = self.monitor.location;
            let display = self.monitor.destination();
            if before != self.monitor.location
                || display.as_ref().is_some_and(|m| {
                    let [x, y] = m.at.map(|v| v as f32);
                    self.area[0] < x
                        || self.area[0] >= x + m.size[0] as f32
                        || self.area[1] < y
                        || self.area[1] >= y + m.size[1] as f32
                })
            {
                self.monitor.close();
                self.refresh();
                return;
            }
        }
        if self.monitor.location != Some(true) || !self.out || self.dark {
            self.monitor.close();
            self.monitor.due = self.monitor.next_check;
            return;
        }
        if self.monitor.due.is_some_and(|t| t > now) {
            return;
        }
        let state = studio::state();
        let active = state == State::Recording;
        let preview = active
            && !studio::PRACTICE.load(Ordering::Acquire)
            && !studio::WINDOW_CAPTURE.load(Ordering::Acquire)
            && !self.cfg.media_tools.no_preview;
        if !preview {
            self.monitor.sampler = None;
        } else if self.monitor.sampler.is_none() {
            self.monitor.sampler = Sampler::start();
        }
        let mut sampler = self.monitor.sampler.take();
        let frame = sampler.as_mut().and_then(|s| s.latest(self.monitor.source));
        self.monitor.due = Some(
            (now + Duration::from_millis(if active { 250 } else { 900 }))
                .min(self.monitor.next_check.unwrap_or(now)),
        );
        if self.draw_monitor(state, frame).is_err() {
            self.monitor.close();
        } else {
            self.monitor.sampler = sampler;
        }
    }
    fn draw_monitor(&mut self, state: State, frame: Option<&Pixels>) -> Result<()> {
        let Some(skin) = self.skin.as_ref() else {
            return Ok(());
        };
        if self.monitor.floating.is_none() {
            let hint = Hint::new(&self.paint)?;
            win::set_capture_visible(hint.window().0 as isize, false);
            self.monitor.floating = Some(hint);
        }
        let panel = self.monitor.floating.as_ref().unwrap();
        let cfg = &self.cfg.media_tools;
        let [x, y, w, h] = self.bar;
        let [ax, ay, aw, ah] = self.area;
        let scale = self.scale.min(aw / 380.).min(ah / 240.).max(0.25);
        let (pw, ph) = ((356. * scale).ceil(), (128. * scale).ceil());
        let gap = 74. * scale;
        let center = [x + (w - pw) / 2., y + (h - ph) / 2.];
        let [left, top] = match self.cfg.edge.as_str() {
            "top" => [center[0], y + h + gap],
            "left" => [x + w + gap, center[1]],
            "right" => [x - pw - gap, center[1]],
            _ => [center[0], y - ph - gap],
        };
        let left = left.min(ax + aw - pw - 4.).max(ax + 4.);
        let top = top.min(ay + ah - ph - 4.).max(ay + 4.);
        // Reuse the composition surface and brush until the display scale changes.
        if self
            .monitor
            .canvas
            .as_ref()
            .is_none_or(|(_, size)| *size != [pw, ph])
        {
            let surface = self.paint.surface([pw, ph])?;
            let brush = self
                .paint
                .compositor
                .CreateSurfaceBrushWithSurface(&surface)?;
            panel.visual.SetBrush(&brush)?;
            panel.visual.SetSize(Vector2::new(pw, ph))?;
            self.monitor.canvas = Some((surface, [pw, ph]));
        }
        let (surface, _) = self.monitor.canvas.as_ref().unwrap();
        let lang = words(native_text::current());
        let (elapsed, take) = if !state.active() {
            (0, 1)
        } else {
            let t = studio::TIMING.lock().unwrap_or_else(|e| e.into_inner());
            (
                (t.elapsed + t.since.map_or(Duration::ZERO, |at| at.elapsed())).as_secs(),
                t.take.max(1),
            )
        };
        self.paint.draw(surface, scale, |pen| {
            Panel {
                skin,
                cfg,
                lang,
                elapsed,
                take,
                state,
                frame,
            }
            .paint(pen)
        })?;
        let place = [
            left.round() as i32,
            top.round() as i32,
            pw as i32,
            ph as i32,
        ];
        if self.monitor.place == Some(place) {
            return Ok(());
        }
        self.monitor.place = Some(place);
        unsafe {
            SetWindowPos(
                panel.window(),
                Some(HWND_TOPMOST),
                left.round() as i32,
                top.round() as i32,
                pw as i32,
                ph as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        }
    }
}

// Bound work to a single pending request and a single completed thumbnail.
// Stop when the panel closes, pauses or moves back. Never read the desktop in idle mode.
struct Sampler {
    request: SyncSender<[u32; 2]>,
    result: Receiver<Option<Pixels>>,
    frame: Option<Pixels>,
}
impl Sampler {
    fn start() -> Option<Self> {
        let (request, rx) = mpsc::sync_channel(1);
        let (tx, result) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("pulso-preview".into())
            .spawn(move || {
                while let Ok(size) = rx.recv() {
                    if !studio::panel() || studio::state() != State::Recording {
                        break;
                    }
                    if tx.send(sample(size)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            request,
            result,
            frame: None,
        })
    }
    fn latest(&mut self, size: [u32; 2]) -> Option<&Pixels> {
        match self.result.try_recv() {
            Ok(frame) => self.frame = frame,
            Err(mpsc::TryRecvError::Disconnected) => self.frame = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
        let _ = self.request.try_send(size);
        self.frame.as_ref()
    }
}
fn sample([w, h]: [u32; 2]) -> Option<Pixels> {
    if w == 0 || h == 0 {
        return None;
    }
    let ratio = (320. / w as f32).min(180. / h as f32);
    let width = (w as f32 * ratio).round().clamp(1., 320.) as i32;
    let height = (h as f32 * ratio).round().clamp(1., 180.) as i32;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: both DCs and the bitmap belong to this worker. The top-down
    // 32-bit DIB has exactly width*height*4 bytes and is copied before cleanup.
    unsafe {
        let source = GetDC(None);
        if source.is_invalid() {
            return None;
        }
        let target = CreateCompatibleDC(Some(source));
        let mut result = None;
        if !target.is_invalid() {
            let mut bits = std::ptr::null_mut();
            if let Ok(bitmap) =
                CreateDIBSection(Some(source), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            {
                let old = SelectObject(target, bitmap.into());
                if !old.is_invalid()
                    && !bits.is_null()
                    && StretchBlt(
                        target,
                        0,
                        0,
                        width,
                        height,
                        Some(source),
                        0,
                        0,
                        w as i32,
                        h as i32,
                        SRCCOPY,
                    )
                    .as_bool()
                    && GdiFlush().as_bool()
                {
                    let mut data = std::slice::from_raw_parts(
                        bits.cast::<u8>(),
                        (width * height * 4) as usize,
                    )
                    .to_vec();
                    for pixel in data.as_chunks_mut::<4>().0 {
                        pixel[3] = 255;
                    }
                    result = Some(Pixels {
                        width: width as u32,
                        height: height as u32,
                        data,
                    });
                }
                let _ = SelectObject(target, old);
                let _ = DeleteObject(bitmap.into());
            }
            let _ = DeleteDC(target);
        }
        let _ = ReleaseDC(None, source);
        result
    }
}

struct Panel<'a> {
    skin: &'a super::skin::Skin,
    cfg: &'a crate::config::MediaTools,
    lang: &'a super::words::Words,
    elapsed: u64,
    take: u32,
    state: State,
    frame: Option<&'a Pixels>,
}
impl Panel<'_> {
    fn paint(self, pen: &super::paint::Pen) -> Result<()> {
        let Self {
            skin,
            cfg,
            lang,
            elapsed,
            take,
            state,
            frame,
        } = self;
        let ink = (skin.ink, 1.);
        let soft = (skin.ink, 0.76);
        let whole = [0.5, 0.5, 355., 127.];
        let radius = Corner::Soft(skin.radius.min(24.));
        pen.plate(
            whole,
            radius,
            (
                if skin.dark {
                    [33, 34, 39]
                } else {
                    [249, 249, 250]
                },
                1.,
            ),
        )?;
        pen.line(whole, radius, 1., skin.line)?;
        pen.plate([12., 12., 164., 92.], Corner::Soft(8.), ([17, 18, 21], 1.))?;
        if let Some(frame) = frame {
            let k = (164. / frame.width as f32).min(92. / frame.height as f32);
            let (fw, fh) = (frame.width as f32 * k, frame.height as f32 * k);
            pen.cover(
                frame,
                [94. - fw / 2., 58. - fh / 2., fw, fh],
                Corner::Round(5.),
            )?;
        } else {
            pen.glyph(
                if state == State::Paused {
                    "pulso-pausa"
                } else {
                    "pulso-pulso"
                },
                [75., 39., 38., 38.],
                ([255; 3], 1.),
            )?;
        }
        let short = if studio::PRACTICE.load(Ordering::Acquire) && state == State::Recording {
            "pulso.demoLive"
        } else if state == State::Idle {
            "pulso.mode"
        } else {
            state.label()
        };
        pen.words(
            lang.get(short),
            [188., 9., 156., 20.],
            Type::new(13., 600),
            ink,
        )?;
        let time = format!(
            "{:02}:{:02}:{:02}  ·  #{take:03}",
            elapsed / 3600,
            elapsed / 60 % 60,
            elapsed % 60
        );
        pen.words(&time, [188., 32., 158., 20.], Type::new(15., 600), ink)?;
        let profile = format!(
            "{}p  ·  {} fps",
            if cfg.qhd { 1440 } else { 1080 },
            if cfg.fast { 60 } else { 30 }
        );
        pen.words(
            &profile,
            [12., 105., 164., 19.],
            Type::new(11., 500).centered(),
            soft,
        )?;
        if studio::PRACTICE.load(Ordering::Acquire) && state.active() {
            pen.words(
                lang.get("pulso.demoSource"),
                [188., 62., 156., 26.],
                Type::new(12., 500),
                soft,
            )?;
        } else if cfg.silent {
            pen.words(
                lang.get("pulso.silent"),
                [188., 62., 156., 22.],
                Type::new(12., 500),
                soft,
            )?;
        } else {
            for (i, name) in ["PC", "MIC"].iter().enumerate() {
                if i == 1 && !cfg.mic {
                    continue;
                }
                let raw = studio::PEAKS[i].swap(0, Ordering::Relaxed);
                let db = 20. * (raw.max(1) as f32 / 32768.).log10();
                let v = (1. + db / 60.).clamp(0., 1.);
                let y = 62. + i as f32 * 27.;
                pen.words(name, [188., y, 30., 18.], Type::new(10., 600), soft)?;
                pen.plate([220., y + 6., 80., 6.], Corner::Round(3.), (skin.ink, 0.14))?;
                if v > 0.02 {
                    let color = if db > -1. {
                        [226, 58, 68]
                    } else if db > -8. {
                        [213, 151, 50]
                    } else {
                        [29, 171, 120]
                    };
                    pen.plate([220., y + 6., 80. * v, 6.], Corner::Round(3.), (color, 1.))?;
                }
                let level = if raw == 0 {
                    "−∞".into()
                } else {
                    format!("{db:.0}")
                };
                pen.words(&level, [308., y, 39., 18.], Type::new(11., 500), soft)?;
            }
            pen.words("dBFS", [308., 106., 38., 16.], Type::new(9., 400), soft)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "pulso_walkthrough.rs"]
mod walkthrough;
