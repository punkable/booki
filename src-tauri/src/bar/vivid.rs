//! What is behind the glass, more vivid than it is. Windows blurs it and
//! hands it over; its compositor does the rest on the graphics card, given an
//! effect of Direct2D described the way it asks for.
use windows::core::{implement, Interface, Result, GUID, HSTRING, PCWSTR};
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
};
use windows::Win32::Foundation::{E_BOUNDS, E_INVALIDARG};
use windows::Win32::Graphics::Direct2D::CLSID_D2D1ColorMatrix;
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING,
};
use windows::UI::Composition::{
    CompositionBackdropBrush, CompositionEffectBrush, CompositionEffectSourceParameter, Compositor,
};

/// How much more colour there is, and how much more light.
const COLOUR: f32 = 1.75;
const LIGHT: f32 = 1.04;
/// `D2D1_COLORMATRIX_ALPHA_MODE_PREMULTIPLIED`.
const PREMULTIPLIED: u32 = 1;

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Vivid {
    source: IGraphicsEffectSource,
}

/// Every colour moved away from its own grey.
fn matrix() -> [f32; 20] {
    let grey = [0.2126, 0.7152, 0.0722];
    let mut all = [0.0; 20];
    for from in 0..3 {
        for to in 0..3 {
            let own = if from == to { COLOUR } else { 0.0 };
            all[from * 4 + to] = (grey[from] * (1.0 - COLOUR) + own) * LIGHT;
        }
    }
    all[15] = 1.0;
    all
}

impl IGraphicsEffect_Impl for Vivid_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::from("vivid"))
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectSource_Impl for Vivid_Impl {}

#[allow(non_snake_case)]
impl IGraphicsEffectD2D1Interop_Impl for Vivid_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(CLSID_D2D1ColorMatrix)
    }
    fn GetNamedPropertyMapping(
        &self,
        _: &PCWSTR,
        _: *mut u32,
        _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> Result<()> {
        // Nothing of it is animated.
        Err(E_INVALIDARG.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(3)
    }
    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match index {
            0 => PropertyValue::CreateSingleArray(&matrix()),
            1 => PropertyValue::CreateUInt32(PREMULTIPLIED),
            2 => PropertyValue::CreateBoolean(true),
            _ => return Err(E_BOUNDS.into()),
        }?
        .cast()
    }
    fn GetSource(&self, _: u32) -> Result<IGraphicsEffectSource> {
        Ok(self.source.clone())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

pub(super) fn vivid(
    compositor: &Compositor,
    behind: &CompositionBackdropBrush,
) -> Result<CompositionEffectBrush> {
    let name = HSTRING::from("behind");
    let source = CompositionEffectSourceParameter::Create(&name)?.cast()?;
    let effect: IGraphicsEffect = Vivid { source }.into();
    let brush = compositor.CreateEffectFactory(&effect)?.CreateBrush()?;
    brush.SetSourceParameter(&name, behind)?;
    Ok(brush)
}
