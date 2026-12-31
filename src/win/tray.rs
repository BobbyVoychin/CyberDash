// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The icon by the clock.

use super::WM_TRAY;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

/// Chosen with the keyboard. Not in Microsoft's bindings.
pub const NIN_KEYSELECT: u32 = WM_USER + 1;

pub struct Tray {
    data: NOTIFYICONDATAW,
    /// Sent to every window when the taskbar starts again.
    pub restarted: u32,
    /// CyberDash ends, so no icon may come any more.
    gone: Arc<AtomicBool>,
}

impl Tray {
    pub fn new(hwnd: HWND) -> Self {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: WM_TRAY,
            ..Default::default()
        };
        for (to, from) in data.szTip.iter_mut().zip("CyberDash".encode_utf16()) {
            *to = from;
        }
        unsafe {
            let (w, h) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            let module = GetModuleHandleW(None).ok().map(Into::into);
            if let Ok(icon) = LoadImageW(module, PCWSTR(1 as _), IMAGE_ICON, w, h, LR_DEFAULTCOLOR) {
                data.hIcon = HICON(icon.0);
            }
            Tray { data, restarted: RegisterWindowMessageW(w!("TaskbarCreated")), gone: Arc::default() }
        }
    }

    /// Puts the icon there, away from the window: just after the PC started the taskbar may take
    /// seconds to answer, or not be there yet. Then it is tried again for about two minutes, and when
    /// the taskbar comes even later, it says so itself.
    pub fn add(&self) {
        let (icon, gone) = (Icon(self.data), self.gone.clone());
        super::reader::in_background(move || {
            for wait in [1, 1, 2, 4, 8, 15, 30, 60, 0] {
                if gone.load(Relaxed) || icon.add() {
                    return;
                }
                std::thread::sleep(Duration::from_secs(wait));
            }
        });
    }

    pub fn remove(&self) {
        self.gone.store(true, Relaxed);
        unsafe { _ = Shell_NotifyIconW(NIM_DELETE, &self.data) };
    }
}

struct Icon(NOTIFYICONDATAW);

// only numbers that stand for the window and the picture, which Windows takes from any thread
unsafe impl Send for Icon {}

impl Icon {
    fn add(&self) -> bool {
        let mut data = self.0;
        unsafe {
            // a taskbar that was slow to answer may have taken it all the same
            let there = Shell_NotifyIconW(NIM_ADD, &data).as_bool() || Shell_NotifyIconW(NIM_MODIFY, &data).as_bool();
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            there && Shell_NotifyIconW(NIM_SETVERSION, &data).as_bool()
        }
    }
}
