//! The right-click menu: laid out, drawn and changed here. The window around it is the system's part.

use super::canvas::*;
use super::icons::Icon;
use super::text::Weight::{self, *};
use super::widgets::*;
use crate::model::*;
use crate::settings;
use tiny_skia::Pixmap;

pub const WIDTH: f32 = 316.0;
/// Room around the menu for its shadow.
pub const MARGIN: f32 = 40.0;
const X: f32 = 13.0;
const W: f32 = WIDTH - 2.0 * X;

pub struct Menu {
    pub open: Option<Section>,
    pub colour_for: Option<Section>,
    pub picker: bool,
    pub hover: Option<Action>,
    pub focus: Option<Action>,
    /// The ring around the focus only shows once the keyboard is used.
    pub keyboard: bool,
    pub scroll: f32,
    /// Height of everything, and of the part that fits on the screen.
    pub full: f32,
    pub seen: f32,
    pub widgets: Vec<Widget>,
    pub town_text: String,
    pub towns: Vec<Town>,
    /// "Looking...", "Nothing found" and the like.
    pub town_note: &'static str,
    pub zone_text: String,
    pub zones: Vec<Zone>,
    pub code: String,
    hue: f32,
    pub start_with_computer: bool,
}

/// What the caller has to do after a click.
#[derive(Clone, PartialEq, Debug)]
pub enum After {
    /// Settings changed: save them and draw again.
    Changed,
    /// Only the menu itself looks different.
    Redraw,
    FindTown(String),
    StartWithComputer(bool),
    About,
    Quit,
}

impl Menu {
    pub fn new(start_with_computer: bool) -> Self {
        Menu {
            open: None,
            colour_for: None,
            picker: false,
            hover: None,
            focus: None,
            keyboard: false,
            scroll: 0.0,
            full: 0.0,
            seen: 0.0,
            widgets: Vec::new(),
            town_text: String::new(),
            towns: Vec::new(),
            town_note: "",
            zone_text: String::new(),
            zones: Vec::new(),
            code: String::new(),
            hue: 0.5,
            start_with_computer,
        }
    }

    /// `most` is the height that fits on the screen.
    pub fn draw(&mut self, art: &mut Art, s: &Settings, sections: &[Section], scale: f32, most: f32) -> Pixmap {
        let mut measure = Page { c: None, m: self, s, sections, widgets: Vec::new() };
        let full = measure.all();
        self.full = full;
        self.seen = full.min(most);
        self.scroll = self.scroll.clamp(0.0, self.full - self.seen);

        let mut c = Canvas::new(art, WIDTH + 2.0 * MARGIN, self.seen + 2.0 * MARGIN, scale);
        let area = Area::new(MARGIN, MARGIN, WIDTH, self.seen);
        c.glow(area, 16.0, 34.0, 8.0, Rgb(0).alpha(0.6));
        c.fill(area, 16.0, BACK);
        c.outline(area, 16.0, 1.0, Rgb(0xffffff).alpha(0.14));
        let scrolls = self.full > self.seen;
        if scrolls {
            c.clip(Area::new(MARGIN + 1.0, MARGIN + 1.0, WIDTH - 2.0, self.seen - 2.0));
        }
        c.offset = (MARGIN, MARGIN - self.scroll);
        let mut page = Page { c: Some(c), m: self, s, sections, widgets: Vec::new() };
        page.all();
        let Page { c, widgets, .. } = page;
        let mut c = c.expect("set above");
        self.widgets = widgets;
        if scrolls {
            c.offset = (MARGIN, MARGIN);
            let (track, bar) = (self.seen - 16.0, self.seen / self.full);
            let y = 8.0 + track * self.scroll / self.full;
            c.fill(Area::new(WIDTH - 7.0, y, 4.0, track * bar), 2.0, Rgb(0xffffff).alpha(0.25));
            c.unclip();
        }
        c.finish()
    }

    /// `x` and `y` are inside the menu, without its margin.
    pub fn at(&self, x: f32, y: f32) -> Option<&Widget> {
        if y < 0.0 || y >= self.seen {
            return None;
        }
        self.widgets.iter().rev().find(|w| w.area.has(x, y + self.scroll))
    }

    pub fn find(&self, a: &Action) -> Option<&Widget> {
        self.widgets.iter().find(|w| w.action == *a)
    }

    /// Scrolls so the focus can be seen.
    pub fn reveal(&mut self) {
        let Some(area) = self.focus.as_ref().and_then(|f| self.find(f)).map(|w| w.area) else { return };
        if area.y - 8.0 < self.scroll {
            self.scroll = area.y - 8.0;
        } else if area.y + area.h + 8.0 > self.scroll + self.seen {
            self.scroll = area.y + area.h + 8.0 - self.seen;
        }
        self.scroll = self.scroll.clamp(0.0, (self.full - self.seen).max(0.0));
    }

    fn paint(&mut self, s: &mut Settings, sections: &[Section], c: Rgb) {
        match self.colour_for {
            Some(one) => _ = s.custom.insert(one, c),
            None => sections.iter().filter(|s| s.is_hardware()).for_each(|&one| _ = s.custom.insert(one, c)),
        }
        self.code = format!("{:06x}", c.0);
    }

    fn current(&self, s: &Settings, sections: &[Section]) -> Option<Rgb> {
        match self.colour_for {
            Some(one) => Some(s.custom_colour(one)),
            None => {
                let mut all = sections.iter().filter(|s| s.is_hardware()).map(|&x| s.custom_colour(x));
                let first = all.next()?;
                all.all(|c| c == first).then_some(first)
            }
        }
    }

    fn sync_picker(&mut self, s: &Settings, sections: &[Section]) {
        let c = self.current(s, sections).unwrap_or(Rgb(0x42c6eb));
        self.code = format!("{:06x}", c.0);
        self.hue = to_hsv(c).0;
    }

    pub fn act(&mut self, a: &Action, s: &mut Settings, sections: &[Section]) -> After {
        match a {
            Action::Mode(m) => s.set_mode(*m, sections),
            Action::Section(x) => s.toggle_section(*x),
            Action::Detail(x, d) => s.toggle_detail(*x, *d),
            Action::Theme(t) => {
                s.set_theme(*t, sections);
                if *t == Theme::Custom {
                    self.open = None;
                }
                self.sync_picker(s, sections);
            }
            Action::Colour(c) => {
                self.paint(s, sections, *c);
                self.picker = false;
            }
            Action::Span(v) => s.span = *v,
            Action::Size(v) => s.size = *v,
            Action::OnTop => s.on_top = !s.on_top,
            Action::Town(i) => {
                if let Some(t) = self.towns.get(*i) {
                    s.town = Some(t.clone());
                }
                self.towns.clear();
                self.town_text.clear();
                self.town_note = "";
            }
            Action::Zone(i) => {
                if let Some(z) = self.zones.get(*i) {
                    s.zone = Some(z.clone());
                }
                self.zone_text.clear();
                self.zones.clear();
            }
            Action::Open(x) => {
                self.open = if self.open == Some(*x) { None } else { Some(*x) };
                return After::Redraw;
            }
            Action::ColourFor(x) => {
                self.colour_for = *x;
                self.sync_picker(s, sections);
                return After::Redraw;
            }
            Action::AnyColour => {
                self.picker = !self.picker;
                self.sync_picker(s, sections);
                return After::Redraw;
            }
            Action::FindTown if self.town_text.trim().chars().count() > 1 => {
                self.town_note = "Looking...";
                self.towns.clear();
                return After::FindTown(self.town_text.trim().to_string());
            }
            Action::StartWithComputer => {
                self.start_with_computer = !self.start_with_computer;
                return After::StartWithComputer(self.start_with_computer);
            }
            Action::About => return After::About,
            Action::Quit => return After::Quit,
            _ => return After::Redraw,
        }
        After::Changed
    }

    /// Pressing or dragging on a slider or on the colour picker. Returns false for anything else.
    pub fn drag(&mut self, a: &Action, x: f32, y: f32, s: &mut Settings, sections: &[Section]) -> bool {
        let Some(area) = self.find(a).map(|w| w.area) else { return false };
        let part = |v: f32, from: f32, size: f32| ((v - from) / size).clamp(0.0, 1.0);
        let (px, py) = (part(x, area.x, area.w), part(y + self.scroll, area.y, area.h));
        match a {
            Action::Transparency => {
                let v = part(x, area.x + 8.0, area.w - 16.0) * 90.0;
                s.clear = ((v / 5.0).round() * 5.0) as u8;
            }
            Action::Shade => self.paint(s, sections, hsv(self.hue, px, 1.0 - py)),
            Action::Hue => {
                self.hue = px.min(0.999);
                let (_, sat, v) = to_hsv(self.current(s, sections).unwrap_or(Rgb(0x42c6eb)));
                self.paint(s, sections, hsv(self.hue, sat.max(0.05), v.max(0.05)));
            }
            _ => return false,
        }
        true
    }

    /// Left and right on a slider or the picker, one step at a time.
    pub fn nudge(&mut self, a: &Action, up: bool, s: &mut Settings, sections: &[Section]) -> bool {
        let by = if up { 1.0 } else { -1.0 };
        match a {
            Action::Transparency => s.clear = (s.clear as i32 + by as i32 * 5).clamp(0, 90) as u8,
            Action::Hue | Action::Shade => {
                let (_, sat, v) = to_hsv(self.current(s, sections).unwrap_or(Rgb(0x42c6eb)));
                if *a == Action::Hue {
                    self.hue = (self.hue + by * 0.02).clamp(0.0, 0.999);
                    self.paint(s, sections, hsv(self.hue, sat.max(0.05), v.max(0.05)));
                } else {
                    self.paint(s, sections, hsv(self.hue, sat + by * 0.05, v));
                }
            }
            _ => return false,
        }
        true
    }

    /// The text box that has the focus, if any.
    fn typing(&mut self) -> Option<&mut String> {
        match self.focus {
            Some(Action::TownBox) => Some(&mut self.town_text),
            Some(Action::ZoneBox) => Some(&mut self.zone_text),
            Some(Action::ColourCode) => Some(&mut self.code),
            _ => None,
        }
    }

    pub fn is_typing(&mut self) -> bool {
        self.typing().is_some()
    }

    /// A typed or pasted text; `None` removes the last letter. True when the settings changed too.
    pub fn write(&mut self, text: Option<&str>, s: &mut Settings, sections: &[Section]) -> bool {
        let code = self.focus == Some(Action::ColourCode);
        let Some(line) = self.typing() else { return false };
        match text {
            None => _ = line.pop(),
            Some(t) => {
                for c in t.chars().filter(|c| !c.is_control()) {
                    if line.chars().count() < if code { 6 } else { 60 } && (!code || c.is_ascii_hexdigit()) {
                        line.push(c);
                    }
                }
            }
        }
        if let Some(c) = code.then(|| settings::colour(&self.code)).flatten() {
            self.hue = to_hsv(c).0;
            self.paint(s, sections, c);
            return true;
        }
        false
    }
}

/// Shares out a row between buttons: equal parts, but never less than each needs.
fn share_out(total: f32, needs: &[f32]) -> Vec<f32> {
    let mut fixed = vec![false; needs.len()];
    loop {
        let taken: f32 = needs.iter().zip(&fixed).filter(|(_, f)| **f).map(|(n, _)| n).sum();
        let left = fixed.iter().filter(|f| !**f).count().max(1);
        let each = (total - taken) / left as f32;
        let Some(i) = (0..needs.len()).find(|&i| !fixed[i] && needs[i] > each) else {
            return needs.iter().zip(&fixed).map(|(n, f)| if *f { *n } else { each }).collect();
        };
        fixed[i] = true;
    }
}

struct Page<'a, 'm> {
    c: Option<Canvas<'a>>,
    m: &'m Menu,
    s: &'m Settings,
    sections: &'m [Section],
    widgets: Vec<Widget>,
}

impl Page<'_, '_> {
    /// Adds a widget and draws its hover shade and focus ring.
    fn add(&mut self, w: Widget, shade: bool) {
        let hovered = shade && self.m.hover.as_ref() == Some(&w.action);
        let focused = self.m.keyboard && self.m.focus.as_ref() == Some(&w.action);
        if let Some(c) = &mut self.c {
            if hovered {
                hover(c, w.area);
            }
            if focused {
                focus_ring(c, w.area);
            }
        }
        self.widgets.push(w);
    }

    fn text(&mut self, t: &str, x: f32, y: f32, size: f32, w: Weight, colour: impl Into<Colour>) {
        if let Some(c) = &mut self.c {
            c.text(t, x, y, size, w, colour);
        }
    }

    fn icon(&mut self, i: Icon, x: f32, y: f32, size: f32, colour: impl Into<Colour>) {
        if let Some(c) = &mut self.c {
            c.icon(i, x, y, size, colour);
        }
    }

    fn heading(&mut self, t: &str, y: f32) -> f32 {
        self.text(t, X + 4.0, y + 1.0, 12.0, Medium, DIM);
        y + 21.6
    }

    fn all(&mut self) -> f32 {
        let mut y = self.heading("How much to show", 15.0);
        y = self.modes(y);
        y = self.heading("Sections", y + 14.0);
        for s in self.sections {
            y = self.section(*s, y);
        }
        y = self.heading("Theme", y + 14.0);
        y = self.themes(y);
        if self.s.theme == Theme::Custom {
            y = self.palette(y + 8.0);
        }
        y = self.heading("Settings", y + 14.0);
        y = self.options(y);
        self.foot(y + 10.0)
    }

    fn modes(&mut self, y: f32) -> f32 {
        let now = self.s.matching_mode(self.sections);
        if let Some(c) = &mut self.c {
            c.fill(Area::new(X, y, W, 66.5), 11.0, Rgb(0).alpha(0.33));
            let needs = Mode::ALL.map(|m| c.width(m.title(), Regular, 13.5) + 8.0);
            let mut x = X + 3.0;
            for (m, w) in Mode::ALL.into_iter().zip(share_out(W - 18.0, &needs)) {
                let area = Area::new(x, y + 3.0, w, 60.5);
                let on = now == Some(m);
                self.radio(Action::Mode(m), m.title(), area, on);
                let colour = if on { ON_GOLD } else { SOFT };
                let c = self.c.as_mut().expect("drawing");
                c.icon(m.icon(), x + w / 2.0 - 14.0, y + 9.0, 28.0, colour);
                c.text_middle(m.title(), x + w / 2.0, y + 40.0, 13.5, if on { Medium } else { Regular }, colour);
                x += w + 4.0;
            }
            let looked_at = [&self.m.hover, &self.m.focus].into_iter().find_map(|a| match a {
                Some(Action::Mode(m)) => Some(m.adds()),
                _ => None,
            });
            let hint = looked_at.unwrap_or(now.map_or("Your own mix of details", Mode::adds));
            let c = self.c.as_mut().expect("drawing");
            c.text_middle(hint, X + W / 2.0, y + 73.5, 12.0, Regular, SOFT);
        }
        y + 88.1
    }

    /// A button in a row of choices, gold when chosen.
    fn radio(&mut self, a: Action, label: &str, area: Area, on: bool) {
        if on && let Some(c) = &mut self.c {
            c.fill(area, 8.0, GOLD);
        }
        self.add(Widget::new(a, Role::Radio, label, area).checked(on), !on);
    }

    fn switch(&mut self, a: Action, label: &str, y: f32, on: bool) {
        let area = Area::new(X + W - 42.0, y + 0.5, 42.0, 30.0);
        self.add(Widget::new(a, Role::Switch, label, area).checked(on), true);
        if let Some(c) = &mut self.c {
            let x = area.x + 5.0;
            if on {
                c.fill(Area::new(x, y + 6.5, 32.0, 18.0), 9.0, GOLD);
            } else {
                c.fill(Area::new(x, y + 6.5, 32.0, 18.0), 9.0, Rgb(0xffffff).alpha(0.17));
            }
            c.circle(x + if on { 23.0 } else { 9.0 }, y + 15.5, 6.0, Rgb(0xffffff));
        }
    }

    fn section(&mut self, s: Section, y: f32) -> f32 {
        let on = self.s.has(s);
        let open = self.m.open == Some(s);
        let count = if on { format!("{} of {}", self.s.count(s), s.details().len()) } else { "hidden".into() };
        let go = Area::new(X, y + 1.5, W - 42.0, 28.0);
        let label = format!("{}, {count}", s.title());
        self.add(Widget::new(Action::Open(s), Role::Button, label, go).expanded(open), true);
        let dim = if on { 1.0 } else { 0.5 };
        self.icon(s.icon(), X + 5.0, y + 5.5, 20.0, spectrum(s).alpha(dim));
        self.text(&s.title(), X + 35.0, y + 6.7, 13.5, Regular, BRIGHT.alpha(dim));
        if let Some(c) = &mut self.c {
            let right = go.x + go.w - 27.0;
            c.text_right(&count, right, y + 8.2, 11.5, Regular, DIM.alpha(dim));
            let turn = if open { 90.0 } else { 0.0 };
            c.icon_with(Icon::Chev, right + 6.0, y + 8.5, 14.0, DIM.alpha(dim), Some(2.5), turn);
        }
        self.switch(Action::Section(s), &format!("Show {}", s.title()), y, on);
        if open { self.details(s, y + 33.0) } else { y + 31.0 }
    }

    fn details(&mut self, s: Section, y: f32) -> f32 {
        let list = s.details();
        let rows = list.len().div_ceil(2) as f32;
        let mut h = 10.0 + rows * 24.25 + (rows - 1.0);
        let extra = match s {
            Section::Weather => 34.0 + self.m.towns.len() as f32 * 25.0 + if self.m.town_note.is_empty() { 0.0 } else { 20.0 },
            Section::Clock => 34.0 + self.m.zones.len() as f32 * 25.0,
            _ => 0.0,
        };
        h += extra;
        if let Some(c) = &mut self.c {
            c.fill(Area::new(X, y, W, h), 10.0, Rgb(0).alpha(0.27));
        }
        let w = (W - 14.0) / 2.0;
        for (i, (_, label)) in list.iter().enumerate() {
            let on = self.s.has_detail(s, i as u8);
            let area = Area::new(X + 5.0 + (i % 2) as f32 * (w + 4.0), y + 5.0 + (i / 2) as f32 * 25.25, w, 24.25);
            self.add(Widget::new(Action::Detail(s, i as u8), Role::Check, *label, area).checked(on), true);
            let Some(c) = &mut self.c else { continue };
            let tick = Area::new(area.x + 5.0, area.y + 5.1, 14.0, 14.0);
            if on {
                c.fill(tick, 4.0, GOLD);
                let at = |x: f32, dy: f32| (tick.x + x, tick.y + dy);
                c.curve(&[at(3.6, 7.3), at(6.0, 9.8), at(10.4, 4.3)], ON_GOLD.into(), 1.8, None, None);
            } else {
                c.outline(tick, 4.0, 1.5, Rgb(0x7d76a3));
            }
            c.text(label, area.x + 26.0, area.y + 5.0, 12.5, Regular, if on { BRIGHT } else { DIM });
        }
        let below = y + h - extra + 1.0;
        match s {
            Section::Weather => self.town(below),
            Section::Clock => self.zone(below),
            _ => {}
        }
        let mut end = y + h + 8.0;
        if s == Section::Weather {
            let lines = if self.s.has(s) {
                ["Updates every 30 minutes. Switch weather off and", "it stops updating and never goes online."]
            } else {
                ["Weather is off: it does not update or go online.", ""]
            };
            for line in lines.iter().filter(|l| !l.is_empty()) {
                self.text(line, X + 4.0, end - 1.0, 12.0, Regular, SOFT);
                end += 16.8;
            }
            end += 6.0;
        }
        end
    }

    fn edit(&mut self, a: Action, label: &str, area: Area, text: &str, empty: &str) {
        let typing = self.m.focus.as_ref() == Some(&a);
        if let Some(c) = &mut self.c {
            text_box(c, area, text, empty, typing);
        }
        self.widgets.push(Widget::new(a, Role::Edit, label, area).value(text));
    }

    fn town(&mut self, y: f32) {
        let empty = self.s.town.as_ref().map_or("Type your town".into(), |t| format!("{} (type to change)", t.name));
        let empty = self.c.as_ref().map_or(empty.clone(), |c| c.art.fonts.fit(&empty, Regular, 12.5, W - 82.0));
        self.edit(Action::TownBox, "Town", Area::new(X + 5.0, y, W - 64.0, 28.0), &self.m.town_text, &empty);
        let find = Area::new(X + W - 55.0, y, 50.0, 28.0);
        if let Some(c) = &mut self.c {
            c.fill(find, 8.0, Rgb(0xffffff).alpha(0.09));
            c.text_middle("Find", find.middle().0, y + 7.0, 12.5, Regular, BRIGHT);
        }
        self.add(Widget::new(Action::FindTown, Role::Button, "Find town", find), true);
        let mut at = y + 31.0;
        if !self.m.town_note.is_empty() {
            self.text(self.m.town_note, X + 10.0, at + 2.0, 12.0, Regular, SOFT);
            at += 20.0;
        }
        for (i, t) in self.m.towns.iter().enumerate() {
            self.choice(Action::Town(i), &t.name, at + i as f32 * 25.0);
        }
    }

    fn zone(&mut self, y: f32) {
        let empty = self.s.zone.as_ref().map_or("Second time zone: type a city".into(), |z| format!("{} (type to change)", z.city));
        self.edit(Action::ZoneBox, "City of the second time zone", Area::new(X + 5.0, y, W - 10.0, 28.0), &self.m.zone_text, &empty);
        for (i, z) in self.m.zones.iter().enumerate() {
            self.choice(Action::Zone(i), &z.city, y + 31.0 + i as f32 * 25.0);
        }
    }

    fn choice(&mut self, a: Action, label: &str, y: f32) {
        self.add(Widget::new(a, Role::Button, label, Area::new(X + 5.0, y, W - 10.0, 24.0)), true);
        let short = self.c.as_ref().map(|c| c.art.fonts.fit(label, Regular, 12.5, W - 28.0));
        self.text(&short.unwrap_or_default(), X + 14.0, y + 5.0, 12.5, Regular, BRIGHT);
    }

    fn themes(&mut self, y: f32) -> f32 {
        let hardware: Vec<Section> = self.sections.iter().copied().filter(|s| s.is_hardware()).collect();
        for (i, t) in Theme::ALL.into_iter().enumerate() {
            let x = X + i as f32 * (W - 58.0) / 3.0;
            let on = self.s.theme == t;
            self.add(Widget::new(Action::Theme(t), Role::Radio, t.title(), Area::new(x, y, 58.0, 57.95)).checked(on), true);
            let Some(c) = &mut self.c else { continue };
            let (cx, cy) = (x + 29.0, y + 19.0);
            let circle = Area::new(cx - 14.0, cy - 14.0, 28.0, 28.0);
            match t {
                Theme::Spectrum => {
                    c.fill_gradient(circle, 14.0, true, &[(0.0, Rgb(0xf5a63c)), (0.4, Rgb(0x46dc6e)), (0.6, Rgb(0x42c6eb)), (1.0, Rgb(0xf264cc))])
                }
                Theme::Gold => c.circle(cx, cy, 14.0, GOLD),
                Theme::Matrix => c.circle(cx, cy, 14.0, Rgb(0x2bff6a)),
                Theme::Custom => {
                    let wheel: Vec<Rgb> = hardware.iter().chain(hardware.first()).map(|&s| self.s.custom_colour(s)).collect();
                    c.wheel(cx, cy, 14.0, &wheel);
                }
            }
            if on {
                c.ring(cx, cy, 17.0, 2.0, GOLD);
            } else {
                c.ring(cx, cy, 16.5, 1.0, Rgb(0xffffff).alpha(0.19));
            }
            c.text_middle(t.title(), cx, y + 38.0, 11.5, Regular, if on { Rgb(0xffffff) } else { SOFT });
        }
        y + 57.95
    }

    fn palette(&mut self, y: f32) -> f32 {
        let picker = self.m.picker;
        let h = 137.6 + if picker { 146.0 } else { 0.0 };
        if let Some(c) = &mut self.c {
            c.fill(Area::new(X, y, W, h), 10.0, Rgb(0).alpha(0.27));
        }
        let (x0, room) = (X + 8.0, W - 16.0);
        let mut list = vec![None];
        list.extend(self.sections.iter().filter(|s| s.is_hardware()).map(|s| Some(*s)));
        let w = (room - 3.0 * (list.len() - 1) as f32) / list.len() as f32;
        for (i, target) in list.iter().enumerate() {
            let area = Area::new(x0 + i as f32 * (w + 3.0), y + 8.0, w, 32.0);
            let on = self.m.colour_for == *target;
            if on && let Some(c) = &mut self.c {
                c.fill(area, 8.0, Rgb(0xffffff).alpha(0.14));
                c.outline(area, 8.0, 1.5, GOLD);
            }
            let label = target.map_or("All sections".into(), Section::title);
            self.add(Widget::new(Action::ColourFor(*target), Role::Radio, label, area).checked(on), true);
            let Some(c) = &mut self.c else { continue };
            let cx = area.middle().0;
            match target {
                None => c.text_middle("All", cx, y + 16.9, 12.5, Regular, BRIGHT),
                Some(s) => {
                    let letter = if let Section::Drive(l) = s { l.to_string() } else { String::new() };
                    let extra = if letter.is_empty() { 0.0 } else { 2.0 + c.width(&letter, Regular, 10.0) };
                    let x = cx - (19.0 + extra) / 2.0;
                    c.icon(s.icon(), x, y + 14.5, 19.0, self.s.custom_colour(*s));
                    c.text(&letter, x + 21.0, y + 18.5, 10.0, Regular, SOFT);
                }
            }
        }
        let what = match self.m.colour_for {
            None => "all sections".into(),
            Some(Section::Drive(l)) => format!("drive {l}:"),
            Some(Section::Net) => "network".into(),
            Some(s) => s.title(),
        };
        self.text(&format!("Colour for {what}"), X + 10.0, y + 48.0, 12.0, Regular, SOFT);
        let now = self.m.current(self.s, self.sections);
        let step = room / 7.0;
        for i in 0..=PALETTE.len() {
            let (cx, cy) = (x0 + step * ((i % 7) as f32 + 0.5), y + 82.6 + (i / 7) as f32 * 34.0);
            let area = Area::new(cx - 13.0, cy - 13.0, 26.0, 26.0);
            let (action, label, on) = match PALETTE.get(i) {
                Some((name, c)) => (Action::Colour(*c), *name, now == Some(*c)),
                None => (Action::AnyColour, "Any colour", now.is_some_and(|c| PALETTE.iter().all(|p| p.1 != c))),
            };
            let bigger = if self.m.hover.as_ref() == Some(&action) { 1.12 } else { 1.0 };
            let role = if i < PALETTE.len() { Role::Radio } else { Role::Button };
            let mut widget = Widget::new(action, role, label, area).checked(on);
            if role == Role::Button {
                widget = widget.expanded(picker);
            }
            self.add(widget, false);
            let Some(c) = &mut self.c else { continue };
            match PALETTE.get(i) {
                Some((_, colour)) => c.circle(cx, cy, 13.0 * bigger, *colour),
                None => c.wheel(cx, cy, 13.0 * bigger, &[0xff5a5a, 0xffe14d, 0x46dc6e, 0x42c6eb, 0xa084ff, 0xf264cc, 0xff5a5a].map(Rgb)),
            }
            if on {
                c.ring(cx, cy, 16.0, 2.0, Rgb(0xffffff));
            }
        }
        if picker {
            self.picker(x0, y + 137.6, room, now.unwrap_or(Rgb(0x42c6eb)));
        }
        y + h
    }

    fn picker(&mut self, x: f32, y: f32, w: f32, now: Rgb) {
        let shades = Area::new(x, y, w, 84.0);
        let hues = Area::new(x, y + 92.0, w, 12.0);
        let (_, sat, v) = to_hsv(now);
        if let Some(c) = &mut self.c {
            c.shades(shades, self.m.hue);
            c.ring(x + sat * w, y + (1.0 - v) * 84.0, 5.0, 2.0, Rgb(0xffffff));
            c.hues(hues);
            c.ring((x + self.m.hue * w).clamp(x + 6.0, x + w - 6.0), y + 98.0, 6.0, 2.0, Rgb(0xffffff));
        }
        self.add(Widget::new(Action::Shade, Role::Slider, "Shade", shades).value(format!("{}%", (sat * 100.0).round())), false);
        self.add(Widget::new(Action::Hue, Role::Slider, "Colour", hues).value(format!("{}%", (self.m.hue * 100.0).round())), false);
        self.text("Colour code   #", x + 2.0, y + 117.0, 12.0, Regular, SOFT);
        self.edit(Action::ColourCode, "Colour code", Area::new(x + 94.0, y + 111.0, 84.0, 27.0), &self.m.code, "42c6eb");
    }

    fn line(&mut self, icon: Icon, label: &str, y: f32) {
        self.icon(icon, X + 5.0, y + 6.0, 19.0, DIM);
        self.text(label, X + 34.0, y + 6.7, 13.5, Regular, BRIGHT);
    }

    /// A row of small choices at the right side.
    fn pick(&mut self, y: f32, list: &[(Action, &str, bool)]) {
        let x0 = X + W - 176.0;
        let Some(c) = &mut self.c else { return };
        c.fill(Area::new(x0, y + 0.7, 176.0, 29.6), 11.0, Rgb(0).alpha(0.33));
        let needs: Vec<f32> = list.iter().map(|(_, t, _)| c.width(t, Regular, 12.0) + 4.0).collect();
        let mut x = x0 + 3.0;
        let room = 170.0 - 4.0 * (list.len() - 1) as f32;
        for ((a, label, on), w) in list.iter().zip(share_out(room, &needs)) {
            self.radio(a.clone(), label, Area::new(x, y + 3.7, w, 23.6), *on);
            let (weight, colour) = if *on { (Medium, ON_GOLD) } else { (Regular, SOFT) };
            let c = self.c.as_mut().expect("drawing");
            c.text_middle(label, x + w / 2.0, y + 8.7, 12.0, weight, colour);
            x += w + 4.0;
        }
    }

    fn options(&mut self, y: f32) -> f32 {
        let at = |i: usize| y + i as f32 * 31.0;
        let s = self.s;
        self.line(Icon::Past, "Graphs", at(0));
        self.pick(at(0), &Span::ALL.map(|v| (Action::Span(v), v.button(), s.span == v)));
        self.line(Icon::Size, "Size", at(1));
        self.pick(at(1), &Size::ALL.map(|v| (Action::Size(v), v.title(), s.size == v)));

        self.line(Icon::Drop, "Transparency", at(2));
        let value = format!("{}%", s.clear);
        let slider = Area::new(X + W - 151.2, at(2) + 7.5, 112.0, 16.0);
        if let Some(c) = &mut self.c {
            let knob = slider.x + 8.0 + (slider.w - 16.0) * s.clear as f32 / 90.0;
            let track = Area::new(slider.x, slider.y + 5.0, slider.w, 6.0);
            c.fill(track, 3.0, Rgb(0xffffff).alpha(0.17));
            c.fill(Area { w: knob - slider.x, ..track }, 3.0, GOLD);
            c.circle(knob, slider.y + 8.0, 7.5, GOLD);
            c.text_right(&value, X + W, at(2) + 8.7, 12.0, Regular, SOFT);
        }
        self.add(Widget::new(Action::Transparency, Role::Slider, "Transparency", slider).value(value), false);

        self.line(Icon::Cloud, "Weather", at(3));
        let note = if s.has(Section::Weather) { "every 30 min, never when off" } else { "off, no updates" };
        if let Some(c) = &mut self.c {
            c.text_right(note, X + W - 5.0, at(3) + 8.7, 12.0, Regular, SOFT);
        }
        self.line(Icon::Pin, "Always on top", at(4));
        self.switch(Action::OnTop, "Always on top", at(4), s.on_top);
        self.line(Icon::Power, "Start with the computer", at(5));
        self.switch(Action::StartWithComputer, "Start with the computer", at(5), self.m.start_with_computer);
        at(6)
    }

    fn foot(&mut self, y: f32) -> f32 {
        if let Some(c) = &mut self.c {
            c.fill(Area::new(X, y, W, 1.0), 0.0, Rgb(0xffffff).alpha(0.11));
        }
        let w = (W - 6.0) / 2.0;
        for (i, (a, icon, label)) in [(Action::About, Icon::Info, "About"), (Action::Quit, Icon::Quit, "Quit")].into_iter().enumerate() {
            let area = Area::new(X + i as f32 * (w + 6.0), y + 10.0, w, 29.55);
            self.add(Widget::new(a, Role::Button, label, area), true);
            let Some(c) = &mut self.c else { continue };
            let x = area.middle().0 - (24.0 + c.width(label, Regular, 13.5)) / 2.0;
            c.icon(icon, x, y + 16.3, 17.0, DIM);
            c.text(label, x + 24.0, y + 16.0, 13.5, Regular, BRIGHT);
        }
        y + 39.55 + X
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_get_more_room() {
        let w = share_out(257.0, &[41.7, 46.2, 55.2, 73.6]);
        assert_eq!(w[3], 73.6);
        assert!((w[0] - 61.13).abs() < 0.01 && w[0] == w[2]);
        assert!((w.iter().sum::<f32>() - 257.0).abs() < 0.01);
    }
}
