//! What is behind the glass, more vivid than it is. Windows blurs it and
//! hands it over; its compositor does the rest on the graphics card, given an
//! effect of Direct2D described the way it asks for.
use windows::core::{implement, Interface, Result, GUID, HSTRING, PCWSTR};
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
};
use windows::Win32::Foundation::{E_BOUNDS, E_INVALIDARG};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1ColorMatrix, CLSID_D2D1Composite, CLSID_D2D1GaussianBlur,
};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING,
};
use windows::UI::Composition::{
    CompositionBrush, CompositionEffectBrush, CompositionEffectSourceParameter,
    CompositionSurfaceBrush, Compositor,
};

/// How much more colour there is, and how much more light.
const BODY: [f32; 2] = [1.6, 1.03];
/// `D2D1_COLORMATRIX_ALPHA_MODE_PREMULTIPLIED`.
const PREMULTIPLIED: u32 = 1;
/// `D2D1_COMPOSITE_MODE_DESTINATION_IN`: the first one where the second is.
const INSIDE: u32 = 3;

enum Value {
    Many([f32; 20]),
    One(u32),
    Real(f32),
    Is(bool),
}

/// An effect of Direct2D, told to Windows' compositor.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    /// Two of a kind in one brush are told apart by it.
    name: &'static str,
    id: GUID,
    values: Vec<Value>,
    sources: Vec<IGraphicsEffectSource>,
}

/// Every colour moved away from its own grey, and lighter.
pub(super) fn matrix([colour, light]: [f32; 2]) -> [f32; 20] {
    let grey = [0.2126, 0.7152, 0.0722];
    let mut all = [0.0; 20];
    for from in 0..3 {
        for to in 0..3 {
            let own = if from == to { colour } else { 0.0 };
            all[from * 4 + to] = (grey[from] * (1.0 - colour) + own) * light;
        }
    }
    all[15] = 1.0;
    all
}
fn coloured(source: IGraphicsEffectSource, how: [f32; 2]) -> Effect {
    Effect {
        name: "colour",
        id: CLSID_D2D1ColorMatrix,
        values: vec![
            Value::Many(matrix(how)),
            Value::One(PREMULTIPLIED),
            Value::Is(true),
        ],
        sources: vec![source],
    }
}

/// Blurred more than Windows does by itself: no shape is left of it.
fn melted(source: IGraphicsEffectSource) -> Effect {
    const REACH: f32 = 28.0;
    /// Balanced, and with no dark edge.
    const HOW: u32 = 1;
    const EDGE: u32 = 1;
    Effect {
        name: "melted",
        id: CLSID_D2D1GaussianBlur,
        values: vec![Value::Real(REACH), Value::One(HOW), Value::One(EDGE)],
        sources: vec![source],
    }
}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(self.name))
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectSource_Impl for Effect_Impl {}

#[allow(non_snake_case)]
impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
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
        Ok(self.values.len() as u32)
    }
    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        match self.values.get(index as usize).ok_or(E_BOUNDS)? {
            Value::Many(all) => PropertyValue::CreateSingleArray(all),
            Value::One(one) => PropertyValue::CreateUInt32(*one),
            Value::Real(real) => PropertyValue::CreateSingle(*real),
            Value::Is(is) => PropertyValue::CreateBoolean(*is),
        }?
        .cast()
    }
    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        let source = self.sources.get(index as usize).ok_or(E_BOUNDS)?;
        Ok(source.clone())
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(self.sources.len() as u32)
    }
}

/// What is behind at the edge of the glass, where the mask is.
pub(super) fn rim(
    compositor: &Compositor,
    behind: &CompositionBrush,
    mask: &CompositionSurfaceBrush,
    dark: bool,
) -> Result<CompositionEffectBrush> {
    let [ground, edge] = ["behind", "edge"].map(HSTRING::from);
    let source = CompositionEffectSourceParameter::Create(&ground)?.cast()?;
    let bright: IGraphicsEffectSource =
        coloured(source, [1.9, if dark { 1.7 } else { 1.22 }]).into();
    let effect: IGraphicsEffect = Effect {
        name: "edge",
        id: CLSID_D2D1Composite,
        values: vec![Value::One(INSIDE)],
        sources: vec![
            bright,
            CompositionEffectSourceParameter::Create(&edge)?.cast()?,
        ],
    }
    .into();
    let brush = compositor.CreateEffectFactory(&effect)?.CreateBrush()?;
    brush.SetSourceParameter(&ground, behind)?;
    brush.SetSourceParameter(&edge, mask)?;
    Ok(brush)
}
/// The same glass, with its edge somewhere else.
pub(super) fn reshape(
    brush: &CompositionEffectBrush,
    mask: &CompositionSurfaceBrush,
) -> Result<()> {
    brush.SetSourceParameter(&HSTRING::from("edge"), mask)
}

/// The colours of what is behind, and hardly its light.
pub(super) fn ink(
    compositor: &Compositor,
    behind: &CompositionBrush,
    dark: bool,
) -> Result<CompositionEffectBrush> {
    let name = HSTRING::from("behind");
    let source = CompositionEffectSourceParameter::Create(&name)?.cast()?;
    let effect: IGraphicsEffect = coloured(melted(source).into(), inked(dark)).into();
    let brush = compositor.CreateEffectFactory(&effect)?.CreateBrush()?;
    brush.SetSourceParameter(&name, behind)?;
    Ok(brush)
}
/// How much colour and how much light the ink leaves.
pub(super) fn inked(dark: bool) -> [f32; 2] {
    [
        if dark { 2.3 } else { 1.8 },
        super::skin::INK_LIGHT[usize::from(!dark)],
    ]
}

pub(super) fn vivid(
    compositor: &Compositor,
    behind: &CompositionBrush,
) -> Result<CompositionEffectBrush> {
    let name = HSTRING::from("behind");
    let source = CompositionEffectSourceParameter::Create(&name)?.cast()?;
    let effect: IGraphicsEffect = coloured(source, BODY).into();
    let brush = compositor.CreateEffectFactory(&effect)?.CreateBrush()?;
    brush.SetSourceParameter(&name, behind)?;
    Ok(brush)
}
