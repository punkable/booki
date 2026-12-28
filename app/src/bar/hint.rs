//! The name of what the pointer is on, beside the bar.
use super::motion;
use super::paint::{Corner, Paint, Pixels, Type};
use super::screen::make_window;
use super::skin::Skin;
use std::time::{Duration, Instant};
use windows::core::{h, Interface, Result};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SW_HIDE,
};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::SpriteVisual;
use windows_numerics::{Vector2, Vector3};

const PAD: [f32; 2] = [10.0, 7.0];
const MOST: f32 = 280.0;
/// The picture before the name, and the air after it.
const PICTURE: [f32; 2] = [24.0, 8.0];

pub(super) struct Hint {
    window: HWND,
    _target: DesktopWindowTarget,
    pub(super) visual: SpriteVisual,
    /// The name, the line under it and the place.
    shown: Option<(String, String, [i32; 4])>,
    /// Where its window is: names move in it.
    strip: [f32; 4],
    /// It fades, and is out of the way then.
    pub gone_at: Option<Instant>,
    /// Nothing moves on this PC.
    pub calm: bool,
}

/// The part of the screen where names are seen: all that is free of it. The
/// name moves in a window that never does, along the bar or with the hand that
/// takes an icon away. A little less than all, which would be a film's.
fn room([x, y, wide, tall]: [f32; 4]) -> [f32; 4] {
    [x + 1.0, y + 1.0, wide - 2.0, tall - 2.0].map(f32::round)
}

impl Hint {
    pub(super) fn new(paint: &Paint) -> Result<Self> {
        let window = make_window()?;
        let interop: ICompositorDesktopInterop = paint.compositor.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(window, true)? };
        let visual = paint.compositor.CreateSpriteVisual()?;
        let root = paint.compositor.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&visual)?;
        target.SetRoot(&root)?;
        Ok(Self {
            window,
            _target: target,
            visual,
            shown: None,
            strip: [0.0; 4],
            gone_at: None,
            calm: false,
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
        if self.shown.take().is_none() {
            return;
        }
        self.gone_at = Some(Instant::now() + motion::NAME_GOES);
        if self.calm || self.fade(0.0, motion::NAME_GOES).is_err() {
            self.due(Instant::now() + motion::NAME_GOES);
        }
    }

    /// It is not seen any more.
    pub(super) fn due(&mut self, now: Instant) {
        if self.gone_at.take_if(|at| now >= *at).is_some() {
            let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
            // The next one is not seen first as this one.
            let _ = self.visual.StopAnimation(h!("Opacity"));
            let _ = self.visual.SetOpacity(0.0);
        }
    }

    fn put(&self) {
        let [x, y, w, h] = self.strip.map(|side| side as i32);
        let how = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        let _ = unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), x, y, w, h, how) };
    }

    /// From however much is seen of it now.
    fn fade(&self, to: f32, long: Duration) -> Result<()> {
        let way = self.visual.Compositor()?.CreateScalarKeyFrameAnimation()?;
        way.InsertExpressionKeyFrame(0.0, h!("this.StartingValue"))?;
        way.InsertKeyFrame(1.0, to)?;
        way.SetDuration(long.into())?;
        self.visual.StartAnimation(h!("Opacity"), &way)
    }

    /// To the next one, from wherever it is.
    fn goes_along(&self, there: Vector3) -> Result<()> {
        let compositor = self.visual.Compositor()?;
        let way = compositor.CreateVector3KeyFrameAnimation()?;
        // What a spring does (motion.rs), as Windows writes it.
        let ease = compositor
            .CreateCubicBezierEasingFunction(Vector2::new(0.16, 0.9), Vector2::new(0.3, 1.0))?;
        way.InsertExpressionKeyFrame(0.0, h!("this.StartingValue"))?;
        way.InsertKeyFrameWithEasingFunction(1.0, there, &ease)?;
        way.SetDuration(motion::NAME_FOLLOWS.into())?;
        self.visual.StartAnimation(h!("Offset"), &way)
    }

    /// `beside` is the middle of what it speaks of, on the bar's inner side.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(
        &mut self,
        paint: &Paint,
        skin: &Skin,
        scale: f32,
        [name, detail]: [&str; 2],
        picture: Option<&Pixels>,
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
        let mut left = PAD[0];
        if picture.is_some() {
            left += PICTURE[0] + PICTURE[1];
            size[1] = size[1].max(PICTURE[0]);
        }
        let size = [size[0] + left + PAD[0], size[1] + PAD[1] * 2.0];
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
        // Windows moves a window some pictures before what is in it: this one
        // stays where it is, and only the name moves in it.
        self.strip = room(area);
        let place = [at[0], at[1], w, h].map(|side| side as i32);
        let off = [at[0] - self.strip[0], at[1] - self.strip[1]];
        let next = (name.to_string(), detail.to_string(), place);
        if let Some(shown) = &self.shown {
            if *shown == next {
                return Ok(());
            }
            // Only going along with the hand.
            if (&shown.0, &shown.1, &shown.2[2..]) == (&next.0, &next.1, &place[2..]) {
                self.visual.StopAnimation(h!("Offset"))?;
                self.visual.SetOffset(Vector3::new(off[0], off[1], 0.0))?;
                self.put();
                self.shown = Some(next);
                return Ok(());
            }
        }
        let surface = paint.surface([w, h])?;
        paint.draw(&surface, scale, |pen| {
            let whole = [0.5, 0.5, w / scale - 1.0, h / scale - 1.0];
            let ground = if skin.dark { [44; 3] } else { [249; 3] };
            pen.plate(whole, Corner::Round(10.0), (ground, 1.0))?;
            pen.line(whole, Corner::Round(10.0), 1.0, skin.line)?;
            let wide = w / scale - left - PAD[0] + 1.0;
            let mut down = PAD[1];
            if let Some(picture) = picture {
                let middle = h / scale / 2.0;
                let side = PICTURE[0];
                pen.icon(picture, [PAD[0], middle - side / 2.0, side, side], false)?;
                down = middle - top / 2.0;
            }
            let ink = skin.ink;
            pen.words(name, [left, down, wide, top], first, (ink, 1.0))?;
            if !detail.is_empty() {
                let below = [
                    left,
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
        // From one to the next it is the same one: only the first comes in, and
        // it goes along to where the hand is now.
        let there = Vector3::new(off[0], off[1], 0.0);
        if self.shown.is_some() && !self.calm {
            self.goes_along(there)?;
        } else {
            self.visual.StopAnimation(h!("Offset"))?;
            self.visual.SetOffset(there)?;
        }
        if self.shown.is_none() {
            if self.gone_at.take().is_none() {
                self.visual.StopAnimation(h!("Opacity"))?;
                self.visual.SetOpacity(0.0)?;
            }
            let long = match self.calm {
                true => Duration::from_millis(1),
                false => motion::NAME_COMES,
            };
            self.fade(1.0, long)?;
        }
        self.put();
        self.shown = Some(next);
        Ok(())
    }
}
