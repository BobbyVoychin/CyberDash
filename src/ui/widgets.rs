// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Things in our own windows that can be clicked, reached with the keyboard and read aloud.

use super::canvas::*;
use super::text::Weight;
use crate::model::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    Mode(Mode),
    Open(Section),
    Section(Section),
    Detail(Section, u8),
    Theme(Theme),
    /// Which section the colour is for, or all of them.
    ColourFor(Option<Section>),
    Colour(Rgb),
    AnyColour,
    Shade,
    Hue,
    ColourCode,
    Span(Span),
    Size,
    Transparency,
    /// Opens the choice of the main network, and one of them; nothing for the one in use.
    Adapters,
    UseAdapter(Option<u128>),
    /// Opens the panel that asks for it.
    InternetSpeed,
    /// Graphics or drives that are not shown by themselves, or all networks.
    More(Group),
    Help,
    GetHelp,
    Suggest,
    CopyAddress,
    /// The town of a clock: where it is typed, the search for it, and one that was found.
    TownBox(Section),
    FindTown(Section),
    Town(Section, usize),
    /// Back to the time of the PC.
    NoTown,
    /// The lines about a town, only read aloud.
    TownInfo,
    /// The switch that keeps the app from sending anything.
    Hat,
    OnTop,
    StartWithComputer,
    About,
    Quit,
    // the About window
    Website,
    Licence,
    SettingsFile,
    WeatherSource,
    CopyDetails,
    CheckUpdate,
    GetUpdate,
    Close,
    // the panel for the internet speed
    DownBox,
    UpBox,
    SaveSpeed,
    /// The internet speed of a network that is not the main one.
    SpeedOf(Section),
    Measure,
    StopTest,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Graphics,
    Drives,
    Networks,
    /// Networks few look for: not connected, or made by software.
    Quiet,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Button,
    Link,
    Radio,
    Check,
    Switch,
    Slider,
    Edit,
    /// Only read aloud.
    Text,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Widget {
    pub action: Action,
    pub role: Role,
    pub label: String,
    /// Inside the window, before scrolling.
    pub area: Area,
    pub checked: Option<bool>,
    pub expanded: Option<bool>,
    pub value: Option<String>,
}

impl Widget {
    pub fn new(action: Action, role: Role, label: impl Into<String>, area: Area) -> Self {
        Widget { action, role, label: label.into(), area, checked: None, expanded: None, value: None }
    }
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }
    pub fn expanded(mut self, on: bool) -> Self {
        self.expanded = Some(on);
        self
    }
    pub fn value(mut self, v: impl Into<String>) -> Self {
        self.value = Some(v.into());
        self
    }
}

/// Screen readers go from one to the next by its action, so no two in a window may have the same.
pub fn all_differ(widgets: &[Widget]) -> bool {
    widgets.iter().enumerate().all(|(i, w)| widgets[..i].iter().all(|o| o.action != w.action))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Next,
    Back,
}

/// Tab goes to the next group; radio buttons in one group count as one stop, on the chosen one.
pub fn tab(widgets: &[Widget], from: Option<&Action>, way: Move) -> Option<Action> {
    let group = |w: &Widget| (w.role == Role::Radio).then(|| std::mem::discriminant(&w.action));
    let at = from.and_then(|a| widgets.iter().position(|w| w.action == *a));
    let mut stops: Vec<usize> = Vec::new();
    for (i, w) in widgets.iter().enumerate().filter(|(_, w)| w.role != Role::Text) {
        let same = |j: &usize| group(w).is_some() && group(&widgets[*j]) == group(w);
        match stops.iter().position(same) {
            Some(k) if Some(i) == at || (w.checked == Some(true) && Some(stops[k]) != at) => stops[k] = i,
            Some(_) => {}
            None => stops.push(i),
        }
    }
    if stops.is_empty() {
        return None;
    }
    let n = stops.len();
    let next = match (at.and_then(|a| stops.iter().position(|s| *s == a)), way) {
        (None, Move::Next) => 0,
        (None, Move::Back) => n - 1,
        (Some(k), Move::Next) => (k + 1) % n,
        (Some(k), Move::Back) => (k + n - 1) % n,
    };
    Some(widgets[stops[next]].action.clone())
}

/// Arrow keys move inside a group of radio buttons, or to the widget above or below.
pub fn arrow(widgets: &[Widget], from: &Action, way: Move) -> Option<Action> {
    let at = widgets.iter().position(|w| w.action == *from)?;
    let same = |w: &Widget| widgets[at].role != Role::Radio || std::mem::discriminant(&w.action) == std::mem::discriminant(from);
    let list: Vec<usize> = (0..widgets.len()).filter(|i| widgets[*i].role != Role::Text && same(&widgets[*i])).collect();
    let k = list.iter().position(|i| *i == at)?;
    let n = list.len();
    let next = if way == Move::Next { (k + 1) % n } else { (k + n - 1) % n };
    Some(widgets[list[next]].action.clone())
}

pub const BACK: Rgb = Rgb(0x1b1733);
pub const BRIGHT: Rgb = Rgb(0xefecff);
pub const SOFT: Rgb = Rgb(0xc9c3e6);
pub const DIM: Rgb = Rgb(0xa69fce);
pub const GOLD: Rgb = Rgb(0xe2b04a);
pub const ON_GOLD: Rgb = Rgb(0x1b1407);

pub fn hover(c: &mut Canvas, a: Area) {
    c.fill(a, 8.0, Rgb(0xffffff).alpha(0.08));
}

pub fn focus_ring(c: &mut Canvas, a: Area) {
    c.outline(a.grow(2.0), 9.0, 2.0, GOLD);
}

/// One of a list of which only one can be chosen, with a short note at the right side.
pub fn choice(c: &mut Canvas, area: Area, label: &str, note: &str, on: bool) {
    let (cx, cy) = (area.x + 11.0, area.y + 12.0);
    c.ring(cx, cy, 5.5, 1.5, if on { GOLD } else { Rgb(0x7d76a3) });
    if on {
        c.circle(cx, cy, 2.8, GOLD);
    }
    let right = area.x + area.w - 6.0;
    c.text_right(note, right, area.y + 5.5, 11.5, Weight::Regular, DIM);
    let room = right - c.width(note, Weight::Regular, 11.5) - 8.0 - (area.x + 24.0);
    let label = c.art.fonts.fit(label, Weight::Regular, 12.5, room);
    c.text(&label, area.x + 24.0, area.y + 5.0, 12.5, Weight::Regular, if on { BRIGHT } else { SOFT });
}

/// A switch in the middle of an area of 42 by 30.
pub fn toggle(c: &mut Canvas, a: Area, on: bool) {
    let (x, y) = (a.x + 5.0, a.y + 6.0);
    c.fill(Area::new(x, y, 32.0, 18.0), 9.0, if on { GOLD.alpha(1.0) } else { Rgb(0xffffff).alpha(0.17) });
    c.circle(x + if on { 23.0 } else { 9.0 }, y + 9.0, 6.0, Rgb(0xffffff));
}

/// A one line text box. `caret` shows it is being typed in.
pub fn text_box(c: &mut Canvas, a: Area, text: &str, empty: &str, caret: bool) {
    c.fill(a, 8.0, Rgb(0).alpha(0.33));
    c.outline(a, 8.0, 1.0, if caret { GOLD.alpha(1.0) } else { Rgb(0xffffff).alpha(0.14) });
    let y = a.y + ((a.h - 14.0) / 2.0).floor();
    let room = a.w - 18.0;
    if text.is_empty() {
        c.text(empty, a.x + 9.0, y, 12.5, Weight::Regular, DIM);
    }
    // while typing, the end of the text matters most
    let mut from = 0;
    while c.width(&text[from..], Weight::Regular, 12.5) > room {
        from += text[from..].chars().next().map_or(1, char::len_utf8);
    }
    let end = c.text(&text[from..], a.x + 9.0, y, 12.5, Weight::Regular, BRIGHT);
    if caret {
        c.fill(Area::new(end + 1.0, a.y + 6.0, 1.0, a.h - 12.0), 0.0, GOLD);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some() -> Vec<Widget> {
        let a = Area::default();
        vec![
            Widget::new(Action::Mode(Mode::Noob), Role::Radio, "Noob", a).checked(false),
            Widget::new(Action::Mode(Mode::Player), Role::Radio, "Player", a).checked(true),
            Widget::new(Action::Hat, Role::Text, "Only read aloud", a),
            Widget::new(Action::OnTop, Role::Switch, "On top", a),
            Widget::new(Action::Quit, Role::Button, "Quit", a),
        ]
    }

    #[test]
    fn tab_stops_once_in_a_group_on_the_chosen_button() {
        let w = some();
        assert_eq!(tab(&w, None, Move::Next), Some(Action::Mode(Mode::Player)));
        assert_eq!(tab(&w, Some(&Action::Mode(Mode::Player)), Move::Next), Some(Action::OnTop));
        assert_eq!(tab(&w, Some(&Action::OnTop), Move::Back), Some(Action::Mode(Mode::Player)));
        assert_eq!(tab(&w, Some(&Action::Quit), Move::Next), Some(Action::Mode(Mode::Player)));
        assert_eq!(tab(&w, Some(&Action::Mode(Mode::Noob)), Move::Next), Some(Action::OnTop));
        assert_eq!(tab(&[], None, Move::Next), None);
    }

    #[test]
    fn arrows_stay_in_the_group() {
        let w = some();
        assert_eq!(arrow(&w, &Action::Mode(Mode::Player), Move::Next), Some(Action::Mode(Mode::Noob)));
        assert_eq!(arrow(&w, &Action::OnTop, Move::Next), Some(Action::Quit));
    }
}
