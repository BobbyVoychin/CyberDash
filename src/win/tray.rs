// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The icon by the clock.

use super::WM_TRAY;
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
            Tray { data, restarted: RegisterWindowMessageW(w!("TaskbarCreated")) }
        }
    }

    pub fn add(&mut self) {
        unsafe {
            _ = Shell_NotifyIconW(NIM_ADD, &self.data);
            self.data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            _ = Shell_NotifyIconW(NIM_SETVERSION, &self.data);
        }
    }

    pub fn remove(&mut self) {
        unsafe { _ = Shell_NotifyIconW(NIM_DELETE, &self.data) };
    }
}
