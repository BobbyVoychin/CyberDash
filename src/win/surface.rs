// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! A see-through window without a frame, filled from a picture.

use std::ffi::c_void;
use tiny_skia::Pixmap;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut c_void,
    size: (i32, i32),
}

impl Surface {
    pub fn new() -> Self {
        Surface { dc: HDC::default(), bitmap: HBITMAP::default(), old: HGDIOBJ::default(), bits: std::ptr::null_mut(), size: (0, 0) }
    }

    fn resize(&mut self, w: i32, h: i32) -> bool {
        if self.size == (w, h) {
            return true;
        }
        *self = Surface::new();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // from the top down
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                _ = DeleteDC(dc);
                return false;
            };
            self.old = SelectObject(dc, bitmap.into());
            (self.dc, self.bitmap, self.bits, self.size) = (dc, bitmap, bits, (w, h));
        }
        true
    }

    /// Shows the picture with its left top corner at `at`, in screen pixels.
    pub fn show(&mut self, hwnd: HWND, at: (i32, i32), picture: &Pixmap) {
        let (w, h) = (picture.width() as i32, picture.height() as i32);
        if !self.resize(w, h) {
            return;
        }
        // Windows wants blue first, the picture has red first
        let out = unsafe { std::slice::from_raw_parts_mut(self.bits as *mut u8, (w * h * 4) as usize) };
        for (to, from) in out.as_chunks_mut::<4>().0.iter_mut().zip(picture.data().as_chunks::<4>().0) {
            to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
        }
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let (place, size, zero) = (POINT { x: at.0, y: at.1 }, SIZE { cx: w, cy: h }, POINT::default());
        unsafe {
            _ = UpdateLayeredWindow(hwnd, None, Some(&place), Some(&size), Some(self.dc), Some(&zero), COLORREF(0), Some(&blend), ULW_ALPHA);
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        if !self.dc.is_invalid() {
            unsafe {
                SelectObject(self.dc, self.old);
                _ = DeleteObject(self.bitmap.into());
                _ = DeleteDC(self.dc);
            }
        }
    }
}
