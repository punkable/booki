//! The name of what the pointer is on, beside the bar.
use super::paint::{Corner, Paint, Type};
use super::screen::make_window;
use super::skin::Skin;
use windows::core::{Interface, Result};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SW_HIDE,
};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::SpriteVisual;
use windows_numerics::Vector2;

const PAD: [f32; 2] = [10.0, 7.0];
const MOST: f32 = 280.0;

pub(super) struct Hint {
    window: HWND,
    _target: DesktopWindowTarget,
    visual: SpriteVisual,
    shown: Option<(String, String, [i32; 4])>,
}

impl Hint {
    pub(super) fn new(paint: &Paint) -> Result<Self> {
        let window = make_window()?;
        let interop: ICompositorDesktopInterop = paint.compositor.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(window, true)? };
        let visual = paint.compositor.CreateSpriteVisual()?;
        target.SetRoot(&visual)?;
        Ok(Self {
            window,
            _target: target,
            visual,
            shown: None,
        })
    }

    pub(super) fn window(&self) -> HWND {
        self.window
    }

    pub(super) fn shows(&self) -> bool {
        self.shown.is_some()
    }

    /// Over what was just put on top.
    pub(super) fn raise(&self) {
        if self.shows() {
            let how = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            let _ = unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, how) };
        }
    }

    pub(super) fn hide(&mut self) {
        if self.shown.take().is_some() {
            let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
        }
    }

    /// `beside` is the middle of what it speaks of, on the bar's inner side.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(
        &mut self,
        paint: &Paint,
        skin: &Skin,
        scale: f32,
        [name, detail]: [&str; 2],
        beside: [f32; 2],
        edge: &str,
        area: [f32; 4],
    ) -> Result<()> {
        let first = Type::new(12.0, 600);
        let second = Type::new(11.0, 400);
        let mut size = paint.measure(name, first, MOST);
        let top = size[1];
        if !detail.is_empty() {
            let more = paint.measure(detail, second, MOST);
            size = [size[0].max(more[0]), size[1] + more[1] + 1.0];
        }
        let size = [size[0] + PAD[0] * 2.0, size[1] + PAD[1] * 2.0];
        let [w, h] = size.map(|side| (side * scale).ceil());
        let [x, y] = match edge {
            "top" => [beside[0] - w / 2.0, beside[1]],
            "left" => [beside[0], beside[1] - h / 2.0],
            "right" => [beside[0] - w, beside[1] - h / 2.0],
            _ => [beside[0] - w / 2.0, beside[1] - h],
        };
        let air = 8.0 * scale;
        let inside = |at: f32, from: f32, room: f32, side: f32| {
            at.min(from + room - side - air).max(from + air).round()
        };
        let at = [
            inside(x, area[0], area[2], w),
            inside(y, area[1], area[3], h),
        ];
        let place = [at[0], at[1], w, h].map(|side| side as i32);
        let next = (name.to_string(), detail.to_string(), place);
        if self.shown.as_ref() == Some(&next) {
            return Ok(());
        }
        let surface = paint.surface([w, h])?;
        paint.draw(&surface, scale, |pen| {
            let whole = [0.5, 0.5, w / scale - 1.0, h / scale - 1.0];
            let ground = if skin.dark { [44; 3] } else { [249; 3] };
            pen.plate(whole, Corner::Round(6.0), (ground, 1.0))?;
            pen.line(whole, Corner::Round(6.0), 1.0, skin.line)?;
            let wide = w / scale - PAD[0] * 2.0 + 1.0;
            let ink = skin.ink;
            pen.words(name, [PAD[0], PAD[1], wide, top], first, (ink, 1.0))?;
            if !detail.is_empty() {
                let below = [
                    PAD[0],
                    PAD[1] + top + 1.0,
                    wide,
                    h / scale - PAD[1] * 2.0 - top,
                ];
                pen.words(detail, below, second, (ink, 0.75))?;
            }
            Ok(())
        })?;
        let brush = paint.compositor.CreateSurfaceBrushWithSurface(&surface)?;
        self.visual.SetBrush(&brush)?;
        self.visual.SetSize(Vector2::new(w, h))?;
        let [x, y, w, h] = place;
        let how = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        let _ = unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), x, y, w, h, how) };
        self.shown = Some(next);
        Ok(())
    }
}
