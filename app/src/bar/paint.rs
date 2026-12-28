//! Pictures: Direct2D and DirectWrite draw each one once, and Windows'
//! compositor moves, grows and blends them on the graphics card.
use super::skin::{Back, Finish, Skin, Tint};
use std::cell::RefCell;
use std::mem::ManuallyDrop;
use windows::core::{Interface, Result, HSTRING};
use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Win32::Foundation::{HMODULE, POINT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_COMPOSITE_MODE_SOURCE_OVER,
    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_F,
    D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Composition::{
    ICompositionDrawingSurfaceInterop, ICompositorInterop,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
#[cfg(debug_assertions)]
use windows::UI::Composition::CompositionStretch;
use windows::UI::Composition::{
    CompositionBrush, CompositionDrawingSurface, CompositionGraphicsDevice, Compositor,
};
use windows_numerics::{Matrix3x2, Vector2};

/// `[x, y, width, height]`, in units.
pub(super) type Box4 = [f32; 4];

pub(super) struct Paint {
    pub compositor: Compositor,
    graphics: CompositionGraphicsDevice,
    text: IDWriteFactory,
    soft: bool,
    /// The graphics card it draws with.
    card: RefCell<ID3D11Device>,
}

/// `soft`: with the processor, for a card that brought Booki down.
fn device(soft: bool) -> Result<ID3D11Device> {
    let make = |kind| {
        let mut device = None;
        unsafe {
            D3D11CreateDevice(
                None,
                kind,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
        }
        device.ok_or_else(windows::core::Error::empty)
    };
    if soft {
        return make(D3D_DRIVER_TYPE_WARP);
    }
    // Without a graphics card Windows draws with the processor.
    make(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| make(D3D_DRIVER_TYPE_WARP))
}

const KEEPS: u64 = 24 * 1024 * 1024;

fn drawing_device(card: &ID3D11Device) -> Result<ID2D1Device> {
    let dxgi: IDXGIDevice = card.cast()?;
    unsafe {
        let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let device = factory.CreateDevice(&dxgi)?;
        // What it keeps in case it is drawn again: its own measure is made for
        // a program that fills the screen.
        device.SetMaximumTextureMemory(KEEPS);
        Ok(device)
    }
}

/// Where what is painted is on the screen, for the pictures.
#[cfg(debug_assertions)]
pub(super) static STANDS: std::sync::Mutex<[f32; 4]> = std::sync::Mutex::new([0.0, 0.0, 1.0, 1.0]);

impl Paint {
    /// To make shapes with, that Windows moves by itself.
    pub(super) fn shapes() -> Result<ID2D1Factory> {
        let factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)? };
        factory.cast()
    }

    pub(super) fn new(soft: bool) -> Result<Self> {
        let compositor = Compositor::new()?;
        let interop: ICompositorInterop = compositor.cast()?;
        let card = device(soft)?;
        unsafe {
            Ok(Self {
                graphics: interop.CreateGraphicsDevice(&drawing_device(&card)?)?,
                soft,
                card: RefCell::new(card),
                text: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                compositor,
            })
        }
    }

    /// The graphics card went away (a driver was updated, the PC changed
    /// cards): draw with the one there is now. Everything has to be drawn anew.
    pub(super) fn renew(&self) -> Result<()> {
        let graphics: windows::Win32::System::WinRT::Composition::ICompositionGraphicsDeviceInterop =
            self.graphics.cast()?;
        let card = device(self.soft)?;
        unsafe { graphics.SetRenderingDevice(&drawing_device(&card)?)? };
        self.card.replace(card);
        Ok(())
    }

    /// What was kept in case it was drawn again goes, if it was not used for
    /// this long.
    pub(super) fn trim(&self, unused: std::time::Duration) {
        use windows::Win32::Graphics::Dxgi::IDXGIDevice3;
        use windows::Win32::System::WinRT::Composition::ICompositionGraphicsDeviceInterop;
        let trim = || -> Result<()> {
            let graphics: ICompositionGraphicsDeviceInterop = self.graphics.cast()?;
            unsafe {
                let drawing: ID2D1Device = graphics.GetRenderingDevice()?.cast()?;
                drawing.ClearResources(unused.as_millis() as u32);
                self.card.borrow().cast::<IDXGIDevice3>()?.Trim();
            }
            Ok(())
        };
        if let Err(error) = trim() {
            log::debug!("bar: nothing was given back: {error}");
        }
    }

    /// Whether the card is not there any more, though nothing was drawn since.
    pub(super) fn gone(&self) -> bool {
        unsafe { self.card.borrow().GetDeviceRemovedReason() }.is_err()
    }

    /// What there is behind, blurred by Windows.
    fn host(&self) -> Result<CompositionBrush> {
        #[cfg(debug_assertions)]
        if let Some(brush) = self.stand_in() {
            return brush;
        }
        self.compositor.CreateHostBackdropBrush()?.cast()
    }

    /// A PC with no graphics card, as the ones that take the pictures, has
    /// nothing to blur with: its own desktop picture, blurred, in its place.
    #[cfg(debug_assertions)]
    fn stand_in(&self) -> Option<Result<CompositionBrush>> {
        let file = std::env::var("BOOKI_BEHIND").ok()?;
        // A large one takes seconds without optimizing: it is read once.
        static READ: std::sync::OnceLock<Option<Pixels>> = std::sync::OnceLock::new();
        let picture = READ.get_or_init(|| {
            let picture = Pixels::read(&std::fs::read(file).ok()?)?;
            Some(picture.smaller(4).blurred(6))
        });
        let picture = picture.as_ref()?;
        let [x, y, ..] = *STANDS.lock().ok()?;
        Some((|| {
            use windows::Win32::UI::WindowsAndMessaging::{
                GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
            };
            let side = |what| unsafe { GetSystemMetrics(what) }.max(1) as f32;
            let screen = [0.0, 0.0, side(SM_CXSCREEN), side(SM_CYSCREEN)];
            let surface = self.surface([screen[2], screen[3]])?;
            self.draw(&surface, 1.0, |pen| {
                pen.through(picture, screen, screen, Corner::Round(0.0))
            })?;
            let brush = self.compositor.CreateSurfaceBrushWithSurface(&surface)?;
            brush.SetStretch(CompositionStretch::None)?;
            brush.SetHorizontalAlignmentRatio(0.0)?;
            brush.SetVerticalAlignmentRatio(0.0)?;
            brush.SetOffset(Vector2::new(-x, -y))?;
            brush.cast()
        })())
    }

    /// What Windows draws behind a surface.
    pub(super) fn behind(&self, back: Back, dark: bool) -> Result<CompositionBrush> {
        if crate::win::platform::host_blur() {
            match self.host() {
                Ok(blur) => return self.effects(back, blur),
                Err(error) if self.gone() => return Err(error),
                Err(error) => {
                    log::warn!("bar: desktop blur unavailable: {error}");
                    crate::win::platform::set_host_blur(false);
                }
            }
        }
        // A frame may already have been laid out for a blurred background.
        let level = if dark { 24 } else { 236 };
        let color = windows::UI::Color {
            A: if back == Back::Vivid { 0 } else { 180 },
            R: level,
            G: level,
            B: level,
        };
        self.compositor.CreateColorBrushWithColor(color)?.cast()
    }

    fn effects(&self, back: Back, blur: CompositionBrush) -> Result<CompositionBrush> {
        if let Back::Ink(dark) = back {
            return match super::vivid::ink(&self.compositor, &blur, dark) {
                Ok(brush) => brush.cast(),
                Err(error) => {
                    log::warn!("bar: there is no ink here: {error}");
                    // What it would be over a grey: its words are read.
                    let [r, g, b] = if dark { [20, 20, 18] } else { [226; 3] };
                    let plain = windows::UI::Color {
                        A: 236,
                        R: r,
                        G: g,
                        B: b,
                    };
                    self.compositor.CreateColorBrushWithColor(plain)?.cast()
                }
            };
        }
        if let Back::Dew(dark) = back {
            match super::vivid::dew(&self.compositor, &blur, dark) {
                Ok(brush) => return brush.cast(),
                Err(error) => log::warn!("bar: there is no dew here: {error}"),
            }
        }
        if back == Back::Vivid {
            match super::vivid::vivid(&self.compositor, &blur) {
                Ok(brush) => return brush.cast(),
                Err(error) => log::warn!("bar: the glass is not vivid here: {error}"),
            }
        }
        Ok(blur)
    }

    pub(super) fn surface(&self, size: [f32; 2]) -> Result<CompositionDrawingSurface> {
        self.graphics.CreateDrawingSurface(
            Size {
                Width: size[0].ceil().max(1.0),
                Height: size[1].ceil().max(1.0),
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )
    }

    /// Draw on a picture, `scale` pixels to a unit.
    pub(super) fn draw(
        &self,
        surface: &CompositionDrawingSurface,
        scale: f32,
        with: impl FnOnce(&Pen) -> Result<()>,
    ) -> Result<()> {
        let surface: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let mut at = POINT::default();
        unsafe {
            let on: ID2D1DeviceContext = surface.BeginDraw(None, &mut at)?;
            on.SetTransform(&Matrix3x2 {
                M11: scale,
                M12: 0.0,
                M21: 0.0,
                M22: scale,
                M31: at.x as f32,
                M32: at.y as f32,
            });
            on.Clear(Some(&D2D1_COLOR_F::default()));
            // Colour fringes need an opaque ground, and this one is glass.
            on.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let drawn = with(&Pen {
                on: &on,
                text: &self.text,
                given: RefCell::default(),
            });
            surface.EndDraw()?;
            drawn
        }
    }

    /// How far a text goes, the spaces at its end too.
    pub(super) fn wide(&self, text: &str, how: Type) -> f32 {
        wide(&self.text, text, how)
    }

    pub(super) fn page(&self, text: &str, how: Type, width: f32) -> Result<Page> {
        Page::new(&self.text, text, how, width)
    }

    /// How wide a line of text is, and how tall it is in that width.
    pub(super) fn measure(&self, text: &str, how: Type, width: f32) -> [f32; 2] {
        let measured = || -> Result<[f32; 2]> {
            let layout = type_set(&self.text, text, how, [width, 1000.0])?;
            let mut size = DWRITE_TEXT_METRICS::default();
            unsafe { layout.GetMetrics(&mut size)? };
            Ok([size.width.ceil(), size.height.ceil()])
        };
        measured().unwrap_or([
            width.min(text.chars().count() as f32 * how.size * 0.6),
            how.size * 1.4,
        ])
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub(super) struct Type {
    pub size: f32,
    /// 400 is regular, 600 is semibold.
    pub weight: i32,
    pub align: Align,
    /// Large figures have a cut of their own.
    pub display: bool,
    /// Lines there may be; what is left over ends in an ellipsis.
    pub lines: u32,
    pub slanted: bool,
    /// From the top of its room, and not in the middle of it: what is beside
    /// another one begins where that one does.
    pub top: bool,
}
impl Type {
    pub(super) const fn new(size: f32, weight: i32) -> Self {
        Self {
            size,
            weight,
            align: Align::Left,
            display: false,
            lines: 1,
            slanted: false,
            top: false,
        }
    }
    pub(super) const fn centered(self) -> Self {
        Self {
            align: Align::Center,
            ..self
        }
    }
    pub(super) const fn display(self) -> Self {
        Self {
            display: true,
            ..self
        }
    }
}

/// The font of Windows 11. Windows 10 does not have it, and DirectWrite does
/// not say so: it would write with one of its own choice.
fn has_variable(factory: &IDWriteFactory) -> bool {
    static THERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *THERE.get_or_init(|| {
        #[cfg(debug_assertions)]
        if std::env::var_os("BOOKI_OLD_FONT").is_some() {
            return false;
        }
        let (mut all, mut at, mut there) = (None, 0, windows::core::BOOL(0));
        let name = windows::core::w!("Segoe UI Variable Text");
        unsafe {
            let asked = factory.GetSystemFontCollection(&mut all, false);
            let found = asked.and_then(|()| match &all {
                Some(all) => all.FindFamilyName(name, &mut at, &mut there),
                None => Ok(()),
            });
            found.is_ok() && there.as_bool()
        }
    })
}

/// Inter, that Booki brings with it (tools/fonts/make.py). An alphabet it does
/// not have is written by Windows with its own.
fn letters(factory: &IDWriteFactory) -> Option<IDWriteFontCollection> {
    const CUTS: [&[u8]; 4] = [
        include_bytes!("../../assets/fonts/text-400.ttf"),
        include_bytes!("../../assets/fonts/text-500.ttf"),
        include_bytes!("../../assets/fonts/text-600.ttf"),
        include_bytes!("../../assets/fonts/display-600.ttf"),
    ];
    thread_local! {
        static READ: std::cell::OnceCell<Option<IDWriteFontCollection>> =
            const { std::cell::OnceCell::new() };
    }
    let read = || -> Result<IDWriteFontCollection> {
        // Windows 10 has it since the end of 2017.
        let factory5: IDWriteFactory5 = factory.cast()?;
        unsafe {
            let loader = factory5.CreateInMemoryFontFileLoader()?;
            factory5.RegisterFontFileLoader(&loader)?;
            let all = factory5.CreateFontSetBuilder()?;
            for cut in CUTS {
                let file = loader.CreateInMemoryFontFileReference(
                    factory,
                    cut.as_ptr().cast(),
                    cut.len() as u32,
                    None,
                )?;
                all.AddFontFile(&file)?;
            }
            factory5
                .CreateFontCollectionFromFontSet(&all.CreateFontSet()?)?
                .cast()
        }
    };
    READ.with(|kept| {
        kept.get_or_init(|| {
            #[cfg(debug_assertions)]
            if std::env::var_os("BOOKI_OLD_FONT").is_some() {
                return None;
            }
            read()
                .inspect_err(|error| log::warn!("bar: written with Windows' own letters: {error}"))
                .ok()
        })
        .clone()
    })
}

fn type_set(
    factory: &IDWriteFactory,
    text: &str,
    how: Type,
    [width, height]: [f32; 2],
) -> Result<IDWriteTextLayout> {
    let own = letters(factory);
    let family = HSTRING::from(match (&own, has_variable(factory), how.display) {
        (Some(_), _, true) => "Booki Display",
        (Some(_), _, false) => "Booki Text",
        (None, true, true) => "Segoe UI Variable Display",
        (None, true, false) => "Segoe UI Variable Text",
        (None, false, _) => "Segoe UI",
    });
    // Its letters are taller than those of Windows for the same size.
    let size = if own.is_some() {
        how.size * 0.95
    } else {
        how.size
    };
    let weight = match (&own, how.weight) {
        (Some(_), weight) if weight > 500 || how.display => 600,
        (Some(_), 500) => 500,
        (Some(_), _) => 400,
        (None, weight) => weight,
    };
    let text: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let format = factory.CreateTextFormat(
            &family,
            own.as_ref(),
            DWRITE_FONT_WEIGHT(weight),
            if how.slanted {
                DWRITE_FONT_STYLE_ITALIC
            } else {
                DWRITE_FONT_STYLE_NORMAL
            },
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            windows::core::w!(""),
        )?;
        format.SetWordWrapping(if how.lines > 1 {
            DWRITE_WORD_WRAPPING_WRAP
        } else {
            DWRITE_WORD_WRAPPING_NO_WRAP
        })?;
        format.SetParagraphAlignment(match how.top {
            true => DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
            false => DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
        })?;
        format.SetTextAlignment(match how.align {
            Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
            Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
        })?;
        let ends = factory.CreateEllipsisTrimmingSign(&format)?;
        let trimming = DWRITE_TRIMMING {
            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
            delimiter: 0,
            delimiterCount: 0,
        };
        format.SetTrimming(&trimming, &ends)?;
        let layout = factory.CreateTextLayout(&text, &format, width.max(0.0), height)?;
        // Figures keep their place while they change.
        let even = factory.CreateTypography()?;
        even.AddFontFeature(DWRITE_FONT_FEATURE {
            nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
            parameter: 1,
        })?;
        let all = DWRITE_TEXT_RANGE {
            startPosition: 0,
            length: text.len() as u32,
        };
        layout.SetTypography(&even, all)?;
        if own.is_some() && how.display {
            // Large figures stand closer together.
            let layout: IDWriteTextLayout1 = layout.cast()?;
            layout.SetCharacterSpacing(0.0, size * -0.012, 0.0, all)?;
        }
        Ok(layout)
    }
}

/// A text in several lines, as it was set: where each letter is.
pub(super) struct Page {
    layout: IDWriteTextLayout,
    /// Where each letter begins in what Windows counts, and where it all ends.
    units: Vec<u32>,
    pub tall: f32,
}

impl Page {
    fn new(factory: &IDWriteFactory, text: &str, how: Type, width: f32) -> Result<Self> {
        let how = Type { lines: 2, ..how };
        let layout = type_set(factory, text, how, [width, 100_000.0])?;
        let mut units = vec![0];
        for letter in text.chars() {
            units.push(units[units.len() - 1] + letter.len_utf16() as u32);
        }
        let mut size = DWRITE_TEXT_METRICS::default();
        unsafe {
            layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
            layout.GetMetrics(&mut size)?;
        }
        Ok(Self {
            layout,
            units,
            tall: size.height.max(how.size * 1.4),
        })
    }

    /// Where the caret goes before a letter: its place and how tall it is.
    pub(super) fn caret(&self, at: usize) -> [f32; 3] {
        let at = self.units[at.min(self.units.len() - 1)];
        let (mut x, mut y) = (0.0, 0.0);
        let mut hit = DWRITE_HIT_TEST_METRICS::default();
        let found = unsafe {
            self.layout
                .HitTestTextPosition(at, false, &mut x, &mut y, &mut hit)
        };
        match found {
            Ok(()) => [x, y, hit.height],
            Err(_) => [0.0, 0.0, 18.0],
        }
    }

    /// Which letter is nearest to a point.
    pub(super) fn at(&self, [x, y]: [f32; 2]) -> usize {
        let (mut after, mut inside) = (windows::core::BOOL(0), windows::core::BOOL(0));
        let mut hit = DWRITE_HIT_TEST_METRICS::default();
        let found = unsafe {
            self.layout
                .HitTestPoint(x, y, &mut after, &mut inside, &mut hit)
        };
        if found.is_err() {
            return 0;
        }
        let unit = hit.textPosition + if after.as_bool() { hit.length } else { 0 };
        self.units
            .partition_point(|one| *one < unit)
            .min(self.units.len() - 1)
    }

    /// The boxes of what is chosen.
    pub(super) fn boxes(&self, some: std::ops::Range<usize>) -> Vec<Box4> {
        let of = |at: usize| self.units[at.min(self.units.len() - 1)];
        let (from, to) = (of(some.start), of(some.end));
        let mut all = vec![DWRITE_HIT_TEST_METRICS::default(); 64];
        let mut many = 0;
        for _ in 0..2 {
            let found = unsafe {
                self.layout
                    .HitTestTextRange(from, to - from, 0.0, 0.0, Some(&mut all), &mut many)
            };
            if found.is_ok() {
                break;
            }
            all.resize(many.max(64) as usize, Default::default());
        }
        all.truncate(many as usize);
        let place = |one: &DWRITE_HIT_TEST_METRICS| {
            // An empty line that is chosen shows a little.
            [one.left, one.top, one.width.max(5.0), one.height]
        };
        all.iter().map(place).collect()
    }
}

/// How far a text goes, the spaces at its end too.
fn wide(factory: &IDWriteFactory, text: &str, how: Type) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let mut size = DWRITE_TEXT_METRICS::default();
    let measured = type_set(factory, text, how, [100_000.0, 100.0])
        .and_then(|layout| unsafe { layout.GetMetrics(&mut size) });
    match measured {
        Ok(()) => size.widthIncludingTrailingWhitespace,
        Err(_) => text.chars().count() as f32 * how.size * 0.55,
    }
}

fn colour((rgb, alpha): Tint) -> D2D1_COLOR_F {
    let [r, g, b] = rgb.map(|part| f32::from(part) / 255.0);
    D2D1_COLOR_F { r, g, b, a: alpha }
}
fn rect([x, y, w, h]: Box4) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
fn inset([x, y, w, h]: Box4, by: f32) -> Box4 {
    [x + by, y + by, w - by * 2.0, h - by * 2.0]
}

/// How the corners of a box are.
#[derive(Clone, Copy)]
pub(super) enum Corner {
    Round(f32),
    /// It eases into its sides, and is seen as round as the other
    /// (`corners::eased`).
    Soft(f32),
}

pub(super) struct Pen<'a> {
    on: &'a ID2D1DeviceContext,
    text: &'a IDWriteFactory,
    /// The pictures given to the card while this is drawn: the same icon and
    /// the same wallpaper are in many cards.
    given: RefCell<Vec<(*const u8, ID2D1Bitmap1)>>,
}

impl Pen<'_> {
    fn brush(&self, tint: Tint) -> Result<ID2D1SolidColorBrush> {
        unsafe { self.on.CreateSolidColorBrush(&colour(tint), None) }
    }

    fn shape(&self, at: Box4, corner: Corner) -> Result<ID2D1Geometry> {
        unsafe {
            let factory = self.on.GetFactory()?;
            let radius = match corner {
                Corner::Round(r) | Corner::Soft(r) => r.min(at[2] / 2.0).min(at[3] / 2.0).max(0.0),
            };
            if matches!(corner, Corner::Round(_)) || radius < 1.0 {
                return factory
                    .CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                        rect: rect(at),
                        radiusX: radius,
                        radiusY: radius,
                    })?
                    .cast();
            }
            // One corner of xⁿ + yⁿ = 1, turned to the four of them.
            const STEPS: usize = 16;
            let half = at[2].min(at[3]) / 2.0;
            let [radius, power] = super::corners::eased(radius, half);
            let curve: Vec<[f32; 2]> = (0..=STEPS)
                .map(|step| {
                    let angle = step as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2;
                    [angle.cos(), angle.sin()].map(|side| side.max(0.0).powf(2.0 / power))
                })
                .collect();
            let [x, y, w, h] = at;
            let centers = [
                [x + w - radius, y + h - radius],
                [x + radius, y + h - radius],
                [x + radius, y + radius],
                [x + w - radius, y + radius],
            ];
            let mut points = Vec::with_capacity(4 * (STEPS + 1));
            for (turn, [cx, cy]) in centers.into_iter().enumerate() {
                points.extend(curve.iter().map(|&[a, b]| {
                    let [dx, dy] = match turn {
                        0 => [a, b],
                        1 => [-b, a],
                        2 => [-a, -b],
                        _ => [b, -a],
                    };
                    Vector2::new(cx + dx * radius, cy + dy * radius)
                }));
            }
            let path = factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(points[0], D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLines(&points[1..]);
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            path.cast()
        }
    }

    pub(super) fn plate(&self, at: Box4, corner: Corner, fill: Tint) -> Result<()> {
        unsafe {
            self.on
                .FillGeometry(&self.shape(at, corner)?, &self.brush(fill)?, None);
        }
        Ok(())
    }

    /// Nothing is left there: something else has this shape and stands on it.
    pub(super) fn bite(&self, at: Box4, radius: f32) -> Result<()> {
        let shape = self.shape(at, Corner::Round(radius))?;
        let none = self.brush(([0; 3], 0.0))?;
        unsafe {
            self.on.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
            self.on.FillGeometry(&shape, &none, None);
            self.on.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
        }
        Ok(())
    }

    /// A surface of the dock: its fill, and what its material is like.
    pub(super) fn material(&self, at: Box4, radius: f32, fill: Tint, skin: &Skin) -> Result<()> {
        let round = Corner::Round(radius);
        self.plate(at, round, fill)?;
        match skin.finish {
            Finish::Plain => {}
            Finish::Grain => self.grain(at, round)?,
            Finish::Polished => self.polish(at, radius, skin)?,
            Finish::Dew(foot) => return self.dew(at, radius, foot, skin),
        }
        if skin.finish != Finish::Polished {
            self.line(at, round, 1.0, skin.line)?;
        }
        Ok(())
    }

    /// The light in a pane of glass: a little of it from above, and one thin
    /// edge that is lighter where it comes in. What glows is not glass.
    pub(super) fn polish(&self, at: Box4, radius: f32, skin: &Skin) -> Result<()> {
        let round = Corner::Round(radius);
        let much = if skin.dark { 0.42 } else { 1.0 };
        let light = |alpha: f32| ([255; 3], alpha * much);
        let sheen = [(0.0, light(0.12)), (0.5, light(0.0)), (1.0, light(0.03))];
        self.poured(at, round, &sheen, None)?;
        // So that it has an edge on white too.
        let shade = if skin.dark { 0.3 } else { 0.1 };
        self.line(at, round, 1.0, ([0; 3], shade))?;
        let edge = [(0.0, light(0.5)), (0.5, light(0.24)), (1.0, light(0.16))];
        self.poured(at, round, &edge, Some(1.0))
    }

    /// Deeper towards its foot, and the light that catches its upper edge.
    pub(super) fn dew(
        &self,
        at: Box4,
        radius: f32,
        foot: crate::colour::Rgb,
        skin: &Skin,
    ) -> Result<()> {
        let round = Corner::Round(radius);
        self.poured(at, round, &[(0.0, (foot, 0.0)), (1.0, (foot, 0.34))], None)?;
        // So that it has an edge on white too.
        let shade = if skin.dark { 0.24 } else { 0.07 };
        self.line(at, round, 1.0, ([0; 3], shade))?;
        let [top, low] = if skin.dark { [0.34, 0.07] } else { [1.0, 0.34] };
        let edge = [(0.0, ([255; 3], top)), (1.0, ([255; 3], low))];
        self.poured(at, round, &edge, Some(1.0))
    }

    /// Colours from the top to the bottom of a shape, or along its outline.
    fn poured(
        &self,
        at: Box4,
        corner: Corner,
        colours: &[(f32, Tint)],
        line: Option<f32>,
    ) -> Result<()> {
        let [x, y, _, h] = at;
        self.poured_along(at, corner, colours, line, [[x, y], [x, y + h]])
    }
    /// The same, from one point to another.
    fn poured_along(
        &self,
        at: Box4,
        corner: Corner,
        colours: &[(f32, Tint)],
        line: Option<f32>,
        [from, to]: [[f32; 2]; 2],
    ) -> Result<()> {
        let stops: Vec<_> = colours
            .iter()
            .map(|(position, tint)| D2D1_GRADIENT_STOP {
                position: *position,
                color: colour(*tint),
            })
            .collect();
        let how = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2::new(from[0], from[1]),
            endPoint: Vector2::new(to[0], to[1]),
        };
        unsafe {
            let on: &ID2D1RenderTarget = self.on;
            let stops =
                on.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let brush = self.on.CreateLinearGradientBrush(&how, None, &stops)?;
            match line {
                Some(width) => {
                    let corner = match corner {
                        Corner::Round(r) => Corner::Round((r - width / 2.0).max(0.0)),
                        soft => soft,
                    };
                    let shape = self.shape(inset(at, width / 2.0), corner)?;
                    self.on.DrawGeometry(&shape, &brush, width, None);
                }
                None => self.on.FillGeometry(&self.shape(at, corner)?, &brush, None),
            }
        }
        Ok(())
    }

    /// A colour that goes along a card and fades, from one place to another.
    pub(super) fn washed(
        &self,
        at: Box4,
        (colour, much): Tint,
        [from, to]: [f32; 2],
    ) -> Result<()> {
        let all = [(0.0, (colour, much)), (1.0, (colour, 0.0))];
        let ends = [[at[0] + from, at[1]], [at[0] + to, at[1]]];
        self.poured_along(at, Corner::Round(0.0), &all, None, ends)
    }

    /// Colours from one end of a shape to the other.
    pub(super) fn along(
        &self,
        at: Box4,
        corner: Corner,
        colours: &[crate::colour::Rgb],
    ) -> Result<()> {
        let last = (colours.len().max(2) - 1) as f32;
        let stops: Vec<_> = colours
            .iter()
            .enumerate()
            .map(|(nth, rgb)| D2D1_GRADIENT_STOP {
                position: nth as f32 / last,
                color: colour((*rgb, 1.0)),
            })
            .collect();
        let how = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2::new(at[0], at[1]),
            endPoint: Vector2::new(at[0] + at[2], at[1]),
        };
        unsafe {
            let on: &ID2D1RenderTarget = self.on;
            let stops =
                on.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let brush = self.on.CreateLinearGradientBrush(&how, None, &stops)?;
            self.on.FillGeometry(&self.shape(at, corner)?, &brush, None);
        }
        Ok(())
    }

    /// Paint with another corner and another size, and be back.
    pub(super) fn moved(
        &self,
        [x, y]: [f32; 2],
        part: f32,
        with: impl FnOnce(&Self) -> Result<()>,
    ) -> Result<()> {
        unsafe {
            let mut was = Matrix3x2::identity();
            self.on.GetTransform(&mut was);
            let mut here = Matrix3x2::translation(x, y);
            (here.M11, here.M22) = (part, part);
            self.on.SetTransform(&(here * was));
            let done = with(self);
            self.on.SetTransform(&was);
            done
        }
    }

    /// Hardly visible points, lighter and darker, always the same ones.
    fn grain(&self, at: Box4, corner: Corner) -> Result<()> {
        const SIDE: u32 = 96;
        static GRAIN: std::sync::OnceLock<Pixels> = std::sync::OnceLock::new();
        let grain = GRAIN.get_or_init(|| {
            let mut seed = 0x2f6e_2b1du32;
            let data = (0..SIDE * SIDE).flat_map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let alpha = (seed % 6) as u8;
                // Multiplied by its alpha already: white, or black.
                let part = if seed & 0x1000 == 0 { alpha } else { 0 };
                [part, part, part, alpha]
            });
            Pixels {
                width: SIDE,
                height: SIDE,
                data: data.collect(),
            }
        });
        let how = D2D1_BITMAP_BRUSH_PROPERTIES1 {
            extendModeX: D2D1_EXTEND_MODE_WRAP,
            extendModeY: D2D1_EXTEND_MODE_WRAP,
            interpolationMode: D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
        };
        unsafe {
            let brush = self
                .on
                .CreateBitmapBrush(&self.bitmap(grain)?, Some(&how), None)?;
            self.on.FillGeometry(&self.shape(at, corner)?, &brush, None);
        }
        Ok(())
    }

    /// The outline of a box, inside it.
    pub(super) fn line(&self, at: Box4, corner: Corner, width: f32, tint: Tint) -> Result<()> {
        let half = width / 2.0;
        let corner = match corner {
            Corner::Round(r) => Corner::Round((r - half).max(0.0)),
            Corner::Soft(r) => Corner::Soft((r - half).max(0.0)),
        };
        unsafe {
            self.on.DrawGeometry(
                &self.shape(inset(at, half), corner)?,
                &self.brush(tint)?,
                width,
                None,
            );
        }
        Ok(())
    }

    /// The pond of Booki, whole across a box and standing on its lower end.
    pub(super) fn pond(&self, at: Box4, radius: f32, dark: bool) -> Result<()> {
        // She is at its right end, whole, and the water goes on to the left.
        const DRAWN: [f32; 2] = [2240.0, 200.0];
        let [x, y, w, h] = at;
        let by = (w / DRAWN[0]).max(h / DRAWN[1]);
        let [wide, tall] = DRAWN.map(|side| side * by);
        let name = if dark {
            "brand:pond-dark"
        } else {
            "brand:pond"
        };
        self.inside(at, Corner::Round(radius), |pen| {
            let place = [x + w - wide, y + h - tall, wide, tall];
            pen.svg(super::words::glyph(name).unwrap_or(""), place, 1.0)
        })
    }

    /// All of it as one thing that is seen this much.
    pub(super) fn seen_so(
        &self,
        at: Box4,
        much: f32,
        with: impl FnOnce(&Self) -> Result<()>,
    ) -> Result<()> {
        if much >= 0.995 {
            return with(self);
        }
        if much <= 0.005 {
            return Ok(());
        }
        let how = D2D1_LAYER_PARAMETERS1 {
            contentBounds: rect(at),
            geometricMask: ManuallyDrop::new(None),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: much,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe {
            self.on.PushLayer(&how, None);
            let done = with(self);
            self.on.PopLayer();
            done
        }
    }

    /// Paint only inside a shape.
    pub(super) fn inside(
        &self,
        at: Box4,
        corner: Corner,
        with: impl FnOnce(&Self) -> Result<()>,
    ) -> Result<()> {
        let how = D2D1_LAYER_PARAMETERS1 {
            contentBounds: rect(at),
            geometricMask: ManuallyDrop::new(Some(self.shape(at, corner)?.cast()?)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        unsafe {
            self.on.PushLayer(&how, None);
            let done = with(self);
            self.on.PopLayer();
            drop(ManuallyDrop::into_inner(how.geometricMask));
            done
        }
    }

    /// Paint only inside a box.
    pub(super) fn clipped(&self, at: Box4, with: impl FnOnce(&Self) -> Result<()>) -> Result<()> {
        unsafe {
            self.on
                .PushAxisAlignedClip(&rect(at), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            let done = with(self);
            self.on.PopAxisAlignedClip();
            done
        }
    }

    /// How far a text goes, the spaces at its end too.
    pub(super) fn wide(&self, text: &str, how: Type) -> f32 {
        wide(self.text, text, how)
    }

    /// The hollow curve between an edge and what stands on it: its corner is at
    /// `[x, y]` and it goes out to `side` (-1 left, 1 right).
    pub(super) fn fillet(&self, [x, y]: [f32; 2], r: f32, side: f32, fill: Tint) -> Result<()> {
        let steps = 10;
        let mut points = vec![Vector2::new(x, y), Vector2::new(x, y - r)];
        for step in 1..=steps {
            let turn = step as f32 / steps as f32 * std::f32::consts::FRAC_PI_2;
            points.push(Vector2::new(
                x + side * r * (1.0 - turn.cos()),
                y - r * (1.0 - turn.sin()),
            ));
        }
        unsafe {
            let path = self.on.GetFactory()?.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(points[0], D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLines(&points[1..]);
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            self.on.FillGeometry(&path, &self.brush(fill)?, None);
        }
        Ok(())
    }

    pub(super) fn dashes(&self, at: Box4, radius: f32, width: f32, tint: Tint) -> Result<()> {
        unsafe {
            let how = D2D1_STROKE_STYLE_PROPERTIES {
                dashStyle: D2D1_DASH_STYLE_DASH,
                dashCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            };
            let how = self.on.GetFactory()?.CreateStrokeStyle(&how, None)?;
            self.on.DrawGeometry(
                &self.shape(inset(at, width / 2.0), Corner::Round(radius))?,
                &self.brush(tint)?,
                width,
                &how,
            );
        }
        Ok(())
    }

    /// A line that fades at both ends.
    pub(super) fn faded(&self, at: Box4, tint: Tint) -> Result<()> {
        let [x, y, w, h] = at;
        let none = (tint.0, 0.0);
        let stops =
            [(0.0, none), (0.22, tint), (0.78, tint), (1.0, none)].map(|(position, tint)| {
                D2D1_GRADIENT_STOP {
                    position,
                    color: colour(tint),
                }
            });
        let ends = if h > w {
            [Vector2::new(x, y), Vector2::new(x, y + h)]
        } else {
            [Vector2::new(x, y), Vector2::new(x + w, y)]
        };
        unsafe {
            let on: &ID2D1RenderTarget = self.on;
            let stops =
                on.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let how = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: ends[0],
                endPoint: ends[1],
            };
            let brush = self.on.CreateLinearGradientBrush(&how, None, &stops)?;
            self.on.FillRectangle(&rect(at), &brush);
        }
        Ok(())
    }

    /// The shadow a box throws, with nothing under the box itself: it may be
    /// see-through.
    pub(super) fn shadow(
        &self,
        at: Box4,
        radius: f32,
        [drop, blur]: [f32; 2],
        tint: Tint,
    ) -> Result<()> {
        unsafe {
            let shape = self.shape([at[0], at[1] + drop, at[2], at[3]], Corner::Round(radius))?;
            let cast = self.silhouette(blur / 2.0, tint, |on| {
                on.FillGeometry(&shape, &self.brush(([0; 3], 1.0))?, None);
                Ok(())
            })?;
            let factory = self.on.GetFactory()?;
            let all = factory.CreateRectangleGeometry(&rect(inset(at, -blur * 2.0 - drop)))?;
            let outside = factory.CreatePathGeometry()?;
            let sink = outside.Open()?;
            all.CombineWithGeometry(
                &self.shape(at, Corner::Round(radius))?,
                D2D1_COMBINE_MODE_EXCLUDE,
                None,
                0.25,
                &sink,
            )?;
            sink.Close()?;
            let mask = D2D1_LAYER_PARAMETERS1 {
                contentBounds: rect(inset(at, -blur * 2.0 - drop)),
                geometricMask: ManuallyDrop::new(Some(outside.cast()?)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            self.on.PushLayer(&mask, None);
            self.on.DrawImage(
                &cast,
                None,
                None,
                D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            self.on.PopLayer();
            drop_mask(mask);
        }
        Ok(())
    }

    /// The blurred shape of something, in one colour.
    fn silhouette(
        &self,
        blur: f32,
        tint: Tint,
        with: impl FnOnce(&ID2D1DeviceContext) -> Result<()>,
    ) -> Result<ID2D1Image> {
        unsafe {
            // On a context of its own: the picture's belongs to Windows meanwhile.
            let own = self
                .on
                .GetDevice()?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let list = own.CreateCommandList()?;
            own.SetTarget(&list);
            own.BeginDraw();
            let drawn = with(&own);
            own.EndDraw(None, None)?;
            drawn?;
            list.Close()?;
            let effect = self.on.CreateEffect(&CLSID_D2D1Shadow)?;
            effect.SetInput(0, &list, true);
            let bytes = |value: &[f32]| -> Vec<u8> {
                value.iter().flat_map(|part| part.to_ne_bytes()).collect()
            };
            effect.SetValue(
                D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION.0 as u32,
                D2D1_PROPERTY_TYPE_FLOAT,
                &bytes(&[blur]),
            )?;
            let D2D1_COLOR_F { r, g, b, a } = colour(tint);
            effect.SetValue(
                D2D1_SHADOW_PROP_COLOR.0 as u32,
                D2D1_PROPERTY_TYPE_VECTOR4,
                &bytes(&[r, g, b, a]),
            )?;
            effect.GetOutput()
        }
    }

    pub(super) fn page(&self, text: &str, how: Type, width: f32) -> Result<Page> {
        Page::new(self.text, text, how, width)
    }
    pub(super) fn put_page(&self, page: &Page, [x, y]: [f32; 2], tint: Tint) -> Result<()> {
        unsafe {
            self.on.DrawTextLayout(
                Vector2::new(x, y),
                &page.layout,
                &self.brush(tint)?,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        }
        Ok(())
    }

    /// One line that fades where there is no more room, instead of giving up
    /// its last letters for three dots.
    pub(super) fn fading(&self, text: &str, at: Box4, how: Type, tint: Tint) -> Result<()> {
        let [x, y, w, h] = at;
        let long = self.wide(text, how).ceil() + 2.0;
        if long <= w || w <= 0.0 {
            return self.words(text, at, how, tint);
        }
        let stops = [(0.0, 1.0), (1.0, 0.0)].map(|(position, much)| D2D1_GRADIENT_STOP {
            position,
            color: colour(([0; 3], much)),
        });
        let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2::new(x + (w - h * 1.2).max(w * 0.5), y),
            endPoint: Vector2::new(x + w, y),
        };
        unsafe {
            let on: &ID2D1RenderTarget = self.on;
            let stops =
                on.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let brush = self.on.CreateLinearGradientBrush(&ends, None, &stops)?;
            let layer = D2D1_LAYER_PARAMETERS1 {
                contentBounds: rect([x, y - 2.0, w, h + 4.0]),
                geometricMask: ManuallyDrop::new(None),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                opacityBrush: ManuallyDrop::new(Some(brush.cast()?)),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            self.on.PushLayer(&layer, None);
            let done = self.words(text, [x, y, long, h], how, tint);
            self.on.PopLayer();
            drop(ManuallyDrop::into_inner(layer.opacityBrush));
            done
        }
    }

    pub(super) fn words(&self, text: &str, at: Box4, how: Type, tint: Tint) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        let [x, y, w, h] = at;
        unsafe {
            let layout = type_set(self.text, text, how, [w, h])?;
            if how.lines > 1 {
                let mut lines = DWRITE_TEXT_METRICS::default();
                layout.GetMetrics(&mut lines)?;
                if lines.lineCount > how.lines {
                    // As much as fits in its lines, and that there is more.
                    // (Left to itself DirectWrite gives up a whole line.)
                    let one = lines.height / lines.lineCount as f32;
                    let tall = h.max(one * (how.lines + 1) as f32);
                    let all: Vec<char> = text.chars().collect();
                    let cut = |many: usize| -> Result<(IDWriteTextLayout, bool)> {
                        let kept: String = all[..many].iter().collect();
                        let kept = format!("{}…", kept.trim_end());
                        let layout = type_set(self.text, &kept, how, [w, tall])?;
                        let mut lines = DWRITE_TEXT_METRICS::default();
                        layout.GetMetrics(&mut lines)?;
                        Ok((layout, lines.lineCount <= how.lines))
                    };
                    let (mut fits, mut over) = (0, all.len());
                    while over - fits > 1 {
                        let middle = usize::midpoint(fits, over);
                        if cut(middle)?.1 {
                            fits = middle;
                        } else {
                            over = middle;
                        }
                    }
                    self.on.DrawTextLayout(
                        Vector2::new(x, y - (tall - h) / 2.0),
                        &cut(fits)?.0,
                        &self.brush(tint)?,
                        D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
                    );
                    return Ok(());
                }
            }
            self.on.DrawTextLayout(
                Vector2::new(x, y),
                &layout,
                &self.brush(tint)?,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        }
        Ok(())
    }

    /// A line through points from 0 to 1, with what is under it filled.
    pub(super) fn area(&self, points: &[f32], at: Box4, fill: Tint, line: Tint) -> Result<()> {
        let [x, y, w, h] = at;
        let (Some(&first), Some(&last)) = (points.first(), points.last()) else {
            return Ok(());
        };
        // One reading is a flat line.
        let points = if points.len() > 1 {
            points.to_vec()
        } else {
            vec![first, last]
        };
        let step = w / (points.len() - 1) as f32;
        let spot = |(n, part): (usize, &f32)| {
            Vector2::new(x + n as f32 * step, y + h - 1.0 - part * (h - 4.0))
        };
        let spots: Vec<Vector2> = points.iter().enumerate().map(spot).collect();
        unsafe {
            let factory = self.on.GetFactory()?;
            for under in [true, false] {
                let path = factory.CreatePathGeometry()?;
                let sink = path.Open()?;
                if under {
                    sink.BeginFigure(Vector2::new(x, y + h), D2D1_FIGURE_BEGIN_FILLED);
                    sink.AddLines(&spots);
                    sink.AddLine(Vector2::new(x + w, y + h));
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                } else {
                    sink.BeginFigure(spots[0], D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddLines(&spots[1..]);
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                }
                sink.Close()?;
                if under {
                    self.on.FillGeometry(&path, &self.brush(fill)?, None);
                } else {
                    self.on.DrawGeometry(&path, &self.brush(line)?, 1.5, None);
                }
            }
        }
        Ok(())
    }

    /// A ring filled clockwise from the top up to `part` (0–1).
    pub(super) fn ring(
        &self,
        [cx, cy]: [f32; 2],
        radius: f32,
        width: f32,
        part: f32,
        [full, track]: [Tint; 2],
    ) -> Result<()> {
        let part = part.clamp(0.0, 0.9999);
        unsafe {
            let whole = D2D1_ELLIPSE {
                point: Vector2::new(cx, cy),
                radiusX: radius,
                radiusY: radius,
            };
            self.on
                .DrawEllipse(&whole, &self.brush(track)?, width, None);
            if part <= 0.0 {
                return Ok(());
            }
            let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
            let factory = self.on.GetFactory()?;
            let path = factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(Vector2::new(cx, cy - radius), D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: Vector2::new(cx + radius * sin, cy - radius * cos),
                size: D2D_SIZE_F {
                    width: radius,
                    height: radius,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if part > 0.5 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            let caps = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                ..Default::default()
            };
            let caps = factory.CreateStrokeStyle(&caps, None)?;
            self.on
                .DrawGeometry(&path, &self.brush(full)?, width, &caps);
        }
        Ok(())
    }

    /// A glyph all in one colour, also one that brings its own: on a ground of
    /// that very colour it would not be seen.
    pub(super) fn glyph_in(&self, name: &str, at: Box4, tint: Tint) -> Result<()> {
        let own = super::words::glyph(name).unwrap_or("");
        let Some(from) = own.find("fill=\"#") else {
            return self.glyph(name, at, tint);
        };
        let mark = &own[from..(from + 13).min(own.len())]; // fill="#D97757
        let plain = own.replace(mark, &format!("fill=\"{}", crate::colour::hex(tint.0)));
        self.svg(&plain, at, tint.1)
    }

    /// One of Booki's drawings, in one colour.
    pub(super) fn glyph(&self, name: &str, at: Box4, (rgb, alpha): Tint) -> Result<()> {
        let Some(svg) = super::words::glyph(name) else {
            return Ok(());
        };
        let svg = svg.replace("currentColor", &crate::colour::hex(rgb));
        self.svg(&svg, at, alpha)
    }

    pub(super) fn svg(&self, svg: &str, [x, y, w, h]: Box4, alpha: f32) -> Result<()> {
        unsafe {
            let Some(stream) = SHCreateMemStream(Some(svg.as_bytes())) else {
                return Ok(());
            };
            let size = D2D_SIZE_F {
                width: w,
                height: h,
            };
            let on: ID2D1DeviceContext5 = self.on.cast()?;
            let document = on.CreateSvgDocument(&stream, size)?;
            let mut turned = Matrix3x2::identity();
            self.on.GetTransform(&mut turned);
            let moved = Matrix3x2::translation(x, y) * turned;
            self.on.SetTransform(&moved);
            let faint = alpha < 0.999;
            if faint {
                let how = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: rect([0.0, 0.0, w, h]),
                    geometricMask: ManuallyDrop::new(None),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: alpha,
                    opacityBrush: ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                };
                self.on.PushLayer(&how, None);
            }
            on.DrawSvgDocument(&document);
            if faint {
                self.on.PopLayer();
            }
            self.on.SetTransform(&turned);
        }
        Ok(())
    }

    fn bitmap(&self, picture: &Pixels) -> Result<ID2D1Bitmap1> {
        // Nobody lets go of a picture while it is being drawn.
        let of = picture.data.as_ptr();
        let given = self.given.borrow().iter().find(|one| one.0 == of).cloned();
        if let Some((_, bitmap)) = given {
            return Ok(bitmap);
        }
        let how = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
            colorContext: ManuallyDrop::new(None),
        };
        let size = D2D_SIZE_U {
            width: picture.width,
            height: picture.height,
        };
        let bitmap = unsafe {
            self.on
                .CreateBitmap(size, Some(of.cast()), picture.width * 4, &how)
        }?;
        self.given.borrow_mut().push((of, bitmap.clone()));
        Ok(bitmap)
    }

    /// A picture inside a box, whole, over its own soft shadow.
    pub(super) fn icon(&self, picture: &Pixels, at: Box4, shadow: bool) -> Result<()> {
        let [x, y, w, h] = at;
        let (pw, ph) = (picture.width.max(1) as f32, picture.height.max(1) as f32);
        let fit = (w / pw).min(h / ph);
        let [w2, h2] = [pw * fit, ph * fit];
        let place = [x + (w - w2) / 2.0, y + (h - h2) / 2.0, w2, h2];
        let bitmap = self.bitmap(picture)?;
        let draw = |on: &ID2D1DeviceContext, place: Box4| unsafe {
            on.DrawBitmap(
                &bitmap,
                Some(&rect(place)),
                1.0,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                None,
                None,
            );
        };
        if shadow {
            for (drop, blur, alpha) in [(1.0, 0.5, 0.12), (3.0, 3.0, 0.2)] {
                let below = [place[0], place[1] + drop, place[2], place[3]];
                let cast = self.silhouette(blur, ([0; 3], alpha), |on| {
                    draw(on, below);
                    Ok(())
                })?;
                unsafe {
                    self.on.DrawImage(
                        &cast,
                        None,
                        None,
                        D2D1_INTERPOLATION_MODE_LINEAR,
                        D2D1_COMPOSITE_MODE_SOURCE_OVER,
                    );
                }
            }
        }
        draw(self.on, place);
        Ok(())
    }

    /// A picture that fills a box with round corners.
    pub(super) fn cover(&self, picture: &Pixels, at: Box4, corner: Corner) -> Result<()> {
        self.through(picture, at, at, corner)
    }

    /// A picture that fills `at`, seen only through a part of it.
    pub(super) fn through(
        &self,
        picture: &Pixels,
        at: Box4,
        part: Box4,
        corner: Corner,
    ) -> Result<()> {
        let [x, y, w, h] = at;
        let (pw, ph) = (picture.width.max(1) as f32, picture.height.max(1) as f32);
        let fill = (w / pw).max(h / ph);
        let how = D2D1_BITMAP_BRUSH_PROPERTIES1 {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
        };
        let place = D2D1_BRUSH_PROPERTIES {
            opacity: 1.0,
            transform: Matrix3x2 {
                M11: fill,
                M12: 0.0,
                M21: 0.0,
                M22: fill,
                M31: x + (w - pw * fill) / 2.0,
                M32: y + (h - ph * fill) / 2.0,
            },
        };
        unsafe {
            let brush =
                self.on
                    .CreateBitmapBrush(&self.bitmap(picture)?, Some(&how), Some(&place))?;
            self.on
                .FillGeometry(&self.shape(part, corner)?, &brush, None);
        }
        Ok(())
    }
}

/// The mask of a layer is ours to let go.
fn drop_mask(mask: D2D1_LAYER_PARAMETERS1) {
    drop(ManuallyDrop::into_inner(mask.geometricMask));
}

/// A picture as Direct2D takes it: BGRA, already multiplied by its alpha.
#[derive(Clone, PartialEq)]
pub(super) struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Pixels {
    /// As Windows gives them (`win::file_thumbnail`). It may have a larger one
    /// at hand: not so much of it is kept.
    pub(super) fn made((width, height, data): (u32, u32, Vec<u8>), side: u32) -> Self {
        let whole = Self {
            width,
            height,
            data,
        };
        match width.max(height) / side.max(1) {
            0 | 1 => whole,
            by => whole.smaller(by),
        }
    }

    /// Its colours as an effect leaves them: how much colour, and how much light.
    /// The colour it is remembered by: the more of one it has, the more a point
    /// counts.
    pub(super) fn colour(&self) -> crate::colour::Rgb {
        let step = (self.data.len() / 4 / 4096).max(1) * 4;
        let (mut sum, mut all) = ([0.0_f32; 3], 0.0_f32);
        for at in (0..self.data.len().saturating_sub(3)).step_by(step) {
            // Blue goes first in here.
            let [b, g, r] = [0, 1, 2].map(|part| f32::from(self.data[at + part]));
            let far = r.max(g).max(b) - r.min(g).min(b);
            let much = 0.02 + (far / 255.0).powi(2);
            for (sum, part) in sum.iter_mut().zip([r, g, b]) {
                *sum += part * much;
            }
            all += much;
        }
        sum.map(|part| (part / all.max(0.001)) as u8)
    }
    pub(super) fn coloured(mut self, how: [f32; 2]) -> Self {
        let all = super::vivid::matrix(how);
        for one in self.data.as_chunks_mut::<4>().0 {
            // Blue goes first in here.
            let from = [one[2], one[1], one[0]].map(f32::from);
            let to = |at: usize| {
                (0..3)
                    .map(|part| from[part] * all[part * 4 + at])
                    .sum::<f32>()
            };
            let to = [to(2), to(1), to(0)].map(|part| part.round().clamp(0.0, 255.0) as u8);
            one[..3].copy_from_slice(&to);
        }
        self
    }

    /// Each `by` by `by` of it become one.
    pub(super) fn smaller(&self, by: u32) -> Self {
        let (width, height) = ((self.width / by).max(1), (self.height / by).max(1));
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0u32; 4];
                let mut many = 0;
                for row in y * by..((y + 1) * by).min(self.height) {
                    for column in x * by..((x + 1) * by).min(self.width) {
                        let at = ((row * self.width + column) * 4) as usize;
                        for (sum, part) in sum.iter_mut().zip(&self.data[at..at + 4]) {
                            *sum += u32::from(*part);
                        }
                        many += 1;
                    }
                }
                data.extend(sum.map(|sum| (sum / many.max(1)) as u8));
            }
        }
        Self {
            width,
            height,
            data,
        }
    }

    /// Mixed with what is around, `reach` to each side, three times over.
    pub(super) fn blurred(mut self, reach: usize) -> Self {
        let (w, h) = (self.width as usize, self.height as usize);
        for _ in 0..3 {
            for (long, step, lines, next) in [(w, 4, h, w * 4), (h, w * 4, w, 4)] {
                for line in 0..lines {
                    let from = line * next;
                    let old: Vec<[u32; 4]> = (0..long)
                        .map(|at| {
                            let at = from + at * step;
                            [0, 1, 2, 3].map(|part| u32::from(self.data[at + part]))
                        })
                        .collect();
                    for at in 0..long {
                        let near = &old[at.saturating_sub(reach)..(at + reach + 1).min(long)];
                        for part in 0..4 {
                            let sum: u32 = near.iter().map(|one| one[part]).sum();
                            self.data[from + at * step + part] = (sum / near.len() as u32) as u8;
                        }
                    }
                }
            }
        }
        self
    }

    /// From a file's bytes (PNG, JPEG, BMP).
    pub(super) fn read(file: &[u8]) -> Option<Self> {
        Some(Self::rgba(image::load_from_memory(file).ok()?.into_rgba8()))
    }
    pub(super) fn rgba(picture: image::RgbaImage) -> Self {
        let (width, height) = picture.dimensions();
        let mut data = picture.into_raw();
        for pixel in data.as_chunks_mut::<4>().0 {
            let alpha = u16::from(pixel[3]);
            let [r, g, b] = [pixel[0], pixel[1], pixel[2]]
                .map(|part| ((u16::from(part) * alpha + 127) / 255) as u8);
            pixel[..3].copy_from_slice(&[b, g, r]);
        }
        Self {
            width,
            height,
            data,
        }
    }
}

/// Test pixels come only from the supplied drawing, never from the desktop.
#[cfg(test)]
pub(super) fn snapshot(
    width: u32,
    height: u32,
    draw: impl FnOnce(&Pen) -> Result<()>,
) -> Result<Vec<u8>> {
    unsafe {
        let gpu = device(true)?;
        let on = drawing_device(&gpu)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let size = D2D_SIZE_U { width, height };
        let bitmap = |options| {
            on.CreateBitmap(
                size,
                None,
                0,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                    bitmapOptions: options,
                    ..Default::default()
                },
            )
        };
        let image = bitmap(D2D1_BITMAP_OPTIONS_TARGET)?;
        let cpu = bitmap(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)?;
        let text = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        on.SetTarget(&image);
        on.BeginDraw();
        on.Clear(Some(&colour(([16, 17, 22], 1.))));
        on.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        let drawn = draw(&Pen {
            on: &on,
            text: &text,
            given: RefCell::default(),
        });
        on.EndDraw(None, None)?;
        drawn?;
        on.SetTarget(None);
        cpu.CopyFromBitmap(None, &image, None)?;
        let mut out = Vec::with_capacity((width * height * 4) as usize);
        let map = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
        for row in 0..height {
            let data = std::slice::from_raw_parts(
                map.bits.add((row * map.pitch) as usize),
                width as usize * 4,
            );
            for px in data.as_chunks::<4>().0 {
                out.extend([px[2], px[1], px[0], 255]);
            }
        }
        cpu.Unmap()?;
        Ok(out)
    }
}
