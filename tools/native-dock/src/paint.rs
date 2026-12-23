//! Pictures: Direct2D and DirectWrite draw each one once, and Windows'
//! compositor moves, grows and blends them on the graphics card.
use std::ffi::c_void;
use std::mem::{size_of, ManuallyDrop};
use windows::core::{w, Interface, Result, HSTRING, PCWSTR};
use windows::Foundation::Size;
use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::Win32::Foundation::{HMODULE, POINT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN,
    D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::System::WinRT::Composition::{
    ICompositionDrawingSurfaceInterop, ICompositorInterop,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY,
};
use windows::UI::Composition::{
    CompositionDrawingSurface, CompositionGraphicsDevice, Compositor, SpriteVisual,
};
use windows_numerics::{Matrix3x2, Vector2};

/// `0xAARRGGBB`.
pub type Color = u32;

pub struct Paint {
    pub compositor: Compositor,
    graphics: CompositionGraphicsDevice,
    text: IDWriteFactory,
    /// Physical pixels per unit.
    pub dpi: f32,
}

fn device() -> Result<ID3D11Device> {
    let make = |kind| {
        let mut device = None;
        let flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        unsafe {
            D3D11CreateDevice(
                None,
                kind,
                HMODULE::default(),
                flags,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
        }
        device.ok_or_else(windows::core::Error::empty)
    };
    // Without a graphics card Windows draws with the processor.
    make(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| make(D3D_DRIVER_TYPE_WARP))
}

impl Paint {
    pub fn new(dpi: f32) -> Result<Self> {
        let compositor = Compositor::new()?;
        let dxgi: IDXGIDevice = device()?.cast()?;
        unsafe {
            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let interop: ICompositorInterop = compositor.cast()?;
            let graphics = interop.CreateGraphicsDevice(&factory.CreateDevice(&dxgi)?)?;
            Ok(Self {
                compositor,
                graphics,
                text: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                dpi,
            })
        }
    }

    /// A new picture of `w`×`h` units.
    pub fn picture(&self, w: f32, h: f32) -> Result<(SpriteVisual, CompositionDrawingSurface)> {
        let size = Vector2::new((w * self.dpi).ceil(), (h * self.dpi).ceil());
        let surface = self.graphics.CreateDrawingSurface(
            Size {
                Width: size.X,
                Height: size.Y,
            },
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )?;
        let visual = self.compositor.CreateSpriteVisual()?;
        visual.SetBrush(&self.compositor.CreateSurfaceBrushWithSurface(&surface)?)?;
        visual.SetSize(size)?;
        Ok((visual, surface))
    }

    pub fn draw(
        &self,
        surface: &CompositionDrawingSurface,
        with: impl FnOnce(&Pen) -> Result<()>,
    ) -> Result<()> {
        let surface: ICompositionDrawingSurfaceInterop = surface.cast()?;
        let mut at = POINT::default();
        unsafe {
            let on: ID2D1DeviceContext = surface.BeginDraw(None, &mut at)?;
            on.SetTransform(&Matrix3x2 {
                M11: self.dpi,
                M12: 0.0,
                M21: 0.0,
                M22: self.dpi,
                M31: at.x as f32,
                M32: at.y as f32,
            });
            on.Clear(Some(&D2D1_COLOR_F::default()));
            // Colour fringes need an opaque ground, and this one is glass.
            on.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let drawn = with(&Pen {
                on: &on,
                text: &self.text,
            });
            surface.EndDraw()?;
            drawn
        }
    }
}

pub enum Align {
    Left,
    Center,
}

pub struct Pen<'a> {
    on: &'a ID2D1DeviceContext,
    text: &'a IDWriteFactory,
}

impl Pen<'_> {
    fn brush(&self, color: Color) -> Result<ID2D1SolidColorBrush> {
        let part = |shift: u32| (color >> shift & 0xff) as f32 / 255.0;
        let color = D2D1_COLOR_F {
            r: part(16),
            g: part(8),
            b: part(0),
            a: part(24),
        };
        unsafe { self.on.CreateSolidColorBrush(&color, None) }
    }

    /// A box with round corners: `[x, y, width, height]`.
    pub fn round(&self, at: [f32; 4], radius: f32, fill: Color, line: Color) -> Result<()> {
        let [x, y, w, h] = at;
        let shape = |inset: f32| D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x + inset,
                top: y + inset,
                right: x + w - inset,
                bottom: y + h - inset,
            },
            radiusX: radius - inset,
            radiusY: radius - inset,
        };
        unsafe {
            self.on
                .FillRoundedRectangle(&shape(0.0), &self.brush(fill)?);
            if line != 0 {
                self.on
                    .DrawRoundedRectangle(&shape(0.5), &self.brush(line)?, 1.0, None);
            }
        }
        Ok(())
    }

    /// Text on one line, centred top to bottom in its box.
    pub fn words(
        &self,
        text: &str,
        at: [f32; 4],
        size: f32,
        weight: i32,
        color: Color,
        align: Align,
    ) -> Result<()> {
        let text: Vec<u16> = text.encode_utf16().collect();
        let [x, y, w, h] = at;
        unsafe {
            let format = self.text.CreateTextFormat(
                w!("Segoe UI Variable Text"),
                None,
                DWRITE_FONT_WEIGHT(weight),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!(""),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
            })?;
            let layout = self.text.CreateTextLayout(&text, &format, w, h)?;
            self.on.DrawTextLayout(
                Vector2::new(x, y),
                &layout,
                &self.brush(color)?,
                D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        }
        Ok(())
    }

    /// A ring filled clockwise from the top up to `part` (0 to 1).
    pub fn ring(&self, center: Vector2, radius: f32, part: f32, colors: [Color; 2]) -> Result<()> {
        const WIDTH: f32 = 4.0;
        let part = part.clamp(0.0, 0.9999);
        let angle = part * std::f32::consts::TAU;
        let end = Vector2::new(
            center.X + radius * angle.sin(),
            center.Y - radius * angle.cos(),
        );
        unsafe {
            let whole = D2D1_ELLIPSE {
                point: center,
                radiusX: radius,
                radiusY: radius,
            };
            self.on
                .DrawEllipse(&whole, &self.brush(colors[1])?, WIDTH, None);
            let factory = self.on.GetFactory()?;
            let path = factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(
                Vector2::new(center.X, center.Y - radius),
                D2D1_FIGURE_BEGIN_HOLLOW,
            );
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: end,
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
                .DrawGeometry(&path, &self.brush(colors[0])?, WIDTH, &caps);
        }
        Ok(())
    }

    pub fn icon(&self, icon: &Icon, at: [f32; 4]) -> Result<()> {
        let [x, y, w, h] = at;
        let kind = D2D1_BITMAP_PROPERTIES1 {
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
            width: icon.width,
            height: icon.height,
        };
        let place = D2D_RECT_F {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            let bitmap = self.on.CreateBitmap(
                size,
                Some(icon.pixels.as_ptr().cast()),
                icon.width * 4,
                &kind,
            )?;
            self.on.DrawBitmap(
                &bitmap,
                Some(&place),
                1.0,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                None,
                None,
            );
        }
        Ok(())
    }
}

/// An icon as Windows draws it: BGRA, already multiplied by its alpha.
pub struct Icon {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Icon {
    pub fn of(path: &str, size: i32) -> Result<Self> {
        unsafe {
            let item: IShellItemImageFactory =
                SHCreateItemFromParsingName(PCWSTR(HSTRING::from(path).as_ptr()), None)?;
            let bitmap = item.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY)?;
            let mut shape = BITMAP::default();
            GetObjectW(
                HGDIOBJ(bitmap.0),
                size_of::<BITMAP>() as i32,
                Some(&mut shape as *mut _ as *mut c_void),
            );
            let (width, height) = (shape.bmWidth, shape.bmHeight.abs());
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut pixels = vec![0u8; (width * height * 4) as usize];
            let dc = CreateCompatibleDC(None);
            GetDIBits(
                dc,
                bitmap,
                0,
                height as u32,
                Some(pixels.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            );
            let _ = DeleteDC(dc);
            let _ = DeleteObject(HGDIOBJ(bitmap.0));
            Ok(Self {
                width: width as u32,
                height: height as u32,
                pixels,
            })
        }
    }
}
