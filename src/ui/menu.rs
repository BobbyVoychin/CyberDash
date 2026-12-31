// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The right-click menu: laid out, drawn and changed here. The window around it is the system's part.

use super::canvas::*;
use super::icons::Icon;
use super::text::Weight::{self, *};
use super::widgets::*;
use crate::model::*;
use crate::readings::{self, Readings, State};
use crate::settings;
use tiny_skia::Pixmap;

pub const WIDTH: f32 = 316.0;
/// Room around the menu for its shadow.
pub const MARGIN: f32 = 40.0;
const X: f32 = 13.0;
const W: f32 = WIDTH - 2.0 * X;
/// Where the names of the sections start, and where what belongs to them ends, before the arrow.
const NAME: f32 = X + 31.0;
const NOTE: f32 = X + W - 69.0;

/// Beside everything the tinfoil hat keeps off.
const HAT_OFF: &str = "off: Tinfoil hat";
/// While the answer to a search is on its way.
pub const LOOKING: &str = "Looking...";
/// Under the big cities out of the list of the operating system.
const OTHERS: &str = "Not the one? Click Find for more.";
pub const HAT_SAYS: &str = "CyberDash sends nothing over the network";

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
    /// The town that is typed for one of the clocks, and which clock that is.
    pub typed: String,
    pub towns: Vec<Choice>,
    /// "Looking...", "Nothing found" and the like.
    pub note: &'static str,
    typed_for: Option<Section>,
    pub code: String,
    hue: f32,
    pub start_with_computer: bool,
    /// Largest size that fits on this screen, in percent.
    pub largest: u16,
    pub adapters: bool,
    pub more_graphics: bool,
    pub more_drives: bool,
    pub more_networks: bool,
    /// Also those that are not connected or made by software.
    pub quiet_networks: bool,
    pub help: bool,
}

/// One press of a key on a slider.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Less,
    More,
    MuchLess,
    MuchMore,
    Least,
    Most,
}

impl Step {
    /// The new value, for small and big steps of this size.
    fn from(self, v: f32, small: f32, big: f32, least: f32, most: f32) -> f32 {
        match self {
            Step::Less => v - small,
            Step::More => v + small,
            Step::MuchLess => v - big,
            Step::MuchMore => v + big,
            Step::Least => least,
            Step::Most => most,
        }
        .clamp(least, most)
    }
}

/// What can have its own colour: the hardware that is shown by itself or was switched on.
fn paintable(s: &Settings, now: &Readings) -> Vec<Section> {
    now.sections().into_iter().filter(|x| x.is_hardware() && (!x.is_extra() || s.has(*x))).collect()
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
    /// An email in the user's own program: a new idea, or a call for help.
    Mail {
        idea: bool,
    },
    CopyAddress,
    /// Ask for the internet speed of this network.
    AskSpeed(Section),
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
            typed: String::new(),
            towns: Vec::new(),
            note: "",
            typed_for: None,
            code: String::new(),
            hue: 0.5,
            start_with_computer,
            largest: *SIZES.end(),
            adapters: false,
            more_graphics: false,
            more_drives: false,
            more_networks: false,
            quiet_networks: false,
            help: false,
        }
    }

    /// `most` is the height that fits on the screen.
    pub fn draw(&mut self, art: &mut Art, s: &Settings, now: &Readings, scale: f32, most: f32) -> Pixmap {
        self.forget();
        let mut measure = Page { c: None, m: self, s, now, widgets: Vec::new(), over: None };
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
        let mut page = Page { c: Some(c), m: self, s, now, widgets: Vec::new(), over: None };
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
        self.widgets.iter().rev().find(|w| w.role != Role::Text && w.area.has(x, y + self.scroll))
    }

    /// The clock whose town is being typed.
    fn placing(&self) -> Option<Section> {
        match self.focus {
            Some(Action::TownBox(s) | Action::FindTown(s) | Action::Town(s, _)) => Some(s),
            Some(Action::NoTown) => Some(Section::Clock),
            _ => None,
        }
    }

    /// Stops typing a town and changes nothing. False when none was being typed.
    pub fn leave(&mut self) -> bool {
        let Some(s) = self.placing() else { return false };
        self.focus = Some(Action::Open(s));
        true
    }

    /// What was typed goes as soon as the focus is elsewhere.
    fn forget(&mut self) {
        let placing = self.placing();
        if self.typed_for != placing || placing.is_none() {
            self.typed.clear();
            self.towns.clear();
            self.note = "";
        }
        self.typed_for = placing;
    }

    /// What Enter does in the box for a town. A city that only has the typed text somewhere in its
    /// name, as "York" in "New York", is not what was asked for.
    pub fn enter_town(&self, s: Section) -> Action {
        let typed = self.typed.trim().to_lowercase();
        let sure = |t: &Town| t.place().is_some() || t.name.to_lowercase().starts_with(&typed);
        if self.towns.first().is_some_and(|(t, _)| sure(t)) { Action::Town(s, 0) } else { Action::FindTown(s) }
    }

    /// True over a place that can be clicked to change it.
    pub fn is_place(&self, a: &Action) -> bool {
        matches!(a, Action::TownBox(_)) && self.focus.as_ref() != Some(a)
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

    /// Scrolls so that what was found can be seen, but never past the box itself. True if it moved.
    pub fn show_found(&mut self) -> bool {
        let Some(last) = self.widgets.iter().rfind(|w| matches!(w.action, Action::Town(..) | Action::NoTown)) else { return false };
        let clock = if let Action::Town(s, _) = last.action { s } else { Section::Clock };
        let Some(top) = self.find(&Action::TownBox(clock)).map(|w| w.area.y - 8.0) else { return false };
        let to = self.scroll.max(last.area.y + last.area.h + 8.0 - self.seen).min(top.max(self.scroll.min(top)));
        std::mem::replace(&mut self.scroll, to.clamp(0.0, (self.full - self.seen).max(0.0))) != self.scroll
    }

    fn paint(&mut self, s: &mut Settings, now: &Readings, c: Rgb) {
        match self.colour_for {
            Some(one) => _ = s.custom.insert(one, c),
            None => paintable(s, now).into_iter().for_each(|one| _ = s.custom.insert(one, c)),
        }
        self.code = format!("{:06x}", c.0);
    }

    fn current(&self, s: &Settings, now: &Readings) -> Option<Rgb> {
        match self.colour_for {
            Some(one) => Some(s.custom_colour(one)),
            None => {
                let mut all = paintable(s, now).into_iter().map(|x| s.custom_colour(x));
                let first = all.next()?;
                all.all(|c| c == first).then_some(first)
            }
        }
    }

    fn sync_picker(&mut self, s: &Settings, now: &Readings) {
        let c = self.current(s, now).unwrap_or(Rgb(0x42c6eb));
        self.code = format!("{:06x}", c.0);
        self.hue = to_hsv(c).0;
    }

    pub fn act(&mut self, a: &Action, s: &mut Settings, now: &Readings) -> After {
        match a {
            Action::Mode(m) => s.set_mode(*m, &now.sections()),
            // the second clock is nothing without a town, so that is asked first
            Action::Section(Section::Second) if s.second.is_none() => {
                self.focus = Some(Action::TownBox(Section::Second));
                return After::Redraw;
            }
            Action::Section(x) => s.toggle_section(*x),
            Action::Detail(x, d) => s.toggle_detail(*x, *d),
            Action::Theme(t) => {
                s.set_theme(*t, &now.sections());
                if *t == Theme::Custom {
                    self.open = None;
                }
                self.sync_picker(s, now);
            }
            Action::Colour(c) => {
                self.paint(s, now, *c);
                self.picker = false;
            }
            Action::Span(v) => s.span = *v,
            Action::UseAdapter(id) => {
                s.use_adapter(*id, now);
                self.adapters = false;
            }
            Action::Adapters => {
                self.adapters = !self.adapters;
                return After::Redraw;
            }
            Action::More(Group::Graphics) => {
                self.more_graphics = !self.more_graphics;
                return After::Redraw;
            }
            Action::More(Group::Drives) => {
                self.more_drives = !self.more_drives;
                return After::Redraw;
            }
            Action::More(Group::Networks) => {
                self.more_networks = !self.more_networks;
                return After::Redraw;
            }
            Action::More(Group::Quiet) => {
                self.quiet_networks = !self.quiet_networks;
                return After::Redraw;
            }
            Action::Help => {
                self.help = !self.help;
                return After::Redraw;
            }
            Action::GetHelp => return After::Mail { idea: false },
            Action::Suggest => return After::Mail { idea: true },
            Action::CopyAddress => return After::CopyAddress,
            Action::OnTop => s.on_top = !s.on_top,
            Action::Hat => {
                s.hat = !s.hat;
                self.towns.clear();
                self.note = "";
            }
            Action::Town(clock, i) => {
                let Some((t, _)) = self.towns.get(*i) else { return After::Redraw };
                s.set_town(*clock, Some(t.clone()));
                self.leave();
            }
            Action::NoTown => {
                s.set_town(Section::Clock, None);
                self.leave();
            }
            Action::Open(x) => {
                self.open = if self.open == Some(*x) { None } else { Some(*x) };
                return After::Redraw;
            }
            Action::ColourFor(x) => {
                self.colour_for = *x;
                self.sync_picker(s, now);
                return After::Redraw;
            }
            Action::AnyColour => {
                self.picker = !self.picker;
                self.sync_picker(s, now);
                return After::Redraw;
            }
            Action::FindTown(_) if s.hat => {
                self.note = "Tinfoil hat is on: big cities only.";
                return After::Redraw;
            }
            Action::FindTown(clock) if self.typed.trim().chars().count() > 1 || !self.typed.trim().is_ascii() => {
                self.focus = Some(Action::TownBox(*clock));
                self.note = LOOKING;
                self.towns.clear();
                return After::FindTown(self.typed.trim().to_string());
            }
            Action::StartWithComputer => {
                self.start_with_computer = !self.start_with_computer;
                return After::StartWithComputer(self.start_with_computer);
            }
            Action::InternetSpeed => return After::AskSpeed(Section::Net),
            Action::SpeedOf(s) => return After::AskSpeed(*s),
            Action::About => return After::About,
            Action::Quit => return After::Quit,
            _ => return After::Redraw,
        }
        After::Changed
    }

    /// Pressing or dragging on a slider or on the colour picker. Returns false for anything else.
    pub fn drag(&mut self, a: &Action, x: f32, y: f32, s: &mut Settings, now: &Readings) -> bool {
        let Some(area) = self.find(a).map(|w| w.area) else { return false };
        let part = |v: f32, from: f32, size: f32| ((v - from) / size).clamp(0.0, 1.0);
        let (px, py) = (part(x, area.x, area.w), part(y + self.scroll, area.y, area.h));
        match a {
            Action::Transparency => {
                let v = part(x, area.x + 8.0, area.w - 16.0) * 90.0;
                s.clear = ((v / 5.0).round() * 5.0) as u8;
            }
            Action::Size => {
                let (least, most) = (*SIZES.start() as f32, *SIZES.end() as f32);
                let v = least + part(x, area.x + 8.0, area.w - 16.0) * (most - least);
                s.size = round_size(v).min(self.largest.max(*SIZES.start()));
            }
            Action::Shade => self.paint(s, now, hsv(self.hue, px, 1.0 - py)),
            Action::Hue => {
                self.hue = px.min(0.999);
                let (_, sat, v) = to_hsv(self.current(s, now).unwrap_or(Rgb(0x42c6eb)));
                self.paint(s, now, hsv(self.hue, sat.max(0.05), v.max(0.05)));
            }
            _ => return false,
        }
        true
    }

    /// Keys on a slider or the picker, one step at a time.
    pub fn nudge(&mut self, a: &Action, by: Step, s: &mut Settings, now: &Readings) -> bool {
        match a {
            Action::Transparency => s.clear = by.from(s.clear as f32, 5.0, 10.0, 0.0, 90.0) as u8,
            Action::Size => {
                let (least, most) = (*SIZES.start(), self.largest.clamp(*SIZES.start(), *SIZES.end()));
                s.size = by.from(s.size.min(most) as f32, 1.0, 10.0, least as f32, most as f32) as u16;
            }
            Action::Hue | Action::Shade => {
                let (_, sat, v) = to_hsv(self.current(s, now).unwrap_or(Rgb(0x42c6eb)));
                if *a == Action::Hue {
                    self.hue = by.from(self.hue, 0.02, 0.1, 0.0, 0.999);
                    self.paint(s, now, hsv(self.hue, sat.max(0.05), v.max(0.05)));
                } else {
                    self.paint(s, now, hsv(self.hue, by.from(sat, 0.05, 0.2, 0.0, 1.0), v));
                }
            }
            _ => return false,
        }
        true
    }

    /// A screen reader sets a slider to a number, as read aloud.
    pub fn set(&mut self, a: &Action, to: f32, s: &mut Settings, now: &Readings) -> bool {
        match a {
            Action::Transparency => s.clear = ((to.clamp(0.0, 90.0) / 5.0).round() * 5.0) as u8,
            Action::Size => {
                let most = self.largest.clamp(*SIZES.start(), *SIZES.end());
                s.size = (to.clamp(0.0, 1000.0).round() as u16).clamp(*SIZES.start(), most);
            }
            Action::Hue | Action::Shade => {
                let to = to.clamp(0.0, 100.0) / 100.0;
                let (_, sat, v) = to_hsv(self.current(s, now).unwrap_or(Rgb(0x42c6eb)));
                if *a == Action::Hue {
                    self.hue = to.min(0.999);
                    self.paint(s, now, hsv(self.hue, sat.max(0.05), v.max(0.05)));
                } else {
                    self.paint(s, now, hsv(self.hue, to, v));
                }
            }
            _ => return false,
        }
        true
    }

    /// The text box that has the focus, if any.
    fn typing(&mut self) -> Option<&mut String> {
        match self.focus {
            Some(Action::TownBox(_)) => Some(&mut self.typed),
            Some(Action::ColourCode) => Some(&mut self.code),
            _ => None,
        }
    }

    pub fn is_typing(&mut self) -> bool {
        self.typing().is_some()
    }

    /// A typed or pasted text; `None` removes the last letter. True when the settings changed too.
    pub fn write(&mut self, text: Option<&str>, s: &mut Settings, now: &Readings) -> bool {
        let code = self.focus == Some(Action::ColourCode);
        if matches!(self.focus, Some(Action::TownBox(_))) {
            // what was found belongs to the old text
            self.towns.clear();
            self.note = "";
        }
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
            self.paint(s, now, c);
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
    now: &'m Readings,
    widgets: Vec<Widget>,
    /// What lies over the lines below: the results for a town, or a hint. With its top.
    over: Option<(Over, f32)>,
}

enum Over {
    Found(Section),
    Hint(String),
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
        let all = self.now.sections();
        for s in all.iter().filter(|s| !s.is_extra()) {
            if *s == Section::Net {
                y = self.more(Group::Drives, all.iter().filter(|s| matches!(s, Section::Extra(_))), y);
                y = self.networks(y);
                continue;
            }
            y = self.section(*s, y);
            if *s == Section::Gpu {
                y = self.more(Group::Graphics, all.iter().filter(|s| matches!(s, Section::Card(_))), y);
            }
        }
        y = self.heading("Theme", y + 14.0);
        y = self.themes(y);
        if self.s.theme == Theme::Custom {
            y = self.palette(y + 8.0);
        }
        y = self.heading("Settings", y + 14.0);
        y = self.options(y);
        let end = self.foot(y + 10.0);
        self.lay_over().max(end)
    }

    fn modes(&mut self, y: f32) -> f32 {
        let now = self.s.matching_mode(&self.now.sections());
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
            toggle(c, area, on);
        }
    }

    /// A line that opens when clicked, with a note and an arrow at the right side.
    /// A mark such as "Main" stands beside the label, which gives way to it.
    fn opens(&mut self, a: Action, icon: (Icon, Colour), [label, note, mark]: [&str; 3], say: String, (dim, open): (f32, bool), area: Area) {
        self.add(Widget::new(a, Role::Button, say, area).expanded(open), true);
        let y = area.y - 1.5;
        self.icon(icon.0, X + 5.0, y + 5.5, 20.0, icon.1);
        if let Some(c) = &mut self.c {
            let right = area.x + area.w - 27.0;
            c.text_right(note, right, y + 8.2, 11.5, Regular, DIM.alpha(dim));
            let turn = if open { 90.0 } else { 0.0 };
            c.icon_with(Icon::Chev, right + 6.0, y + 8.5, 14.0, DIM.alpha(dim), Some(2.5), turn);
            let w = if mark.is_empty() { 0.0 } else { c.width(mark, Medium, 10.5) + 12.0 };
            let room = right - c.width(note, Regular, 11.5) - 8.0 - (X + 35.0) - if w > 0.0 { w + 8.0 } else { 0.0 };
            let label = c.art.fonts.fit(label, Regular, 13.5, room);
            let end = c.text(&label, X + 35.0, y + 6.7, 13.5, Regular, BRIGHT.alpha(dim));
            if w > 0.0 {
                c.fill(Area::new(end + 8.0, y + 7.5, w, 16.0), 8.0, GOLD.alpha(0.18 * dim));
                c.text(mark, end + 14.0, y + 9.2, 10.5, Medium, GOLD.alpha(dim));
            }
        }
    }

    fn section(&mut self, s: Section, y: f32) -> f32 {
        let on = self.s.has(s);
        let open = self.m.open == Some(s);
        let (mut label, icon, mut kind) = self.now.label(s);
        let network = self.now.adapter(s).filter(|_| s.is_net());
        // with a list of them, the main one has its own name there too
        let main = s == Section::Net && !self.now.adapters.is_empty();
        if let Some(n) = network.filter(|_| main || s != Section::Net) {
            (label, kind) = (n.label(), n.kind_beside_name());
        }
        // choosing a town is also how the second clock is switched on
        let has_place = s == Section::Second || on && s == Section::Clock;
        let typing = has_place && self.m.placing() == Some(s);
        let mut whole = false;
        let note = if on {
            let (all, shown) = s.listed().fold((0, 0), |(all, shown), d| (all + 1, shown + self.s.shows(s, d) as usize));
            whole = shown == all;
            format!("{shown} of {all}")
        } else if network.is_some_and(|n| s.is_extra() && kind.is_empty() && n.state == State::Disconnected) {
            "not connected".into()
        } else if s.is_extra() && !kind.is_empty() {
            // says what it is, since it is not on the dashboard yet
            match kind {
                "VPN" => kind.into(),
                // so there is room for its name
                "Virtual machine" => "virtual".into(),
                k => k.replace(" drive", "").replace(" disk", "").replace("USB flash", "USB").to_lowercase(),
            }
        } else {
            "hidden".into()
        };
        let heard = if main { format!("main, {note}") } else { note.clone() };
        // a number only says something when a part is hidden
        let note = if whole { "" } else { &note };
        let go = Area::new(X, y + 1.5, W - 42.0, 28.0);
        let say = if kind.is_empty() || label == kind { format!("{label}, {heard}") } else { format!("{label}, {kind}, {heard}") };
        let dim = if on { 1.0 } else { 0.5 };
        let shown = if has_place { [if typing { "" } else { &label }, "", ""] } else { [label.as_str(), note, if main { "Main" } else { "" }] };
        self.opens(Action::Open(s), (icon, spectrum(s).alpha(dim)), shown, say, (dim, open), go);
        if has_place {
            self.place(s, &label, y, typing, dim);
        }
        self.switch(Action::Section(s), &format!("Show {label}"), y, on);
        if open { self.details(s, y + 33.0) } else { y + 31.0 }
    }

    /// All networks on one line that opens. The only one of a PC needs no list.
    fn networks(&mut self, y: f32) -> f32 {
        let list = self.now.networks();
        if list.len() < 2 {
            return self.section(Section::Net, y);
        }
        self.more(Group::Networks, list.iter(), y)
    }

    /// Graphics or drives that are only shown when asked for, or all networks.
    fn more<'s>(&mut self, group: Group, list: impl Iterator<Item = &'s Section>, mut y: f32) -> f32 {
        let list: Vec<Section> = list.copied().collect();
        if list.is_empty() {
            return y;
        }
        let (label, icon, colour, open) = match group {
            Group::Graphics => ("Other GPUs", Icon::Gpu, spectrum(list[0]), self.m.more_graphics),
            Group::Drives => ("Other drives", Icon::Drive, spectrum(list[0]), self.m.more_drives),
            Group::Networks => ("Networks", Icon::Networks, spectrum(Section::Net), self.m.more_networks),
            Group::Quiet => return self.quiet(&list, y),
        };
        let on = list.iter().filter(|s| self.s.has(**s)).count();
        let note = if on == 0 { list.len().to_string() } else { format!("{on} of {} shown", list.len()) };
        let dim = if on > 0 { 1.0 } else { 0.5 };
        let area = Area::new(X, y + 1.5, W, 28.0);
        self.opens(Action::More(group), (icon, colour.alpha(dim)), [label, &note, ""], format!("{label}, {note}"), (dim, open), area);
        y += 31.0;
        if open {
            if group == Group::Networks {
                y = self.main_network(y);
            }
            let (quiet, usual): (Vec<_>, Vec<_>) = list.into_iter().partition(|s| self.is_quiet(*s));
            for s in usual {
                y = self.section(s, y);
            }
            y = self.more(Group::Quiet, quiet.iter(), y);
        }
        y
    }

    /// A network that few look for: not on the dashboard, and not connected or made by software.
    fn is_quiet(&self, s: Section) -> bool {
        let Section::Adapter(id) = s else { return false };
        let usual = |n: &readings::Net| n.state != State::Disconnected && (n.link.is_physical() || n.link == readings::Link::Vpn);
        self.s.section(s).off && self.s.adapter.as_ref().is_none_or(|a| a.0 != id) && !self.now.adapter(s).is_some_and(usual)
    }

    fn quiet(&mut self, list: &[Section], mut y: f32) -> f32 {
        let open = self.m.quiet_networks;
        let label = if open { "Show fewer".into() } else { format!("Show {} more", list.len()) };
        let area = Area::new(X, y + 1.5, W, 28.0);
        self.add(
            Widget::new(Action::More(Group::Quiet), Role::Button, format!("{label}, networks that are not connected or virtual"), area).expanded(open),
            true,
        );
        if let Some(c) = &mut self.c {
            let end = c.text(&label, X + 35.0, y + 6.7, 13.0, Regular, DIM);
            c.icon_with(Icon::Chev, end + 4.0, y + 8.5, 13.0, DIM.alpha(1.0), Some(2.5), if open { 270.0 } else { 90.0 });
        }
        y += 31.0;
        if open {
            for s in list {
                y = self.section(*s, y);
            }
        }
        y
    }

    fn details(&mut self, s: Section, y: f32) -> f32 {
        let list = s.details();
        let rows = list.len().div_ceil(2) as f32;
        let about = self.about_town(s);
        let h = 10.0 + rows * 24.25 + (rows - 1.0) + if about.is_empty() { 0.0 } else { 6.0 + 17.0 * about.len() as f32 };
        if let Some(c) = &mut self.c {
            c.fill(Area::new(X, y, W, h), 10.0, Rgb(0).alpha(0.27));
            for (i, line) in about.iter().enumerate() {
                let line = c.art.fonts.fit(line, Regular, 12.0, W - 20.0);
                c.text(&line, X + 11.0, y + h - 5.0 - 17.0 * (about.len() - i) as f32, 12.0, Regular, SOFT);
            }
        }
        if !about.is_empty() {
            let area = Area::new(X, y + h - 5.0 - 17.0 * about.len() as f32, W, 17.0 * about.len() as f32);
            self.widgets.push(Widget::new(Action::TownInfo, Role::Text, about.join(" "), area));
        }
        let w = (W - 14.0) / 2.0;
        let network = self.now.adapter(s).filter(|n| matches!(s, Section::Adapter(_)) && n.link.is_physical()).and_then(|n| n.network);
        for (i, detail) in s.listed().enumerate() {
            // the same line shows the one or the other
            let known = detail == part::THIRD && self.s.internet(network).is_some();
            let label = if known { "Internet speed" } else { list[detail as usize].1 };
            let on = self.s.has_detail(s, detail);
            let area = Area::new(X + 5.0 + (i % 2) as f32 * (w + 4.0), y + 5.0 + (i / 2) as f32 * 25.25, w, 24.25);
            let blocked = self.s.is_blocked(s, detail);
            if blocked {
                self.widgets.push(Widget::new(Action::Detail(s, detail), Role::Text, format!("{label}, {HAT_OFF}"), area));
            } else {
                self.add(Widget::new(Action::Detail(s, detail), Role::Check, label, area).checked(on), true);
            }
            let Some(c) = &mut self.c else { continue };
            if blocked {
                c.outline(Area::new(area.x + 5.0, area.y + 5.1, 14.0, 14.0), 4.0, 1.5, Rgb(0x7d76a3).alpha(0.4));
                c.text(label, area.x + 26.0, area.y + 5.0, 12.5, Regular, DIM.alpha(0.5));
                continue;
            }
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
        let mut end = y + h + 8.0;
        let vpn = self.now.vpn_in_use.map(Section::Adapter);
        let lines = match s {
            _ if self.s.hat && s.is_net() => ["Tinfoil hat is on: nothing is asked online, and", "the last line of the network is left out."],
            Section::Net if self.s.wants_public_ip() && vpn.is_some_and(|v| self.s.shows(v, part::FOURTH)) => {
                ["A VPN is on, and the public IP stands with it:", "that is what websites see. Asked once an hour."]
            }
            Section::Net if self.s.wants_public_ip() && vpn.is_some() && self.now.net.link != readings::Link::Vpn => {
                ["A VPN is on, so the public IP is that of the VPN:", "what websites see. Asked once an hour."]
            }
            Section::Net if self.s.wants_public_ip() => ["The public IP is asked from Cloudflare once an", "hour. Untick it and nothing is asked."],
            Section::Net => ["The public IP is asked from Cloudflare, and", "never when it is off."],
            // these have one only while they are the way to the internet
            Section::Adapter(_) if !self.now.adapter(s).is_some_and(|n| n.link.is_physical()) => {
                ["The public IP shows while your internet traffic", "goes over this network. Asked from Cloudflare."]
            }
            Section::Adapter(_) if vpn.is_some() => ["A VPN is on, so the public IP of this network is", "not asked: that would go around the VPN."],
            Section::Adapter(_) => ["The public IP is asked from Cloudflare over this", "network when ticked, and never around a VPN."],
            _ => return end,
        };
        for line in lines.iter().filter(|l| !l.is_empty()) {
            self.text(line, X + 4.0, end - 1.0, 12.0, Regular, SOFT);
            end += 16.8;
        }
        end += 6.0;
        match network {
            Some(n) => self.speed_line(Action::SpeedOf(s), n, end) + 4.0,
            None => end,
        }
    }

    /// The time zone a clock has from its town, and why there is no weather.
    fn about_town(&self, s: Section) -> Vec<String> {
        let second = match s {
            Section::Clock => 0,
            Section::Second => 1,
            _ => return Vec::new(),
        };
        let Some(town) = self.s.town(s) else {
            return vec![if second == 0 { "No town set: the time of this PC, and no weather." } else { "No town set yet." }.into()];
        };
        let name = town.short();
        let mut lines = vec![if town.zone.is_empty() {
            format!("The time of this PC. Choose {name} again for its own.")
        } else {
            format!("Time zone of {name}: {}", readings::utc(self.now.clock.from_utc[second]))
        }];
        let ticked = (0..s.details().len() as u8).any(|d| s.is_weather(d) && self.s.has_detail(s, d));
        if self.s.hat {
            lines.push("Tinfoil hat is on: no weather.".into());
        } else if ticked && town.spot == Spot::Nowhere {
            lines.push("Its place is not certain, so no weather.".into());
        }
        lines
    }

    fn edit(&mut self, a: Action, label: &str, area: Area, text: &str, empty: &str) {
        let typing = self.m.focus.as_ref() == Some(&a);
        if let Some(c) = &mut self.c {
            text_box(c, area, text, empty, typing);
        }
        self.widgets.push(Widget::new(a, Role::Edit, label, area).value(text));
    }

    /// The town of a clock, at the right side of its line. A click turns it into a box to type in, in
    /// the same place.
    fn place(&mut self, s: Section, label: &str, y: f32, typing: bool, dim: f32) {
        let town = self.s.town(s);
        let name = town.map(|t| t.name.clone());
        let action = Action::TownBox(s);
        let what = if s == Section::Clock { "Town of the clock" } else { "Town of the second clock" };
        let say = name.as_ref().map_or(format!("{what}, not set"), |n| format!("{what}, now {n}"));
        if typing {
            // big cities are found while typing; the search for all others goes online
            let end = NOTE - if self.s.hat { 0.0 } else { 42.0 };
            self.edit(action, &say, Area::new(NAME, y + 2.5, end - NAME, 26.0), &self.m.typed, "Type a town");
            self.over = Some((Over::Found(s), y + 31.0));
            if !self.s.hat {
                let area = Area::new(NOTE - 40.0, y + 3.5, 40.0, 24.0);
                if let Some(c) = &mut self.c {
                    c.fill(area, 8.0, Rgb(0xffffff).alpha(0.09));
                    c.text_middle("Find", area.middle().0, area.y + 5.2, 12.0, Regular, BRIGHT);
                }
                self.add(Widget::new(Action::FindTown(s), Role::Button, "Find any town", area), true);
            }
            return;
        }
        let pointed = self.m.hover.as_ref() == Some(&action);
        let mut area = Area::new(NOTE - 80.0, y + 3.5, 80.0, 24.0);
        if let Some(c) = &mut self.c {
            let room = NOTE - 30.0 - (X + 35.0 + c.width(label, Regular, 13.5) + 10.0);
            // with its country, or alone where that does not fit
            let whole = town.map_or("Set town".into(), Town::in_country);
            let fits = c.width(&whole, Regular, 12.0) <= room;
            let short = c.art.fonts.fit(if fits { &whole } else { town.map_or("", Town::short) }, Regular, 12.0, room);
            let w = c.width(&short, Regular, 12.0) + 30.0;
            area = Area::new(NOTE - w, area.y, w, area.h);
            c.fill(area, 8.0, Rgb(0xffffff).alpha(if pointed { 0.16 } else { 0.06 }));
            // one still to be set is as clear as the rest of the line
            let ink = if pointed { BRIGHT.into() } else { SOFT.alpha(if name.is_some() { dim } else { 1.0 }) };
            c.icon(Icon::Place, area.x + 6.0, area.y + 5.5, 13.0, ink);
            c.text(&short, area.x + 23.0, area.y + 5.2, 12.0, Regular, ink);
        }
        self.widgets.push(Widget::new(action, Role::Edit, say, area).value(""));
        if let Some(n) = name.filter(|_| pointed) {
            self.over = Some((Over::Hint(format!("{n}. Click to change")), y + 31.0));
        }
    }

    /// Draws the results or the hint over the lines below, so the menu keeps its height. Gives where it ends.
    fn lay_over(&mut self) -> f32 {
        let Some((over, y)) = self.over.take() else { return 0.0 };
        let back = |c: &mut Canvas, area: Area| {
            c.flush();
            c.glow(area, 10.0, 14.0, 4.0, Rgb(0).alpha(0.6));
            c.fill(area, 10.0, Rgb(0x2b2549));
            c.outline(area, 10.0, 1.0, Rgb(0xffffff).alpha(0.16));
        };
        let s = match over {
            Over::Found(s) => s,
            Over::Hint(text) => {
                if let Some(c) = &mut self.c {
                    let text = c.art.fonts.fit(&text, Regular, 12.0, W - 16.0);
                    let w = c.width(&text, Regular, 12.0) + 16.0;
                    let area = Area::new((NOTE - w).max(X), y, w, 24.0);
                    back(c, area);
                    c.text(&text, area.x + 8.0, y + 5.2, 12.0, Regular, BRIGHT);
                }
                return 0.0;
            }
        };
        let action = Action::TownBox(s);
        let mut rows: Vec<(Action, &str, &str)> =
            self.m.towns.iter().enumerate().map(|(i, (t, hours))| (Action::Town(s, i), t.name.as_str(), hours.as_str())).collect();
        if s == Section::Clock && self.s.town.is_some() && self.m.typed.is_empty() {
            rows.push((Action::NoTown, "No town: the time of this PC", ""));
        }
        // Enter takes the first of the big cities, so it has to say how to get to the others
        let big = self.m.towns.first().is_some_and(|(t, _)| t.spot == Spot::Unknown);
        let note = if big && !self.s.hat { OTHERS } else { self.m.note };
        let lines = rows.len() + !note.is_empty() as usize;
        if lines == 0 {
            return 0.0;
        }
        let area = Area::new(NAME, y, X + W - NAME, 8.0 + lines as f32 * 25.0);
        if let Some(c) = &mut self.c {
            back(c, area);
        }
        self.text(note, NAME + 9.0, y + 9.0 + rows.len() as f32 * 25.0, 12.0, Regular, SOFT);
        // what lies under it cannot be clicked, nor reached with the keyboard
        self.widgets.retain(|w| w.area.y >= area.y + area.h || w.area.y + w.area.h <= area.y || w.area.x + w.area.w <= area.x);
        let first = self.widgets.len();
        for (i, (a, label, more)) in rows.into_iter().enumerate() {
            self.choice(a, label, more, y + 4.0 + i as f32 * 25.0);
        }
        // the arrow keys go from the box straight to them
        let found = self.widgets.split_off(first);
        let at = self.widgets.iter().position(|w| w.action == action).map_or(first, |i| i + 1);
        self.widgets.splice(at..at, found);
        area.y + area.h + 8.0
    }

    fn choice(&mut self, a: Action, label: &str, more: &str, y: f32) {
        let say = if more.is_empty() { label.to_string() } else { format!("{label}, {more}") };
        self.add(Widget::new(a, Role::Button, say, Area::new(NAME + 4.0, y, X + W - NAME - 8.0, 24.0)), true);
        let taken = self.c.as_ref().map_or(0.0, |c| c.width(more, Regular, 11.0) + if more.is_empty() { 0.0 } else { 8.0 });
        let short = self.c.as_ref().map(|c| c.art.fonts.fit(label, Regular, 12.5, X + W - NAME - 18.0 - taken));
        if let Some(c) = &mut self.c {
            c.text_right(more, X + W - 9.0, y + 6.2, 11.0, Regular, SOFT);
        }
        self.text(&short.unwrap_or_default(), NAME + 9.0, y + 5.0, 12.5, Regular, BRIGHT);
    }

    fn themes(&mut self, y: f32) -> f32 {
        let hardware = paintable(self.s, self.now);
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
        list.extend(paintable(self.s, self.now).into_iter().map(Some));
        let w = (room - 3.0 * (list.len() - 1) as f32) / list.len() as f32;
        for (i, target) in list.iter().enumerate() {
            let area = Area::new(x0 + i as f32 * (w + 3.0), y + 8.0, w, 32.0);
            let on = self.m.colour_for == *target;
            if on && let Some(c) = &mut self.c {
                c.fill(area, 8.0, Rgb(0xffffff).alpha(0.14));
                c.outline(area, 8.0, 1.5, GOLD);
            }
            let label = target.map_or("All sections".into(), |s| self.now.label(s).0);
            self.add(Widget::new(Action::ColourFor(*target), Role::Radio, label, area).checked(on), true);
            let Some(c) = &mut self.c else { continue };
            let cx = area.middle().0;
            match target {
                None => c.text_middle("All", cx, y + 16.9, 12.5, Regular, BRIGHT),
                Some(s) => {
                    let letter = match s {
                        Section::Card(n) => n.to_string(),
                        s => s.letter().map(String::from).unwrap_or_default(),
                    };
                    let extra = if letter.is_empty() { 0.0 } else { 2.0 + c.width(&letter, Regular, 10.0) };
                    let x = cx - (19.0 + extra) / 2.0;
                    c.icon(self.now.label(*s).1, x, y + 14.5, 19.0, self.s.custom_colour(*s));
                    c.text(&letter, x + 21.0, y + 18.5, 10.0, Regular, SOFT);
                }
            }
        }
        let what = match self.m.colour_for {
            None => "all sections".into(),
            Some(Section::Drive(l) | Section::Extra(l)) => format!("drive {l}:"),
            Some(Section::Net) => "network".into(),
            Some(s) => self.now.label(s).0,
        };
        self.text(&format!("Colour for {what}"), X + 10.0, y + 48.0, 12.0, Regular, SOFT);
        let now = self.m.current(self.s, self.now);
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

    /// A slider with its value beside it. `part` is where the knob is, 0 to 1.
    fn slider(&mut self, a: Action, label: &str, icon: Icon, y: f32, part: f32, value: String) {
        self.line(icon, label, y);
        let area = Area::new(X + W - 151.2, y + 7.5, 112.0, 16.0);
        if let Some(c) = &mut self.c {
            let knob = area.x + 8.0 + (area.w - 16.0) * part.clamp(0.0, 1.0);
            let track = Area::new(area.x, area.y + 5.0, area.w, 6.0);
            c.fill(track, 3.0, Rgb(0xffffff).alpha(0.17));
            c.fill(Area { w: knob - area.x, ..track }, 3.0, GOLD);
            c.circle(knob, area.y + 8.0, 7.5, GOLD);
            c.text_right(&value, X + W, y + 8.7, 12.0, Regular, SOFT);
        }
        self.add(Widget::new(a, Role::Slider, label, area).value(value), false);
    }

    fn options(&mut self, mut y: f32) -> f32 {
        const H: f32 = 31.0;
        let s = self.s;
        self.line(Icon::Past, "Graphs", y);
        self.pick(y, &Span::ALL.map(|v| (Action::Span(v), v.button(), s.span == v)));
        y += H;
        // on a small screen it can be drawn smaller than was chosen
        let size = s.size.min(self.m.largest);
        let part = (size as f32 - *SIZES.start() as f32) / (*SIZES.end() - *SIZES.start()) as f32;
        self.slider(Action::Size, "Size", Icon::Size, y, part, format!("{size}%"));
        y += H;
        self.slider(Action::Transparency, "Transparency", Icon::Drop, y, s.clear as f32 / 90.0, format!("{}%", s.clear));
        y += H;

        y = self.internet(y);
        self.line(Icon::Hat, "Tinfoil hat", y);
        self.switch(Action::Hat, &format!("Tinfoil hat: {HAT_SAYS}"), y, s.hat);
        self.text(HAT_SAYS, X + 34.0, y + 25.0, 12.0, Regular, SOFT);
        y += H + 14.0;
        self.line(Icon::Pin, "Always on top", y);
        self.switch(Action::OnTop, "Always on top", y, s.on_top);
        y += H;
        self.line(Icon::Power, "Start with the computer", y);
        self.switch(Action::StartWithComputer, "Start with the computer", y, self.m.start_with_computer);
        y + H
    }

    /// Which network is the main one: the one in use, or always the same.
    fn main_network(&mut self, y: f32) -> f32 {
        let (now, open) = (self.now, self.m.adapters);
        let chosen = self.s.adapter.as_ref();
        let named = |a: &(u128, String)| now.network(a.0).map_or(a.1.clone(), |n| n.label());
        let note = chosen.map_or("Automatic".into(), named);
        let note = self.c.as_ref().map_or(note.clone(), |c| c.art.fonts.fit(&note, Regular, 11.5, 110.0));
        let area = Area::new(X, y + 1.5, W, 28.0);
        let say = format!("Main network, {note}");
        self.opens(Action::Adapters, (Icon::Star, DIM.alpha(1.0)), ["Main network", &note, ""], say, (1.0, open), area);
        let mut y = y + 31.0;
        if !open {
            return y;
        }
        let mut list = vec![(None, "Automatic: the one in use".to_string(), "")];
        let all = now.networks().into_iter().filter_map(|s| now.adapter(s));
        list.extend(all.filter(|n| n.id != 0).map(|n| (Some(n.id), n.label(), n.kind_beside_name())));
        for (id, title, kind) in list {
            let on = chosen.map(|a| a.0) == id;
            let area = Area::new(X + 24.0, y, W - 24.0, 24.0);
            let say = if kind.is_empty() { title.clone() } else { format!("{title}, {kind}") };
            self.add(Widget::new(Action::UseAdapter(id), Role::Radio, say, area).checked(on), true);
            if let Some(c) = &mut self.c {
                choice(c, area, &title, kind, on);
            }
            y += 25.0;
        }
        y + 4.0
    }

    /// The speed that counts as 100%, or a quiet line to set it. Not there without a real network.
    fn internet(&mut self, y: f32) -> f32 {
        let net = &self.now.net;
        let Some(network) = net.network else { return y };
        self.speed_line(Action::InternetSpeed, network, y)
    }

    fn speed_line(&mut self, a: Action, network: u128, y: f32) -> f32 {
        let known = self.s.internet.get(&network);
        let (label, note) = match known {
            Some(v) => ("Internet speed", readings::internet(v.speed())),
            None => ("Set internet speed", String::new()),
        };
        let area = Area::new(X, y + 1.5, W, 28.0);
        let say = if note.is_empty() { label.into() } else { format!("{label}, {note}") };
        self.add(Widget::new(a, Role::Button, say, area), true);
        self.line(Icon::Speed, label, y);
        if let Some(c) = &mut self.c {
            c.text_right(&note, X + W - 6.0, y + 8.2, 11.5, Regular, DIM);
        }
        y + 31.0
    }

    fn foot(&mut self, y: f32) -> f32 {
        if let Some(c) = &mut self.c {
            c.fill(Area::new(X, y, W, 1.0), 0.0, Rgb(0xffffff).alpha(0.11));
        }
        let all = [(Action::Help, Icon::Help, "Help and ideas"), (Action::About, Icon::Info, "About"), (Action::Quit, Icon::Quit, "Quit")];
        let needs = all.each_ref().map(|(_, _, label)| self.c.as_ref().map_or(0.0, |c| c.width(label, Regular, 13.5) + 34.0));
        let mut left = X;
        for ((a, icon, label), w) in all.into_iter().zip(share_out(W - 8.0, &needs)) {
            let area = Area::new(left, y + 10.0, w, 29.55);
            left += w + 4.0;
            let mut widget = Widget::new(a.clone(), Role::Button, label, area);
            if a == Action::Help {
                widget = widget.expanded(self.m.help);
            }
            self.add(widget, true);
            let Some(c) = &mut self.c else { continue };
            let x = area.middle().0 - (22.0 + c.width(label, Regular, 13.5)) / 2.0;
            c.icon(icon, x, y + 16.3, 17.0, DIM);
            c.text(label, x + 22.0, y + 16.0, 13.5, Regular, BRIGHT);
        }
        let mut y = y + 39.55;
        if self.m.help {
            y = self.help(y + 5.0);
        }
        y + X
    }

    /// Two emails that open in the user's own program, and the address for who has none.
    fn help(&mut self, y: f32) -> f32 {
        if self.s.hat {
            if let Some(c) = &mut self.c {
                c.fill(Area::new(X, y, W, 47.0), 10.0, Rgb(0).alpha(0.27));
            }
            self.text("Tinfoil hat is on. From another PC, write to:", X + 9.0, y + 5.0, 12.0, Regular, SOFT);
            return self.support(y + 18.0) + 29.0;
        }
        if let Some(c) = &mut self.c {
            c.fill(Area::new(X, y, W, 95.0), 10.0, Rgb(0).alpha(0.27));
        }
        let w = (W - 14.0) / 2.0;
        for (i, (a, label)) in [(Action::GetHelp, "Get help"), (Action::Suggest, "Suggest a feature")].into_iter().enumerate() {
            let area = Area::new(X + 5.0 + i as f32 * (w + 4.0), y + 5.0, w, 28.0);
            if let Some(c) = &mut self.c {
                c.fill(area, 8.0, Rgb(0xffffff).alpha(0.09));
                c.text_middle(label, area.middle().0, y + 12.0, 12.5, Regular, BRIGHT);
            }
            self.add(Widget::new(a, Role::Button, label, area), true);
        }
        self.text("Opens your own email program. CyberDash sends", X + 9.0, y + 38.0, 12.0, Regular, SOFT);
        self.text("nothing itself. Or write to:", X + 9.0, y + 53.0, 12.0, Regular, SOFT);
        self.support(y + 66.5) + 28.5
    }

    /// The address with a button to copy it.
    fn support(&mut self, y: f32) -> f32 {
        self.text(super::about::SUPPORT, X + 9.0, y + 6.0, 12.5, Regular, BRIGHT);
        let copy = Area::new(X + W - 55.0, y, 50.0, 24.0);
        if let Some(c) = &mut self.c {
            c.fill(copy, 8.0, Rgb(0xffffff).alpha(0.09));
            c.text_middle("Copy", copy.middle().0, y + 5.0, 12.5, Regular, BRIGHT);
        }
        self.add(Widget::new(Action::CopyAddress, Role::Button, format!("Copy {}", super::about::SUPPORT), copy), true);
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::readings::Link;

    #[test]
    fn a_screen_reader_can_tell_all_lines_apart() {
        use crate::readings::{Drive, Gpu, Net};
        let adapter = |id, link| Net { id, title: format!("Adapter {id}"), link, ..Default::default() };
        let now = Readings {
            drives: vec![Drive { letter: 'C', ..Default::default() }, Drive { letter: 'G', ..Default::default() }],
            adapters: vec![adapter(2, Link::Vpn), adapter(3, Link::Virtual)],
            // two of the same
            cards: vec![Gpu { name: Some("GeForce RTX 4070".into()), ..Default::default() }; 2],
            ..Default::default()
        };
        let mut art = Art::new();
        let mut presses = vec![
            Action::Adapters,
            Action::More(Group::Graphics),
            Action::More(Group::Drives),
            Action::More(Group::Networks),
            Action::More(Group::Quiet),
            Action::Help,
            Action::Theme(Theme::Custom),
        ];
        presses.extend(now.sections().into_iter().chain([Section::Extra('G'), Section::Adapter(2)]).map(Action::Open));
        for hat in [false, true] {
            for press in &presses {
                let mut s = Settings { hat, ..Default::default() };
                let mut m = Menu::new(false);
                _ = m.act(press, &mut s, &now);
                m.draw(&mut art, &s, &now, 1.0, 5000.0);
                assert!(m.widgets.len() > 15 && all_differ(&m.widgets), "{press:?}, hat {hat}");
            }
        }
    }

    #[test]
    fn other_graphics_are_offered_only_where_there_are_some() {
        use crate::readings::Gpu;
        let (mut art, more) = (Art::new(), Action::More(Group::Graphics));
        let mut offers = |cards: Vec<Gpu>, a: &Action| {
            let now = Readings { cards, ..Default::default() };
            let mut m = Menu::new(false);
            m.more_graphics = true;
            m.draw(&mut art, &Settings::default(), &now, 1.0, 5000.0);
            m.widgets.iter().find(|w| w.action == *a).map(|w| w.label.clone())
        };
        let second = Gpu { name: Some("Iris Xe".into()), shares_ram: true, ..Default::default() };
        assert_eq!(offers(vec![], &more), None);
        assert_eq!(offers(vec![second.clone()], &more).as_deref(), Some("Other GPUs, 1"));
        assert_eq!(offers(vec![second], &Action::Section(Section::Card(2))).as_deref(), Some("Show GPU 2: Iris Xe"));
    }

    #[test]
    fn all_networks_are_on_one_line_and_none_is_there_twice() {
        use crate::readings::Net;
        let net = |id, title: &str, link, state| Net { id, title: title.into(), link, state, ..Default::default() };
        let mut now = Readings {
            net: net(2, "Ethernet", Link::Ethernet, State::Online),
            adapters: vec![
                net(5, "VMware Network Adapter VMnet8", Link::Machine, State::Online),
                net(4, "Bluetooth Network Connection", Link::Bluetooth, State::Disconnected),
                net(7, "Office", Link::Vpn, State::Disconnected),
                net(3, "Tailscale", Link::Vpn, State::Online),
                net(1, "Wi-Fi", Link::Wifi, State::Disconnected),
            ],
            automatic: 2,
            ..Default::default()
        };
        let (mut art, mut m, mut s) = (Art::new(), Menu::new(false), Settings::default());
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        assert!(m.find(&Action::Section(Section::Net)).is_none(), "only behind its line");
        assert_eq!(m.find(&Action::More(Group::Networks)).unwrap().label, "Networks, 1 of 6 shown");
        m.act(&Action::More(Group::Networks), &mut s, &now);
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        let rows = |m: &Menu| m.widgets.iter().filter(|w| matches!(w.action, Action::Section(s) if s.is_net())).map(|w| w.label.clone()).collect::<Vec<_>>();
        // what is connected and real stands there at once, the rest behind a line of its own
        assert_eq!(rows(&m), ["Show Ethernet", "Show Tailscale"]);
        let more = Action::More(Group::Quiet);
        assert!(m.find(&more).unwrap().label.starts_with("Show 4 more"));
        m.act(&more, &mut s, &now);
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        assert_eq!(rows(&m), ["Show Ethernet", "Show Tailscale", "Show Wi-Fi", "Show Office", "Show Bluetooth", "Show VMware VMnet8"]);
        assert!(m.find(&more).unwrap().label.starts_with("Show fewer"));
        m.act(&more, &mut s, &now);
        // also what is on the dashboard, connected or not, and Wi-Fi on top when the cable is the main one
        let mut some = s.clone();
        some.toggle_section(Section::Adapter(1));
        some.toggle_section(Section::Adapter(5));
        m.draw(&mut art, &some, &now, 1.0, 5000.0);
        assert_eq!(rows(&m), ["Show Wi-Fi", "Show Ethernet", "Show Tailscale", "Show VMware VMnet8"]);
        some.adapter = Some((4, String::new()));
        some.toggle_section(Section::Adapter(7));
        m.draw(&mut art, &some, &now, 1.0, 5000.0);
        assert!(m.find(&more).is_none() && rows(&m).len() == 6, "no line with nothing behind it");
        m.quiet_networks = true;
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        assert_eq!(m.find(&Action::Open(Section::Net)).unwrap().label, "Ethernet, main, 6 of 9");
        // another one becomes the main one
        m.act(&Action::Adapters, &mut s, &now);
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        assert!(m.find(&Action::UseAdapter(None)).unwrap().checked == Some(true) && m.find(&Action::UseAdapter(Some(1))).is_some());
        assert_eq!(m.act(&Action::UseAdapter(Some(1)), &mut s, &now), After::Changed);
        assert_eq!(s.adapter, Some((1, "Wi-Fi".into())));
        // all can have a public IP: a VPN or a virtual one while it is the way to the internet
        for id in [1, 3, 4, 5] {
            m.open = Some(Section::Adapter(id));
            m.draw(&mut art, &s, &now, 1.0, 5000.0);
            assert!(m.find(&Action::Detail(Section::Adapter(id), part::FOURTH)).is_some(), "{id}");
        }
        // each real one has its own speed, and what is made by software has none
        now.adapters.iter_mut().for_each(|n| n.network = n.link.is_physical().then_some(n.id + 100));
        s.set_internet(101, crate::model::Internet::new([80, 20]));
        for (id, line) in [(1, Some("Internet speed, ↓80 ↑20 Mbps")), (4, Some("Set internet speed")), (3, None), (5, None)] {
            m.open = Some(Section::Adapter(id));
            m.draw(&mut art, &s, &now, 1.0, 5000.0);
            let speed = Action::SpeedOf(Section::Adapter(id));
            assert_eq!(m.find(&speed).map(|w| w.label.as_str()), line, "{id}");
            assert_eq!(m.act(&speed, &mut s.clone(), &now), After::AskSpeed(Section::Adapter(id)));
        }
        // the only network of a PC needs no list
        let one = Readings { adapters: Vec::new(), ..now };
        let mut m = Menu::new(false);
        m.draw(&mut art, &Settings::default(), &one, 1.0, 5000.0);
        assert!(m.find(&Action::More(Group::Networks)).is_none() && m.find(&Action::Section(Section::Net)).is_some());
        assert_eq!(m.find(&Action::Open(Section::Net)).unwrap().label, "Network, Ethernet, 6 of 9");
    }

    #[test]
    fn long_names_get_more_room() {
        let w = share_out(257.0, &[41.7, 46.2, 55.2, 73.6]);
        assert_eq!(w[3], 73.6);
        assert!((w[0] - 61.13).abs() < 0.01 && w[0] == w[2]);
        assert!((w.iter().sum::<f32>() - 257.0).abs() < 0.01);
    }

    #[test]
    fn keys_move_the_size_within_what_fits() {
        let (mut m, mut s, now) = (Menu::new(false), Settings::default(), Readings::default());
        m.largest = 130;
        for (step, want) in
            [(Step::More, 101), (Step::MuchMore, 111), (Step::Most, 130), (Step::MuchMore, 130), (Step::Less, 129), (Step::Least, 80), (Step::Less, 80)]
        {
            assert!(m.nudge(&Action::Size, step, &mut s, &now));
            assert_eq!(s.size, want, "{step:?}");
        }
        assert!(m.set(&Action::Size, 115.0, &mut s, &now) && s.size == 115);
        assert!(m.set(&Action::Transparency, 42.0, &mut s, &now) && s.clear == 40);
        assert!(m.set(&Action::Shade, 50.0, &mut s, &now));
        assert!(!m.set(&Action::Quit, 1.0, &mut s, &now));
    }

    fn sofia() -> Choice {
        (Town { name: "Sofia, Bulgaria".into(), zone: "FLE Standard Time".into(), spot: Spot::At(42.7, 23.3) }, "UTC+2".into())
    }

    #[test]
    fn the_town_of_each_clock_is_one_click_away() {
        let (mut m, mut s, now, mut art) = (Menu::new(false), Settings::default(), Readings::default(), Art::new());
        const BOTH: [Section; 2] = [Section::Clock, Section::Second];
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        assert!(BOTH.iter().all(|c| m.find(&Action::TownBox(*c)).is_some()));
        // the switch of the second clock asks for its town first
        assert_eq!(m.act(&Action::Section(Section::Second), &mut s, &now), After::Redraw);
        assert_eq!((m.focus.clone(), s.has(Section::Second)), (Some(Action::TownBox(Section::Second)), false));
        for (clock, other) in [(Section::Clock, Section::Second), (Section::Second, Section::Clock)] {
            m.focus = Some(Action::TownBox(clock));
            m.draw(&mut art, &s, &now, 1.0, 5000.0);
            assert!(m.towns.is_empty() && m.typed.is_empty(), "nothing of the other clock");
            m.write(Some("so"), &mut s, &now);
            m.towns = vec![(Town { spot: Spot::Unknown, ..sofia().0 }, "UTC+2".into())];
            assert_eq!(m.enter_town(clock), Action::Town(clock, 0));
            m.typed = "ofi".into();
            assert_eq!(m.enter_town(clock), Action::FindTown(clock), "not what was typed");
            assert_eq!(m.act(&Action::FindTown(clock), &mut Settings { hat: true, ..s.clone() }, &now), After::Redraw, "the hat");
            // big cities can be chosen with the hat on, for both clocks
            s.hat = true;
            assert_eq!(m.act(&Action::Town(clock, 0), &mut s, &now), After::Changed);
            s.hat = false;
            assert!(s.has(clock) && s.town(clock).is_some_and(|t| t.zone == "FLE Standard Time"));
            assert!(s.weather_town(clock).is_none(), "no weather until it is ticked");
            m.draw(&mut art, &s, &now, 1.0, 5000.0);
            // Find gives the text to the search
            m.focus = Some(Action::TownBox(clock));
            m.draw(&mut art, &s, &now, 1.0, 5000.0);
            m.write(Some(" Plovdiv "), &mut s, &now);
            assert_eq!(m.act(&Action::FindTown(clock), &mut s, &now), After::FindTown("Plovdiv".into()));
            assert_eq!(m.note, LOOKING);
            m.focus = Some(Action::TownBox(other));
            m.draw(&mut art, &s, &now, 1.0, 5000.0);
            assert_eq!(m.note, "", "an answer that comes now is for nobody");
        }
        // back to the time of the PC
        m.focus = Some(Action::TownBox(Section::Clock));
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        assert!(m.find(&Action::NoTown).is_some());
        m.act(&Action::NoTown, &mut s, &now);
        assert!(s.town.is_none() && s.second.is_some());
        m.focus = Some(Action::TownBox(Section::Second));
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        assert!(m.find(&Action::NoTown).is_none(), "the second clock has its switch");
    }

    #[test]
    fn big_cities_say_how_to_find_the_others() {
        let (mut m, s, now, mut art) = (Menu::new(false), Settings::default(), Readings::default(), Art::new());
        let clock = Section::Clock;
        // with a third line the box over the menu reaches the line of the RAM
        let mut under = |spot, hat| {
            (m.focus, m.typed_for, m.typed) = (Some(Action::TownBox(clock)), Some(clock), "sof".into());
            m.towns = vec![(Town { spot, ..sofia().0 }, "UTC+2".into()); 2];
            m.draw(&mut art, &Settings { hat, ..s.clone() }, &now, 1.0, 5000.0);
            m.find(&Action::Section(Section::Ram)).is_none()
        };
        assert!(!under(Spot::At(42.7, 23.3), false), "after Find these are all");
        assert!(under(Spot::Unknown, false));
        assert!(!under(Spot::Unknown, true), "with the hat on there is no Find");
    }

    #[test]
    fn found_towns_lie_over_the_menu_and_stay_in_sight() {
        let (mut m, mut s, now, mut art) = (Menu::new(false), Settings::default(), Readings::default(), Art::new());
        s.set_town(Section::Second, Some(sofia().0));
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        let tall = m.full;
        for clock in [Section::Clock, Section::Second] {
            let give = |m: &mut Menu| (m.focus, m.typed_for, m.towns) = (Some(Action::TownBox(clock)), Some(clock), (0..5).map(|_| sofia()).collect());
            give(&mut m);
            m.draw(&mut art, &s, &now, 1.0, 5000.0);
            assert!(m.full == tall && all_differ(&m.widgets) && m.find(&Action::Section(Section::Cpu)).is_none());
            assert_eq!(arrow(&m.widgets, &Action::TownBox(clock), Move::Next), Some(Action::Town(clock, 0)));
            assert!(m.leave() && !m.leave());
            m.draw(&mut art, &s, &now, 1.0, 5000.0);
            assert!(m.towns.is_empty() && m.find(&Action::Section(Section::Cpu)).is_some());
            // on a small screen the results scroll into view, and the box stays in sight
            for (scale, most) in [(1.0, 300.0), (1.0, 450.0), (1.0, 600.0), (2.0, 300.0), (2.0, 600.0)] {
                give(&mut m);
                m.scroll = 0.0;
                m.draw(&mut art, &s, &now, scale, most);
                m.show_found();
                m.draw(&mut art, &s, &now, scale, most);
                let (top, last) = (m.find(&Action::TownBox(clock)).unwrap().area.y, m.find(&Action::Town(clock, 4)).unwrap().area);
                assert!(top >= m.scroll && last.y + last.h <= m.scroll + m.seen, "{scale} {most}");
            }
        }
        // with the hat on the boxes stay and the search goes; a clock that is off has no box
        s.hat = true;
        m.focus = Some(Action::TownBox(Section::Clock));
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        assert!(m.find(&Action::TownBox(Section::Clock)).is_some() && m.find(&Action::FindTown(Section::Clock)).is_none());
        m.open = Some(Section::Clock);
        m.focus = None;
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        assert!([part::SKY, part::DAYS].iter().all(|d| m.find(&Action::Detail(Section::Clock, *d)).unwrap().role == Role::Text));
        s.toggle_section(Section::Clock);
        m.draw(&mut art, &s, &now, 1.0, 5000.0);
        assert!(m.find(&Action::TownBox(Section::Clock)).is_none());
    }
}
