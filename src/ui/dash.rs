//! Lays out and draws the dashboard. Every size and distance comes from `docs/mockup/index.html`.

use super::canvas::*;
use super::icons::Icon;
use super::text::Weight::{self, *};
use super::widgets::{Action, Role, Widget};
use crate::model::*;
use crate::readings::{self as r, Limits, Readings, Temperature};
use tiny_skia::Pixmap;

pub const WIDTH: f32 = 264.0;
const LEFT: f32 = 16.0;
const RIGHT: f32 = 248.0;
/// Where labels, bars and details start when there is an icon.
const INSET: f32 = 47.0;
const OFF: Colour = Colour { rgb: Rgb(0xffffff), alpha: 0.11 };
const SMALL: f32 = 11.5;

/// Text explained while the pointer is over an area.
pub struct Hint {
    pub area: Area,
    pub text: String,
}

pub struct Picture {
    pub pixmap: Pixmap,
    pub hints: Vec<Hint>,
    /// Each section in words, for screen readers.
    pub words: Vec<Widget>,
}

pub fn draw(art: &mut Art, s: &Settings, now: &Readings, scale: f32) -> Picture {
    // the height is only known after the layout, so the first round draws nothing
    let mut measure = Dash { c: None, s, now, hints: Vec::new(), words: Vec::new(), look: s.look() };
    let h = measure.rows();
    let mut canvas = Canvas::new(art, WIDTH, h, scale);
    canvas.text_shadow = s.clear > 50;
    canvas.fill(Area::new(0.0, 0.0, WIDTH, h), 18.0, s.look().panel.alpha(1.0 - s.clear as f32 / 100.0));
    let mut dash = Dash { c: Some(canvas), s, now, hints: Vec::new(), words: Vec::new(), look: s.look() };
    dash.rows();
    let Dash { c, hints, words, .. } = dash;
    Picture { pixmap: c.expect("set above").finish(), hints, words }
}

struct Dash<'a> {
    /// Nothing while only measuring.
    c: Option<Canvas<'a>>,
    s: &'a Settings,
    now: &'a Readings,
    hints: Vec<Hint>,
    words: Vec<Widget>,
    look: Look,
}

/// One detail in the lines under a bar.
enum Cell {
    Text(String, &'static str),
    Temp(Temperature),
    /// Percent full, with a small bar.
    Full(f32),
    Address(Icon, String, &'static str),
}

const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

enum Figure {
    None,
    Text(String),
    /// Two speeds: a word or arrow and a number each.
    Two(&'static str, f32, &'static str, f32),
}

impl Cell {
    fn words(&self) -> String {
        match self {
            Cell::Text(t, "") => t.clone(),
            Cell::Text(t, tip) => format!("{t} ({tip})"),
            Cell::Temp(t) => format!("{} {}", degrees(t), t.word()),
            Cell::Full(v) => format!("{} full", percent(*v)),
            Cell::Address(_, v, kind) => format!("{kind} {v}"),
        }
    }
}

impl Figure {
    fn words(&self) -> Option<String> {
        match self {
            Figure::None => None,
            Figure::Text(t) => Some(t.clone()),
            Figure::Two(a, x, b, y) => {
                let name = |s: &'static str| match s {
                    "↓" => "down",
                    "↑" => "up",
                    s => s,
                };
                Some(format!("{} {}, {} {} megabytes a second", name(a), r::speed(*x), name(b), r::speed(*y)))
            }
        }
    }
}

struct Row {
    section: Section,
    icon: Icon,
    name: String,
    figure: Figure,
    percent: Option<f32>,
    graph: &'static str,
    cells: Vec<Option<Cell>>,
}

/// Where text of this size goes in a line of this height.
fn text_top(y: f32, line: f32, size: f32) -> f32 {
    let h = (size * 0.932).round() + (size * 0.189).round();
    y + ((line - h) / 2.0).floor()
}

fn percent(v: f32) -> String {
    format!("{}%", v.round())
}

impl<'a> Dash<'a> {
    fn on(&self, s: Section, d: u8) -> bool {
        self.s.shows(s, d)
    }

    /// Draws everything and returns the height.
    fn rows(&mut self) -> f32 {
        let muted = self.look.muted;
        let mut y = 14.0;
        let mut gap = 0.0;
        let clock = self.s.has(Section::Clock);
        let weather_now = self.on(Section::Weather, part::NOW) || self.on(Section::Weather, part::TOWN);
        let days = self.on(Section::Weather, part::DAYS);
        // a short weather line fits beside the clock
        let beside = weather_now && !days && clock && !self.on(Section::Clock, part::ZONE);
        if clock {
            let top = y;
            y = self.clock(y, beside);
            gap = 12.0;
            let mut words = self.clock_words();
            if beside {
                words.extend(self.weather_words());
            }
            self.say(Section::Clock, top, y, words);
        }
        if (weather_now || days) && !beside {
            let top = y + gap;
            y = self.weather(top, weather_now, days);
            gap = 12.0;
            let words = self.weather_words();
            self.say(Section::Weather, top, y, words);
        }
        let rows = self.hardware();
        let last_graph = rows.iter().rev().find(|r| self.on(r.section, part::GRAPH)).map(|r| r.section);
        let any = gap > 0.0 || !rows.is_empty();
        for row in rows {
            y = self.row(y + 12.0, row, last_graph);
        }
        if !any {
            let lines = ["Everything is hidden.", "Right-click to show something."];
            for (i, line) in lines.iter().enumerate() {
                self.text(line, LEFT, text_top(y + i as f32 * 17.0, 17.0, 13.0), 13.0, Regular, muted);
            }
            y += 34.0;
        }
        y + 12.0
    }

    fn text(&mut self, t: &str, x: f32, y: f32, size: f32, w: Weight, colour: impl Into<Colour>) {
        if let Some(c) = &mut self.c {
            c.text(t, x, y, size, w, colour);
        }
    }

    fn right(&mut self, t: &str, right: f32, y: f32, size: f32, w: Weight, colour: impl Into<Colour>) {
        if let Some(c) = &mut self.c {
            c.text_right(t, right, y, size, w, colour);
        }
    }

    fn hint(&mut self, area: Area, text: impl Into<String>) {
        if self.c.is_some() {
            self.hints.push(Hint { area, text: text.into() });
        }
    }

    fn say(&mut self, s: Section, top: f32, bottom: f32, words: Vec<String>) {
        if self.c.is_some() {
            let area = Area::new(LEFT, top, RIGHT - LEFT, bottom - top);
            self.words.push(Widget::new(Action::Section(s), Role::Text, words.join(", "), area));
        }
    }

    fn clock_words(&self) -> Vec<String> {
        let now = &self.now.clock;
        let mut w = Vec::new();
        if self.on(Section::Clock, part::TIME) {
            w.push(format!("{:02}:{:02}", now.hour, now.minute));
        }
        if self.on(Section::Clock, part::DATE) {
            w.push(now.date.clone());
        }
        if self.on(Section::Clock, part::ZONE)
            && let (Some(z), Some((h, m))) = (&self.s.zone, now.second)
        {
            w.push(format!("{} {h:02}:{m:02}", z.city));
        }
        w
    }

    fn weather_words(&self) -> Vec<String> {
        let mut w = vec![format!("Weather: {}", self.town())];
        if let Some(now) = &self.now.weather {
            w.push(format!("{}° {}", now.now, now.sky.word()));
            if self.on(Section::Weather, part::DAYS) {
                w.extend(now.days.iter().map(|d| format!("{} {}, {}° to {}°", DAYS[d.weekday as usize % 7], d.sky.word(), d.low, d.high)));
            }
        }
        w
    }

    fn clock(&mut self, y: f32, beside: bool) -> f32 {
        let (text, muted) = (self.look.text, self.look.muted);
        let zone = self.on(Section::Clock, part::ZONE);
        let sky_h = if beside { self.sky_height() } else { 0.0 };
        let time = self.on(Section::Clock, part::TIME);
        let h = f32::max(if time { 36.0 } else { 0.0 }, if zone { 36.4 } else { sky_h });
        let now = &self.now.clock;
        if time {
            self.text(&format!("{:02}:{:02}", now.hour, now.minute), LEFT, text_top(y + h - 36.0, 36.0, 36.0), 36.0, Light, text);
        }
        if beside && let Some(c) = &self.c {
            let w = self.sky_width(c);
            self.sky(RIGHT - w, y + h - sky_h);
        }
        if zone {
            let (city, at) = match (&self.s.zone, now.second) {
                (Some(z), Some((h, m))) => (z.city.as_str(), format!("{h:02}:{m:02}")),
                _ => ("second time zone", "choose a city".to_string()),
            };
            let top = y + h - 36.4;
            let city = self.fit(city, 12.0, 120.0);
            self.right(&city, RIGHT, text_top(top, 15.6, 12.0), 12.0, Regular, muted);
            if self.s.zone.is_some() {
                self.right(&at, RIGHT, text_top(top + 15.6, 20.8, 16.0), 16.0, Medium, text);
            } else {
                self.right(&at, RIGHT, text_top(top + 15.6, 20.8, 12.0), 12.0, Regular, muted);
            }
        }
        if !self.on(Section::Clock, part::DATE) {
            return y + h;
        }
        let gap = if h > 0.0 { 3.0 } else { 0.0 };
        let date = now.date.clone();
        self.text(&date, LEFT, text_top(y + h + gap, 16.9, 13.0), 13.0, Regular, muted);
        y + h + gap + 16.9
    }

    fn fit(&self, t: &str, size: f32, room: f32) -> String {
        self.c.as_ref().map_or(String::new(), |c| c.art.fonts.fit(t, Regular, size, room))
    }

    fn town(&self) -> String {
        self.s.town.as_ref().map_or("choose a town".into(), |t| t.name.split(',').next().unwrap_or_default().to_string())
    }

    fn sky_height(&self) -> f32 {
        let n = if self.on(Section::Weather, part::NOW) { 26.0 } else { 0.0 };
        n + if self.on(Section::Weather, part::TOWN) { 14.3 } else { 0.0 }
    }

    fn degrees(&self) -> String {
        self.now.weather.as_ref().map_or("--".into(), |w| format!("{}°", w.now))
    }

    fn sky_width(&self, c: &Canvas) -> f32 {
        let a = if self.on(Section::Weather, part::NOW) { 34.0 + c.width(&self.degrees(), Medium, 21.0) } else { 0.0 };
        let b = if self.on(Section::Weather, part::TOWN) { c.width(&self.town(), Regular, 11.0) } else { 0.0 };
        a.max(b)
    }

    /// Weather now and the town, at its left top corner.
    fn sky(&mut self, x: f32, mut y: f32) {
        let (text, muted) = (self.look.text, self.look.muted);
        if self.on(Section::Weather, part::NOW) {
            let icon = self.now.weather.as_ref().map_or(Icon::Cloud, |w| w.sky.icon());
            let dim = if self.now.weather.is_some() { 1.0 } else { 0.35 };
            if let Some(c) = &mut self.c {
                c.icon(icon, x, y, 26.0, text.alpha(dim));
            }
            let t = self.degrees();
            self.text(&t, x + 34.0, text_top(y + 2.5, 21.0, 21.0), 21.0, Medium, text);
            y += 26.0;
        }
        if self.on(Section::Weather, part::TOWN) {
            let town = self.fit(&self.town(), 11.0, 100.0);
            self.text(&town, x, text_top(y, 14.3, 11.0), 11.0, Regular, muted);
        }
    }

    fn weather(&mut self, y: f32, now: bool, days: bool) -> f32 {
        let (text, muted) = (self.look.text, self.look.muted);
        let h = if days { 55.9 } else { self.sky_height() };
        if now {
            self.sky(LEFT, y + h - self.sky_height());
        }
        if days {
            let (share, first) = if now { (220.0 / 4.5, LEFT + 220.0 / 3.0 + 4.0) } else { (224.0 / 3.0, LEFT) };
            let list = self.now.weather.as_ref().map(|w| w.days.clone()).unwrap_or_default();
            for i in 0..3 {
                let middle = first + share / 2.0 + i as f32 * (share + 4.0);
                let day = list.get(i);
                let name = day.map_or("-", |d| DAYS[d.weekday as usize % 7]);
                let range = day.map_or("- -".into(), |d| format!("{}° {}°", d.high, d.low));
                let Some(c) = &mut self.c else { continue };
                c.text_middle(name, middle, text_top(y, 14.3, 11.0), 11.0, Regular, muted);
                c.icon(day.map_or(Icon::Cloud, |d| d.sky.icon()), middle - 11.0, y + 16.3, 22.0, text.alpha(if day.is_some() { 1.0 } else { 0.35 }));
                c.text_middle(&range, middle, y + 41.3, 12.0, Medium, text);
            }
        }
        y + h
    }

    fn hardware(&self) -> Vec<Row> {
        let n = self.now;
        let top = |t: &Option<r::TopApp>, tip| t.as_ref().map(|(name, use_)| Cell::Text(format!("{name} {use_}"), tip));
        let mut rows = Vec::new();
        for section in n.sections().into_iter().filter(|s| s.is_hardware() && self.s.has(*s)) {
            let (mut icon, mut name) = (section.icon(), section.title());
            let (figure, percent, graph, cells) = match section {
                Section::Cpu => (
                    n.cpu.ghz.map_or(Figure::None, |v| Figure::Text(format!("{v:.1} GHz"))),
                    n.cpu.used,
                    "CPU use",
                    vec![
                        n.cpu.temperature.map(Cell::Temp),
                        top(&n.cpu.top, "Using the most CPU now"),
                        n.cpu.cores.map(|v| Cell::Text(format!("{v} {}", if v == 1 { "core" } else { "cores" }), "")),
                        n.cpu.busiest.map(|v| Cell::Text(format!("busiest core {}", self::percent(v)), "")),
                    ],
                ),
                Section::Ram => (
                    n.ram.used.map_or(Figure::None, |_| Figure::Text(format!("{} of {} GB", r::gigabytes(n.ram.used_gb), r::gigabytes(n.ram.total_gb)))),
                    n.ram.used,
                    "RAM use",
                    vec![
                        n.ram.used.map(|_| Cell::Text(format!("{} GB free", r::gigabytes(n.ram.free_gb)), "")),
                        top(&n.ram.top, "Using the most RAM now"),
                        n.ram.kind.clone().map(|v| Cell::Text(v, "")),
                        n.ram.slots.clone().map(|v| Cell::Text(v, "")),
                    ],
                ),
                Section::Gpu => (
                    match (n.gpu.memory_gb, n.gpu.total_gb) {
                        (Some(a), Some(b)) => Figure::Text(format!("{} of {} GB", r::gigabytes(a), r::gigabytes(b))),
                        (Some(a), None) => Figure::Text(format!("{} GB", r::gigabytes(a))),
                        _ => Figure::None,
                    },
                    n.gpu.used,
                    "GPU use",
                    vec![
                        n.gpu.temperature.map(Cell::Temp),
                        top(&n.gpu.top, "Using the most GPU now"),
                        n.gpu.name.clone().map(|v| Cell::Text(v, "")),
                        n.gpu.ghz.map(|v| {
                            // a resting card runs very slowly
                            Cell::Text(if v < 0.095 { format!("{:.0} MHz", v * 1000.0) } else { format!("{v:.1} GHz") }, "")
                        }),
                    ],
                ),
                Section::Drive(letter) => {
                    let Some(d) = n.drives.iter().find(|d| d.letter == letter) else { continue };
                    name = format!("{letter}:");
                    (
                        match (d.read, d.write) {
                            (Some(a), Some(b)) => Figure::Two("read", a, "write", b),
                            _ => Figure::None,
                        },
                        d.active,
                        "Read and write speed",
                        vec![
                            d.temperature.map(Cell::Temp),
                            d.full().map(Cell::Full),
                            d.full().map(|_| Cell::Text(format!("{} free", r::space(d.free)), "")),
                            d.full().map(|_| Cell::Text(format!("{} in total", r::space(d.size)), "")),
                        ],
                    )
                }
                Section::Net => {
                    (icon, name) = (n.net.link.icon(), n.net.link.title().into());
                    (
                        match (n.net.down, n.net.up) {
                            (Some(a), Some(b)) => Figure::Two("↓", a, "↑", b),
                            _ => Figure::None,
                        },
                        n.net.share(),
                        "Download and upload",
                        vec![
                            n.net.name.clone().map(|v| Cell::Text(v, "Network name")),
                            n.net
                                .speed
                                .filter(|v| *v > 0)
                                .map(|v| Cell::Text(format!("{} link", r::link(v)), "The number and bar show how much of this is in use")),
                            n.net.private_ip.clone().map(|v| Cell::Address(Icon::Home, v, "Private IP")),
                            n.net.public_ip.clone().map(|v| Cell::Address(Icon::Net, v, "Public IP")),
                        ],
                    )
                }
                _ => continue,
            };
            rows.push(Row { section, icon, name, figure, percent, graph, cells });
        }
        rows
    }

    fn row(&mut self, y: f32, row: Row, last_graph: Option<Section>) -> f32 {
        let s = row.section;
        let (text, muted) = (self.look.text, self.look.muted);
        let hot = row.percent.is_some_and(|v| v.round() >= 90.0);
        let colour = self.s.level(s, row.percent.unwrap_or(0.0));
        let icon = self.on(s, part::ICON);
        let x = if icon { INSET } else { LEFT };
        if icon && let Some(c) = &mut self.c {
            c.icon(row.icon, LEFT, y + 1.0, 22.0, colour);
        }
        let mut end = RIGHT;
        if self.on(s, part::NUMBER)
            && let (Some(v), Some(c)) = (row.percent, &mut self.c)
        {
            end = c.text_right(&percent(v), RIGHT, y + 1.0, 14.0, Medium, if hot { HOT } else { text }) - 9.0;
        }
        if let Some(c) = &mut self.c {
            c.text(&row.name, x, y + 1.0, 14.0, Medium, text);
        }
        if self.on(s, part::FIGURE)
            && let Some(c) = &self.c
        {
            let from = x + c.width(&row.name, Medium, 14.0);
            self.figure(&row.figure, from, y + 3.0, end, colour, s == Section::Net);
        }
        let mut bottom = y + 18.2;
        if self.on(s, part::BAR) {
            self.bar(Area::new(x, bottom + 5.0, RIGHT - x, 7.0), row.percent.unwrap_or(0.0), colour);
            bottom += 12.0;
        }
        if self.on(s, part::GRAPH) {
            self.graph(x, bottom + 6.0, s, row.graph, colour, last_graph == Some(s));
            bottom += 28.0;
        }
        let mut words = vec![row.name.clone()];
        words.extend(row.percent.filter(|_| self.on(s, part::NUMBER)).map(percent));
        if self.on(s, part::FIGURE) {
            words.extend(row.figure.words());
        }
        // details fill two to a line, so hiding one closes the gap
        let on: Vec<Cell> = row.cells.into_iter().zip(part::FIRST..).filter_map(|(cell, d)| cell.filter(|_| self.on(s, d))).collect();
        words.extend(on.iter().map(Cell::words));
        for pair in on.chunks(2) {
            self.cells(pair, x, bottom + 3.0, if hot { HOT } else { colour }, muted);
            bottom += 19.0;
        }
        let bottom = bottom.max(if icon { y + 23.0 } else { 0.0 });
        self.say(s, y, bottom, words);
        bottom
    }

    fn figure(&mut self, f: &Figure, from: f32, y: f32, end: f32, colour: Rgb, arrows: bool) {
        let (text, muted) = (self.look.text, self.look.muted);
        let Some(c) = &mut self.c else { return };
        match f {
            Figure::None => {}
            Figure::Text(t) => {
                let t = c.art.fonts.fit(t, Regular, SMALL, end - from - 6.0);
                c.text(&t, from + 6.0, y, SMALL, Regular, muted);
            }
            Figure::Two(a, x1, b, x2) => {
                const TIGHT: f32 = -0.1;
                let space = c.width(" ", Regular, SMALL) + TIGHT + if arrows { -2.0 } else { 0.0 };
                let mut x = from + 5.0;
                x = c.text_spaced(a, x, y, SMALL, Regular, colour, TIGHT) + space;
                x = c.text_spaced(&r::speed(*x1), x, y, SMALL, Medium, text, TIGHT) + 5.0;
                x = c.text_spaced(b, x, y, SMALL, Regular, colour.mix(muted, 0.62), TIGHT) + space;
                x = c.text_spaced(&r::speed(*x2), x, y, SMALL, Medium, text, TIGHT);
                if x1.min(*x2) < 1e4 && x + c.width(" MB/s", Regular, SMALL) <= end + 9.0 {
                    c.text_spaced(" MB/s", x, y, SMALL, Regular, muted, TIGHT);
                }
            }
        }
    }

    fn bar(&mut self, a: Area, v: f32, colour: Rgb) {
        let Some(c) = &mut self.c else { return };
        c.fill(a, 4.0, OFF);
        c.fill(Area::new(a.x + 2.0, a.y, a.w - 4.0, 1.0), 0.0, Rgb(0).alpha(0.22));
        let used = Area { w: (a.w * v.clamp(0.0, 100.0) / 100.0).max(7.0), ..a };
        c.glow(used, 4.0, 9.0, 0.0, colour.alpha(0.45));
        c.fill_across(used, 4.0, colour.alpha(0.45), colour.into());
        // the tip follows the whole pixels of the bar
        let tip = (((used.x + used.w) * c.scale).round() / c.scale, (used.y * c.scale).round() / c.scale);
        c.circle(tip.0 - 3.5, tip.1 + 3.5, 2.5, Rgb(0xffffff).alpha(0.9));
    }

    fn graph(&mut self, x: f32, y: f32, s: Section, name: &str, colour: Rgb, last: bool) {
        let (muted, span) = (self.look.muted, self.s.span);
        let history = &self.now.history;
        let speeds = matches!(s, Section::Drive(_) | Section::Net);
        let peak = history.peak(s, span);
        let label = if speeds { format!("{} MB/s", r::speed(peak)) } else { "100%".into() };
        let mut tip = format!("{name}, last {}", span.long());
        if speeds {
            tip += &format!(", highest {label}");
        }
        self.hint(Area::new(x, y, RIGHT - x, 22.0), tip);
        let Some(c) = &mut self.c else { return };
        let w = RIGHT - 56.0 - x;
        // dashes on the top edge, a line on the bottom one
        let mut at = x;
        while at < x + w {
            c.fill(Area::new(at, y, 3.0_f32.min(x + w - at), 1.0), 0.0, OFF);
            at += 5.0;
        }
        c.fill(Area::new(x, y + 21.0, w, 1.0), 0.0, OFF);
        let top = if speeds { peak / 0.96 } else { 100.0 };
        let lines = if speeds { 2 } else { 1 };
        for i in 0..lines {
            let line = self.now.history.line(s, i == 1, span);
            let step = w / (r::POINTS - 1) as f32;
            let first = r::POINTS - line.len();
            let height = |v: &f32| if top > 0.0 { y + 21.0 - (v / top).clamp(0.0, 1.0) * 20.0 } else { y + 21.0 };
            let points: Vec<(f32, f32)> = line.iter().enumerate().map(|(n, v)| (x + (first + n) as f32 * step, height(v))).collect();
            match i {
                0 => c.curve(&points, colour.into(), 1.5, None, Some(y + 21.0)),
                _ => c.curve(&points, colour.alpha(0.55), 1.5, Some([3.0, 2.0]), None),
            }
        }
        c.text_right(&label, RIGHT, y - 1.0, 9.5, Regular, muted);
        // the range is written once, beside the last graph
        if last {
            c.text_right(span.short(), RIGHT, y + 11.0, 9.5, Regular, muted);
        }
    }

    fn cells(&mut self, pair: &[Cell], x: f32, y: f32, colour: Rgb, muted: Rgb) {
        let room = RIGHT - x - if pair.len() > 1 { 10.0 } else { 0.0 };
        let (mut first, second) = (self.cell_width(&pair[0], room), pair.get(1).map_or(0.0, |c| self.cell_width(c, room)));
        if first + second > room {
            // the longer one is shortened
            first = first.min((room - second).max(room / 2.0));
        }
        self.cell(&pair[0], x, first, y, colour, muted);
        if let Some(c) = pair.get(1) {
            let w = second.min(room - first);
            self.cell(c, RIGHT - w, w, y, colour, muted);
        }
    }

    fn cell_width(&self, cell: &Cell, most: f32) -> f32 {
        let Some(c) = &self.c else { return 0.0 };
        let w = match cell {
            Cell::Text(t, _) => c.width(t, Regular, SMALL),
            Cell::Temp(t) => 12.0 + c.width(&degrees(t), Medium, SMALL) + c.width(&format!(" {}", t.word()), Regular, SMALL),
            Cell::Full(v) => 53.0 + c.width(&format!("{} full", percent(*v)), Regular, SMALL).max(27.0),
            Cell::Address(_, t, _) => 15.0 + c.width(t, Regular, 11.0),
        };
        w.min(most)
    }

    fn cell(&mut self, cell: &Cell, x: f32, w: f32, y: f32, colour: Rgb, muted: Rgb) {
        let text = self.look.text;
        let area = Area::new(x, y, w, 16.0);
        match cell {
            Cell::Text(t, tip) => {
                let short = self.fit(t, SMALL, w);
                self.text(&short, x, y + 0.5, SMALL, Regular, muted);
                if short != *t {
                    self.hint(area, t.clone());
                } else if !tip.is_empty() {
                    self.hint(area, *tip);
                }
            }
            Cell::Temp(t) => {
                let word = t.word();
                let dot = Rgb(match word {
                    "healthy" => 0x46dc6e,
                    "warm" => 0xffb340,
                    _ => 0xff4d6a,
                });
                let Some(c) = &mut self.c else { return };
                c.circle(x + 3.5, y + 8.0, 3.5, dot);
                let at = c.text(&degrees(t), x + 12.0, y + 0.5, SMALL, Medium, text);
                c.text(&format!(" {word}"), at, y + 0.5, SMALL, Regular, if word == "healthy" { muted } else { dot });
                let Limits { warm, hot } = t.limits;
                self.hint(area, format!("Healthy below {warm}°, too hot from {hot}°"));
            }
            Cell::Full(v) => {
                let red = v.round() >= 90.0;
                let bar = if red { HOT } else { colour };
                let Some(c) = &mut self.c else { return };
                let t = format!("{} full", percent(*v));
                let start = c.text_right(&t, x + w, y + 0.5, SMALL, Regular, if red { HOT } else { muted });
                let left = start.min(x + w - 27.0) - 53.0;
                c.fill(Area::new(left, y + 6.0, 48.0, 4.0), 2.0, OFF);
                if v.round() >= 1.0 {
                    c.fill(Area::new(left, y + 6.0, (48.0 * v / 100.0).clamp(4.0, 48.0), 4.0), 2.0, bar);
                }
                self.hint(area, "Space used");
            }
            Cell::Address(icon, t, tip) => {
                let short = self.c.as_ref().map(|c| c.art.fonts.fit(t, Regular, 11.0, w - 15.0)).unwrap_or_default();
                let Some(c) = &mut self.c else { return };
                c.icon_with(*icon, x, y + 2.3, 11.0, colour.into(), Some(2.0), 0.0);
                c.text(&short, x + 15.0, y + 1.8, 11.0, Regular, muted);
                self.hint(area, if short == *t { tip.to_string() } else { t.clone() });
            }
        }
    }
}

fn degrees(t: &Temperature) -> String {
    format!("{}°", t.celsius.round())
}
