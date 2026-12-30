// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Lays out and draws the dashboard. Every size and distance comes from `docs/mockup/index.html`.

use super::canvas::*;
use super::icons::Icon;
use super::text::Weight::{self, *};
use super::widgets::{Action, Role, Widget};
use crate::model::*;
use crate::readings::{self as r, Level, Limits, Readings, State, Temperature};
use tiny_skia::Pixmap;

pub const WIDTH: f32 = 264.0;
const LEFT: f32 = 16.0;
const RIGHT: f32 = 248.0;
/// Where labels, bars and details start when there is an icon.
const INSET: f32 = 47.0;
const OFF: Colour = Colour { rgb: Rgb(0xffffff), alpha: 0.11 };
const SMALL: f32 = 11.5;
/// Warnings look the same in every theme.
const WARM: Rgb = Rgb(0xffb340);
/// Heat has a red of its own, and shows in other places than high use: under the icon, and around
/// the section when it is Fried.
const HEAT: Rgb = Rgb(0xff4a36);
/// Text on a label filled with it.
const ON_LABEL: Rgb = Rgb(0x1a0d12);
/// The width and height of that label, for the longest "100°" and "Fried".
const LABEL: (f32, f32) = (31.0, 26.0);

/// Said about the small hat in the corner.
const HAT: &str = "Tinfoil hat is on: CyberDash sends nothing over the network";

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

/// The height at normal size. Lays everything out without drawing.
pub fn height(s: &Settings, now: &Readings) -> f32 {
    Dash { c: None, s, now, swell: 1.0, hints: Vec::new(), words: Vec::new(), look: s.look() }.rows()
}

/// `swell` is how bright the alarm around a hot section is; 1 is its steady light.
pub fn draw(art: &mut Art, s: &Settings, now: &Readings, scale: f32, swell: f32) -> Picture {
    let h = height(s, now);
    let mut canvas = Canvas::new(art, WIDTH, h, scale);
    canvas.text_shadow = s.clear > 50;
    canvas.fill(Area::new(0.0, 0.0, WIDTH, h), 18.0, s.look().panel.alpha(1.0 - s.clear as f32 / 100.0));
    let mut dash = Dash { c: Some(canvas), s, now, swell, hints: Vec::new(), words: Vec::new(), look: s.look() };
    dash.rows();
    let Dash { c, hints, words, .. } = dash;
    Picture { pixmap: c.expect("set above").finish(), hints, words }
}

struct Dash<'a> {
    /// Nothing while only measuring.
    c: Option<Canvas<'a>>,
    swell: f32,
    s: &'a Settings,
    now: &'a Readings,
    hints: Vec<Hint>,
    words: Vec<Widget>,
    look: Look,
}

/// One detail in the lines under a bar.
#[derive(Clone)]
enum Cell {
    Text(String, &'static str),
    /// An app and what it uses. The name is shortened before the figure.
    App(String, String, &'static str),
    /// How busy a drive is, with a small bar in its own colour. Never red: busy is normal.
    Active(f32, Rgb),
    Address(Icon, String, &'static str),
    /// The internet speed that counts as 100%, and what to say about it.
    Internet([u32; 2], String),
    Busiest(f32),
    /// Keeps its place free.
    Empty,
}

#[derive(Clone)]
enum Figure {
    None,
    Text(String),
    /// A drive that is not asked: no number and no bar.
    Paused,
    /// Something is wrong; shown even when the live figure is hidden.
    Alert(&'static str),
    /// Two speeds: a word or arrow and a number each.
    Two(&'static str, f32, &'static str, f32),
}

impl Cell {
    fn words(&self) -> String {
        match self {
            Cell::Text(t, _) => t.clone(),
            Cell::App(name, uses, tip) => format!("{}: {name} {uses}", tip.to_lowercase()),
            Cell::Active(v, _) => format!("{} active", percent(*v)),
            Cell::Address(_, v, kind) => format!("{kind} {v}"),
            Cell::Internet([down, up], _) => format!("internet speed {down} down, {up} up, in megabits a second"),
            Cell::Busiest(v) => format!("busiest core {}", percent(*v)),
            Cell::Empty => String::new(),
        }
    }
}

impl Figure {
    fn words(&self) -> Option<String> {
        match self {
            Figure::None => None,
            Figure::Paused => Some("paused".into()),
            Figure::Text(t) => Some(t.clone()),
            Figure::Alert(t) => Some(t.to_string()),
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

impl Figure {
    /// About how much room it takes, without the unit that may be left out.
    fn width(&self, c: &Canvas) -> f32 {
        let one = |t: &str| c.width(t, Regular, SMALL);
        match self {
            Figure::None => 0.0,
            Figure::Paused => one("paused"),
            Figure::Text(t) => one(t),
            Figure::Alert(t) => c.width(t, Medium, SMALL),
            Figure::Two(a, x, b, y) => one(&format!("{a} {} {b} {}", r::speed(*x), r::speed(*y))) + 10.0,
        }
    }
}

#[derive(Clone)]
struct Row {
    section: Section,
    icon: Icon,
    /// Said when pointing at the icon.
    about: String,
    name: String,
    figure: Figure,
    percent: Option<f32>,
    /// What the percentage is a share of, when that needs saying.
    share: String,
    /// Said in the place of the percentage, whether it is a warning, and what it means.
    note: Option<(&'static str, bool, &'static str)>,
    /// Not every section has something that can be full.
    bar: bool,
    /// Empty when there is nothing to draw one from.
    graph: &'static str,
    /// Goes under the icon.
    temperature: Option<Temperature>,
    cells: Vec<Option<Cell>>,
}

/// Where text of this size goes in a line of this height.
fn text_top(y: f32, line: f32, size: f32) -> f32 {
    let h = (size * 0.932).round() + (size * 0.189).round();
    y + ((line - h) / 2.0).floor()
}

/// The top of text of this size when its letters stand on this line.
fn on_line(line: f32, size: f32) -> f32 {
    line - (size * 0.932).round()
}

/// Where the weather of the second time zone starts, at the right edge, and whether the degrees,
/// this wide, fit beside the icon. The time goes before it and must not pass `left`: with a long way
/// of writing the time there may be room for the icon only, or for nothing.
fn there_place(left: f32, time: f32, degrees: f32) -> Option<(f32, bool)> {
    let whole = RIGHT - degrees - 16.0;
    let icon = RIGHT - 13.0;
    if whole - 7.0 - time > left { Some((whole, true)) } else { (icon - 7.0 - time > left).then_some((icon, false)) }
}

/// Where the name of the city starts: right above its time, and further left only when it is too
/// long for the room before the hours at the right edge, this wide.
fn city_place(time: f32, city: f32, hours: f32) -> f32 {
    time.min(RIGHT - hours - 6.0 - city)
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
        if self.s.hat {
            // in the empty corner, so nothing moves
            let area = Area::new(RIGHT - 11.0, 2.0, 12.0, 12.0);
            if let Some(c) = &mut self.c {
                c.icon(Icon::Hat, area.x, area.y, area.w, muted);
                self.words.push(Widget::new(Action::Hat, Role::Text, HAT, area));
            }
            self.hint(area.grow(3.0), HAT);
        }
        let rows = self.hardware();
        let any = gap > 0.0 || !rows.is_empty();
        for row in rows {
            y = self.row(y + 12.0, row);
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
            w.push(now.time.text());
        }
        if self.on(Section::Clock, part::DATE) {
            w.push(now.date.clone());
            w.extend(Some(now.weekday.clone()).filter(|d| !now.date.contains(d)));
        }
        if self.on(Section::Clock, part::ZONE)
            && let (Some(z), Some(t)) = (&self.s.zone, &now.second)
        {
            w.push(format!("{} {}, {}", z.short(), t.text(), r::hours(now.ahead)));
            if let Some(there) = self.there() {
                w.push(format!("{} {}", now.outside(there.now), there.sky.word()));
            }
        }
        w
    }

    /// The weather in the city of the second time zone.
    fn there(&self) -> Option<&'a r::Weather> {
        self.now.there.as_ref().filter(|_| self.on(Section::Clock, part::THERE) && self.s.zone.is_some())
    }

    fn weather_words(&self) -> Vec<String> {
        let mut w = vec![format!("Weather: {}", self.town())];
        if let Some(now) = &self.now.weather {
            let clock = &self.now.clock;
            w.push(format!("{} {}", clock.outside(now.now), now.sky.word()));
            if self.on(Section::Weather, part::DAYS) {
                w.extend(now.days.iter().map(|d| format!("{} {}, {} to {}", clock.day(d.weekday), d.sky.word(), clock.outside(d.low), clock.outside(d.high))));
            }
        }
        w
    }

    fn clock(&mut self, y: f32, beside: bool) -> f32 {
        let (text, muted) = (self.look.text, self.look.muted);
        let zone = self.on(Section::Clock, part::ZONE);
        let sky_h = if beside { self.sky_height() } else { 0.0 };
        let time = self.on(Section::Clock, part::TIME);
        let h = f32::max(if time { 36.0 } else { 0.0 }, if zone { 31.0 } else { sky_h });
        let now = &self.now.clock;
        let mut end = LEFT;
        if time && let Some(c) = &mut self.c {
            let top = text_top(y + h - 36.0, 36.0, 36.0);
            let t = &now.time;
            // AM and PM are small, on the same line as the big digits
            let half = |c: &mut Canvas, x| c.text(&t.half, x, on_line(top + 34.0, 10.0), 10.0, Regular, muted);
            if t.half_first && !t.half.is_empty() {
                end = half(c, end) + 3.0;
            }
            end = c.text(&t.digits, end, top, 36.0, Light, text);
            if !t.half_first && !t.half.is_empty() {
                end = half(c, end + 3.0);
            }
        }
        if beside && let Some(c) = &self.c {
            let w = self.sky_width(c);
            self.sky(RIGHT - w, y + h - sky_h);
        }
        if zone {
            // smaller than the time of the PC, on the same line, with how far it is ahead
            let line = y + h - 5.0;
            let above = line - 16.0;
            if let (Some(z), Some(t), true) = (&self.s.zone, &now.second, self.c.is_some()) {
                let width = |t: &str, w, size| self.c.as_ref().map_or(0.0, |c| c.width(t, w, size));
                let (hours, half) = (r::hours(now.ahead), if t.half.is_empty() { 0.0 } else { width(&t.half, Regular, 8.0) + 2.0 });
                let (long, apart) = (width(&t.digits, Medium, 14.0) + half, width(&hours, Regular, 10.0));
                let city = self.fit(z.short(), 11.0, (RIGHT - end - 10.0 - apart - 6.0).min(100.0));
                let name = width(&city, Regular, 11.0);
                let degrees = self.there().map_or(String::new(), |w| now.outside(w.now));
                let wide = width(&degrees, Regular, 11.0);
                let place = self.there().and_then(|w| Some((w, there_place(end + 12.0, long, wide)?)));
                let from = place.as_ref().map_or(RIGHT, |(_, (x, _))| x - 7.0) - long;
                self.text(&city, city_place(from, name, apart), on_line(above, 11.0), 11.0, Regular, muted);
                self.right(&hours, RIGHT, on_line(above, 10.0), 10.0, Regular, muted);
                let (digits, small) = if t.half_first { (from + half, from) } else { (from, from + long - half + 2.0) };
                self.text(&t.digits, digits, on_line(line, 14.0), 14.0, Medium, text);
                self.text(&t.half, small, on_line(line, 8.0), 8.0, Regular, muted);
                if let Some((w, (x, whole))) = place {
                    let area = Area::new(x, line - 11.5, if whole { 16.0 + wide } else { 13.0 }, 13.0);
                    if let Some(c) = &mut self.c {
                        c.icon(w.sky.icon(), area.x, area.y, 13.0, muted);
                    }
                    if whole {
                        self.text(&degrees, x + 16.0, on_line(line, 11.0), 11.0, Regular, muted);
                    }
                    self.hint(area.grow(3.0), format!("{} now: {}, {}", z.short(), w.sky.word(), now.outside(w.now)));
                }
            } else if self.s.zone.is_none() {
                self.right("second time zone", RIGHT, on_line(above, 11.0), 11.0, Regular, muted);
                self.right("choose a town", RIGHT, on_line(line, 11.0), 11.0, Regular, muted);
            }
        }
        if !self.on(Section::Clock, part::DATE) {
            return y + h;
        }
        let gap = if h > 0.0 { 3.0 } else { 0.0 };
        let date = self.fit(&now.date, 13.0, RIGHT - LEFT);
        self.text(&date, LEFT, text_top(y + h + gap, 16.9, 13.0), 13.0, Regular, muted);
        // the PC's own way of writing the date may leave the day of the week out
        if !now.date.contains(&now.weekday) {
            self.hint(Area::new(LEFT, y + h + gap, 160.0, 16.9), now.weekday.clone());
        } else if date != now.date {
            self.hint(Area::new(LEFT, y + h + gap, RIGHT - LEFT, 16.9), now.date.clone());
        }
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
        self.now.weather.as_ref().map_or("--".into(), |w| self.now.clock.outside(w.now))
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
        // with the days beside it, "Now" stands above it as the weekdays do above theirs
        let heading = days && self.on(Section::Weather, part::NOW);
        if now {
            self.sky(LEFT, if heading { y + 15.6 } else { y + h - self.sky_height() });
        }
        if heading {
            let degrees = self.degrees();
            if let Some(c) = &mut self.c {
                let middle = LEFT + (34.0 + c.width(&degrees, Medium, 21.0)) / 2.0;
                c.text_middle("Now", middle, text_top(y, 14.3, 11.0), 11.0, Regular, muted);
            }
        }
        if days {
            let (share, first) = if now { (220.0 / 4.5, LEFT + 220.0 / 3.0 + 4.0) } else { (224.0 / 3.0, LEFT) };
            let list = self.now.weather.as_ref().map(|w| w.days.clone()).unwrap_or_default();
            for i in 0..3 {
                let middle = first + share / 2.0 + i as f32 * (share + 4.0);
                let day = list.get(i);
                let clock = &self.now.clock;
                let name = day.map_or("-", |d| clock.day(d.weekday));
                let range = day.map_or("- -".into(), |d| format!("{} {}", clock.outside(d.high), clock.outside(d.low)));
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
        // an app keeps its place while none is busy, so nothing jumps
        let app = |t: &Option<r::TopApp>, tip| Some(t.as_ref().map_or(Cell::Empty, |(name, uses)| Cell::App(name.clone(), uses.clone(), tip)));
        // a chip at rest runs very slowly
        let speed = |v: f32| if v < 0.095 { format!("{:.0} MHz", v * 1000.0) } else { format!("{v:.1} GHz") };
        let mut rows = Vec::new();
        for section in n.sections().into_iter().filter(|s| s.is_hardware() && self.s.has(*s)) {
            let (mut name, icon, kind) = n.label(section);
            let mut about = String::new();
            let mut share = String::new();
            let mut bar = true;
            let mut note = None;
            let mut temperature = None;
            let (figure, percent, graph, cells) = match section {
                Section::Cpu => (
                    n.cpu.ghz.map_or(Figure::None, |v| {
                        // the highest speed only if the PC knows a sensible one
                        let most = n.cpu.max_ghz.filter(|m| *m >= v);
                        Figure::Text(most.map_or(format!("{v:.1} GHz"), |m| format!("{v:.1} of {m:.1} GHz")))
                    }),
                    n.cpu.used,
                    "CPU use",
                    {
                        temperature = n.cpu.temperature;
                        let many = |n: u32, what| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
                        let cores = n.cpu.cores.map(|(c, t)| Cell::Text(format!("{}, {}", many(c, "core"), many(t, "thread")), ""));
                        vec![app(&n.cpu.top, "Using the most CPU"), n.cpu.busiest.map(Cell::Busiest), app(&n.cpu.second, "Second most CPU"), cores]
                    },
                ),
                Section::Ram => (
                    n.ram.used.map_or(Figure::None, |_| Figure::Text(format!("{} of {} GB", r::gigabytes(n.ram.used_gb), r::gigabytes(n.ram.total_gb)))),
                    n.ram.used,
                    "RAM use",
                    vec![
                        app(&n.ram.top, "Using the most RAM"),
                        n.ram.used.map(|_| Cell::Text(format!("{} GB free", r::gigabytes(n.ram.free_gb)), "")),
                        app(&n.ram.second, "Second most RAM"),
                        n.ram.kind.clone().map(|v| Cell::Text(v, "")),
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
                    {
                        temperature = n.gpu.temperature;
                        about = n.gpu.name.clone().unwrap_or_default();
                        let free = n.gpu.memory_gb.zip(n.gpu.total_gb).map(|(used, all)| (all - used).max(0.0));
                        let now = n.gpu.ghz.map(|v| match n.gpu.max_ghz.filter(|m| *m >= v) {
                            Some(most) => {
                                Cell::Text(format!("{} of {most:.1} GHz", if v < 0.095 { "<0.1".into() } else { format!("{v:.1}") }), "Speed now and at most")
                            }
                            None => Cell::Text(speed(v), "Speed now"),
                        });
                        vec![
                            app(&n.gpu.top, "Using the most GPU"),
                            free.map(|v| Cell::Text(format!("{} GB free", r::gigabytes(v)), "Free memory of the graphics card")),
                            app(&n.gpu.second, "Second most GPU"),
                            now,
                        ]
                    },
                ),
                Section::Drive(_) | Section::Extra(_) => {
                    let Some(d) = n.drive(section) else { continue };
                    // an empty card reader or a share that does not answer
                    if section.is_extra() && d.full().is_none() && !d.paused {
                        continue;
                    }
                    temperature = d.temperature;
                    about = if d.name.is_empty() { kind.into() } else { format!("{}, {}", d.name, kind) };
                    name = format!("{}:", d.letter);
                    bar = !d.paused;
                    if d.paused {
                        about += ". The tinfoil hat is on, so it is not asked for its space";
                    } else {
                        share = "Space used".into();
                    }
                    // without a real disk behind it there is no activity
                    let speeds = !matches!(d.kind, r::Kind::Disc | r::Kind::Network | r::Kind::Cloud | r::Kind::Virtual) || d.active.is_some();
                    (
                        match (d.read, d.write) {
                            _ if d.paused => Figure::Paused,
                            _ if !speeds => Figure::Text("space used".into()),
                            (Some(a), Some(b)) => Figure::Two("read", a, "write", b),
                            _ => Figure::None,
                        },
                        d.full(),
                        if speeds { "Read and write speed" } else { "" },
                        vec![
                            d.active.filter(|_| speeds).map(|v| Cell::Active(v, self.s.colour(section))),
                            d.full().map(|_| Cell::Text(format!("{} free", r::space(d.free)), "")),
                            d.response.map(|v| Cell::Text(format!("{} ms response", r::speed(v)), "How long the drive takes to answer")),
                            d.full().map(|_| Cell::Text(format!("{} total", r::space(d.size)), "")),
                        ],
                    )
                }
                Section::Net | Section::Adapter(_) => {
                    let Some(net) = n.adapter(section) else { continue };
                    about = if net.title.is_empty() || net.title == kind { kind.into() } else { format!("{}, {kind}", net.title) };
                    let internet = self.s.internet(net.network).filter(|_| section == Section::Net);
                    let link = net.speed.filter(|v| *v > 0).map(r::link);
                    // nobody knows how much a tunnel or a made-up adapter could carry
                    bar = net.link.is_physical() || net.link == r::Link::None;
                    if net.link == r::Link::Vpn {
                        note = Some(match net.state {
                            State::Online => (
                                "connected",
                                false,
                                "Windows says the adapter of this VPN is connected. Quitting a VPN program may leave it on, so disconnect in the program first. CyberDash does not test the tunnel",
                            ),
                            _ => (State::Disconnected.word(), true, "Windows says the adapter of this VPN is not connected"),
                        });
                    }
                    if section == Section::Net {
                        name = kind.into();
                        share = match (internet, &link) {
                            (Some([down, up]), _) => format!("Share of your internet speed: {down} Mbps down, {up} Mbps up"),
                            (None, Some(link)) if net.network.is_some() => {
                                format!("Share of the link, {link}. For a share of your internet speed, set it in the menu under Settings")
                            }
                            (None, Some(link)) => format!("Share of the link, {link}"),
                            _ => String::new(),
                        };
                    }
                    (
                        match (net.down, net.up) {
                            _ if net.state != State::Online && net.link == r::Link::Vpn => Figure::None,
                            _ if net.state != State::Online => Figure::Alert(net.state.word()),
                            (Some(a), Some(b)) => Figure::Two("↓", a, "↑", b),
                            _ => Figure::None,
                        },
                        net.share(internet),
                        "Download and upload",
                        vec![
                            net.name.clone().map(|v| Cell::Text(v, "Network name")),
                            net.private_ip.clone().map(|v| Cell::Address(Icon::Home, v, "Private IP")),
                            match (internet, link) {
                                (Some(v), link) => {
                                    let link = link.map(|l| format!(". The link to it: {l}")).unwrap_or_default();
                                    Some(Cell::Internet(v, format!("Your internet speed, not what is in use now{link}")))
                                }
                                (None, Some(link)) => Some(Cell::Text(format!("{link} link"), "The number and bar show how much of this is in use")),
                                _ => None,
                            },
                            net.public_ip.clone().map(|v| Cell::Address(Icon::Net, v, "Public IP")),
                        ],
                    )
                }
                _ => continue,
            };
            rows.push(Row { section, icon, about, name, figure, percent, share, note, bar, graph, temperature, cells });
        }
        rows
    }

    fn row(&mut self, y: f32, row: Row) -> f32 {
        let s = row.section;
        let (text, muted) = (self.look.text, self.look.muted);
        let hot = row.percent.is_some_and(|v| v.round() >= 90.0);
        // high use only colours the number and the bar
        let (colour, used) = (self.s.colour(s), self.s.level(s, row.percent.unwrap_or(0.0)));
        let icon = self.on(s, part::ICON);
        let temperature = row.temperature.filter(|_| self.on(s, part::TEMPERATURE));
        let fried = temperature.is_some() && self.now.fried.contains(&s);
        if fried && let Some(c) = self.c.take() {
            let quiet = Readings { fried: Vec::new(), ..self.now.clone() };
            let bottom = Dash { c: None, swell: 1.0, s: self.s, now: &quiet, hints: Vec::new(), words: Vec::new(), look: self.s.look() }.row(y, row.clone());
            self.c = Some(c);
            self.alarm(y, bottom);
        }
        let x = if icon || temperature.is_some() { INSET } else { LEFT };
        if icon && let Some(c) = &mut self.c {
            match fried {
                true => c.icon(Icon::Flame, LEFT, y + 1.0, 22.0, HEAT),
                false => c.icon(row.icon, LEFT, y + 1.0, 22.0, colour),
            }
            if !row.about.is_empty() {
                self.hint(Area::new(LEFT, y + 1.0, 22.0, 22.0), row.about.clone());
            }
        }
        let mut end = RIGHT;
        if self.on(s, part::NUMBER)
            && let (Some(v), Some(c)) = (row.percent, &mut self.c)
        {
            end = c.text_right(&percent(v), RIGHT, y + 1.0, 14.0, Medium, if hot { HOT } else { text }) - 9.0;
            if !row.share.is_empty() {
                self.hint(Area::new(end + 5.0, y, RIGHT - end - 5.0, 18.0), row.share.clone());
            }
        }
        if let Some((word, warns, why)) = row.note
            && let Some(c) = &mut self.c
        {
            end = c.text_right(word, RIGHT, y + 3.0, SMALL, Regular, if warns { WARM } else { muted }) - 9.0;
            self.hint(Area::new(end + 5.0, y, RIGHT - end - 5.0, 18.0), why);
        }
        let live = self.on(s, part::FIGURE) || matches!(row.figure, Figure::Alert(_) | Figure::Paused);
        if let Some(c) = &mut self.c {
            // a long adapter name leaves room for the speeds
            let most = (end - x - if live { row.figure.width(c) + 6.0 } else { 0.0 }).max(48.0);
            let name = c.art.fonts.fit(&row.name, Medium, 14.0, most);
            let from = c.text(&name, x, y + 1.0, 14.0, Medium, text);
            if live {
                self.figure(&row.figure, from, y + 3.0, end, colour, s.is_net());
            }
        }
        let mut bottom = y + 18.2;
        if self.on(s, part::BAR) && row.bar {
            self.bar(Area::new(x, bottom + 5.0, RIGHT - x, 7.0), row.percent.unwrap_or(0.0), used);
            if row.percent.is_some() && !row.share.is_empty() {
                self.hint(Area::new(x, bottom + 2.0, RIGHT - x, 12.0), row.share.clone());
            }
            bottom += 12.0;
        }
        if self.on(s, part::GRAPH) && !row.graph.is_empty() {
            self.graph(x, bottom + 6.0, s, row.graph, colour);
            bottom += 28.0;
        }
        let mut words = vec![row.name.clone()];
        let what = if s.letter().is_some() && !matches!(row.figure, Figure::Text(_)) { " space used" } else { "" };
        words.extend(row.percent.filter(|_| self.on(s, part::NUMBER)).map(|v| percent(v) + what));
        words.extend(row.note.map(|n| n.0.to_string()));
        if live {
            words.extend(row.figure.words());
        }
        // details fill two to a line, so hiding one closes the gap
        let on: Vec<Cell> = row.cells.into_iter().zip(part::FIRST..).filter_map(|(cell, d)| cell.filter(|_| self.on(s, d))).collect();
        words.extend(on.iter().map(Cell::words).filter(|w| !w.is_empty()));
        for pair in on.chunks(2) {
            self.cells(pair, x, bottom + 3.0, colour, muted);
            bottom += 19.0;
        }
        let mut under = if icon { y + 23.0 } else { y };
        if let Some(t) = temperature {
            self.temperature(t, under);
            words.push(told(&t));
            under += 24.0;
        }
        let bottom = bottom.max(under);
        self.say(s, y, bottom, words);
        bottom
    }

    /// A frame with a red light inside, around the whole section and clear of the next one.
    fn alarm(&mut self, top: f32, bottom: f32) {
        let Some(c) = &mut self.c else { return };
        let a = Area::new(6.0, top - 5.0, WIDTH - 12.0, bottom - top + 10.0);
        c.ember(a, 10.0, 26.0, HEAT.alpha((0.42 * self.swell).min(0.85)), 0.07 * self.swell);
        c.outline(a, 10.0, 1.5, HEAT.alpha((0.8 * self.swell).min(1.0)));
    }

    /// The number and its word, in the middle under the icon. Hot turns them red, and too hot puts
    /// them on a filled label, so that never looks like a part of the icon.
    fn temperature(&mut self, t: Temperature, y: f32) {
        let (text, muted) = (self.look.text, self.look.muted);
        let Some(c) = &mut self.c else { return };
        let middle = LEFT + 11.0;
        let label = (t.level == Level::Fried).then_some(HEAT);
        let (text, muted) = if t.level == Level::Spicy { (HEAT, HEAT) } else { (text, muted) };
        let shadow = c.text_shadow;
        if let Some(colour) = label {
            c.fill(Area::new(middle - LABEL.0 / 2.0, y + 2.0, LABEL.0, LABEL.1), 5.0, colour);
            c.text_shadow = false;
        }
        c.text_middle(&degrees(&t), middle, y + 2.0, SMALL, Medium, label.map_or(text, |_| ON_LABEL));
        c.text_middle(t.level.word(), middle, y + 13.5, 9.5, Regular, label.map_or(muted, |_| ON_LABEL));
        c.text_shadow = shadow;
        let Limits { spicy, fried, .. } = t.limits;
        self.hint(Area::new(LEFT - 4.0, y, 30.0, 24.0), format!("{}. Hot from {spicy}°, too hot from {fried}°", told(&t)));
    }

    fn figure(&mut self, f: &Figure, from: f32, y: f32, end: f32, colour: Rgb, arrows: bool) {
        let (text, muted) = (self.look.text, self.look.muted);
        let Some(c) = &mut self.c else { return };
        match f {
            Figure::None => {}
            Figure::Paused => _ = c.text("paused", from + 6.0, y, SMALL, Regular, muted),
            Figure::Text(t) => {
                let t = c.art.fonts.fit(t, Regular, SMALL, end - from - 6.0);
                c.text(&t, from + 6.0, y, SMALL, Regular, muted);
            }
            Figure::Alert(t) => _ = c.text(t, from + 6.0, y, SMALL, Medium, WARM),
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

    fn graph(&mut self, x: f32, y: f32, s: Section, name: &str, colour: Rgb) {
        let (muted, span) = (self.look.muted, self.s.span);
        let history = &self.now.history;
        let speeds = s.letter().is_some() || s.is_net();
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
    }

    fn cells(&mut self, pair: &[Cell], x: f32, y: f32, colour: Rgb, muted: Rgb) {
        let room = RIGHT - x - if pair.len() > 1 { 10.0 } else { 0.0 };
        let width = |cell: &Cell, short| self.cell_width(cell, room, short);
        let (mut first, mut second) = (width(&pair[0], false), pair.get(1).map_or(0.0, |c| width(c, false)));
        if first + second > room {
            (first, second) = (width(&pair[0], true), pair.get(1).map_or(0.0, |c| width(c, true)));
        }
        if first + second > room {
            // the name of an app, or a network beside its address, gives way first; then the longer one
            let least = match pair {
                // a long IPv6 address gives way to the speed
                [Cell::Internet(..), _] => first,
                [Cell::App(..), _] | [_, Cell::Address(..)] => 60.0,
                _ => room / 2.0,
            };
            first = first.min((room - second).max(least));
        }
        self.cell(&pair[0], x, first, y, colour, muted);
        if let Some(c) = pair.get(1) {
            let w = second.min(room - first);
            self.cell(c, RIGHT - w, w, y, colour, muted);
        }
    }

    fn cell_width(&self, cell: &Cell, most: f32, short: bool) -> f32 {
        let Some(c) = &self.c else { return 0.0 };
        let w = match cell {
            Cell::Text(t, _) => c.width(t, Regular, SMALL),
            Cell::Internet(v, _) => c.width(&r::internet(*v), Regular, SMALL),
            Cell::App(name, uses, _) => c.width(&format!("{name} {uses}"), Regular, SMALL),
            Cell::Active(v, _) => 53.0 + c.width(&format!("{} active", percent(*v)), Regular, SMALL),
            Cell::Address(_, t, _) => 15.0 + c.width(t, Regular, 11.0),
            // counted at its widest, so the words do not change with the number
            Cell::Busiest(_) => c.width(if short { "busiest 100%" } else { "busiest core 100%" }, Regular, SMALL),
            Cell::Empty => 0.0,
        };
        w.min(most)
    }

    fn cell(&mut self, cell: &Cell, x: f32, w: f32, y: f32, colour: Rgb, muted: Rgb) {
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
            Cell::Internet(v, tip) => {
                self.text(&r::internet(*v), x, y + 0.5, SMALL, Regular, muted);
                self.hint(area, tip.clone());
            }
            Cell::App(name, uses, tip) => {
                let Some(c) = &mut self.c else { return };
                let uses = format!(" {uses}");
                let short = c.art.fonts.fit(name, Regular, SMALL, w - c.width(&uses, Regular, SMALL));
                c.text(&(short.clone() + &uses), x, y + 0.5, SMALL, Regular, muted);
                self.hint(
                    area,
                    if short == *name {
                        format!("{tip} now")
                    } else {
                        format!("{name}: {} now", tip.to_lowercase().replace("cpu", "CPU").replace("ram", "RAM").replace("gpu", "GPU"))
                    },
                );
            }
            Cell::Active(v, bar) => {
                let Some(c) = &mut self.c else { return };
                let t = format!("{} active", percent(*v));
                let left = c.text(&t, x, y + 0.5, SMALL, Regular, muted) + 5.0;
                c.fill(Area::new(left, y + 6.0, 48.0, 4.0), 2.0, OFF);
                if v.round() >= 1.0 {
                    c.fill(Area::new(left, y + 6.0, (48.0 * v / 100.0).clamp(4.0, 48.0), 4.0), 2.0, *bar);
                }
                self.hint(area, "How busy the drive is now");
            }
            Cell::Busiest(v) => {
                let Some(c) = &mut self.c else { return };
                let long = w >= c.width("busiest core 100%", Regular, SMALL) - 0.5;
                c.text_right(&format!("{} {}", if long { "busiest core" } else { "busiest" }, percent(*v)), x + w, y + 0.5, SMALL, Regular, muted);
                self.hint(area, "The core with the most work now");
            }
            Cell::Empty => {}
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

/// "62°, Cosy: normal and healthy"
/// What a screen reader says when the alarm starts.
pub fn alarm_words(s: Section, now: &Readings) -> String {
    now.temperature(s).map_or(String::new(), |t| format!("{} {} degrees, {}: {}", s.title(), t.celsius.round(), t.level.word(), t.level.means()))
}

fn told(t: &Temperature) -> String {
    format!("{}, {}: {}", degrees(t), t.level.word(), t.level.means())
}

fn degrees(t: &Temperature) -> String {
    format!("{}°", t.celsius.round())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn degrees_of_the_second_zone_only_where_they_fit() {
        assert_eq!(there_place(110.0, 40.0, 20.0), Some((212.0, true)));
        assert_eq!(there_place(150.0, 68.0, 20.0), Some((235.0, false)), "the icon alone");
        assert_eq!(there_place(170.0, 68.0, 20.0), None, "never over the big time");
    }

    #[test]
    fn hours_apart_are_short() {
        let say = |m| r::hours(m);
        assert_eq!([say(0), say(120), say(-480), say(330), say(345), say(-30), say(20)], ["+0h", "+2h", "-8h", "+5½h", "+5¾h", "-½h", "+0:20"]);
    }

    #[test]
    fn the_city_is_above_its_time_until_it_is_too_long() {
        assert_eq!(city_place(165.0, 27.0, 17.0), 165.0);
        assert_eq!(city_place(165.0, 60.0, 17.0), 165.0, "up to the hours");
        assert_eq!(city_place(165.0, 100.0, 17.0), 125.0, "then it grows to the left");
    }
}
