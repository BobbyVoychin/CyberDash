// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! What screen readers get: every button, box and number of a window, through UI Automation.
//! Windows calls these from its own threads, so they only see a copy, and wishes are passed on.

#![allow(non_upper_case_globals)] // Microsoft's own names

use super::WM_SPOKEN;
use crate::model::{Mode, SIZES};
use crate::ui::widgets::{Action, Role, Widget};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{BOOL, BSTR, ComObject, HRESULT, IUnknown, Interface, PCWSTR, Result};
use windows_core::{IUnknownImpl, implement};

/// What a screen reader asked for on behalf of the user.
pub enum Wish {
    Press(Action),
    Focus(Action),
    Text(Action, String),
    Number(Action, f64),
}

#[derive(Default)]
struct Now {
    widgets: Vec<Widget>,
    focus: Option<Action>,
    /// Screen position of the left top corner of the widgets.
    at: (f32, f32),
    size: (f32, f32),
    scale: f32,
    wishes: Vec<Wish>,
}

pub struct Spoken {
    window: isize,
    name: &'static str,
    /// Whether anything ever asked about this window.
    asked: AtomicBool,
    now: Mutex<Now>,
    /// What was handed out. Windows keeps every new object it gets, so the same thing is always
    /// answered with the same one.
    given: Mutex<Given>,
}

/// Goes up when Windows has let go of everything, and with that nothing handed out is any good.
static ROUND: AtomicU32 = AtomicU32::new(0);

#[derive(Default)]
struct Given {
    round: u32,
    /// The window is gone. A reader that is just asking gets nothing new, which nobody would free.
    closed: bool,
    root: Option<ComObject<Root>>,
    items: Vec<ComObject<Item>>,
}

pub type Shared = Arc<Spoken>;

impl Spoken {
    pub fn new(window: HWND, name: &'static str) -> Shared {
        Arc::new(Spoken { window: window.0 as isize, name, asked: AtomicBool::new(false), now: Mutex::default(), given: Mutex::default() })
    }

    fn given(&self) -> MutexGuard<'_, Given> {
        let mut given = self.given.lock().unwrap_or_else(|e| e.into_inner());
        let round = ROUND.load(Relaxed);
        if given.round != round {
            *given = Given { round, closed: given.closed, ..Default::default() };
        }
        given
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn hwnd(&self) -> HWND {
        HWND(self.window as _)
    }

    pub fn wishes(&self) -> Vec<Wish> {
        std::mem::take(&mut self.now().wishes)
    }

    fn wish(&self, w: Wish) {
        self.now().wishes.push(w);
        unsafe { _ = PostMessageW(Some(self.hwnd()), WM_SPOKEN, WPARAM(0), LPARAM(0)) };
    }

    fn widget(&self, a: &Action) -> Result<Widget> {
        self.now().widgets.iter().find(|w| w.action == *a).cloned().ok_or_else(|| HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into())
    }
}

/// Answers the first question of a screen reader about a window.
pub fn answer(s: &Shared, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    if l.0 as i32 != UiaRootObjectId {
        return None;
    }
    let root: IRawElementProviderSimple = root(s).ok()?.to_interface();
    Some(unsafe { UiaReturnRawElementProvider(s.hwnd(), w, l, &root) })
}

/// Lets go of what screen readers still hold, just before the window closes.
pub fn close(s: &Shared) {
    if s.asked.load(Relaxed) {
        unsafe {
            UiaReturnRawElementProvider(s.hwnd(), WPARAM(0), LPARAM(0), None);
            // those of the other windows too, which then hand out new ones: one by one it takes so
            // long that the next window would open seconds later
            _ = UiaDisconnectAllProviders();
        }
        ROUND.fetch_add(1, Relaxed);
    }
    // they hold this and this holds them: ends that circle
    *s.given() = Given { round: ROUND.load(Relaxed), closed: true, ..Default::default() };
}

/// What is handed out has to be taken back when the window closes.
fn give(s: &Shared) -> Result<MutexGuard<'_, Given>> {
    let given = s.given();
    if given.closed {
        return Err(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into());
    }
    s.asked.store(true, Relaxed);
    Ok(given)
}

fn root(s: &Shared) -> Result<ComObject<Root>> {
    Ok(give(s)?.root.get_or_insert_with(|| Root(s.clone()).into()).clone())
}

fn item(s: &Shared, a: &Action) -> Result<ComObject<Item>> {
    let items = &mut give(s)?.items;
    if let Some(i) = items.iter().find(|i| i.a == *a) {
        return Ok(i.clone());
    }
    items.push(Item { s: s.clone(), a: a.clone() }.into());
    Ok(items[items.len() - 1].clone())
}

/// Keeps the copy up to date and tells a listening screen reader what changed.
pub fn update(s: &Shared, widgets: &[Widget], focus: Option<&Action>, at: (f32, f32), size: (f32, f32), scale: f32) {
    let mut all: Vec<Widget> = Vec::with_capacity(widgets.len());
    for w in widgets {
        // two with the same action would send a reader round in circles for ever
        if all.iter().all(|o| o.action != w.action) {
            all.push(w.clone());
        }
    }
    let count = all.len();
    let old = {
        let mut now = s.now();
        let old = (std::mem::replace(&mut now.widgets, all), std::mem::replace(&mut now.focus, focus.cloned()));
        (now.at, now.size, now.scale) = (at, size, scale);
        old
    };
    unsafe {
        if !UiaClientsAreListening().as_bool() {
            return;
        }
        if old.0.len() != count {
            let Ok(root) = root(s) else { return };
            let root: IRawElementProviderSimple = root.to_interface();
            _ = UiaRaiseStructureChangedEvent(&root, StructureChangeType_ChildrenInvalidated, std::ptr::null_mut(), 0);
        }
        for w in widgets {
            let Some(before) = old.0.iter().find(|o| o.action == w.action) else { continue };
            let Ok(item) = item(s, &w.action) else { return };
            let item: IRawElementProviderSimple = item.to_interface();
            let tell = |id, from: VARIANT, to: VARIANT| _ = UiaRaiseAutomationPropertyChangedEvent(&item, id, &from, &to);
            if before.checked != w.checked && matches!(w.role, Role::Switch | Role::Check) {
                tell(UIA_ToggleToggleStatePropertyId, toggle(before).0.into(), toggle(w).0.into());
            }
            if before.expanded != w.expanded {
                tell(UIA_ExpandCollapseExpandCollapseStatePropertyId, expand(before).0.into(), expand(w).0.into());
            }
            if before.checked == Some(false) && w.checked == Some(true) && w.role == Role::Radio {
                _ = UiaRaiseAutomationEvent(&item, UIA_SelectionItem_ElementSelectedEventId);
            }
            if before.value != w.value && w.role == Role::Slider {
                tell(UIA_RangeValueValuePropertyId, number(before).into(), number(w).into());
            }
        }
        if let Some(a) = focus.filter(|a| old.1.as_ref() != Some(a)) {
            let Ok(item) = item(s, a) else { return };
            let item: IRawElementProviderSimple = item.to_interface();
            _ = UiaRaiseAutomationEvent(&item, UIA_AutomationFocusChangedEventId);
        }
    }
}

/// Says something once, without being asked.
pub fn say(s: &Shared, words: &str) {
    unsafe {
        if UiaClientsAreListening().as_bool() {
            let Ok(root) = root(s) else { return };
            let root: IRawElementProviderSimple = root.to_interface();
            _ = UiaRaiseNotificationEvent(&root, NotificationKind_Other, NotificationProcessing_ImportantAll, &BSTR::from(words), &BSTR::from("heat"));
        }
    }
}

fn toggle(w: &Widget) -> ToggleState {
    if w.checked == Some(true) { ToggleState_On } else { ToggleState_Off }
}

fn expand(w: &Widget) -> ExpandCollapseState {
    if w.expanded == Some(true) { ExpandCollapseState_Expanded } else { ExpandCollapseState_Collapsed }
}

fn number(w: &Widget) -> f64 {
    w.value.as_deref().and_then(|v| v.trim_end_matches('%').parse().ok()).unwrap_or(0.0)
}

fn none<T>() -> Result<T> {
    // success with an empty answer
    Err(windows::core::Error::empty())
}

/// The window itself.
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Root(Shared);

impl Root_Impl {
    fn item(&self, w: Option<&Widget>) -> Result<IRawElementProviderFragment> {
        w.map_or_else(none, |w| Ok(item(&self.0, &w.action)?.to_interface()))
    }
}

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        none()
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(match id {
            UIA_NamePropertyId => self.0.name.into(),
            UIA_ControlTypePropertyId => UIA_WindowControlTypeId.0.into(),
            UIA_IsKeyboardFocusablePropertyId => true.into(),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        unsafe { UiaHostProviderFromHwnd(self.0.hwnd()) }
    }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, way: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let now = self.0.now();
        match way {
            NavigateDirection_FirstChild => self.item(now.widgets.first()),
            NavigateDirection_LastChild => self.item(now.widgets.last()),
            _ => none(),
        }
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        none()
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let n = self.0.now();
        Ok(UiaRect { left: n.at.0 as f64, top: n.at.1 as f64, width: (n.size.0 * n.scale) as f64, height: (n.size.1 * n.scale) as f64 })
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        none()
    }
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(root(&self.0)?.to_interface())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let n = self.0.now();
        let (x, y) = ((x as f32 - n.at.0) / n.scale, (y as f32 - n.at.1) / n.scale);
        self.item(n.widgets.iter().rev().find(|w| w.area.has(x, y)))
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let n = self.0.now();
        self.item(n.widgets.iter().find(|w| Some(&w.action) == n.focus.as_ref()))
    }
}

/// One thing in the window. Found again by what it does, since the list changes all the time.
#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IInvokeProvider,
    IToggleProvider,
    ISelectionItemProvider,
    IExpandCollapseProvider,
    IRangeValueProvider,
    IValueProvider
)]
struct Item {
    s: Shared,
    a: Action,
}

impl Item_Impl {
    fn w(&self) -> Result<Widget> {
        self.s.widget(&self.a)
    }
    fn press(&self) -> Result<()> {
        self.w()?;
        self.s.wish(Wish::Press(self.a.clone()));
        Ok(())
    }
}

/// A number that stays the same for the same thing.
fn id_of(a: &Action) -> i32 {
    format!("{a:?}").bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) as i32
}

impl IRawElementProviderSimple_Impl for Item_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        let w = self.w()?;
        let me: IUnknown = self.to_interface::<IRawElementProviderSimple>().cast()?;
        let has = match id {
            UIA_InvokePatternId => matches!(w.role, Role::Button | Role::Link) && w.expanded.is_none(),
            UIA_TogglePatternId => matches!(w.role, Role::Switch | Role::Check),
            UIA_SelectionItemPatternId => w.role == Role::Radio,
            UIA_ExpandCollapsePatternId => w.expanded.is_some(),
            UIA_RangeValuePatternId => w.role == Role::Slider,
            UIA_ValuePatternId => w.role == Role::Edit,
            _ => false,
        };
        if has { Ok(me) } else { none() }
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let w = self.w()?;
        Ok(match id {
            UIA_NamePropertyId => w.label.as_str().into(),
            UIA_AutomationIdPropertyId => format!("{:?}", self.a).as_str().into(),
            UIA_ControlTypePropertyId => match w.role {
                Role::Button | Role::Switch => UIA_ButtonControlTypeId,
                Role::Link => UIA_HyperlinkControlTypeId,
                Role::Radio => UIA_RadioButtonControlTypeId,
                Role::Check => UIA_CheckBoxControlTypeId,
                Role::Slider => UIA_SliderControlTypeId,
                Role::Edit => UIA_EditControlTypeId,
                Role::Text => UIA_TextControlTypeId,
            }
            .0
            .into(),
            UIA_HelpTextPropertyId => match self.a {
                Action::Mode(m) => Mode::adds(m).into(),
                _ => VARIANT::default(),
            },
            UIA_IsKeyboardFocusablePropertyId => (w.role != Role::Text).into(),
            UIA_HasKeyboardFocusPropertyId => (self.s.now().focus.as_ref() == Some(&self.a)).into(),
            UIA_IsEnabledPropertyId | UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        none()
    }
}

impl IRawElementProviderFragment_Impl for Item_Impl {
    fn Navigate(&self, way: NavigateDirection) -> Result<IRawElementProviderFragment> {
        if way == NavigateDirection_Parent {
            return Ok(root(&self.s)?.to_interface());
        }
        let now = self.s.now();
        let at = now.widgets.iter().position(|w| w.action == self.a);
        let to = match way {
            NavigateDirection_NextSibling => at.map(|i| i + 1),
            NavigateDirection_PreviousSibling => at.and_then(|i| i.checked_sub(1)),
            _ => None,
        };
        to.and_then(|i| now.widgets.get(i)).map_or_else(none, |w| Ok(item(&self.s, &w.action)?.to_interface()))
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        unsafe {
            let list = SafeArrayCreateVector(VT_I4, 0, 2);
            for (i, v) in [UiaAppendRuntimeId as i32, id_of(&self.a)].iter().enumerate() {
                SafeArrayPutElement(list, &(i as i32), v as *const i32 as _)?;
            }
            Ok(list)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let w = self.w()?;
        let n = self.s.now();
        let part = |v: f32| (v * n.scale) as f64;
        Ok(UiaRect { left: n.at.0 as f64 + part(w.area.x), top: n.at.1 as f64 + part(w.area.y), width: part(w.area.w), height: part(w.area.h) })
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        none()
    }
    fn SetFocus(&self) -> Result<()> {
        self.s.wish(Wish::Focus(self.a.clone()));
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(root(&self.s)?.to_interface())
    }
}

impl IInvokeProvider_Impl for Item_Impl {
    fn Invoke(&self) -> Result<()> {
        self.press()
    }
}

impl IToggleProvider_Impl for Item_Impl {
    fn Toggle(&self) -> Result<()> {
        self.press()
    }
    fn ToggleState(&self) -> Result<ToggleState> {
        Ok(toggle(&self.w()?))
    }
}

impl ISelectionItemProvider_Impl for Item_Impl {
    fn Select(&self) -> Result<()> {
        self.press()
    }
    fn AddToSelection(&self) -> Result<()> {
        self.press()
    }
    fn RemoveFromSelection(&self) -> Result<()> {
        Err(E_FAIL.into())
    }
    fn IsSelected(&self) -> Result<BOOL> {
        Ok((self.w()?.checked == Some(true)).into())
    }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        none()
    }
}

impl IExpandCollapseProvider_Impl for Item_Impl {
    fn Expand(&self) -> Result<()> {
        if self.w()?.expanded == Some(false) { self.press() } else { Ok(()) }
    }
    fn Collapse(&self) -> Result<()> {
        if self.w()?.expanded == Some(true) { self.press() } else { Ok(()) }
    }
    fn ExpandCollapseState(&self) -> Result<ExpandCollapseState> {
        Ok(expand(&self.w()?))
    }
}

impl IRangeValueProvider_Impl for Item_Impl {
    fn SetValue(&self, v: f64) -> Result<()> {
        self.s.wish(Wish::Number(self.a.clone(), v));
        Ok(())
    }
    fn Value(&self) -> Result<f64> {
        Ok(number(&self.w()?))
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(false.into())
    }
    fn Maximum(&self) -> Result<f64> {
        Ok(match self.a {
            Action::Transparency => 90.0,
            Action::Size => *SIZES.end() as f64,
            _ => 100.0,
        })
    }
    fn Minimum(&self) -> Result<f64> {
        Ok(if self.a == Action::Size { *SIZES.start() as f64 } else { 0.0 })
    }
    fn LargeChange(&self) -> Result<f64> {
        Ok(10.0)
    }
    fn SmallChange(&self) -> Result<f64> {
        Ok(if self.a == Action::Size { 1.0 } else { 5.0 })
    }
}

impl IValueProvider_Impl for Item_Impl {
    fn SetValue(&self, v: &PCWSTR) -> Result<()> {
        let text = if v.is_null() { String::new() } else { unsafe { v.to_string() }.unwrap_or_default() }.chars().take(100).collect();
        self.s.wish(Wish::Text(self.a.clone(), text));
        Ok(())
    }
    fn Value(&self) -> Result<BSTR> {
        Ok(self.w()?.value.unwrap_or_default().as_str().into())
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok(false.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::canvas::Area;
    use windows::core::GUID;

    fn one() -> Shared {
        let s = Spoken::new(HWND::default(), "x");
        s.now().widgets.push(Widget::new(Action::Quit, Role::Button, "Quit", Area { x: 0.0, y: 0.0, w: 9.0, h: 9.0 }));
        s
    }

    /// Windows keeps every object it gets, and a screen reader asks all the time.
    #[test]
    fn the_same_thing_is_always_the_same_object() {
        let s = one();
        let first: IRawElementProviderFragment = root(&s).unwrap().to_interface();
        let button = unsafe { first.Navigate(NavigateDirection_FirstChild) }.unwrap();
        for _ in 0..3 {
            let root: IRawElementProviderFragment = root(&s).unwrap().to_interface();
            assert!(root == first);
            unsafe {
                let item = root.Navigate(NavigateDirection_FirstChild).unwrap();
                assert!(item == button && item.Navigate(NavigateDirection_Parent).unwrap() == first);
                _ = item.GetRuntimeId().unwrap();
                _ = item.BoundingRectangle().unwrap();
                _ = item.FragmentRoot().unwrap();
                let simple: IRawElementProviderSimple = item.cast().unwrap();
                _ = simple.GetPropertyValue(UIA_NamePropertyId).unwrap();
                _ = simple.GetPatternProvider(UIA_InvokePatternId).unwrap();
                // what Windows asks when it hands one to another program
                let marshal = GUID::from_u128(0x00000003_0000_0000_c000_000000000046);
                let mut found = std::ptr::null_mut();
                assert!(item.query(&marshal, &mut found).is_ok());
                drop(IUnknown::from_raw(found));
            }
        }
        close(&s);
        // a reader that is still busy with it gets nothing new to hold
        unsafe {
            assert!(first.Navigate(NavigateDirection_FirstChild).is_err() && button.Navigate(NavigateDirection_Parent).is_err());
        }
        assert!(root(&s).is_err());
        drop((first, button));
        assert_eq!(Arc::strong_count(&s), 1);
    }
}
