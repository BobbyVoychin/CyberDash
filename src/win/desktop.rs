//! Screens, other windows and the pointer.

use super::{CLASS, TIMER_DESKTOP};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

pub fn pointer() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe { _ = GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// The usable part of the screen nearest to a point, without the taskbar.
pub fn work_area((x, y): (i32, i32)) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { _ = GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), &mut info) };
    info.rcWork
}

/// Nearest place where something of this size is fully on a screen.
pub fn keep_visible(at: (i32, i32), size: (i32, i32)) -> (i32, i32) {
    let area = work_area((at.0 + size.0 / 2, at.1 + size.1 / 2));
    fit(at, size, area)
}

pub fn fit(at: (i32, i32), size: (i32, i32), area: RECT) -> (i32, i32) {
    let one = |v: i32, size: i32, low: i32, high: i32| v.min(high - size).max(low);
    (one(at.0, size.0, area.left, area.right), one(at.1, size.1, area.top, area.bottom))
}

fn class_of(hwnd: HWND) -> String {
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut name) };
    String::from_utf16_lossy(&name[..n.max(0) as usize])
}

fn is_desktop(hwnd: HWND) -> bool {
    matches!(class_of(hwnd).as_str(), "WorkerW" | "Progman")
}

/// True after "show desktop" (Win+D): the desktop then lies above every ordinary window.
pub fn is_shown() -> bool {
    unsafe {
        let front = GetForegroundWindow();
        if front.is_invalid() || !is_desktop(front) {
            return false;
        }
        // an open window above the desktop means the desktop was only clicked
        let mut next = GetTopWindow(None).ok();
        while let Some(hwnd) = next {
            if is_desktop(hwnd) && IsWindowVisible(hwnd).as_bool() {
                return true;
            }
            if is_app(hwnd) {
                return false;
            }
            next = GetWindow(hwnd, GW_HWNDNEXT).ok();
        }
    }
    false
}

/// An ordinary window that can be seen, not a small helper or one of ours.
fn is_app(hwnd: HWND) -> bool {
    unsafe {
        let style = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32);
        IsWindowVisible(hwnd).as_bool()
            && !IsIconic(hwnd).as_bool()
            && !style.contains(WS_EX_TOPMOST)
            && !style.contains(WS_EX_TOOLWINDOW)
            && !is_cloaked(hwnd)
            && !matches!(frame(hwnd), RECT { left, top, right, bottom } if right <= left || bottom <= top)
    }
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut v = 0u32;
    unsafe { _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, &mut v as *mut _ as _, 4) };
    v != 0
}

/// The window as seen, without its invisible border.
fn frame(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(hwnd, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() {
            _ = GetWindowRect(hwnd, &mut r);
        }
    }
    r
}

/// No part of our window can be seen, so drawing it would be wasted work.
pub fn is_covered(ours: HWND) -> bool {
    unsafe {
        let r = frame(ours);
        let left = CreateRectRgnIndirect(&r);
        let mut covered = false;
        let mut next = GetWindow(ours, GW_HWNDPREV).ok();
        while let Some(hwnd) = next {
            let style = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32);
            let solid = !style.contains(WS_EX_LAYERED) && !style.contains(WS_EX_TRANSPARENT);
            if solid && IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() && !is_cloaked(hwnd) {
                let above = CreateRectRgnIndirect(&frame(hwnd));
                covered = CombineRgn(Some(left), Some(left), Some(above), RGN_DIFF) == NULLREGION;
                _ = DeleteObject(above.into());
                if covered {
                    break;
                }
            }
            next = GetWindow(hwnd, GW_HWNDPREV).ok();
        }
        _ = DeleteObject(left.into());
        covered
    }
}

/// Asks Windows to tell us when another window comes to the front.
pub fn watch() {
    unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(front_changed), 0, 0, WINEVENT_OUTOFCONTEXT) };
}

extern "system" fn front_changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    // Windows is still moving things around, so look a moment later
    unsafe {
        if let Ok(dash) = FindWindowExW(None, None, CLASS, w!("CyberDash")) {
            SetTimer(Some(dash), TIMER_DESKTOP, 120, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_moved_back_onto_the_screen() {
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        assert_eq!(fit((1900, -20), (264, 500), area), (1656, 0));
        assert_eq!(fit((100, 100), (264, 500), area), (100, 100));
        assert_eq!(fit((0, 0), (264, 2000), area), (0, 0), "too tall: the top stays visible");
        let left = RECT { left: -1920, top: 0, right: 0, bottom: 1040 };
        assert_eq!(fit((-3000, 10), (264, 500), left), (-1920, 10));
    }
}
