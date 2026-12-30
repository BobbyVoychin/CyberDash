// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Draws shapes, icons and text. Positions are in the sizes of the mock-up; `scale` turns them into pixels.

use super::icons::{Icon, Ink};
use super::svgpath;
use super::text::{Fonts, Weight};
use tiny_skia::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rgb(pub u32);

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Colour {
    pub rgb: Rgb,
    pub alpha: f32,
}

impl Rgb {
    pub fn parts(self) -> [u8; 3] {
        [(self.0 >> 16) as u8, (self.0 >> 8) as u8, self.0 as u8]
    }
    pub fn alpha(self, alpha: f32) -> Colour {
        Colour { rgb: self, alpha }
    }
    /// `share` of this colour, the rest of the other.
    pub fn mix(self, other: Rgb, share: f32) -> Rgb {
        let (a, b) = (self.parts(), other.parts());
        let m = |i: usize| (a[i] as f32 * share + b[i] as f32 * (1.0 - share)).round() as u32;
        Rgb(m(0) << 16 | m(1) << 8 | m(2))
    }
}

impl From<Rgb> for Colour {
    fn from(rgb: Rgb) -> Self {
        rgb.alpha(1.0)
    }
}

impl Colour {
    fn skia(self) -> Color {
        let [r, g, b] = self.rgb.parts();
        Color::from_rgba8(r, g, b, (self.alpha * 255.0).round() as u8)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Area { x, y, w, h }
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn grow(&self, by: f32) -> Area {
        Area::new(self.x - by, self.y - by, self.w + 2.0 * by, self.h + 2.0 * by)
    }
    pub fn middle(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// Fonts and icon outlines, loaded once and shared by every window.
pub struct Art {
    pub fonts: Fonts,
    icons: [Option<Vec<Path>>; Icon::COUNT],
}

impl Default for Art {
    fn default() -> Self {
        Self::new()
    }
}

impl Art {
    pub fn new() -> Self {
        Art { fonts: Fonts::new(), icons: std::array::from_fn(|_| None) }
    }
}

struct Run {
    text: String,
    weight: Weight,
    size: f32,
    x: f32,
    y: f32,
    spacing: f32,
    colour: Colour,
    shadow: bool,
}

pub struct Canvas<'a> {
    pub art: &'a mut Art,
    pub pixmap: Pixmap,
    pub scale: f32,
    /// Moves everything down or up, for scrolling.
    pub offset: (f32, f32),
    /// Dark edge around the text written from now on, for see-through dashboards.
    pub text_shadow: bool,
    clip: Option<Mask>,
    runs: Vec<Run>,
}

fn paint(colour: Colour) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color(colour.skia());
    p
}

fn stroke(width: f32) -> Stroke {
    Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() }
}

fn round_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    if r <= 0.0 {
        return Some(PathBuilder::from_rect(Rect::from_xywh(x, y, w, h)?));
    }
    let k = r * 0.447_715_3;
    let (right, bottom) = (x + w, y + h);
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(right - r, y);
    p.cubic_to(right - k, y, right, y + k, right, y + r);
    p.line_to(right, bottom - r);
    p.cubic_to(right, bottom - k, right - k, bottom, right - r, bottom);
    p.line_to(x + r, bottom);
    p.cubic_to(x + k, bottom, x, bottom - k, x, bottom - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + k, x + k, y, x + r, y);
    p.close();
    p.finish()
}

impl<'a> Canvas<'a> {
    pub fn new(art: &'a mut Art, w: f32, h: f32, scale: f32) -> Self {
        let size = |v: f32| ((v * scale).round() as u32).clamp(1, 8000);
        let pixmap = Pixmap::new(size(w), size(h)).expect("the size is never zero or huge");
        Canvas { art, pixmap, scale, offset: (0.0, 0.0), text_shadow: false, clip: None, runs: Vec::new() }
    }

    /// Whole pixels, so edges stay sharp: (x, y, width, height).
    fn snap(&self, a: Area) -> (f32, f32, f32, f32) {
        let x0 = ((a.x + self.offset.0) * self.scale).round();
        let y0 = ((a.y + self.offset.1) * self.scale).round();
        let x1 = ((a.x + self.offset.0 + a.w) * self.scale).round();
        let y1 = ((a.y + self.offset.1 + a.h) * self.scale).round();
        (x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0))
    }

    /// Only draws inside this area until `unclip`. Text written so far is drawn first.
    pub fn clip(&mut self, a: Area) {
        self.flush();
        let (x, y, w, h) = self.snap(a);
        let mut mask = Mask::new(self.pixmap.width(), self.pixmap.height()).expect("same size as the picture");
        if let Some(p) = round_path(x, y, w, h, 0.0) {
            mask.fill_path(&p, FillRule::Winding, false, Transform::identity());
        }
        self.clip = Some(mask);
    }

    pub fn unclip(&mut self) {
        self.flush();
        self.clip = None;
    }

    pub fn fill(&mut self, a: Area, radius: f32, colour: impl Into<Colour>) {
        let (x, y, w, h) = self.snap(a);
        if let Some(p) = round_path(x, y, w, h, radius * self.scale) {
            self.pixmap.fill_path(&p, &paint(colour.into()), FillRule::Winding, Transform::identity(), self.clip.as_ref());
        }
    }

    /// Left to right, from one colour to another.
    pub fn fill_across(&mut self, a: Area, radius: f32, from: Colour, to: Colour) {
        let (x, y, w, h) = self.snap(a);
        let stops = vec![GradientStop::new(0.0, from.skia()), GradientStop::new(1.0, to.skia())];
        self.gradient((x, y, w, h), radius, (x, y), (x + w, y), stops);
    }

    pub fn fill_gradient(&mut self, a: Area, radius: f32, slant: bool, stops: &[(f32, Rgb)]) {
        let (x, y, w, h) = self.snap(a);
        let stops = stops.iter().map(|&(at, c)| GradientStop::new(at, Colour::from(c).skia())).collect();
        let end = if slant { (x + w, y + h) } else { (x, y + h) };
        self.gradient((x, y, w, h), radius, (x, y), end, stops);
    }

    fn gradient(&mut self, (x, y, w, h): (f32, f32, f32, f32), radius: f32, a: (f32, f32), b: (f32, f32), stops: Vec<GradientStop>) {
        let shader = LinearGradient::new(Point::from_xy(a.0, a.1), Point::from_xy(b.0, b.1), stops, SpreadMode::Pad, Transform::identity());
        let (Some(shader), Some(p)) = (shader, round_path(x, y, w, h, radius * self.scale)) else { return };
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        self.pixmap.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), self.clip.as_ref());
    }

    /// An outline of `width` just inside the area.
    pub fn outline(&mut self, a: Area, radius: f32, width: f32, colour: impl Into<Colour>) {
        let (x, y, w, h) = self.snap(a);
        let t = (width * self.scale).max(1.0);
        if let Some(p) = round_path(x + t / 2.0, y + t / 2.0, w - t, h - t, radius * self.scale - t / 2.0) {
            self.pixmap.stroke_path(&p, &paint(colour.into()), &stroke(t), Transform::identity(), self.clip.as_ref());
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, colour: impl Into<Colour>) {
        let (x, y) = ((cx + self.offset.0) * self.scale, (cy + self.offset.1) * self.scale);
        if let Some(p) = PathBuilder::from_circle(x, y, r * self.scale) {
            self.pixmap.fill_path(&p, &paint(colour.into()), FillRule::Winding, Transform::identity(), self.clip.as_ref());
        }
    }

    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, width: f32, colour: impl Into<Colour>) {
        let (x, y) = ((cx + self.offset.0) * self.scale, (cy + self.offset.1) * self.scale);
        if let Some(p) = PathBuilder::from_circle(x, y, r * self.scale) {
            self.pixmap.stroke_path(&p, &paint(colour.into()), &stroke(width * self.scale), Transform::identity(), self.clip.as_ref());
        }
    }

    /// A filled circle whose colour depends on the direction from the middle, starting at the top.
    pub fn wheel(&mut self, cx: f32, cy: f32, r: f32, colours: &[Rgb]) {
        if colours.is_empty() {
            return;
        }
        let (x0, y0, r) = ((cx + self.offset.0) * self.scale, (cy + self.offset.1) * self.scale, r * self.scale);
        let n = colours.len() - 1;
        self.pixels((x0 - r - 1.0, y0 - r - 1.0, 2.0 * r + 2.0, 2.0 * r + 2.0), |x, y| {
            let (dx, dy) = (x - x0, y - y0);
            let edge = (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
            let turn = (dx.atan2(-dy) / std::f32::consts::TAU).rem_euclid(1.0) * n as f32;
            let i = (turn as usize).min(n.saturating_sub(1));
            let c = colours[(i + 1).min(n)].mix(colours[i], turn - i as f32);
            c.alpha(edge)
        });
    }

    /// The colours of one hue: more colour to the right, darker to the bottom.
    pub fn shades(&mut self, a: Area, hue: f32) {
        let (x0, y0, w, h) = self.snap(a);
        self.pixels((x0, y0, w, h), |x, y| hsv(hue, (x - x0) / w, 1.0 - (y - y0) / h).into());
    }

    pub fn hues(&mut self, a: Area) {
        let (x0, y0, w, h) = self.snap(a);
        self.pixels((x0, y0, w, h), |x, _| hsv((x - x0) / w, 1.0, 1.0).into());
    }

    /// Soft light or shade around a box. The box itself stays clear.
    pub fn glow(&mut self, a: Area, round: f32, blur: f32, down: f32, colour: Colour) {
        let (x0, y0, w, h) = self.snap(a);
        let sigma = blur * self.scale / 2.0;
        let (down, round) = (down * self.scale, (round * self.scale).min(w / 2.0).min(h / 2.0));
        let reach = (sigma * 2.6).ceil();
        let side = |p: f32, lo: f32, hi: f32| (step((p - lo) / sigma) - step((p - hi) / sigma)).max(0.0);
        let (left, top) = ((x0 - reach).floor(), (y0 - reach + down).floor());
        let (across, along) = ((w + 2.0 * reach) as usize + 2, (h + 2.0 * reach) as usize + 2);
        // the shade is the same along each row and column, so work each out once
        let columns: Vec<f32> = (0..across).map(|i| side(left + i as f32 + 0.5, x0, x0 + w)).collect();
        let rows: Vec<f32> = (0..along).map(|i| side(top + i as f32 + 0.5, y0 + down, y0 + down + h)).collect();
        self.pixels((left, top, across as f32, along as f32), |x, y| {
            // distance to the edge of the box with its round corners
            let (dx, dy) = ((x - x0 - w / 2.0).abs() - w / 2.0 + round, (y - y0 - h / 2.0).abs() - h / 2.0 + round);
            let outside = if dx <= 0.0 || dy <= 0.0 { dx.max(dy) } else { dx.hypot(dy) } - round;
            let clear = (outside + 0.5).clamp(0.0, 1.0);
            colour.rgb.alpha(clear * colour.alpha * columns[(x - left) as usize] * rows[(y - top) as usize])
        });
    }

    /// Light that comes from the edge of a box and fades towards its middle. Nothing falls outside.
    pub fn ember(&mut self, a: Area, round: f32, deep: f32, colour: Colour, middle: f32) {
        let (x0, y0, w, h) = self.snap(a);
        let (round, deep) = (round * self.scale, deep * self.scale);
        self.pixels((x0, y0, w, h), |x, y| {
            let (dx, dy) = ((x - x0 - w / 2.0).abs() - w / 2.0 + round, (y - y0 - h / 2.0).abs() - h / 2.0 + round);
            let inside = round - if dx <= 0.0 || dy <= 0.0 { dx.max(dy) } else { dx.hypot(dy) };
            let near = (1.0 - inside / deep).clamp(0.0, 1.0);
            colour.rgb.alpha((inside + 0.5).clamp(0.0, 1.0) * (middle + (colour.alpha - middle) * near * near))
        });
    }

    /// Colours each pixel in a box by its middle point.
    fn pixels(&mut self, (x, y, w, h): (f32, f32, f32, f32), f: impl Fn(f32, f32) -> Colour) {
        let (pw, ph) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        let (x0, y0) = ((x.floor() as i32).max(0), (y.floor() as i32).max(0));
        let (x1, y1) = (((x + w).ceil() as i32).min(pw), ((y + h).ceil() as i32).min(ph));
        let clip = self.clip.as_ref().map(|m| m.data());
        let data = self.pixmap.data_mut();
        for py in y0..y1 {
            for px in x0..x1 {
                let at = (py * pw + px) as usize;
                if clip.is_some_and(|c| c[at] == 0) {
                    continue;
                }
                let c = f(px as f32 + 0.5, py as f32 + 0.5);
                blend(&mut data[at * 4..at * 4 + 4], c.rgb.parts(), (c.alpha * 255.0 + 0.5) as u32);
            }
        }
    }

    /// `size` is the width and height; `colour` is used where the icon has no colour of its own.
    pub fn icon(&mut self, icon: Icon, x: f32, y: f32, size: f32, colour: impl Into<Colour>) {
        self.icon_with(icon, x, y, size, colour.into(), None, 0.0)
    }

    #[allow(clippy::too_many_arguments)] // one line for each thing an icon can have
    pub fn icon_with(&mut self, icon: Icon, x: f32, y: f32, size: f32, colour: Colour, line: Option<f32>, turn: f32) {
        let paths = self.art.icons[icon as usize].get_or_insert_with(|| icon.shapes().iter().filter_map(|s| svgpath::parse(s.d)).collect());
        let (px, py) = (((x + self.offset.0) * self.scale).round(), ((y + self.offset.1) * self.scale).round());
        let k = size * self.scale / 24.0;
        let place = Transform::from_rotate_at(turn, 12.0, 12.0).post_scale(k, k).post_translate(px, py);
        for (shape, path) in icon.shapes().iter().zip(paths.iter()) {
            let c = shape.colour.map_or(colour, |c| c.alpha(colour.alpha));
            match shape.ink {
                Ink::Line(w) => {
                    let w = line.unwrap_or(w);
                    self.pixmap.stroke_path(path, &paint(c), &stroke(w), place, self.clip.as_ref());
                }
                Ink::Solid | Ink::Tint => {
                    let c = if shape.ink == Ink::Tint { c.rgb.alpha(c.alpha * 0.2) } else { c };
                    self.pixmap.fill_path(path, &paint(c), FillRule::Winding, place, self.clip.as_ref());
                }
            }
        }
    }

    /// A line through points given in mock-up sizes. With `floor`, the space down to it is tinted.
    pub fn curve(&mut self, points: &[(f32, f32)], colour: Colour, width: f32, dash: Option<[f32; 2]>, floor: Option<f32>) {
        if points.len() < 2 {
            return;
        }
        let at = |&(x, y): &(f32, f32)| ((x + self.offset.0) * self.scale, (y + self.offset.1) * self.scale);
        let mut p = PathBuilder::new();
        for (i, point) in points.iter().enumerate() {
            let (x, y) = at(point);
            if i == 0 { p.move_to(x, y) } else { p.line_to(x, y) }
        }
        let line = p.clone().finish();
        if let Some(floor) = floor {
            let (right, bottom) = at(&(points[points.len() - 1].0, floor));
            p.line_to(right, bottom);
            p.line_to(at(&points[0]).0, bottom);
            p.close();
            if let Some(shape) = p.finish() {
                let tint = colour.rgb.alpha(colour.alpha * 0.2);
                self.pixmap.fill_path(&shape, &paint(tint), FillRule::Winding, Transform::identity(), self.clip.as_ref());
            }
        }
        if let Some(line) = line {
            let mut s = stroke(width * self.scale);
            s.dash = dash.and_then(|[on, off]| StrokeDash::new(vec![on * self.scale, off * self.scale], 0.0));
            self.pixmap.stroke_path(&line, &paint(colour), &s, Transform::identity(), self.clip.as_ref());
        }
    }

    /// A thick line coloured from top to bottom, used by the logo.
    pub fn curve_down(&mut self, points: &[(f32, f32)], width: f32, (top, bottom): (f32, f32), stops: &[(f32, Rgb)]) {
        let at = |v: f32, o: f32| (v + o) * self.scale;
        let mut p = PathBuilder::new();
        for (i, &(x, y)) in points.iter().enumerate() {
            let (x, y) = (at(x, self.offset.0), at(y, self.offset.1));
            if i == 0 { p.move_to(x, y) } else { p.line_to(x, y) }
        }
        let (from, to) = (Point::from_xy(0.0, at(top, self.offset.1)), Point::from_xy(0.0, at(bottom, self.offset.1)));
        let stops = stops.iter().map(|&(at, c)| GradientStop::new(at, Colour::from(c).skia())).collect();
        let shader = LinearGradient::new(from, to, stops, SpreadMode::Pad, Transform::identity());
        if let (Some(line), Some(shader)) = (p.finish(), shader) {
            let paint = Paint { shader, anti_alias: true, ..Default::default() };
            self.pixmap.stroke_path(&line, &paint, &stroke(width * self.scale), Transform::identity(), self.clip.as_ref());
        }
    }

    pub fn width(&self, text: &str, weight: Weight, size: f32) -> f32 {
        self.art.fonts.width(text, weight, size)
    }

    /// Writes text; `x` is its left side and `y` the top of its line. Returns where it ends.
    pub fn text(&mut self, text: &str, x: f32, y: f32, size: f32, weight: Weight, colour: impl Into<Colour>) -> f32 {
        self.text_spaced(text, x, y, size, weight, colour, 0.0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_spaced(&mut self, text: &str, x: f32, y: f32, size: f32, weight: Weight, colour: impl Into<Colour>, spacing: f32) -> f32 {
        let end = x + self.width(text, weight, size) + spacing * text.chars().count() as f32;
        let run = Run {
            text: text.to_string(),
            weight,
            size: size * self.scale,
            x: (x + self.offset.0) * self.scale,
            y: ((y + self.offset.1 + (size * ASCENT).round()) * self.scale).round(),
            spacing: spacing * self.scale,
            colour: colour.into(),
            shadow: self.text_shadow,
        };
        self.runs.push(run);
        end
    }

    pub fn text_right(&mut self, text: &str, right: f32, y: f32, size: f32, weight: Weight, colour: impl Into<Colour>) -> f32 {
        let x = right - self.width(text, weight, size);
        self.text(text, x, y, size, weight, colour);
        x
    }

    pub fn text_middle(&mut self, text: &str, middle: f32, y: f32, size: f32, weight: Weight, colour: impl Into<Colour>) {
        let x = middle - self.width(text, weight, size) / 2.0;
        self.text(text, x, y, size, weight, colour);
    }

    /// Text is drawn last, so its shadow can go under all of it at once. What lies over earlier text
    /// asks for this first.
    pub fn flush(&mut self) {
        let runs = std::mem::take(&mut self.runs);
        if runs.is_empty() {
            return;
        }
        let (pw, ph) = (self.pixmap.width() as i32, self.pixmap.height() as i32);
        let mut placed = Vec::new();
        let mut lines = Vec::new();
        for r in &runs {
            let from = placed.len();
            self.art.fonts.place(&r.text, r.weight, r.size, r.x, r.spacing, &mut placed);
            lines.push((from..placed.len(), r));
        }
        let clip = self.clip.as_ref().map(|m| m.data());
        let each = |f: &mut dyn FnMut(usize, u32, &Run)| {
            for (range, run) in &lines {
                for (gx, glyph) in &placed[range.clone()] {
                    for row in 0..glyph.height as i32 {
                        let y = run.y as i32 + glyph.top + row;
                        if y < 0 || y >= ph {
                            continue;
                        }
                        for col in 0..glyph.width as i32 {
                            let x = gx + glyph.left + col;
                            let ink = glyph.ink[(row as usize) * glyph.width + col as usize];
                            if ink == 0 || x < 0 || x >= pw {
                                continue;
                            }
                            let at = (y * pw + x) as usize;
                            if clip.is_none_or(|c| c[at] > 0) {
                                f(at, ink as u32, run);
                            }
                        }
                    }
                }
            }
        };
        if runs.iter().any(|r| r.shadow) {
            let mut dark = vec![0u8; (pw * ph) as usize];
            each(&mut |at, ink, run| {
                if run.shadow {
                    dark[at] = dark[at].max(ink as u8);
                }
            });
            for (blur, down) in [(4.0, 0.0), (2.0, 1.0)] {
                let mut soft = dark.clone();
                blur_mask(&mut soft, pw as usize, ph as usize, blur * self.scale / 2.0);
                let shift = (down * self.scale).round() as usize * pw as usize;
                for (at, px) in self.pixmap.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate().skip(shift) {
                    let ink = soft[at - shift];
                    if ink > 0 {
                        blend(px, [0; 3], ink as u32);
                    }
                }
            }
        }
        let data = self.pixmap.data_mut();
        each(&mut |at, ink, run| {
            let a = (ink as f32 * run.colour.alpha + 0.5) as u32;
            blend(&mut data[at * 4..at * 4 + 4], run.colour.rgb.parts(), a);
        });
    }

    pub fn finish(mut self) -> Pixmap {
        self.flush();
        self.pixmap
    }
}

/// Height of capital letters and stems above the line text stands on, as a share of its size.
const ASCENT: f32 = 0.932;

/// Puts a colour over a pixel whose colour is already multiplied by its alpha.
fn blend(px: &mut [u8], rgb: [u8; 3], alpha: u32) {
    if alpha == 0 {
        return;
    }
    let keep = 255 - alpha.min(255);
    let over = |new: u32, old: u8| ((new * alpha + old as u32 * keep + 127) / 255).min(255) as u8;
    for i in 0..3 {
        px[i] = over(rgb[i] as u32, px[i]);
    }
    px[3] = over(255, px[3]);
}

/// Share of a soft edge that lies before `x`: 0 far left, 1 far right.
fn step(x: f32) -> f32 {
    // close fit to the normal distribution, good to 0.01
    1.0 / (1.0 + (-1.7 * x - 0.07 * x * x * x).exp())
}

/// Three quick passes come close to a true soft blur.
fn blur_mask(m: &mut [u8], w: usize, h: usize, sigma: f32) {
    let r = ((sigma * sigma * 4.0 + 1.0).sqrt() / 2.0).round().max(1.0) as usize;
    let mut line = vec![0u8; w.max(h)];
    let mut pass = |m: &mut [u8], start: usize, gap: usize, n: usize| {
        let mut sum = 0usize;
        for (i, v) in line[..n].iter_mut().enumerate() {
            *v = m[start + i * gap];
        }
        for v in &line[..r.min(n)] {
            sum += *v as usize;
        }
        for i in 0..n {
            if i + r < n {
                sum += line[i + r] as usize;
            }
            if i > r {
                sum -= line[i - r - 1] as usize;
            }
            m[start + i * gap] = (sum / (2 * r + 1)) as u8;
        }
    };
    for _ in 0..3 {
        for y in 0..h {
            pass(m, y * w, 1, w);
        }
        for x in 0..w {
            pass(m, x, w, h);
        }
    }
}

pub fn hsv(h: f32, s: f32, v: f32) -> Rgb {
    let (s, v) = (s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let f = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32
    };
    Rgb(f(5.0) << 16 | f(3.0) << 8 | f(1.0))
}

pub fn to_hsv(c: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = c.parts().map(|v| v as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, if max > 0.0 { d / max } else { 0.0 }, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_a_round_trip() {
        for c in [0x42c6eb, 0xf5a63c, 0xffffff, 0x000000, 0xff0000, 0x123456] {
            let (h, s, v) = to_hsv(Rgb(c));
            assert_eq!(hsv(h, s, v), Rgb(c));
        }
    }

    #[test]
    fn mixing_matches_the_mock_up() {
        // the paler "write" next to a sky blue "read"
        assert_eq!(Rgb(0x42c6eb).mix(Rgb(0xaea9c0), 0.62), Rgb(0x6bbbdb));
    }

    #[test]
    fn soft_edges_run_from_nothing_to_full() {
        assert!(step(-3.0) < 0.01 && step(3.0) > 0.99 && (step(0.0) - 0.5).abs() < 1e-6);
    }
}
