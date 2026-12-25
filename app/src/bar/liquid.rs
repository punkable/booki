//! The body that the notch and the dock are (body.rs), moved by Windows with
//! its compositor: it is as smooth as the screen, whatever Booki does.
use super::body::{mix, spring, Body};
use super::skin::Tint;
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows::core::{h, implement, Interface, Result};
use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
};
use windows::Win32::Graphics::Direct2D::{ID2D1Factory, ID2D1Geometry};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGeometrySource2DInterop, IGeometrySource2DInterop_Impl,
};
use windows::UI::Color;
use windows::UI::Composition::{
    CompositionPath, CompositionPathGeometry, Compositor, ContainerVisual, ShapeVisual,
};
use windows_numerics::{Vector2, Vector3};

const OUT: Duration = Duration::from_millis(480);
const IN: Duration = Duration::from_millis(380);
/// The shadow of the bar is let in, or taken away, in this much more.
const RIM: Duration = Duration::from_millis(90);
/// On its way from one to the other.
#[derive(Clone, Copy, Debug)]
struct Way {
    out: bool,
    from: f32,
    since: Instant,
    long: Duration,
}

impl Way {
    /// How much of it is the bar, this far of its time.
    fn part(&self, time: f32) -> f32 {
        // The same spring both ways: what comes out goes back alike.
        mix(self.from, f32::from(u8::from(self.out)), spring(time))
    }
    fn now(&self) -> f32 {
        self.part(self.since.elapsed().as_secs_f32() / self.long.as_secs_f32())
    }
}

/// What Windows takes a drawn shape from.
#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct Drawn(ID2D1Geometry);
impl IGeometrySource2D_Impl for Drawn_Impl {}
impl IGeometrySource2DInterop_Impl for Drawn_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.0.clone())
    }
    fn TryGetGeometryUsingFactory(
        &self,
        _: windows::core::Ref<'_, ID2D1Factory>,
    ) -> Result<ID2D1Geometry> {
        Err(E_NOTIMPL.into())
    }
}

/// A closed curve through all the points.
fn path(factory: &ID2D1Factory, points: &[[f32; 2]]) -> Result<CompositionPath> {
    let shape = unsafe { factory.CreatePathGeometry()? };
    let many = points.len();
    let at = |nth: usize| {
        let [x, y] = points[nth % many];
        Vector2::new(x, y)
    };
    unsafe {
        let pen = shape.Open()?;
        pen.BeginFigure(at(0), D2D1_FIGURE_BEGIN_FILLED);
        for nth in 0..many {
            let (before, from, to, after) = (at(nth + many - 1), at(nth), at(nth + 1), at(nth + 2));
            pen.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: from + (to - before) / 6.0,
                point2: to - (after - from) / 6.0,
                point3: to,
            });
        }
        pen.EndFigure(D2D1_FIGURE_END_CLOSED);
        pen.Close()?;
    }
    let source: IGeometrySource2D = Drawn(shape.cast()?).into();
    CompositionPath::Create(&source)
}

/// What is moved with it, and where it is drawn.
pub(super) struct On<'a> {
    pub compositor: &'a Compositor,
    pub factory: &'a ID2D1Factory,
    pub root: &'a ContainerVisual,
    /// The tiles, that are seen once there is where to put them.
    pub row: &'a ContainerVisual,
    pub line: Tint,
    pub scale: f32,
    /// The bar in the window, in pixels.
    pub bar: [f32; 4],
    pub edge: &'a str,
}

#[derive(Default)]
pub(super) struct Liquid {
    way: Cell<Option<Way>>,
    line: std::cell::RefCell<Option<ShapeVisual>>,
}

impl Liquid {
    /// It begins to flow. How long it takes.
    pub(super) fn flow(&self, on: &On, body: Body, out: bool) -> Result<Duration> {
        let from = match self.way.get() {
            Some(way) => way.now(),
            None if out => 0.0,
            None => 1.0,
        };
        let left = if out { 1.0 - from } else { from };
        let whole = if out { OUT } else { IN };
        let long = whole.mul_f32(left.clamp(0.3, 1.0));
        let way = Way {
            out,
            from,
            since: Instant::now(),
            long,
        };
        self.end(on.root, on.row)?;
        let [x, y, w, h] = on.bar;
        let seen = |[along, deep]: [f32; 2]| match on.edge {
            "top" => [x + along, y + deep],
            "left" => [x + deep, y + along],
            "right" => [x + w - deep, y + along],
            _ => [x + along, y + h - deep],
        };
        let drawn = |part: f32, rim: f32| -> Result<CompositionPath> {
            let points = body.outline(part, rim).into_iter().map(seen);
            path(on.factory, &points.collect::<Vec<_>>())
        };
        let rim = super::screen::AROUND * on.scale;
        let time = long + RIM;
        // Where the shape is by then the bar itself, or still is.
        let (flows, rests) = (
            long.as_secs_f32() / time.as_secs_f32(),
            RIM.as_secs_f32() / time.as_secs_f32(),
        );
        let geometry: CompositionPathGeometry = on
            .compositor
            .CreatePathGeometryWithPath(&drawn(from, 0.0)?)?;
        let flow = on.compositor.CreatePathKeyFrameAnimation()?;
        let even = on.compositor.CreateLinearEasingFunction()?;
        const FRAMES: usize = 26;
        let begins = if out { 0.0 } else { rests };
        if !out {
            flow.InsertKeyFrame(0.0, &drawn(from, rim * f32::from(u8::from(from >= 1.0)))?)?;
        }
        for frame in 0..=FRAMES {
            let time = frame as f32 / FRAMES as f32;
            let shape = drawn(way.part(time), 0.0)?;
            flow.InsertKeyFrameWithEasingFunction((begins + time * flows).min(1.0), &shape, &even)?;
        }
        if out {
            flow.InsertKeyFrameWithEasingFunction(1.0, &drawn(1.0, rim)?, &even)?;
        }
        flow.SetDuration(time.into())?;
        geometry.StartAnimation(h!("Path"), &flow)?;
        on.root
            .SetClip(&on.compositor.CreateGeometricClipWithGeometry(&geometry)?)?;
        // The outline of the bar goes with it: what is painted has its own.
        let shape = on.compositor.CreateSpriteShapeWithGeometry(&geometry)?;
        let ([red, green, blue], alpha) = on.line;
        let colour = Color {
            A: (alpha.clamp(0.0, 1.0) * 255.0) as u8,
            R: red,
            G: green,
            B: blue,
        };
        shape.SetStrokeBrush(&on.compositor.CreateColorBrushWithColor(colour)?)?;
        // Half of it is outside, where nothing is seen.
        shape.SetStrokeThickness(2.0 * on.scale)?;
        let line = on.compositor.CreateShapeVisual()?;
        line.Shapes()?.Append(&shape)?;
        line.SetSize(Vector2::new(x * 2.0 + w, y * 2.0 + h))?;
        let fades = on.compositor.CreateScalarKeyFrameAnimation()?;
        for (at, much) in match out {
            true => [(0.0, 1.0), (flows * 0.9, 1.0), (flows, 0.0), (1.0, 0.0)],
            false => [
                (0.0, 0.0),
                (rests, 0.0),
                (rests + flows * 0.1, 1.0),
                (1.0, 1.0),
            ],
        } {
            fades.InsertKeyFrame(at, much)?;
        }
        fades.SetDuration(time.into())?;
        line.StartAnimation(h!("Opacity"), &fades)?;
        on.root.Children()?.InsertAtTop(&line)?;
        *self.line.borrow_mut() = Some(line);
        self.tiles(on, out, time)?;
        if out {
            self.gives(on, time)?;
        }
        self.way.set(Some(way));
        Ok(time)
    }

    /// Glass has weight: when it arrives, all of it gives a little and is still.
    fn gives(&self, on: &On, time: Duration) -> Result<()> {
        let [x, y, w, h] = on.bar;
        let grows = on.compositor.CreateVector3KeyFrameAnimation()?;
        let one = Vector3::new(1.0, 1.0, 1.0);
        let much = 1.0 + 5.0 * on.scale / w.max(h);
        let ease = on
            .compositor
            .CreateCubicBezierEasingFunction(Vector2::new(0.4, 0.0), Vector2::new(0.2, 1.0))?;
        grows.InsertKeyFrame(0.0, one)?;
        grows.InsertKeyFrameWithEasingFunction(0.58, Vector3::new(much, much, 1.0), &ease)?;
        grows.InsertKeyFrameWithEasingFunction(1.0, one, &ease)?;
        grows.SetDuration(time.into())?;
        // From its edge of the screen, that stays where it is.
        let [cx, cy] = match on.edge {
            "top" => [x + w / 2.0, y],
            "left" => [x, y + h / 2.0],
            "right" => [x + w, y + h / 2.0],
            _ => [x + w / 2.0, y + h],
        };
        on.root.SetCenterPoint(Vector3::new(cx, cy, 0.0))?;
        on.root.StartAnimation(h!("Scale"), &grows)
    }

    /// The tiles come up once the bar is there for them, and sink before it goes.
    fn tiles(&self, on: &On, out: bool, time: Duration) -> Result<()> {
        let [_, _, w, h] = on.bar;
        let fades = on.compositor.CreateScalarKeyFrameAnimation()?;
        let grows = on.compositor.CreateVector3KeyFrameAnimation()?;
        let small = Vector3::new(0.94, 0.94, 1.0);
        let whole = Vector3::new(1.0, 1.0, 1.0);
        let ease = on
            .compositor
            .CreateCubicBezierEasingFunction(Vector2::new(0.1, 0.9), Vector2::new(0.2, 1.0))?;
        fades.InsertExpressionKeyFrame(0.0, h!("this.StartingValue"))?;
        grows.InsertExpressionKeyFrame(0.0, h!("this.StartingValue"))?;
        if out {
            if self.way.get().is_none() {
                on.row.SetOpacity(0.0)?;
                on.row.SetScale(small)?;
            }
            // Under the glass while it grows over them.
            fades.InsertExpressionKeyFrame(0.16, h!("this.StartingValue"))?;
            fades.InsertKeyFrame(0.5, 1.0)?;
            grows.InsertKeyFrameWithEasingFunction(1.0, whole, &ease)?;
        } else {
            fades.InsertKeyFrame(0.34, 0.0)?;
            grows.InsertKeyFrame(0.5, small)?;
        }
        fades.SetDuration(time.into())?;
        grows.SetDuration(time.into())?;
        on.row.SetCenterPoint(Vector3::new(w / 2.0, h / 2.0, 0.0))?;
        on.row.StartAnimation(h!("Opacity"), &fades)?;
        on.row.StartAnimation(h!("Scale"), &grows)
    }

    /// It is all the bar, or all the pill: nothing of this is left.
    pub(super) fn done(&self, root: &ContainerVisual, row: &ContainerVisual) {
        if self.way.take().is_none() {
            return;
        }
        let ended = || -> Result<()> {
            self.end(root, row)?;
            for what in [h!("Opacity"), h!("Scale")] {
                row.StopAnimation(what)?;
            }
            row.SetOpacity(1.0)?;
            row.SetScale(Vector3::new(1.0, 1.0, 1.0))
        };
        if let Err(error) = ended() {
            log::debug!("liquid: {error}");
        }
    }

    fn end(&self, root: &ContainerVisual, _: &ContainerVisual) -> Result<()> {
        if let Some(line) = self.line.borrow_mut().take() {
            root.Children()?.Remove(&line)?;
        }
        root.StopAnimation(h!("Scale"))?;
        root.SetScale(Vector3::new(1.0, 1.0, 1.0))?;
        root.SetClip(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turned_round_half_way_it_goes_on_from_there() {
        let since = Instant::now() - Duration::from_millis(100);
        let way = Way {
            out: true,
            from: 0.2,
            since,
            long: Duration::from_millis(200),
        };
        assert!((way.now() - mix(0.2, 1.0, spring(0.5))).abs() < 0.03);
        let back = Way {
            out: false,
            from: way.now(),
            ..way
        };
        assert!((back.part(0.0) - way.now()).abs() < 0.05 && back.part(1.0) == 0.0);
    }
}
