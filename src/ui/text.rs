// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Letters: measured and drawn from the bundled Ubuntu font. Text with letters it does not have,
//! such as Chinese or Arabic, is drawn by the system.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Weight {
    Light,
    Regular,
    Medium,
}

/// How to write a whole text in a font of the system. Sizes and widths are in pixels.
#[derive(Clone, Copy)]
pub struct System {
    /// Its width, and its ink from the start of the line.
    pub draw: fn(text: &str, medium: bool, size: f32) -> Option<(f32, Glyph)>,
    pub width: fn(text: &str, medium: bool, size: f32) -> Option<f32>,
}

/// One letter as a small grid of ink, 0 to 255.
pub struct Glyph {
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub height: usize,
    pub ink: Vec<u8>,
}

struct Font {
    face: Face<'static>,
    widths: [f32; 128],
    /// Spacing between two letters, looked up once.
    pairs: RefCell<HashMap<(u16, u16), f32>>,
}

pub struct Fonts {
    fonts: [Font; 3],
    glyphs: HashMap<(Weight, u16, u32, u8), Rc<Glyph>>,
    pub system: Option<System>,
    /// Texts drawn by the system.
    foreign: RefCell<HashMap<(String, bool, u32), Option<Foreign>>>,
    /// Widths of such texts.
    lengths: RefCell<HashMap<(String, bool), Option<f32>>>,
}

type Foreign = (f32, Rc<Glyph>);

/// Letters start on a quarter of a pixel, so spacing stays even.
const STEPS: f32 = 4.0;
/// Enough for every size on screen; cleared when the size of the dashboard changes a lot.
const MOST_GLYPHS: usize = 1500;
const MOST_FOREIGN: usize = 200;
const MOST_LENGTHS: usize = 1000;
/// Text is measured at this size, so its width does not depend on the screen.
const MEASURE: f32 = 64.0;

impl Fonts {
    pub fn new() -> Self {
        let load = |data: &'static [u8]| {
            let face = Face::parse(data, 0).expect("the bundled font is valid");
            let mut widths = [0.0; 128];
            for (i, w) in widths.iter_mut().enumerate() {
                *w = advance(&face, i as u8 as char);
            }
            Font { face, widths, pairs: RefCell::default() }
        };
        Fonts {
            fonts: [
                load(include_bytes!("../../assets/fonts/Ubuntu-Light.ttf")),
                load(include_bytes!("../../assets/fonts/Ubuntu-Regular.ttf")),
                load(include_bytes!("../../assets/fonts/Ubuntu-Medium.ttf")),
            ],
            glyphs: HashMap::new(),
            system: None,
            foreign: RefCell::default(),
            lengths: RefCell::default(),
        }
    }

    /// Has letters the bundled font does not have.
    fn is_foreign(&self, text: &str) -> bool {
        self.system.is_some() && !text.is_ascii() && text.chars().any(|c| !matches!(c, '↓' | '↑') && self.fonts[1].face.glyph_index(c).is_none())
    }

    fn by_system(&self, text: &str, weight: Weight, size: f32) -> Option<Foreign> {
        let medium = weight == Weight::Medium;
        let mut all = self.foreign.borrow_mut();
        if all.len() > MOST_FOREIGN {
            all.clear();
        }
        let draw = || self.system.and_then(|s| (s.draw)(text, medium, size)).map(|(w, g)| (w, Rc::new(g)));
        all.entry((text.into(), medium, size.to_bits())).or_insert_with(draw).clone()
    }

    /// For a font size of 1.
    fn system_width(&self, text: &str, weight: Weight) -> Option<f32> {
        let medium = weight == Weight::Medium;
        let mut all = self.lengths.borrow_mut();
        if all.len() > MOST_LENGTHS {
            all.clear();
        }
        let measure = || self.system.and_then(|s| (s.width)(text, medium, MEASURE)).map(|w| w / MEASURE);
        *all.entry((text.into(), medium)).or_insert_with(measure)
    }

    pub fn width(&self, text: &str, weight: Weight, size: f32) -> f32 {
        if self.is_foreign(text)
            && let Some(w) = self.system_width(text, weight)
        {
            return w * size;
        }
        let mut x = 0.0;
        self.walk(text, weight, |_, _, end| x = end);
        x * size
    }

    /// Calls `f` with each letter, its start and its end, for a font size of 1.
    fn walk(&self, text: &str, weight: Weight, mut f: impl FnMut(GlyphId, f32, f32)) {
        let font = &self.fonts[weight as usize];
        let mut x = 0.0;
        let mut last: Option<GlyphId> = None;
        for c in text.chars() {
            let id = glyph(&font.face, c);
            if let Some(last) = last {
                x += *font.pairs.borrow_mut().entry((last.0, id.0)).or_insert_with(|| kerning(&font.face, last, id));
            }
            let w = if c.is_ascii() { font.widths[c as usize] } else { advance(&font.face, c) };
            f(id, x, x + w);
            x += w;
            last = Some(id);
        }
    }

    /// Letters to draw at `size` pixels: (whole pixel position, letter). `x` may be a fraction.
    pub fn place(&mut self, text: &str, weight: Weight, size: f32, x: f32, spacing: f32, out: &mut Vec<(i32, Rc<Glyph>)>) {
        if self.is_foreign(text)
            && let Some((_, glyph)) = self.by_system(text, weight, size)
        {
            out.push((x.round() as i32, glyph));
            return;
        }
        let mut spots = Vec::with_capacity(text.len());
        let mut n = 0.0;
        self.walk(text, weight, |id, at, _| {
            spots.push((id, x + at * size + n * spacing));
            n += 1.0;
        });
        for (id, at) in spots {
            let snapped = (at * STEPS).round() / STEPS;
            let whole = snapped.floor();
            let step = ((snapped - whole) * STEPS) as u8;
            let key = (weight, id.0, size.to_bits(), step);
            if self.glyphs.len() > MOST_GLYPHS {
                self.glyphs.clear();
            }
            let face = &self.fonts[weight as usize].face;
            let glyph = self.glyphs.entry(key).or_insert_with(|| Rc::new(raster(face, id, size, step as f32 / STEPS)));
            if glyph.width > 0 {
                out.push((whole as i32, glyph.clone()));
            }
        }
    }

    /// Text in lines that are no wider than `room`, split between words.
    pub fn wrap(&self, text: &str, weight: Weight, size: f32, room: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split(' ') {
            match lines.last_mut() {
                Some(line) if self.width(&format!("{line} {word}"), weight, size) <= room => *line += &format!(" {word}"),
                _ => lines.push(word.into()),
            }
        }
        lines
    }

    /// Shortens text with "…" so it fits in `room`.
    pub fn fit(&self, text: &str, weight: Weight, size: f32, room: f32) -> String {
        if self.width(text, weight, size) <= room + 0.01 {
            return text.to_string();
        }
        let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        let short = |n: usize| text[..ends[n]].trim_end().to_string() + "…";
        // by halves, so a long name costs a few tries and not one for each letter
        let fits: Vec<usize> = (0..ends.len()).collect();
        let n = fits.partition_point(|n| self.width(&short(*n), weight, size) <= room);
        if n == 0 { String::new() } else { short(n - 1) }
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

/// The font has no arrows, so these two are drawn here, in a thousandth of the letter size.
const DOWN: GlyphId = GlyphId(0xfff0);
const UP: GlyphId = GlyphId(0xfff1);
const ARROW: [(i16, i16); 10] = [(212, 640), (288, 640), (288, 176), (408, 296), (460, 244), (250, 30), (40, 244), (92, 296), (212, 176), (212, 640)];

fn glyph(face: &Face, c: char) -> GlyphId {
    match c {
        '↓' => DOWN,
        '↑' => UP,
        _ => face.glyph_index(c).unwrap_or(GlyphId(0)),
    }
}

fn advance(face: &Face, c: char) -> f32 {
    let id = glyph(face, c);
    if id == DOWN || id == UP {
        return 0.5;
    }
    face.glyph_hor_advance(id).unwrap_or(0) as f32 / face.units_per_em() as f32
}

/// How much closer or further apart two letters stand, from the font's own table.
fn kerning(face: &Face, a: GlyphId, b: GlyphId) -> f32 {
    use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
    let Some(gpos) = face.tables().gpos else { return 0.0 };
    let kern = gpos.features.into_iter().filter(|f| f.tag == ttf_parser::Tag::from_bytes(b"kern"));
    let mut lookups: Vec<u16> = kern.flat_map(|f| f.lookup_indices).collect();
    lookups.sort_unstable();
    lookups.dedup();
    for lookup in lookups.into_iter().filter_map(|i| gpos.lookups.get(i)) {
        for table in lookup.subtables.into_iter::<PositioningSubtable>() {
            let PositioningSubtable::Pair(pair) = table else { continue };
            let Some(place) = pair.coverage().get(a) else { continue };
            let found = match pair {
                PairAdjustment::Format1 { sets, .. } => sets.get(place).and_then(|s| s.get(b)),
                PairAdjustment::Format2 { classes, matrix, .. } => matrix.get((classes.0.get(a), classes.1.get(b))),
            };
            if let Some((first, _)) = found {
                return first.x_advance as f32 / face.units_per_em() as f32;
            }
        }
    }
    0.0
}

/// Collects exact ink coverage: each line adds its share to the pixels it passes,
/// and a running sum along each row turns that into filled shapes.
struct Ink {
    width: usize,
    height: usize,
    sums: Vec<f32>,
    scale: f32,
    dx: f32,
    dy: f32,
    from: (f32, f32),
    start: (f32, f32),
}

impl Ink {
    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.scale + self.dx, self.dy - y * self.scale)
    }

    fn line(&mut self, to: (f32, f32)) {
        let from = std::mem::replace(&mut self.from, to);
        if from.1 == to.1 {
            return;
        }
        let (dir, (x0, y0), (x1, y1)) = if from.1 < to.1 { (1.0, from, to) } else { (-1.0, to, from) };
        let slope = (x1 - x0) / (y1 - y0);
        let mut x = x0;
        for row in y0.max(0.0) as usize..self.height.min(y1.ceil() as usize) {
            let dy = ((row + 1) as f32).min(y1) - (row as f32).max(y0);
            let next = x + slope * dy;
            let d = dy * dir;
            let (left, right) = if x < next { (x, next) } else { (next, x) };
            let first = left.floor();
            let last = right.ceil();
            let i = row * self.width + first as usize;
            if last as i32 <= first as i32 + 1 {
                let middle = 0.5 * (x + next) - first;
                self.sums[i] += d - d * middle;
                self.sums[i + 1] += d * middle;
            } else {
                let s = 1.0 / (right - left);
                let a = 1.0 - (left - first);
                let share = 0.5 * s * a * a;
                let end = right - last + 1.0;
                let end_share = 0.5 * s * end * end;
                let n = last as usize - first as usize;
                self.sums[i] += d * share;
                if n == 2 {
                    self.sums[i + 1] += d * (1.0 - share - end_share);
                } else {
                    let second = s * (1.5 - (left - first));
                    self.sums[i + 1] += d * (second - share);
                    for k in 2..n - 1 {
                        self.sums[i + k] += d * s;
                    }
                    let so_far = second + (n - 3) as f32 * s;
                    self.sums[i + n - 1] += d * (1.0 - so_far - end_share);
                }
                self.sums[i + n] += d * end_share;
            }
            x = next;
        }
    }
}

impl OutlineBuilder for Ink {
    fn move_to(&mut self, x: f32, y: f32) {
        self.from = self.point(x, y);
        self.start = self.from;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.line(self.point(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b, c) = (self.from, self.point(x1, y1), self.point(x, y));
        const N: usize = 6;
        for i in 1..=N {
            let t = i as f32 / N as f32;
            let u = 1.0 - t;
            let f = |a: f32, b: f32, c: f32| u * u * a + 2.0 * u * t * b + t * t * c;
            self.line(if i == N { c } else { (f(a.0, b.0, c.0), f(a.1, b.1, c.1)) });
        }
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, c, d) = (self.from, self.point(x1, y1), self.point(x2, y2), self.point(x, y));
        const N: usize = 8;
        for i in 1..=N {
            let t = i as f32 / N as f32;
            let u = 1.0 - t;
            let f = |a: f32, b: f32, c: f32, d: f32| u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d;
            self.line(if i == N { d } else { (f(a.0, b.0, c.0, d.0), f(a.1, b.1, c.1, d.1)) });
        }
    }
    fn close(&mut self) {
        self.line(self.start);
    }
}

fn raster(face: &Face, id: GlyphId, size: f32, shift: f32) -> Glyph {
    let empty = Glyph { left: 0, top: 0, width: 0, height: 0, ink: Vec::new() };
    let arrow = id == DOWN || id == UP;
    let whole = ttf_parser::Rect { x_min: 40, y_min: 30, x_max: 460, y_max: 640 };
    let Some(b) = face.glyph_bounding_box(id).or(arrow.then_some(whole)) else { return empty };
    let scale = size / if arrow { 1000.0 } else { face.units_per_em() as f32 };
    let left = (b.x_min as f32 * scale + shift).floor() - 1.0;
    let top = (b.y_max as f32 * scale).ceil() + 1.0;
    let width = (b.x_max as f32 * scale + shift - left).ceil() as usize + 3;
    let height = (top - b.y_min as f32 * scale).ceil() as usize + 1;
    let mut ink = Ink { width, height, sums: vec![0.0; width * height + 4], scale, dx: shift - left, dy: top, from: (0.0, 0.0), start: (0.0, 0.0) };
    if arrow {
        for (i, (x, y)) in ARROW.into_iter().enumerate() {
            let (x, y) = (x as f32, if id == UP { 670 - y } else { y } as f32);
            if i == 0 { ink.move_to(x, y) } else { ink.line_to(x, y) }
        }
    } else if face.outline_glyph(id, &mut ink).is_none() {
        return empty;
    }
    let mut out = Vec::with_capacity(width * height);
    for row in ink.sums[..width * height].chunks(width) {
        let mut sum = 0.0;
        out.extend(row.iter().map(|v| {
            sum += v;
            (sum.abs().min(1.0) * 255.0 + 0.5) as u8
        }));
    }
    Glyph { left: left as i32, top: -(top as i32), width, height, ink: out }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Widths measured in the mock-up in a browser.
    #[test]
    fn text_is_as_wide_as_in_the_mock_up() {
        let f = Fonts::new();
        for (text, weight, size, want) in [
            ("00:24", Weight::Light, 36.0, 90.1),
            ("Wednesday 30 December", Weight::Regular, 13.0, 149.6),
            ("CPU", Weight::Medium, 14.0, 27.5),
            ("Ethernet", Weight::Medium, 14.0, 57.9),
            ("Chrome 6.2 GB", Weight::Regular, 11.5, 77.5),
            ("Adds temperatures, top apps and space used", Weight::Regular, 12.0, 243.5),
            ("Tryhard", Weight::Regular, 13.5, 47.2),
        ] {
            let got = f.width(text, weight, size);
            assert!((got - want).abs() < 0.4, "{text}: {got}, mock-up {want}");
        }
    }

    #[test]
    fn both_arrows_have_ink() {
        let mut f = Fonts::new();
        let mut out = Vec::new();
        f.place("↓↑", Weight::Regular, 24.0, 0.0, 0.0, &mut out);
        assert_eq!(out.len(), 2);
        // the wide end is at the bottom of one and at the top of the other
        let half = |g: &Glyph| g.ink[..g.ink.len() / 2].iter().map(|v| *v as u32).sum::<u32>();
        assert!(half(&out[0].1) < half(&out[1].1));
        assert!(out.iter().all(|g| g.1.ink.contains(&255)));
    }

    #[test]
    fn letters_the_font_lacks_come_from_the_system() {
        let mut f = Fonts::new();
        f.system = Some(System {
            draw: |t, _, size| Some((t.chars().count() as f32 * size, Glyph { left: 0, top: 0, width: 1, height: 1, ink: vec![255] })),
            width: |t, _, size| Some(t.chars().count() as f32 * size),
        });
        assert_eq!(f.width("水曜日", Weight::Regular, 10.0), 30.0);
        assert_eq!(f.fit("水曜日水曜日", Weight::Regular, 10.0, 45.0), "水曜日…");
        let (own, mut out) = (Fonts::new().width("Мадрид, Zürich", Weight::Regular, 10.0), Vec::new());
        assert_eq!(f.width("Мадрид, Zürich", Weight::Regular, 10.0), own, "the bundled font has these");
        f.place("水曜日", Weight::Regular, 10.0, 3.4, 0.0, &mut out);
        assert_eq!((out.len(), out[0].0), (1, 3));
    }

    #[test]
    fn long_text_is_shortened() {
        let f = Fonts::new();
        let s = f.fit("A very long network name", Weight::Regular, 11.5, 60.0);
        assert!(s.ends_with('…') && f.width(&s, Weight::Regular, 11.5) <= 60.0, "{s}");
        assert_eq!(f.fit("Home", Weight::Regular, 11.5, 60.0), "Home");
    }

    #[test]
    fn a_letter_has_solid_ink_in_its_middle() {
        let mut f = Fonts::new();
        let mut out = Vec::new();
        f.place("I", Weight::Medium, 40.0, 0.0, 0.0, &mut out);
        let g = &out[0].1;
        assert_eq!(g.ink[g.width * (g.height / 2) + g.width / 2], 255);
        assert_eq!(g.ink[0], 0);
    }
}
