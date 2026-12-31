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

/// What is on the dashboard now, to be remembered for the next start.
pub fn seen(s: &Settings, now: &Readings) -> Vec<Seen> {
    let rows = Dash { c: None, s, now, swell: 1.0, hints: Vec::new(), words: Vec::new(), look: s.look() }.hardware();
    let one = |r: Row| Seen {
        section: r.section,
        kind: now.drive(r.section).map(|d| d.kind as u8).or(now.adapter(r.section).map(|n| n.link as u8)).unwrap_or(0),
        has: r.cells.iter().zip(part::FIRST..).filter(|(c, _)| c.is_some()).fold(0, |v, (_, d)| v | 1 << d)
            | if r.temperature.is_some() { Seen::TEMPERATURE } else { 0 }
            | if r.bar { Seen::BAR } else { 0 }
            | if r.graph.is_empty() { 0 } else { Seen::GRAPH },
    };
    rows.into_iter().take(Seen::MOST).map(one).collect()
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
    /// Just after the start: it had one the last time.
    warm: bool,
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

/// The weather icon of the second clock, and where the degrees start beside it.
const ICON: f32 = 15.0;
const DEGREES: f32 = 18.0;
/// Where the degrees start beside the icon of the weather now, and the size of the next days' degrees.
const NOW: f32 = 36.0;
const RANGE: f32 = 13.5;
/// Where the next days start beside the clock, and how wide each is.
const DAYS: f32 = 140.5;
const DAY: f32 = 37.0;

/// Where the weather of the second clock starts, at the right edge, and whether the degrees, this
/// wide, fit beside the icon. The time goes before it and must not pass `left`: with a long way of
/// writing the time there may be room for the icon only, or for nothing.
fn there_place(left: f32, time: f32, degrees: f32) -> Option<(f32, bool)> {
    let whole = RIGHT - degrees - DEGREES;
    let icon = RIGHT - ICON;
    if whole - 7.0 - time > left { Some((whole, true)) } else { (icon - 7.0 - time > left).then_some((icon, false)) }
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
        let second = self.s.has(Section::Second);
        let clock = second || self.on(Section::Clock, part::TIME) || self.on(Section::Clock, part::DATE);
        let weather_now = self.on(Section::Clock, part::SKY);
        let days = self.on(Section::Clock, part::DAYS);
        // a short weather line fits beside the clock
        let beside = weather_now && !days && clock && !second;
        // and so do the next days, with the weather now under the date
        let up = days && !second && self.on(Section::Clock, part::TIME);
        // With nothing beside it the clock stands in the middle. What is ticked decides, not what has
        // arrived, so it does not jump while the weather loads or fails.
        let alone = !second && !beside && !up;
        if clock {
            let top = y;
            y = self.clock(y, beside, alone, if up { DAYS - 1.0 } else { RIGHT });
            if up {
                y = self.weather_up(top, y, weather_now);
            }
            gap = 12.0;
            let mut words = self.clock_words();
            if beside || up {
                words.extend(self.weather_words());
            }
            self.say(Action::Section(Section::Clock), top, y, words);
        }
        if (weather_now || days) && !beside && !up {
            let top = y + gap;
            y = self.weather(top, weather_now, days);
            gap = 12.0;
            let words = self.weather_words();
            self.say(Action::Detail(Section::Clock, part::SKY), top, y, words);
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

    fn hint(&mut self, area: Area, text: impl Into<String>) {
        if self.c.is_some() {
            self.hints.push(Hint { area, text: text.into() });
        }
    }

    fn say(&mut self, a: Action, top: f32, bottom: f32, words: Vec<String>) {
        if self.c.is_some() {
            let area = Area::new(LEFT, top, RIGHT - LEFT, bottom - top);
            self.words.push(Widget::new(a, Role::Text, words.join(", "), area));
        }
    }

    fn clock_words(&self) -> Vec<String> {
        let now = &self.now.clock;
        let mut w = Vec::new();
        if self.on(Section::Clock, part::TIME) {
            w.push(now.time.text());
        }
        if self.on(Section::Clock, part::DATE) {
            w.push(now.full_date());
        }
        if let Some((town, t)) = self.second() {
            w.push(format!("{} {}", town.short(), t.text()));
            if let Some(there) = self.there() {
                w.push(format!("{} {}", now.outside(there.now), there.sky.word()));
            }
        }
        w
    }

    /// The second clock: its town and its time.
    fn second(&self) -> Option<(&'a Town, &'a r::Time)> {
        self.s.second.as_ref().filter(|_| self.s.has(Section::Second)).zip(self.now.clock.second.as_ref())
    }

    /// The weather in its town.
    fn there(&self) -> Option<&'a r::Weather> {
        self.now.there.as_ref().filter(|_| self.on(Section::Second, part::THERE))
    }

    fn weather_words(&self) -> Vec<String> {
        let mut w = vec![format!("Weather: {}", self.town())];
        if let Some(now) = &self.now.weather {
            let clock = &self.now.clock;
            w.push(format!("{} {}", clock.outside(now.now), now.sky.word()));
            if self.on(Section::Clock, part::DAYS) {
                w.extend(now.days.iter().map(|d| format!("{} {}, {} to {}", clock.day(d.weekday), d.sky.word(), clock.outside(d.low), clock.outside(d.high))));
            }
        }
        w
    }

    /// The clocks and the date. The first clock ends before `limit`, or stands in the middle.
    fn clock(&mut self, y: f32, beside: bool, alone: bool, limit: f32) -> f32 {
        let start = |wide: f32| if alone { (LEFT + RIGHT - wide) / 2.0 } else { LEFT };
        let (text, muted) = (self.look.text, self.look.muted);
        let second = self.s.has(Section::Second);
        // its icon and degrees have some room above them, so it may start a little higher
        let sky_h = if beside { self.sky_height() - 4.3 } else { 0.0 };
        let time = self.on(Section::Clock, part::TIME);
        let h = f32::max(if time { 36.0 } else { 0.0 }, if second { 31.0 } else { sky_h });
        let now = &self.now.clock;
        let mut end = LEFT;
        // a few languages have long words for AM and PM
        let width = |t: &str, w, size| self.c.as_ref().map_or(0.0, |c| c.width(t, w, size));
        let noon = self.fit(&now.time.half, Regular, 10.0, limit - LEFT - 3.0 - width(&now.time.digits, Light, 36.0));
        if time && let Some(c) = &mut self.c {
            let top = text_top(y + h - 36.0, 36.0, 36.0);
            let t = &now.time;
            let small = if noon.is_empty() { 0.0 } else { c.width(&noon, Regular, 10.0) + 3.0 };
            let from = start(c.width(&t.digits, Light, 36.0) + small);
            end = from;
            // AM and PM are small, on the same line as the big digits
            let half = |c: &mut Canvas, x| c.text(&noon, x, on_line(top + 34.0, 10.0), 10.0, Regular, muted);
            if t.half_first && !noon.is_empty() {
                end = half(c, end) + 3.0;
            }
            end = c.text(&t.digits, end, top, 36.0, Light, text);
            if !t.half_first && !noon.is_empty() {
                end = half(c, end + 3.0);
            }
            if let Some(town) = self.s.town.as_ref().filter(|t| !t.zone.is_empty()) {
                self.hint(Area::new(from, y + h - 36.0, end - from, 36.0), format!("Time in {}", town.name));
            }
        }
        if beside {
            let room = RIGHT - end - 12.0;
            self.sky(RIGHT - self.sky_width(room), y + h - self.sky_height(), room);
        }
        if self.c.is_some()
            && let Some((town, t)) = self.second()
        {
            // smaller than the first clock, on the same line
            let line = y + h - 5.0;
            let above = line - 18.0;
            let width = |t: &str, w, size| self.c.as_ref().map_or(0.0, |c| c.width(t, w, size));
            let half = if t.half.is_empty() { 0.0 } else { width(&t.half, Regular, 8.0) + 2.0 };
            let long = width(&t.digits, Medium, 16.0) + half;
            let city = self.fit(town.short(), Regular, 12.0, (RIGHT - end - 10.0).min(120.0));
            let name = width(&city, Regular, 12.0);
            let degrees = self.there().map_or(String::new(), |w| now.outside(w.now));
            let wide = width(&degrees, Regular, 12.5);
            let place = self.there().and_then(|w| Some((w, there_place(end + 12.0, long, wide)?)));
            let from = place.as_ref().map_or(RIGHT, |(_, (x, _))| x - 7.0) - long;
            self.text(&city, from.min(RIGHT - name), on_line(above, 12.0), 12.0, Regular, muted);
            let (digits, small) = if t.half_first { (from + half, from) } else { (from, from + long - half + 2.0) };
            self.text(&t.digits, digits, on_line(line, 16.0), 16.0, Medium, text);
            self.text(&t.half, small, on_line(line, 8.0), 8.0, Regular, muted);
            if let Some((w, (x, whole))) = place {
                let area = Area::new(x, line - 13.0, if whole { DEGREES + wide } else { ICON }, ICON);
                if let Some(c) = &mut self.c {
                    c.icon(w.sky.icon(), area.x, area.y, ICON, muted);
                }
                if whole {
                    self.text(&degrees, x + DEGREES, on_line(line, 12.5), 12.5, Regular, muted);
                }
                self.hint(area.grow(3.0), format!("{} now: {}, {}", town.short(), w.sky.word(), now.outside(w.now)));
            }
        }
        if !self.on(Section::Clock, part::DATE) {
            return y + h;
        }
        let gap = if h > 0.0 { 3.0 } else { 0.0 };
        let top = text_top(y + h + gap, 16.9, 13.0);
        let width = |t: &str, w| self.c.as_ref().map_or(0.0, |c| c.width(t, w, 13.0));
        let weekday = &now.short.weekday;
        let wide = width(weekday, Medium) + 6.0;
        let day = self.fit(&now.short.day, Regular, 13.0, limit - LEFT - wide);
        let long = width(&day, Regular);
        let from = start(wide + long);
        let (a, b) = if now.short.weekday_last { (from + long + 6.0, from) } else { (from, from + wide) };
        self.text(weekday, a, top, 13.0, Medium, text);
        self.text(&day, b, top, 13.0, Regular, muted);
        self.hint(Area::new(from, y + h + gap, wide + long, 16.9), now.full_date());
        y + h + gap + 16.9
    }

    fn fit(&self, t: &str, w: Weight, size: f32, room: f32) -> String {
        self.c.as_ref().map_or(String::new(), |c| c.art.fonts.fit(t, w, size, room))
    }

    fn town(&self) -> String {
        self.s.town.as_ref().map_or(String::new(), |t| t.short().to_string())
    }

    fn sky_height(&self) -> f32 {
        if self.on(Section::Clock, part::SKY) { 44.6 } else { 0.0 }
    }

    fn degrees(&self) -> String {
        self.now.weather.as_ref().map_or("--".into(), |w| self.now.clock.outside(w.now))
    }

    fn sky_width(&self, room: f32) -> f32 {
        let width = |t: &str, w, size| self.c.as_ref().map_or(0.0, |c| c.width(t, w, size));
        (NOW + width(&self.degrees(), Medium, 24.0)).max(width(&self.fit(&self.town(), Medium, 12.0, room), Medium, 12.0))
    }

    /// Weather now and the town, at its left top corner. The town gets no more than `room`.
    fn sky(&mut self, x: f32, mut y: f32, room: f32) {
        let text = self.look.text;
        let icon = self.now.weather.as_ref().map_or(Icon::Cloud, |w| w.sky.icon());
        let dim = if self.now.weather.is_some() { 1.0 } else { 0.35 };
        if let Some(c) = &mut self.c {
            c.icon(icon, x, y, 29.0, text.alpha(dim));
        }
        let t = self.degrees();
        self.text(&t, x + NOW, text_top(y + 2.5, 24.0, 24.0), 24.0, Medium, text);
        y += 29.0;
        self.first_town(x, text_top(y, 15.6, 12.0), room);
    }

    /// The town of the first clock stands out, unlike that of the second.
    fn first_town(&mut self, x: f32, y: f32, room: f32) {
        let town = self.fit(&self.town(), Medium, 12.0, room);
        self.text(&town, x, y, 12.0, Medium, self.look.text);
        if let (Some(c), Some(whole)) = (&self.c, &self.s.town) {
            let area = Area::new(x, y, c.width(&town, Medium, 12.0), 15.6);
            self.hint(area, whole.name.clone());
        }
    }

    /// The next 3 days beside the clock that starts at `top`, and the weather now under what ends at `y`.
    fn weather_up(&mut self, top: f32, mut y: f32, now: bool) -> f32 {
        let (text, muted) = (self.look.text, self.look.muted);
        if now {
            let line = y + 18.6;
            let icon = self.now.weather.as_ref().map_or(Icon::Cloud, |w| w.sky.icon());
            let dim = if self.now.weather.is_some() { 1.0 } else { 0.35 };
            let degrees = self.degrees();
            let mut x = LEFT + 22.0;
            if let Some(c) = &mut self.c {
                c.icon(icon, LEFT - 2.0, y + 3.0, 20.0, text.alpha(dim));
                x = c.text(&degrees, x, on_line(line, 17.0), 17.0, Medium, text) + 6.0;
            }
            self.first_town(x, on_line(line, 12.0), DAYS - 1.0 - x);
            y += 24.1;
        }
        let clock = &self.now.clock;
        for i in 0..3 {
            let day = self.now.weather.as_ref().and_then(|w| w.days.get(i));
            let name = self.fit(day.map_or("-", |d| clock.day(d.weekday)), Regular, 12.0, DAY);
            let Some(c) = &mut self.c else { continue };
            let middle = DAYS + (i as f32 + 0.5) * DAY;
            c.text_middle(&name, middle, text_top(top, 15.6, 12.0), 12.0, Regular, muted);
            c.icon(day.map_or(Icon::Cloud, |d| d.sky.icon()), middle - 12.5, top + 17.0, 25.0, text.alpha(if day.is_some() { 1.0 } else { 0.35 }));
            // one under the other, so frost and Fahrenheit fit too
            let [high, low] = day.map_or(["-".into(), "-".into()], |d| [d.high, d.low].map(|v| clock.outside(v)));
            c.text_middle(&high, middle, text_top(top + 43.0, 17.6, RANGE), RANGE, Medium, text);
            c.text_middle(&low, middle, text_top(top + 61.0, 15.6, 12.0), 12.0, Regular, muted);
        }
        y.max(top + 77.0)
    }

    fn weather(&mut self, y: f32, now: bool, days: bool) -> f32 {
        let (text, muted) = (self.look.text, self.look.muted);
        let h = if days { 61.6 } else { self.sky_height() };
        // with the days beside it, "Now" stands above it as the weekdays do above theirs
        let heading = days && now;
        let (share, first) = if now { (220.0 / 4.5, LEFT + 220.0 / 3.0 + 4.0) } else { (224.0 / 3.0, LEFT) };
        let middle = |i: usize| first + share / 2.0 + i as f32 * (share + 4.0);
        let clock = &self.now.clock;
        let list: &[r::Day] = self.now.weather.as_ref().map_or(&[], |w| &w.days);
        let ranges: [String; 3] = std::array::from_fn(|i| list.get(i).map_or("- -".into(), |d| format!("{} {}", clock.outside(d.high), clock.outside(d.low))));
        // all three as large as the longest allows, such as "-12° -18°"
        let width = |t: &str| self.c.as_ref().map_or(0.0, |c| c.width(t, Medium, RANGE));
        let longest = ranges.iter().map(|t| width(t)).fold(share - 4.0, f32::max);
        let size = RANGE * (share - 4.0) / longest;
        if now {
            let room = if days { middle(0) - width(&ranges[0]) * size / RANGE / 2.0 - 6.0 } else { RIGHT } - LEFT;
            self.sky(LEFT, y + h - self.sky_height(), room);
        }
        if heading {
            let degrees = self.degrees();
            if let Some(c) = &mut self.c {
                let middle = LEFT + (NOW + c.width(&degrees, Medium, 24.0)) / 2.0;
                c.text_middle("Now", middle, text_top(y, 15.6, 12.0), 12.0, Regular, muted);
            }
        }
        for (i, range) in ranges.iter().enumerate().filter(|_| days) {
            let day = list.get(i);
            let Some(c) = &mut self.c else { continue };
            c.text_middle(day.map_or("-", |d| clock.day(d.weekday)), middle(i), text_top(y, 15.6, 12.0), 12.0, Regular, muted);
            c.icon(day.map_or(Icon::Cloud, |d| d.sky.icon()), middle(i) - 12.5, y + 17.7, 25.0, text.alpha(if day.is_some() { 1.0 } else { 0.35 }));
            c.text_middle(range, middle(i), on_line(y + 58.3, size), size, Medium, text);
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
            let expected = n.expected(section);
            let waits = expected.is_some_and(|e| e.1);
            let (figure, percent, mut graph, mut cells) = match section {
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
                Section::Gpu | Section::Card(_) => {
                    let Some(g) = n.graphics(section) else { continue };
                    name = section.title();
                    (
                        match (g.memory_gb, g.total_gb) {
                            (Some(a), Some(b)) => Figure::Text(format!("{} of {} GB", r::gigabytes(a), r::gigabytes(b))),
                            (Some(a), None) => Figure::Text(format!("{} GB", r::gigabytes(a))),
                            _ => Figure::None,
                        },
                        g.used,
                        "GPU use",
                        {
                            temperature = g.temperature;
                            about = g.name.clone().unwrap_or_default();
                            if g.shares_ram && !about.is_empty() {
                                about += ". It has no memory of its own and uses a part of the RAM";
                            }
                            let free = g.memory_gb.zip(g.total_gb).map(|(used, all)| (all - used).clamp(0.0, all));
                            let whose = if g.shares_ram {
                                "Left of the most it may use. It is shared with the RAM, so apps may be using it too"
                            } else {
                                "Free memory of the graphics card"
                            };
                            let now = g.ghz.map(|v| match g.max_ghz.filter(|m| *m >= v) {
                                Some(most) => Cell::Text(
                                    format!("{} of {most:.1} GHz", if v < 0.095 { "<0.1".into() } else { format!("{v:.1}") }),
                                    "Speed now and at most",
                                ),
                                None => Cell::Text(speed(v), "Speed now"),
                            });
                            // The name stands where the speed would be, but only for a driver that never gives one: a
                            // missed reading leaves the place empty.
                            let name = g.name.clone().filter(|v| g.knows_speed == Some(false) && !v.is_empty());
                            let last = now.or(name.map(|v| Cell::Text(v, "The name of the graphics. Their driver gives no speed"))).or(Some(Cell::Empty));
                            vec![
                                app(&g.top, "Using the most GPU"),
                                free.map(|v| Cell::Text(format!("{} GB free", r::gigabytes(v)), whose)),
                                app(&g.second, "Second most GPU"),
                                last,
                            ]
                        },
                    )
                }
                Section::Drive(_) | Section::Extra(_) => {
                    let Some(d) = n.drive(section) else { continue };
                    // an empty card reader or a share that does not answer
                    if section.is_extra() && d.full().is_none() && !d.paused && expected.is_none() {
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
                    let internet = self.s.internet(net.network);
                    let link = net.speed.filter(|v| *v > 0).map(r::link);
                    // nobody knows how much a tunnel or a made-up adapter could carry
                    bar = net.link.is_physical() || net.link == r::Link::None;
                    if net.link == r::Link::Vpn && !waits {
                        note = Some(match net.state {
                            State::Online => (
                                "connected",
                                false,
                                "Windows says the adapter of this VPN is connected. Quitting a VPN program may leave it on, so disconnect in the program first. CyberDash does not test the tunnel",
                            ),
                            _ => (State::Disconnected.word(), true, "Windows says the adapter of this VPN is not connected"),
                        });
                    }
                    let of_internet = internet.map(|[down, up]| format!("Share of your internet speed: {down} Mbps down, {up} Mbps up")).unwrap_or_default();
                    share = of_internet.clone();
                    if section == Section::Net {
                        name = kind.into();
                        share = match (internet, &link) {
                            (Some(_), _) => of_internet.clone(),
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
                            net.public_ip
                                .clone()
                                .map(|v| Cell::Address(Icon::Net, v, if net.ip_of_vpn { "Public IP of the VPN: what websites see" } else { "Public IP" })),
                        ],
                    )
                }
                _ => continue,
            };
            let mut warm = false;
            if let Some((seen, _)) = expected {
                for (cell, d) in cells.iter_mut().zip(part::FIRST..) {
                    if cell.is_none() && seen.has & 1 << d != 0 {
                        *cell = Some(Cell::Empty);
                    }
                }
                warm = seen.has & Seen::TEMPERATURE != 0;
                if waits {
                    bar = seen.has & Seen::BAR != 0;
                    graph = if seen.has & Seen::GRAPH != 0 { graph } else { "" };
                }
            }
            rows.push(Row { section, icon, about, name, figure, percent, share, note, bar, graph, temperature, warm, cells });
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
        let warm = temperature.is_some() || row.warm && self.on(s, part::TEMPERATURE);
        let x = if icon || warm { INSET } else { LEFT };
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
        }
        if warm {
            under += 24.0;
        }
        let bottom = bottom.max(under);
        self.say(Action::Section(s), y, bottom, words);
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
        // an address has its place on the right, also with nothing beside it
        let left = if matches!(pair, [Cell::Address(..)]) { RIGHT - first } else { x };
        self.cell(&pair[0], left, first, y, colour, muted);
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
                let short = self.fit(t, Regular, SMALL, w);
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
    fn degrees_of_the_second_clock_only_where_they_fit() {
        assert_eq!(there_place(110.0, 40.0, 20.0), Some((210.0, true)));
        assert_eq!(there_place(150.0, 68.0, 20.0), Some((233.0, false)), "the icon alone");
        assert_eq!(there_place(170.0, 68.0, 20.0), None, "never over the big time");
    }

    /// The first and last column with something drawn, between these heights, at normal size.
    fn ink(p: &Picture, scale: f32, top: f32, bottom: f32) -> (f32, f32) {
        let (w, back) = (p.pixmap.width() as usize, p.pixmap.pixels()[(20.0 * scale) as usize * (p.pixmap.width() as usize + 1)]);
        let rows = (top * scale) as usize..(bottom * scale) as usize;
        let edge = (8.0 * scale) as usize;
        let drawn = |x: &usize| rows.clone().any(|y| p.pixmap.pixels()[y * w + x] != back);
        let left = (edge..w - edge).find(drawn).expect("something is there");
        let right = (edge..w - edge).rev().find(drawn).expect("something is there");
        (left as f32 / scale, (right + 1) as f32 / scale)
    }

    /// The size at the start, before anything is read, is the size with all numbers.
    #[test]
    fn nothing_jumps_when_the_numbers_come() {
        let warm = || Some(Temperature::new(50.0, r::Limits::CHIP, None));
        let top = |name: &str| Some((name.to_string(), "9%".to_string()));
        let gpu = r::Gpu {
            used: Some(12.0),
            memory_gb: Some(1.3),
            total_gb: Some(8.0),
            temperature: warm(),
            top: top("Game"),
            name: Some("Radeon".into()),
            ..Default::default()
        };
        let disk = |letter, kind| r::Drive { letter, kind, active: Some(2.0), read: Some(3.0), free: 5, size: 9, temperature: warm(), ..Default::default() };
        let net = |id, link| r::Net {
            id,
            link,
            title: "Some adapter".into(),
            down: Some(1.0),
            speed: Some(1_000_000),
            private_ip: Some("192.168.1.2".into()),
            ..Default::default()
        };
        let now = Readings {
            clock: clock_at(r::Time::new("10:24", ""), "Wed", "30 Dec", false).clock,
            cpu: r::Cpu { used: Some(20.0), helper: true, temperature: warm(), top: top("Browser"), cores: Some((8, 16)), ..Default::default() },
            ram: r::Ram { used: Some(50.0), used_gb: 8.0, total_gb: 16.0, free_gb: 8.0, top: top("Browser"), ..Default::default() },
            cards: vec![r::Gpu { temperature: None, ..gpu.clone() }],
            gpu,
            drives: vec![disk('C', r::Kind::Nvme), disk('E', r::Kind::Flash), r::Drive { temperature: None, ..disk('D', r::Kind::HardDisk) }],
            net: net(7, r::Link::Wifi),
            adapters: vec![net(8, r::Link::Vpn), net(9, r::Link::Ethernet)],
            whole: true,
            ..Default::default()
        };
        for mode in Mode::ALL {
            let mut s = Settings::default();
            s.set_mode(mode, &now.sections());
            for part in now.sections().into_iter().filter(|p| !s.has(*p)).collect::<Vec<_>>() {
                s.toggle_section(part);
            }
            s.seen = Some(seen(&s, &now));
            let s = crate::settings::parse(&crate::settings::write(&s));
            let last = s.seen.as_deref().unwrap();
            assert!(last.len() >= 8, "{mode:?}: {last:?}");
            let mut start = Readings { clock: now.clock.clone(), ..Default::default() };
            start.expect(last);
            assert_eq!(height(&s, &start), height(&s, &now), "{mode:?}, nothing read");
            // one after the other, as they come
            (start.cpu, start.ram) = (r::Cpu { temperature: None, top: None, ..now.cpu.clone() }, now.ram.clone());
            assert_eq!(height(&s, &start), height(&s, &now), "{mode:?}, a part of it");
            (start.drives, start.net, start.adapters) = (now.drives.clone(), r::Net { private_ip: None, ..now.net.clone() }, now.adapters.clone());
            assert_eq!(height(&s, &start), height(&s, &now), "{mode:?}, no graphics yet");
            // everything was read once, but the size of a stick comes later and the VPN is still starting
            start = now.clone();
            (start.drives[1].free, start.drives[1].size) = (0, 0);
            start.adapters.remove(0);
            start.expect(last);
            assert_eq!((height(&s, &start), start.sections()), (height(&s, &now), now.sections()), "{mode:?}, slow ones");
            let mut all = now.clone();
            all.expect(last);
            assert_eq!(height(&s, &all), height(&s, &now), "{mode:?}, everything");
            draw(&mut Art::new(), &s, &start, 1.0, 1.0);
        }
    }

    fn clock_at(time: r::Time, weekday: &str, day: &str, weekday_last: bool) -> Readings {
        let short = r::ShortDate { weekday: weekday.into(), day: day.into(), weekday_last };
        Readings {
            clock: r::Clock { time, short, date: "30 December 2026".into(), second: Some(r::Time::new("02:24", "")), ..Default::default() },
            ..Default::default()
        }
    }

    #[test]
    fn a_clock_alone_stands_in_the_middle() {
        let mut art = Art::new();
        let half_first = r::Time { digits: "12:24".into(), half: "오후".into(), half_first: true };
        let times = [r::Time::new("00:24", ""), r::Time::new("1:11 PM", "PM"), r::Time::new("12:24 AM", "AM"), half_first];
        let dates = [("Wed", "30 Dec", false), ("Wed,", "Dec 30", false), ("чт", "31 декември", false), ("(Mi)", "30. Dez.", true)];
        for (mode, scale) in Mode::ALL.into_iter().zip([0.8, 1.0, 1.5, 2.0]) {
            let mut s = Settings { mode, ..Settings::default() };
            for (time, (weekday, day, last)) in times.iter().zip(dates) {
                let now = clock_at(time.clone(), weekday, day, last);
                for hidden in [None, Some(part::TIME), Some(part::DATE)] {
                    hidden.iter().for_each(|d| s.toggle_detail(Section::Clock, *d));
                    let seen = draw(&mut art, &s, &now, scale, 1.0);
                    let lines: &[(f32, f32)] = match hidden {
                        None => &[(14.0, 50.0), (53.0, 69.0)],
                        Some(part::DATE) => &[(14.0, 50.0)],
                        Some(_) => &[(14.0, 31.0)],
                    };
                    for (top, bottom) in lines {
                        let (left, right) = ink(&seen, scale, *top, *bottom);
                        assert!(((left + right) / 2.0 - WIDTH / 2.0).abs() < 2.5, "{mode:?} {time:?} {day} without {hidden:?}: {left} to {right}");
                        assert!(left > LEFT && right < RIGHT);
                    }
                    hidden.iter().for_each(|d| s.toggle_detail(Section::Clock, *d));
                }
            }
        }
    }

    #[test]
    fn a_clock_in_the_middle_does_not_wobble() {
        let art = Art::new();
        let wide: Vec<_> = ('0'..='9').map(|d| art.fonts.width(&d.to_string(), Light, 36.0)).collect();
        assert!(wide.iter().all(|w| *w == wide[0]), "every digit is as wide as the others: {wide:?}");
    }

    #[test]
    fn the_clock_goes_left_for_what_is_beside_it() {
        let mut art = Art::new();
        let town = |name: &str, zone: &str| Some(Town { name: name.into(), zone: zone.into(), spot: Spot::At(51.5, -0.1) });
        let mut base = Settings { town: town("London", "GMT Standard Time"), ..Settings::first_start() };
        base.toggle_section(Section::Cpu);
        let day = r::Day { weekday: 4, sky: r::Sky::Rain, high: 8.0, low: 4.0 };
        let weather = r::Weather { now: 6.0, sky: r::Sky::Cloud, days: vec![day; 3] };
        // where the parts one can point at start: the time and the date
        let mut starts = |s: &Settings| {
            let places = [None, Some(weather.clone())].map(|weather| {
                let now = Readings { weather, ..clock_at(r::Time::new("00:24", ""), "Wed", "30 Dec", false) };
                let hints = draw(&mut art, s, &now, 1.0, 1.0).hints;
                let find = |t: &str| hints.iter().find(|h| h.text.contains(t)).map(|h| h.area.x);
                (find("Time in"), find(&now.clock.full_date()))
            });
            assert_eq!(places[0], places[1], "it does not move when the weather arrives");
            places[0]
        };
        let with = |details: &[u8]| {
            let mut s = base.clone();
            details.iter().for_each(|d| s.toggle_detail(Section::Clock, *d));
            s
        };
        let middle = starts(&base);
        assert!(middle.0.unwrap() > 60.0 && middle.1.unwrap() > 60.0);
        let left = (Some(LEFT), Some(LEFT));
        for details in [&[part::SKY][..], &[part::DAYS], &[part::SKY, part::DAYS]] {
            assert_eq!(starts(&with(details)), left, "{details:?}");
            // the hat takes the weather away for good, so the clock is alone
            assert_eq!(starts(&Settings { hat: true, ..with(details) }), middle);
        }
        let mut two = base.clone();
        two.set_town(Section::Second, town("Sofia", "FLE Standard Time"));
        assert_eq!(starts(&two), left);
        // without a time the days stand under the date, and nothing beside it
        assert_eq!(starts(&with(&[part::TIME, part::DAYS])), (None, middle.1));
        assert_eq!(starts(&with(&[part::TIME, part::SKY])), (None, Some(LEFT)));
    }

    #[test]
    fn graphics_without_a_speed_show_their_name() {
        let mut art = Art::new();
        // the section in words, how high the dashboard is, and the places of the third and fourth detail
        let mut look = |ghz: Option<f32>, knows_speed, hidden: &[u8], second: &str, name: &str| {
            let mut s = Settings::default();
            s.set_mode(Mode::Nightmare, &[Section::Gpu]);
            hidden.iter().for_each(|d| s.toggle_detail(Section::Gpu, *d));
            let gpu = r::Gpu {
                used: Some(12.0),
                memory_gb: Some(1.2),
                total_gb: Some(8.0),
                top: Some(("Chrome".into(), "8%".into())),
                second: Some((second.into(), "2%".into())),
                name: Some(name.into()),
                ghz,
                max_ghz: ghz.map(|_| 1.3),
                knows_speed,
                ..Default::default()
            };
            let now = Readings { gpu, ..Default::default() };
            let seen = draw(&mut art, &s, &now, 1.0, 1.0);
            let said = seen.words.iter().find(|w| w.action == Action::Section(Section::Gpu)).unwrap().label.clone();
            (["Discord", "0.8 of 1.3 GHz", "Iris Xe"].map(|w| said.contains(w)), height(&s, &now), seen.hints)
        };
        let (gave, never) = ((Some(0.8), Some(true)), (None, Some(false)));
        let (missed, not_asked) = ((None, Some(true)), (None, None));
        let mut short = |(ghz, knows): (Option<f32>, Option<bool>), hidden: &[u8]| {
            let (said, high, _) = look(ghz, knows, hidden, "Discord", "Iris Xe");
            (said, high)
        };
        let (said, high) = short(gave, &[]);
        assert_eq!(said, [true, true, false]);
        assert_eq!(short(never, &[]), ([true, false, true], high));
        // the name does not come and go with a missed reading, nor before the driver was asked
        for speed in [missed, not_asked] {
            assert_eq!(short(speed, &[]), ([true, false, false], high));
        }
        assert_eq!(short(missed, &[part::THIRD]).1, short(gave, &[part::THIRD]).1);
        // it goes with the tick of Speed
        for speed in [gave, never, missed, not_asked] {
            assert_eq!(short(speed, &[part::FOURTH]).0, [true, false, false]);
        }
        // long names are cut, and never touch
        for second in ["Discord", "A program with a very long name indeed"] {
            let name = "GeForce RTX 4070 Laptop with a name that never ends";
            let hints = look(None, Some(false), &[], second, name).2;
            // the icon has the name too, but it comes first
            let find = |t: &str| hints.iter().rfind(|h| h.text.contains(t)).unwrap_or_else(|| panic!("{t}")).area;
            let (left, right) = (find("econd most GPU"), find(name));
            assert!(left.x + left.w < right.x && right.x + right.w <= RIGHT + 0.5, "{second}");
        }
    }
}
