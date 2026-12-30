// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Reads the path language used by the icon drawings.

use tiny_skia::{Path, PathBuilder};

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn skip(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b',' | b'\n') {
            self.i += 1;
        }
    }

    fn number(&mut self) -> Option<f32> {
        self.skip();
        let start = self.i;
        let mut dot = false;
        while let Some(&c) = self.b.get(self.i) {
            match c {
                b'-' | b'+' if self.i == start => {}
                b'.' if !dot => dot = true,
                b'0'..=b'9' => {}
                _ => break,
            }
            self.i += 1;
        }
        std::str::from_utf8(&self.b[start..self.i]).ok()?.parse().ok()
    }

    /// Arc flags may be written without a space after them ("0118").
    fn flag(&mut self) -> Option<bool> {
        self.skip();
        let c = *self.b.get(self.i)?;
        self.i += 1;
        matches!(c, b'0' | b'1').then_some(c == b'1')
    }

    fn at_number(&mut self) -> bool {
        self.skip();
        matches!(self.b.get(self.i), Some(b'0'..=b'9' | b'-' | b'+' | b'.'))
    }
}

/// Returns nothing when the text is not a valid path.
pub fn parse(d: &str) -> Option<Path> {
    let mut r = Reader { b: d.as_bytes(), i: 0 };
    let mut p = PathBuilder::new();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let mut start = (0.0, 0.0);
    let mut open = false;
    // second handle of the last curve, for a smooth next one
    let mut handle = None;
    loop {
        r.skip();
        let Some(&command) = r.b.get(r.i) else { break };
        r.i += 1;
        let mut op = command.to_ascii_uppercase();
        let relative = command.is_ascii_lowercase();
        if op == b'Z' {
            p.close();
            (x, y) = start;
            open = false;
            continue;
        }
        loop {
            let (ox, oy) = if relative { (x, y) } else { (0.0, 0.0) };
            if op != b'M' && !open {
                p.move_to(x, y);
                start = (x, y);
                open = true;
            }
            let smooth = handle.take();
            match op {
                b'M' => {
                    (x, y) = (ox + r.number()?, oy + r.number()?);
                    p.move_to(x, y);
                    start = (x, y);
                    open = true;
                    op = b'L';
                }
                b'L' => {
                    (x, y) = (ox + r.number()?, oy + r.number()?);
                    p.line_to(x, y);
                }
                b'H' => {
                    x = ox + r.number()?;
                    p.line_to(x, y);
                }
                b'V' => {
                    y = oy + r.number()?;
                    p.line_to(x, y);
                }
                b'C' => {
                    let mut v = [0.0; 6];
                    for (k, slot) in v.iter_mut().enumerate() {
                        *slot = r.number()? + if k % 2 == 0 { ox } else { oy };
                    }
                    p.cubic_to(v[0], v[1], v[2], v[3], v[4], v[5]);
                    (x, y) = (v[4], v[5]);
                    handle = Some((v[2], v[3]));
                }
                b'S' => {
                    let (hx, hy) = smooth.map_or((x, y), |(a, b)| (2.0 * x - a, 2.0 * y - b));
                    let two = (ox + r.number()?, oy + r.number()?);
                    let to = (ox + r.number()?, oy + r.number()?);
                    p.cubic_to(hx, hy, two.0, two.1, to.0, to.1);
                    (x, y) = to;
                    handle = Some(two);
                }
                b'A' => {
                    let (rx, ry) = (r.number()?, r.number()?);
                    r.number()?; // turning an ellipse is not used by the icons
                    let (large, sweep) = (r.flag()?, r.flag()?);
                    let to = (ox + r.number()?, oy + r.number()?);
                    arc(&mut p, (x, y), (rx, ry), large, sweep, to);
                    (x, y) = to;
                }
                _ => return None,
            }
            if !r.at_number() {
                break;
            }
        }
    }
    p.finish()
}

/// Draws an arc as short curves, by the method in the SVG standard.
fn arc(p: &mut PathBuilder, from: (f32, f32), radii: (f32, f32), large: bool, sweep: bool, to: (f32, f32)) {
    let (mut rx, mut ry) = (radii.0.abs() as f64, radii.1.abs() as f64);
    let (x1, y1, x2, y2) = (from.0 as f64, from.1 as f64, to.0 as f64, to.1 as f64);
    if rx == 0.0 || ry == 0.0 || from == to {
        p.line_to(to.0, to.1);
        return;
    }
    let (dx, dy) = ((x1 - x2) / 2.0, (y1 - y2) / 2.0);
    let grow = (dx / rx).powi(2) + (dy / ry).powi(2);
    if grow > 1.0 {
        rx *= grow.sqrt();
        ry *= grow.sqrt();
    }
    let bottom = (rx * dy).powi(2) + (ry * dx).powi(2);
    let mut k = (((rx * ry).powi(2) - bottom).max(0.0) / bottom).sqrt();
    if large == sweep {
        k = -k;
    }
    let (cx, cy) = (k * rx * dy / ry, -k * ry * dx / rx);
    let (mx, my) = (cx + (x1 + x2) / 2.0, cy + (y1 + y2) / 2.0);
    let a1 = ((dy - cy) / ry).atan2((dx - cx) / rx);
    let a2 = ((-dy - cy) / ry).atan2((-dx - cx) / rx);
    let mut turn = a2 - a1;
    let full = std::f64::consts::TAU;
    if sweep && turn < 0.0 {
        turn += full;
    } else if !sweep && turn > 0.0 {
        turn -= full;
    }
    let steps = (turn.abs() / (full / 4.0) - 1e-6).ceil().max(1.0);
    let step = turn / steps;
    let t = 4.0 / 3.0 * (step / 4.0).tan();
    let mut a = a1;
    for _ in 0..steps as usize {
        let b = a + step;
        let point = |c: f64, s: f64| ((mx + rx * c) as f32, (my + ry * s) as f32);
        let c1 = point(a.cos() - t * a.sin(), a.sin() + t * a.cos());
        let c2 = point(b.cos() + t * b.sin(), b.sin() - t * b.cos());
        let end = point(b.cos(), b.sin());
        p.cubic_to(c1.0, c1.1, c2.0, c2.1, end.0, end.1);
        a = b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::icons::Icon;

    #[test]
    fn every_icon_can_be_read_and_stays_in_its_box() {
        for icon in Icon::ALL {
            for shape in icon.shapes() {
                let path = parse(shape.d).unwrap_or_else(|| panic!("{icon:?}: {}", shape.d));
                let b = path.compute_tight_bounds().unwrap();
                assert!(b.left() >= 0.0 && b.top() >= 0.0 && b.right() <= 24.0 && b.bottom() <= 24.0, "{icon:?} {b:?}");
            }
        }
    }

    #[test]
    fn a_full_circle_has_the_right_size() {
        let b = parse("M2 12A10 10 0 1 0 22 12A10 10 0 1 0 2 12Z").unwrap().compute_tight_bounds().unwrap();
        for (got, want) in [(b.left(), 2.0), (b.top(), 2.0), (b.right(), 22.0), (b.bottom(), 22.0)] {
            assert!((got - want).abs() < 0.02, "{b:?}");
        }
    }

    #[test]
    fn bad_paths_are_refused() {
        assert!(parse("M1").is_none());
        assert!(parse("M1 1X").is_none());
        assert!(parse("").is_none());
    }
}
