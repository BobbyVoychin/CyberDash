// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Screens, other windows and the pointer.

use super::{TIMER_DESKTOP, dash_window};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

/// Other programs move their windows while we look at them, so a walk could go round for ever.
const MOST_WINDOWS: usize = 5000;

pub fn pointer() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe { _ = GetCursorPos(&mut p) };
    (p.x, p.y)
}

/// False when the user told Windows to show no animations.
pub fn may_move() -> bool {
    let mut on = BOOL(1);
    unsafe { _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut BOOL as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    on.as_bool()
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

/// Where a menu goes so it does not cover the dashboard: at the side with more room and level with
/// its top, else above or below it, else where it covers the least. `area` is the room it may use.
pub fn beside(dash: RECT, size: (i32, i32), gap: i32, area: RECT) -> (i32, i32) {
    let (w, h) = size;
    let (left, right) = (dash.left - gap - area.left, area.right - dash.right - gap);
    let (above, below) = (dash.top - gap - area.top, area.bottom - dash.bottom - gap);
    let at = if left.max(right) >= w {
        (if right >= left { dash.right + gap } else { dash.left - gap - w }, dash.top)
    } else if above.max(below) >= h {
        (dash.left, if below >= above { dash.bottom + gap } else { dash.top - gap - h })
    } else {
        (if right >= left { area.right - w } else { area.left }, dash.top)
    };
    fit(at, size, area)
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
        for _ in 0..MOST_WINDOWS {
            let Some(hwnd) = next else { break };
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
        for _ in 0..MOST_WINDOWS {
            let Some(hwnd) = next else { break };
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
        if !dash_window().is_invalid() {
            SetTimer(Some(dash_window()), TIMER_DESKTOP, 120, None);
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

    #[test]
    fn the_menu_opens_beside_the_dashboard() {
        let area = RECT { left: 8, top: 8, right: 1912, bottom: 1032 };
        let menu = (316, 700);
        for scale in [1, 2] {
            let (w, h) = (264 * scale, 400 * scale);
            for (x, y) in [(24, 24), (1920 - 24 - w, 24), (24, 1040 - 24 - h), (1920 - 24 - w, 1040 - 24 - h), (800, 100)] {
                let dash = RECT { left: x, top: y, right: x + w, bottom: y + h };
                let (mx, my) = beside(dash, menu, 8, area);
                assert!(mx >= dash.right + 8 || mx + menu.0 <= dash.left - 8, "covers it at {x}, {y}");
                assert!(my >= area.top && my + menu.1 <= area.bottom, "off the screen at {x}, {y}");
            }
        }
        // level with the top when there is room for it
        assert_eq!(beside(RECT { left: 24, top: 100, right: 288, bottom: 500 }, menu, 8, area), (296, 100));
        // an upright screen: no room at the sides
        let tall = RECT { left: 0, top: 0, right: 560, bottom: 1600 };
        let dash = RECT { left: 150, top: 20, right: 414, bottom: 420 };
        assert_eq!(beside(dash, menu, 8, tall), (150, 428));
        // no room anywhere: at the edge, over as little as possible
        assert_eq!(beside(RECT { left: 100, top: 0, right: 364, bottom: 900 }, menu, 8, RECT { bottom: 1000, ..tall }), (244, 0));
    }
}
