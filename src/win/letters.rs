// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Draws text with letters the bundled font does not have. Windows finds a font for every language.

use crate::ui::text::{Glyph, System};
use windows::Win32::Foundation::{COLORREF, SIZE};
use windows::Win32::Graphics::Gdi::*;
use windows::core::w;

/// The longest text and the largest letters worth drawing here.
const MOST: usize = 200;
/// Drawn this much larger first: some of these fonts have rough letters at small sizes.
const FINER: usize = 4;

pub const SYSTEM: System = System { draw, width };

pub fn draw(text: &str, medium: bool, size: f32) -> Option<(f32, Glyph)> {
    with_font(text, medium, size, |dc, wide| unsafe { paint(dc, wide) })
}

/// The same width as `draw` gives, without drawing.
fn width(text: &str, medium: bool, size: f32) -> Option<f32> {
    with_font(text, medium, size, |dc, wide| {
        let mut room = SIZE::default();
        let ok = unsafe { GetTextExtentPoint32W(dc, wide, &mut room) }.as_bool();
        (ok && room.cx > 0).then_some(room.cx as f32 / FINER as f32)
    })
}

fn with_font<T>(text: &str, medium: bool, size: f32, f: impl FnOnce(HDC, &[u16]) -> Option<T>) -> Option<T> {
    let wide: Vec<u16> = text.encode_utf16().take(MOST).collect();
    if wide.is_empty() || !(1.0..=400.0).contains(&size) {
        return None;
    }
    unsafe {
        let dc = CreateCompatibleDC(None);
        let weight = if medium { FW_MEDIUM } else { FW_NORMAL }.0 as i32;
        // a negative height is the size of the letters, without the room above and below
        let font = CreateFontW(
            -(size * FINER as f32).round() as i32,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            FF_DONTCARE.0 as u32,
            w!("Segoe UI"),
        );
        let old = SelectObject(dc, font.into());
        let result = f(dc, &wide);
        SelectObject(dc, old);
        _ = DeleteObject(font.into());
        _ = DeleteDC(dc);
        result
    }
}

unsafe fn paint(dc: HDC, wide: &[u16]) -> Option<(f32, Glyph)> {
    unsafe {
        let mut room = SIZE::default();
        let mut lines = TEXTMETRICW::default();
        if !GetTextExtentPoint32W(dc, wide, &mut room).as_bool() || !GetTextMetricsW(dc, &mut lines).as_bool() || room.cx <= 0 || room.cy <= 0 {
            return None;
        }
        // some letters lean a little over the edge
        let n = FINER as i32;
        let edge = (2 + room.cy / 8 / n) * n;
        let whole = |v: i32| (v + n - 1) / n * n;
        // the line of the letters falls on a whole pixel
        let above = (n - lines.tmAscent % n) % n;
        let (w, h) = (whole(room.cx + 2 * edge), whole(above + room.cy));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let old = SelectObject(dc, bitmap.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0xff_ffff));
        let drawn = TextOutW(dc, edge, above, wide).as_bool() && GdiFlush().as_bool();
        // white on black, so any of the three colours is the ink
        let fine = std::slice::from_raw_parts(bits as *const [u8; 4], (w * h) as usize);
        let (width, height) = (w as usize / FINER, h as usize / FINER);
        let one = |i: usize| {
            let from = (i / width * w as usize + i % width) * FINER;
            let sum: u32 = (0..FINER).flat_map(|row| &fine[from + row * w as usize..][..FINER]).map(|p| p[1] as u32).sum();
            (sum / (FINER * FINER) as u32) as u8
        };
        let ink = (0..width * height).map(one).collect();
        SelectObject(dc, old);
        _ = DeleteObject(bitmap.into());
        drawn.then(|| (room.cx as f32 / FINER as f32, Glyph { left: -edge / n, top: -(above + lines.tmAscent) / n, width, height, ink }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_foreign_name_is_shortened_quickly() {
        let mut fonts = crate::ui::text::Fonts::new();
        fonts.system = Some(SYSTEM);
        // the best of a few tries, each with other text: a busy PC can hold up any one of them
        let took = (0..4).map(|i| {
            let start = std::time::Instant::now();
            for letter in ["長", "ع", "ห"] {
                let short = fonts.fit(&letter.repeat(80 + i), crate::ui::text::Weight::Regular, 11.5, 90.0);
                let width = fonts.width(&short, crate::ui::text::Weight::Regular, 11.5);
                assert!(short.ends_with('…') && width <= 90.0 && width > 70.0, "{short} {width}");
            }
            start.elapsed().as_millis()
        });
        let best = took.min().unwrap();
        assert!(best < 200, "{best} ms");
    }

    #[test]
    fn every_language_has_letters() {
        for text in ["2026年12月30日", "الأربعاء", "בוקר", "बुधवार", "วันพุธ", "수요일"] {
            let (width, g) = draw(text, false, 26.0).unwrap();
            assert!(width > 20.0 && g.ink.iter().any(|v| *v > 200), "{text}");
            assert_eq!(g.ink.len(), g.width * g.height);
            assert_eq!(super::width(text, false, 26.0), Some(width));
        }
        assert!(draw("", false, 26.0).is_none() && draw("a", false, 9999.0).is_none());
    }
}
