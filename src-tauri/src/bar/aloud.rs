//! What a screen reader is told of the bar, the notch and everything that
//! opens beside them. Each window has a plain list of what is in it; Windows'
//! UI Automation asks for it here, and what it asks to be pressed is pressed
//! as if by hand.
use super::hands::{self, Hand};
use super::sheet::Role;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::core::{implement, Error, IUnknown, Interface, Result, BOOL, BSTR, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// One thing in a window.
#[derive(Clone, Default, PartialEq, Debug)]
pub(super) struct Item {
    pub name: String,
    pub detail: String,
    pub role: Role,
    /// On the screen, in pixels.
    pub at: [f32; 4],
    pub on: Option<bool>,
    /// It does something when it is pressed.
    pub acts: bool,
    /// What is written in it.
    pub text: Option<String>,
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) enum Whole {
    #[default]
    Bar,
    Menu,
    Panel,
    /// It is said as it appears, and takes no keyboard.
    Notice,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub(super) struct Scene {
    pub name: String,
    pub whole: Whole,
    pub at: [f32; 4],
    pub items: Vec<Item>,
    pub focus: Option<usize>,
}

thread_local! {
    static SCENES: RefCell<HashMap<isize, Scene>> = RefCell::new(HashMap::new());
}

fn with<T>(window: isize, look: impl FnOnce(&Scene) -> Option<T>) -> Option<T> {
    SCENES.with_borrow(|all| look(all.get(&window)?))
}

/// Something in a window, or the window itself.
#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot,
    IInvokeProvider,
    IToggleProvider,
    IValueProvider
)]
struct Voice {
    window: isize,
    /// None: the window.
    at: Option<usize>,
}

/// Nothing, and no failure.
fn none<T>() -> Result<T> {
    Err(Error::empty())
}

impl Voice {
    fn item(&self) -> Option<Item> {
        with(self.window, |scene| scene.items.get(self.at?).cloned())
    }
    fn other<T: Interface>(&self, at: Option<usize>) -> Result<T> {
        let window = self.window;
        IRawElementProviderSimple::from(Self { window, at }).cast()
    }
    fn press(&self) {
        if let Some(at) = self.at {
            let window = HWND(self.window as *mut _);
            hands::put(window, Hand::Use(at));
            // Its thread may be asleep.
            let _ = unsafe {
                PostMessageW(
                    Some(window),
                    windows::Win32::UI::WindowsAndMessaging::WM_NULL,
                    WPARAM(0),
                    LPARAM(0),
                )
            };
        }
    }
}

fn numbers(all: &[i32]) -> Result<*mut SAFEARRAY> {
    unsafe {
        let array = SafeArrayCreateVector(VT_I4, 0, all.len() as u32);
        if array.is_null() {
            return none();
        }
        for (at, number) in all.iter().enumerate() {
            SafeArrayPutElement(array, &(at as i32), (number as *const i32).cast())?;
        }
        Ok(array)
    }
}

fn rect([x, y, w, h]: [f32; 4]) -> UiaRect {
    UiaRect {
        left: x.into(),
        top: y.into(),
        width: w.into(),
        height: h.into(),
    }
}

#[allow(non_snake_case, non_upper_case_globals)]
impl IRawElementProviderSimple_Impl for Voice_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        // It lives on the bar's thread and is asked there.
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }

    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        let Some(item) = self.item() else {
            return none();
        };
        let has = match pattern {
            UIA_InvokePatternId => item.acts,
            UIA_TogglePatternId => item.on.is_some(),
            UIA_ValuePatternId => item.text.is_some(),
            _ => false,
        };
        if !has {
            return none();
        }
        let own: IRawElementProviderSimple = self.this.other(self.this.at)?;
        own.cast()
    }

    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let window = self.window;
        let Some(at) = self.at else {
            let whole = with(window, |scene| Some((scene.name.clone(), scene.whole)));
            let (name, whole) = whole.unwrap_or_default();
            return Ok(match property {
                UIA_NamePropertyId => VARIANT::from(name.as_str()),
                UIA_ControlTypePropertyId => VARIANT::from(
                    match whole {
                        Whole::Bar => UIA_ToolBarControlTypeId,
                        Whole::Menu => UIA_MenuControlTypeId,
                        Whole::Panel => UIA_ListControlTypeId,
                        Whole::Notice => UIA_StatusBarControlTypeId,
                    }
                    .0,
                ),
                UIA_LiveSettingPropertyId if whole == Whole::Notice => VARIANT::from(Polite.0),
                UIA_IsKeyboardFocusablePropertyId => VARIANT::from(whole != Whole::Notice),
                _ => VARIANT::default(),
            });
        };
        let Some(item) = self.item() else {
            return Ok(VARIANT::default());
        };
        Ok(match property {
            UIA_NamePropertyId => VARIANT::from(item.name.as_str()),
            UIA_FullDescriptionPropertyId | UIA_HelpTextPropertyId if !item.detail.is_empty() => {
                VARIANT::from(item.detail.as_str())
            }
            UIA_ControlTypePropertyId => VARIANT::from(
                match item.role {
                    Role::Button => UIA_ButtonControlTypeId,
                    Role::MenuItem => UIA_MenuItemControlTypeId,
                    Role::Item => UIA_ListItemControlTypeId,
                    Role::Edit => UIA_EditControlTypeId,
                    Role::Slider => UIA_SliderControlTypeId,
                    Role::Text | Role::None => UIA_TextControlTypeId,
                }
                .0,
            ),
            UIA_IsKeyboardFocusablePropertyId => {
                VARIANT::from(item.acts || item.role == Role::Edit)
            }
            UIA_HasKeyboardFocusPropertyId => {
                VARIANT::from(with(window, |scene| Some(scene.focus == Some(at))) == Some(true))
            }
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => {
                VARIANT::from(item.role != Role::None)
            }
            UIA_IsEnabledPropertyId => VARIANT::from(true),
            UIA_PositionInSetPropertyId | UIA_SizeOfSetPropertyId if item.acts => {
                let all = with(window, |scene| {
                    let same = |one: &&Item| one.acts && one.role == item.role;
                    let place = scene.items[..at].iter().filter(same).count() as i32 + 1;
                    Some((place, scene.items.iter().filter(same).count() as i32))
                });
                let (place, whole) = all.unwrap_or_default();
                VARIANT::from(if property == UIA_SizeOfSetPropertyId {
                    whole
                } else {
                    place
                })
            }
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        match self.at {
            None => unsafe { UiaHostProviderFromHwnd(HWND(self.window as *mut _)) },
            Some(_) => none(),
        }
    }
}

#[allow(non_snake_case, non_upper_case_globals)]
impl IRawElementProviderFragment_Impl for Voice_Impl {
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        // What is nothing to anyone is not there.
        let said: Vec<usize> = with(self.window, |scene| {
            let all = scene.items.iter().enumerate();
            Some(
                all.filter(|(_, item)| item.role != Role::None)
                    .map(|(at, _)| at)
                    .collect(),
            )
        })
        .unwrap_or_default();
        let to = match (self.at, direction) {
            (None, NavigateDirection_FirstChild) => said.first(),
            (None, NavigateDirection_LastChild) => said.last(),
            (Some(_), NavigateDirection_Parent) => return self.this.other(None),
            (Some(at), NavigateDirection_NextSibling) => said.iter().find(|&&other| other > at),
            (Some(at), NavigateDirection_PreviousSibling) => {
                said.iter().rev().find(|&&other| other < at)
            }
            _ => None,
        };
        match to {
            Some(at) => self.this.other(Some(*at)),
            None => none(),
        }
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        match self.at {
            // The window has one of Windows' own.
            None => none(),
            Some(at) => numbers(&[UiaAppendRuntimeId as i32, at as i32 + 1]),
        }
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let at = match self.at {
            Some(_) => self.item().map(|item| item.at),
            None => with(self.window, |scene| Some(scene.at)),
        };
        Ok(rect(at.unwrap_or_default()))
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        none()
    }

    fn SetFocus(&self) -> Result<()> {
        if let Some(at) = self.at {
            hands::put(HWND(self.window as *mut _), Hand::Focus(at));
        }
        Ok(())
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        self.this.other(None)
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderFragmentRoot_Impl for Voice_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let (x, y) = (x as f32, y as f32);
        let under = with(self.window, |scene| {
            scene.items.iter().rposition(|item| {
                let [left, top, w, h] = item.at;
                let inside = x >= left && y >= top && x < left + w && y < top + h;
                inside && item.role != Role::None
            })
        });
        self.this.other(under)
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        match with(self.window, |scene| scene.focus) {
            Some(at) => self.this.other(Some(at)),
            None => none(),
        }
    }
}

#[allow(non_snake_case)]
impl IInvokeProvider_Impl for Voice_Impl {
    fn Invoke(&self) -> Result<()> {
        self.press();
        Ok(())
    }
}

#[allow(non_snake_case)]
impl IToggleProvider_Impl for Voice_Impl {
    fn Toggle(&self) -> Result<()> {
        self.press();
        Ok(())
    }
    fn ToggleState(&self) -> Result<ToggleState> {
        let on = self.item().and_then(|item| item.on) == Some(true);
        Ok(if on { ToggleState_On } else { ToggleState_Off })
    }
}

#[allow(non_snake_case)]
impl IValueProvider_Impl for Voice_Impl {
    fn SetValue(&self, _: &PCWSTR) -> Result<()> {
        // It is written with the keyboard.
        Err(Error::from_hresult(windows::core::HRESULT(
            UIA_E_NOTSUPPORTED as i32,
        )))
    }
    fn Value(&self) -> Result<BSTR> {
        let text = self.item().and_then(|item| item.text).unwrap_or_default();
        Ok(BSTR::from(text))
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(true.into())
    }
}

/// Windows asks who can tell of this window.
pub(super) fn answer(window: HWND, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    if l.0 as i32 != UiaRootObjectId {
        return None;
    }
    let window_id = window.0 as isize;
    let known = SCENES.with_borrow(|all| all.contains_key(&window_id));
    known.then(|| {
        let own: IRawElementProviderSimple = Voice {
            window: window_id,
            at: None,
        }
        .into();
        unsafe { UiaReturnRawElementProvider(window, w, l, &own) }
    })
}

/// How a window is now. Whoever listens is told what is different.
pub(super) fn tell(window: HWND, scene: Scene) {
    let id = window.0 as isize;
    let was = SCENES.with_borrow_mut(|all| all.insert(id, scene.clone()));
    if was.as_ref() == Some(&scene) || !unsafe { UiaClientsAreListening() }.as_bool() {
        return;
    }
    let voice = |at| IRawElementProviderSimple::from(Voice { window: id, at });
    let was = was.unwrap_or_default();
    let new = was.name != scene.name || was.items.len() != scene.items.len();
    unsafe {
        if new {
            let _ = UiaRaiseStructureChangedEvent(
                &voice(None),
                StructureChangeType_ChildrenInvalidated,
                std::ptr::null_mut(),
                0,
            );
            if scene.whole == Whole::Notice {
                let text = BSTR::from(scene.name.as_str());
                let kind = BSTR::from("booki-notice");
                let _ = UiaRaiseNotificationEvent(
                    &voice(None),
                    NotificationKind_Other,
                    NotificationProcessing_ImportantMostRecent,
                    &text,
                    &kind,
                );
            }
        }
        let focus = |scene: &Scene| scene.focus.and_then(|at| scene.items.get(at).cloned());
        if scene.focus.is_some() && focus(&scene).map(|i| i.name) != focus(&was).map(|i| i.name) {
            let _ = UiaRaiseAutomationEvent(&voice(scene.focus), UIA_AutomationFocusChangedEventId);
        }
    }
}

/// It is not on the screen any more.
pub(super) fn forget(window: HWND) {
    SCENES.with_borrow_mut(|all| all.remove(&(window.0 as isize)));
}
