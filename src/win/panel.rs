// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The windows of the menu, the About box, the question about the internet speed and the small hints.

use super::speedtest::Test;
use super::spoken::Wish;
use super::store;
use super::*;
use crate::speedtest::{Progress, Trouble};
use crate::ui::about;
use crate::ui::canvas::{Area, Art, Canvas, Rgb};
use crate::ui::menu::{self, After, Menu, Step};
use crate::ui::speed::{self, Answer, Ask};
use crate::ui::text::Weight;
use crate::ui::widgets::{self, Action, Move, Role, Widget};
use crate::update::Update;
use crate::weather;
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;

pub struct Panel {
    pub hwnd: HWND,
    surface: Surface,
    kind: Kind,
    /// Left top corner of the panel itself, without the room for its shadow.
    at: (i32, i32),
    /// Stays beside the dashboard, not where the pointer was.
    beside: bool,
    last_press: Option<(Action, Instant)>,
    scale: f32,
    pressed: Option<Action>,
    held: Option<(i32, i32)>,
    tracking: bool,
    spoken: spoken::Shared,
    /// The speed test, while it runs. It stops when this panel goes.
    test: Option<Test>,
}

enum Kind {
    Menu(Box<Menu>),
    About { widgets: Vec<Widget>, hover: Option<Action>, focus: Option<Action>, update: Update },
    Speed(Box<Ask>),
}

impl Drop for Panel {
    fn drop(&mut self) {
        spoken::close(&self.spoken);
        unsafe { _ = DestroyWindow(self.hwnd) };
    }
}

impl Panel {
    fn new(kind: Kind, at: (i32, i32), title: PCWSTR, extra: WINDOW_EX_STYLE) -> Option<Self> {
        let name = match kind {
            Kind::Menu(_) => "CyberDash menu",
            Kind::About { .. } => "About CyberDash",
            Kind::Speed(_) => "CyberDash internet speed",
        };
        let hwnd = make_window(title, extra)?;
        unsafe { _ = SetWindowPos(hwnd, None, at.0, at.1, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER) };
        let scale = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
        Some(Panel {
            hwnd,
            surface: Surface::new(),
            kind,
            at,
            beside: false,
            last_press: None,
            scale,
            pressed: None,
            held: None,
            tracking: false,
            spoken: spoken::Spoken::new(hwnd, name),
            test: None,
        })
    }

    pub fn menu(&mut self) -> Option<&mut Menu> {
        match &mut self.kind {
            Kind::Menu(m) => Some(m),
            _ => None,
        }
    }

    /// The question about the internet speed, if that is what this is.
    fn ask(&mut self) -> Option<&mut Ask> {
        match &mut self.kind {
            Kind::Speed(a) => Some(a),
            _ => None,
        }
    }

    pub fn is_testing(&self) -> bool {
        self.test.is_some()
    }

    /// Asks by itself, on the first start.
    pub fn is_first_question(&mut self) -> bool {
        self.ask().is_some_and(|a| a.first)
    }

    fn is_typing(&mut self) -> bool {
        match &mut self.kind {
            Kind::Menu(m) => m.is_typing(),
            Kind::Speed(a) => a.is_typing(),
            Kind::About { .. } => false,
        }
    }

    /// The keyboard is in use, so the focus gets a ring and is scrolled into view.
    fn by_keyboard(&mut self) {
        match &mut self.kind {
            Kind::Menu(m) => {
                m.keyboard = true;
                m.reveal();
            }
            Kind::Speed(a) => a.keyboard = true,
            Kind::About { .. } => {}
        }
    }

    /// Mouse position in the sizes of the mock-up, inside the panel.
    fn inside(&self, (x, y): (i32, i32)) -> (f32, f32) {
        (x as f32 / self.scale - menu::MARGIN, y as f32 / self.scale - menu::MARGIN)
    }

    fn size(&self) -> (f32, f32) {
        match &self.kind {
            Kind::Menu(m) => (menu::WIDTH, m.seen),
            Kind::About { .. } => (about::WIDTH, about::HEIGHT),
            Kind::Speed(a) => (speed::WIDTH, a.height),
        }
    }

    fn under(&self, x: f32, y: f32) -> Option<Action> {
        match &self.kind {
            Kind::Menu(m) => m.at(x, y).map(|w| w.action.clone()),
            Kind::About { widgets, .. } => widgets.iter().find(|w| w.role != Role::Text && w.area.has(x, y)).map(|w| w.action.clone()),
            Kind::Speed(a) => a.widgets.iter().find(|w| w.role != Role::Text && w.area.has(x, y)).map(|w| w.action.clone()),
        }
    }

    fn widgets(&self) -> &[Widget] {
        match &self.kind {
            Kind::Menu(m) => &m.widgets,
            Kind::About { widgets, .. } => widgets,
            Kind::Speed(a) => &a.widgets,
        }
    }

    /// The pointer is over a link, or a place that a click turns into a box.
    fn is_link(&mut self) -> bool {
        let Some(over) = self.hover().clone() else { return false };
        let place = self.menu().is_some_and(|m| m.is_place(&over));
        place || self.widgets().iter().any(|w| w.action == over && w.role == Role::Link)
    }

    fn focus(&mut self) -> &mut Option<Action> {
        match &mut self.kind {
            Kind::Menu(m) => &mut m.focus,
            Kind::About { focus, .. } => focus,
            Kind::Speed(a) => &mut a.focus,
        }
    }

    fn hover(&mut self) -> &mut Option<Action> {
        match &mut self.kind {
            Kind::Menu(m) => &mut m.hover,
            Kind::About { hover, .. } => hover,
            Kind::Speed(a) => &mut a.hover,
        }
    }
}

impl App {
    /// Opens beside the dashboard, or at a point such as the icon beside the clock.
    pub fn open_menu(&mut self, at: Option<(i32, i32)>) {
        self.close_menu();
        let menu = Menu::new(system::starts_with_computer());
        self.menu = Panel::new(Kind::Menu(Box::new(menu)), at.unwrap_or(self.at), w!("CyberDash menu"), WS_EX_TOPMOST);
        if let Some(p) = &mut self.menu {
            p.beside = at.is_none();
        }
        self.draw_menu();
        self.show_panel(true);
    }

    fn show_panel(&self, menu: bool) {
        if let Some(p) = if menu { &self.menu } else { &self.dialog } {
            unsafe {
                _ = ShowWindow(p.hwnd, SW_SHOW);
                _ = SetForegroundWindow(p.hwnd);
                _ = SetFocus(Some(p.hwnd));
            }
        }
    }

    pub fn close_menu(&mut self) {
        self.menu = None;
        // read again next time, since summer time may have come or gone
        self.cities = Vec::new();
    }

    pub fn draw_menu(&mut self) {
        let Some(p) = &mut self.menu else { return };
        let area = desktop::work_area(p.at);
        let gap = (8.0 * p.scale) as i32;
        let room = RECT { left: area.left + gap, top: area.top + gap, right: area.right - gap, bottom: area.bottom - gap };
        let most = (room.bottom - room.top) as f32 / p.scale;
        let Kind::Menu(m) = &mut p.kind else { return };
        m.largest = self.largest;
        let picture = m.draw(&mut self.art, &self.settings, &self.now, p.scale, most);
        let size = ((menu::WIDTH * p.scale) as i32, (m.seen * p.scale) as i32);
        // stays still under the pointer while the size slider moves
        if p.beside && p.pressed != Some(Action::Size) {
            let dash = RECT { left: self.at.0, top: self.at.1, right: self.at.0 + self.size.0, bottom: self.at.1 + self.size.1 };
            p.at = desktop::beside(dash, size, gap, room);
        }
        let at = desktop::fit(p.at, size, room);
        let margin = (menu::MARGIN * p.scale).round() as i32;
        p.at.0 = at.0;
        // only this drawing moves up; a shorter menu goes back to where it was opened
        p.surface.show(p.hwnd, (at.0 - margin, at.1 - margin), &picture);
        // in the menu, places are counted before scrolling
        let corner = (at.0 as f32, at.1 as f32 - m.scroll * p.scale);
        spoken::update(&p.spoken, &m.widgets, m.focus.as_ref(), corner, (menu::WIDTH, m.full), p.scale);
    }

    /// Draws the menu, and moves a list of results into view if it is below the screen.
    pub fn draw_found(&mut self) {
        self.draw_menu();
        if self.menu.as_mut().and_then(Panel::menu).is_some_and(Menu::show_found) {
            self.draw_menu();
        }
    }

    pub fn open_about(&mut self) {
        let area = desktop::work_area(self.at);
        // an update that is under way goes on when this window was closed
        let update = Some(self.reader.update()).filter(|u| *u == Update::Installing).unwrap_or_default();
        let kind = Kind::About { widgets: Vec::new(), hover: None, focus: None, update };
        let Some(mut p) = Panel::new(kind, (area.left, area.top), w!("About CyberDash"), WINDOW_EX_STYLE(0)) else { return };
        let size = (about::WIDTH * p.scale, about::HEIGHT * p.scale);
        p.at = ((area.left + area.right - size.0 as i32) / 2, (area.top + area.bottom - size.1 as i32) / 2);
        self.dialog = Some(p);
        self.draw_about();
        self.show_panel(false);
    }

    /// Asks for the internet speed beside the dashboard. On the first start it takes nothing away
    /// from what the user is doing: it does not become the window that gets the typing.
    pub fn open_speed(&mut self, first: bool, section: Section) {
        let Some(net) = self.now.adapter(section) else { return };
        let Some(network) = net.network else { return };
        let mut ask = Ask::new(network, self.settings.internet.get(&network).copied(), first, self.settings.hat, net.metered);
        ask.way = self.now.speed_of(net.id).map_or(Way::None, |s| s.1);
        ask.name = (section != Section::Net).then(|| net.label());
        if first {
            ask.networks = self.now.real_networks();
            ask.main = self.settings.adapter.as_ref().map(|a| a.0);
        }
        self.dialog = Panel::new(Kind::Speed(Box::new(ask)), self.at, w!("CyberDash internet speed"), WINDOW_EX_STYLE(0));
        if let Some(p) = &mut self.dialog {
            p.beside = true;
        }
        self.look_at_wait();
        self.draw_speed();
        match &self.dialog {
            Some(p) if first => unsafe { _ = ShowWindow(p.hwnd, SW_SHOWNOACTIVATE) },
            _ => self.show_panel(false),
        }
    }

    /// Whether a test is allowed now, and the minutes left if not. Says if the panel must be drawn.
    pub fn look_at_wait(&mut self) -> bool {
        let Some(ask) = self.dialog.as_mut().and_then(Panel::ask) else { return false };
        let wait = self.now.way_out(ask.way).and_then(|out| self.waits.minutes(&out, Instant::now()));
        std::mem::replace(&mut ask.wait, wait) != wait
    }

    fn start_test(&mut self) {
        self.look_at_wait();
        if self.dialog.as_mut().and_then(Panel::ask).is_some_and(|a| a.wait.is_some()) {
            return self.draw_speed();
        }
        let over = match self.dialog.as_mut().and_then(Panel::ask).map(|a| a.way) {
            Some(Way::Usual) => None,
            Some(Way::Over(id)) => Some(id),
            Some(Way::None) | None => return,
        };
        if self.settings.hat || self.dialog.as_ref().is_none_or(Panel::is_testing) {
            return;
        }
        // pressing it is a choice, so from now on the app may go online
        self.settings.fresh = false;
        self.set_gate();
        let test = Test::start(self.dash, over);
        let Some(p) = &mut self.dialog else { return };
        p.test = test;
        let now = p.test.as_ref().map_or(Progress::Failed(Trouble::NoAnswer), Test::progress);
        if let Some(a) = p.ask() {
            a.tested(Some(now));
        }
        self.draw_speed();
    }

    fn stop_test(&mut self) {
        let Some(p) = &mut self.dialog else { return };
        p.test = None;
        if let Some(a) = p.ask() {
            a.tested(None);
        }
        self.draw_speed();
    }

    pub fn test_moved(&mut self) {
        let Some(p) = &mut self.dialog else { return };
        // a late message of a test that was stopped
        let Some((mut now, busy)) = p.test.as_ref().map(|t| (t.progress(), t.busy())) else { return };
        if matches!(now, Progress::Done(_) | Progress::Failed(_)) {
            p.test = None;
        }
        if now == Progress::Failed(Trouble::NotReached) && self.now.way_out(Way::Usual).is_none() {
            now = Progress::Failed(Trouble::NoInternet);
        }
        if let Some(a) = p.ask() {
            a.tested(Some(now));
            if let Some((seconds, out)) = busy.zip(self.now.way_out(a.way)) {
                self.waits.add(out, seconds, Instant::now());
            }
        }
        self.look_at_wait();
        self.draw_speed();
    }

    fn show_update(&mut self, now: Update) {
        if let Some(Kind::About { update, .. }) = self.dialog.as_mut().map(|p| &mut p.kind) {
            *update = now;
            self.draw_about();
        }
    }

    pub fn update_found(&mut self) {
        self.show_update(self.reader.update());
    }

    pub fn draw_speed(&mut self) {
        let Some(p) = &mut self.dialog else { return };
        let Kind::Speed(a) = &mut p.kind else { return };
        let picture = a.draw(&mut self.art, p.scale);
        let size = ((speed::WIDTH * p.scale) as i32, (a.height * p.scale) as i32);
        let area = desktop::work_area(p.at);
        let gap = (8.0 * p.scale) as i32;
        let room = RECT { left: area.left + gap, top: area.top + gap, right: area.right - gap, bottom: area.bottom - gap };
        // where it is put only once, so it can be dragged away
        if std::mem::take(&mut p.beside) {
            let dash = RECT { left: self.at.0, top: self.at.1, right: self.at.0 + self.size.0, bottom: self.at.1 + self.size.1 };
            p.at = desktop::beside(dash, size, gap, room);
        }
        let margin = (speed::MARGIN * p.scale).round() as i32;
        p.surface.show(p.hwnd, (p.at.0 - margin, p.at.1 - margin), &picture);
        spoken::update(&p.spoken, &a.widgets, a.focus.as_ref(), (p.at.0 as f32, p.at.1 as f32), (speed::WIDTH, a.height), p.scale);
    }

    fn save_speed(&mut self) {
        let Some(a) = self.dialog.as_mut().and_then(Panel::ask) else { return };
        let network = a.network;
        let speed = match a.save() {
            Some(Answer::Speed(v)) => Some(v),
            Some(Answer::Nothing) => None,
            None => return self.draw_speed(),
        };
        self.settings.set_internet(network, speed);
        self.close_panel(false);
        self.changed();
    }

    fn draw_about(&mut self) {
        let Some(p) = &mut self.dialog else { return };
        let Kind::About { widgets, hover, focus, update } = &mut p.kind else { return };
        let (picture, all) = about::draw(&mut self.art, &system::windows_name(), self.settings.hat, *update, hover.as_ref(), focus.as_ref(), p.scale);
        *widgets = all;
        let margin = (menu::MARGIN * p.scale).round() as i32;
        p.surface.show(p.hwnd, (p.at.0 - margin, p.at.1 - margin), &picture);
        // the lines above the links are only drawn, so a screen reader gets them as one text
        let words = format!("{}, Developed by Bobby Voychin. {}", about::details(&system::windows_name()).replace("\r\n", ", "), about::NOTICE.join(" "));
        let mut spoken = vec![Widget::new(Action::About, Role::Text, words, Area::new(23.0, 22.0, about::WIDTH - 46.0, 66.0))];
        spoken.extend_from_slice(widgets);
        spoken::update(&p.spoken, &spoken, focus.as_ref(), (p.at.0 as f32, p.at.1 as f32), (about::WIDTH, about::HEIGHT), p.scale);
    }

    fn draw_panel(&mut self, menu: bool) {
        match self.dialog.as_ref().map(|p| &p.kind) {
            _ if menu => self.draw_menu(),
            Some(Kind::Speed(_)) => self.draw_speed(),
            _ => self.draw_about(),
        }
    }

    fn panel(&mut self, menu: bool) -> Option<&mut Panel> {
        if menu { self.menu.as_mut() } else { self.dialog.as_mut() }
    }

    pub fn panel_message(&mut self, hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let menu = self.menu.as_ref().is_some_and(|p| p.hwnd == hwnd);
        match msg {
            WM_ACTIVATE if menu && w.0 & 0xffff == 0 => self.close_menu(),
            WM_MOUSEMOVE => self.panel_moved(menu, point(l)),
            WM_MOUSELEAVE => {
                let p = self.panel(menu)?;
                p.tracking = false;
                if p.hover().take().is_some() {
                    self.draw_panel(menu);
                }
            }
            WM_SETCURSOR => {
                let p = self.panel(menu)?;
                p.is_link().then(hand)?;
                return Some(LRESULT(1));
            }
            WM_LBUTTONDOWN => self.panel_pressed(menu, point(l)),
            WM_LBUTTONUP => self.panel_released(menu, point(l)),
            // something else took the mouse, such as the lock screen
            WM_CAPTURECHANGED => {
                let p = self.panel(menu)?;
                (p.held, p.pressed) = (None, None);
            }
            WM_RBUTTONDOWN if menu => {
                let p = self.panel(menu)?;
                let ((x, y), (pw, ph)) = (p.inside(point(l)), p.size());
                if x < 0.0 || y < 0.0 || x > pw || y > ph {
                    self.close_menu();
                }
            }
            WM_MOUSEWHEEL => {
                let turned = (w.0 >> 16) as i16 as f32 / 120.0;
                if let Some(m) = self.panel(menu)?.menu() {
                    let old = m.scroll;
                    m.scroll = (m.scroll - turned * 60.0).clamp(0.0, (m.full - m.seen).max(0.0));
                    if m.scroll != old {
                        self.draw_menu();
                    }
                }
            }
            WM_KEYDOWN => return self.panel_key(menu, VIRTUAL_KEY(w.0 as u16)),
            WM_CHAR => {
                let c = char::from_u32(w.0 as u32).filter(|c| !c.is_control());
                if let Some(c) = c {
                    self.typed(menu, Some(&c.to_string()));
                }
            }
            WM_GETDLGCODE => return Some(LRESULT((DLGC_WANTALLKEYS | DLGC_WANTCHARS) as isize)),
            WM_GETOBJECT => return spoken::answer(&self.panel(menu)?.spoken, w, l),
            WM_SPOKEN => {
                for wish in self.panel(menu)?.spoken.wishes() {
                    self.grant(menu, wish);
                }
            }
            WM_CLOSE => self.close_panel(menu),
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn close_panel(&mut self, menu: bool) {
        if menu {
            self.close_menu();
        } else if self.dialog.take().is_some_and(|mut p| p.is_first_question()) {
            // answered or skipped: it never asks by itself again
            self.settings.asked = true;
            self.settings.fresh = false;
            self.set_gate();
            self.save_soon();
        }
    }

    fn panel_moved(&mut self, menu: bool, at: (i32, i32)) {
        let Some(p) = (if menu { self.menu.as_mut() } else { self.dialog.as_mut() }) else { return };
        if !p.tracking {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: p.hwnd, dwHoverTime: 0 };
            p.tracking = unsafe { TrackMouseEvent(&mut t) }.is_ok();
        }
        let (x, y) = p.inside(at);
        if let Some((hx, hy)) = p.held {
            let (px, py) = desktop::pointer();
            p.at = (px - hx, py - hy);
            self.draw_panel(menu);
            return;
        }
        if let (Some(a), Kind::Menu(m)) = (p.pressed.clone(), &mut p.kind)
            && m.drag(&a, x, y, &mut self.settings, &self.now)
        {
            self.changed();
            self.draw_menu();
            return;
        }
        let under = p.under(x, y);
        if *p.hover() != under {
            *p.hover() = under;
            if p.is_link() {
                hand();
            }
            self.draw_panel(menu);
        }
    }

    fn panel_pressed(&mut self, menu: bool, at: (i32, i32)) {
        let Some(p) = (if menu { self.menu.as_mut() } else { self.dialog.as_mut() }) else { return };
        let ((x, y), (pw, ph)) = (p.inside(at), p.size());
        if x < 0.0 || y < 0.0 || x > pw || y > ph {
            // a click on the shadow counts as a click beside the menu
            if menu {
                self.close_menu();
            }
            return;
        }
        unsafe { SetCapture(p.hwnd) };
        p.pressed = p.under(x, y);
        if p.pressed.is_none() && !menu {
            let (px, py) = desktop::pointer();
            p.held = Some((px - p.at.0, py - p.at.1));
        }
        let pressed = p.pressed.clone();
        *p.focus() = pressed.clone();
        let quick = Duration::from_millis(unsafe { GetDoubleClickTime() } as u64);
        let before = std::mem::replace(&mut p.last_press, pressed.clone().map(|a| (a, Instant::now())));
        let twice = before.is_some_and(|(a, t)| Some(&a) == pressed.as_ref() && t.elapsed() < quick);
        if let Some(a) = p.ask() {
            a.keyboard = false;
        }
        if let Kind::Menu(m) = &mut p.kind {
            m.keyboard = false;
            if twice && pressed == Some(Action::Size) {
                // a double click goes back to the normal size
                p.pressed = None;
                m.set(&Action::Size, 100.0, &mut self.settings, &self.now);
                self.changed();
            } else if let Some(a) = &pressed
                && m.drag(a, x, y, &mut self.settings, &self.now)
            {
                self.changed();
            }
        }
        self.draw_panel(menu);
    }

    fn panel_released(&mut self, menu: bool, at: (i32, i32)) {
        unsafe { _ = ReleaseCapture() };
        let Some(p) = self.panel(menu) else { return };
        p.held = None;
        let (x, y) = p.inside(at);
        let pressed = p.pressed.take();
        let resized = pressed == Some(Action::Size);
        if let Some(a) = pressed.filter(|a| p.under(x, y).as_ref() == Some(a)) {
            self.act(menu, &a);
        } else if resized {
            self.draw_menu();
        }
    }

    pub fn act(&mut self, menu: bool, a: &Action) {
        if !menu {
            return self.act_dialog(a);
        }
        let Some(Kind::Menu(m)) = self.menu.as_mut().map(|p| &mut p.kind) else { return };
        if matches!(a, Action::TownBox(_) | Action::ColourCode) {
            m.focus = Some(a.clone());
        }
        match m.act(a, &mut self.settings, &self.now) {
            After::Changed => self.changed(),
            After::Redraw => {}
            After::FindTown(name) => {
                self.settings.fresh = false;
                self.set_gate();
                let language = weather::language(&name, &system::languages());
                self.reader.find_town(name, language);
            }
            After::StartWithComputer(on) => {
                if !system::start_with_computer(on) {
                    m.start_with_computer = !on;
                }
            }
            After::Mail { idea } => self.write_mail(idea),
            After::CopyAddress => system::copy(about::SUPPORT),
            After::About => {
                self.close_menu();
                return self.open_about();
            }
            After::AskSpeed(section) => {
                self.close_menu();
                return self.open_speed(false, section);
            }
            After::Quit => return self.quit(),
        }
        self.draw_menu();
    }

    fn write_mail(&self, idea: bool) {
        if self.settings.hat {
            return;
        }
        system::write_mail(&about::mail(idea, &system::windows_name(), self.settings.mode.title()));
    }

    /// Does what a screen reader asked for.
    fn grant(&mut self, menu: bool, wish: Wish) {
        let Some(p) = (if menu { self.menu.as_mut() } else { self.dialog.as_mut() }) else { return };
        match wish {
            Wish::Press(a) => return self.act(menu, &a),
            Wish::Focus(a) => {
                *p.focus() = Some(a);
                p.by_keyboard();
            }
            Wish::Text(a, text) => {
                if let Some(ask) = p.ask() {
                    ask.focus = Some(a);
                    ask.clear_box();
                    ask.write(Some(&text));
                    return self.draw_speed();
                }
                let Some(m) = p.menu() else { return };
                m.focus = Some(a);
                for _ in 0..128 {
                    m.write(None, &mut self.settings, &self.now);
                }
                return self.typed(true, Some(&text));
            }
            Wish::Number(a, to) => {
                let Some(m) = p.menu() else { return };
                if m.set(&a, to as f32, &mut self.settings, &self.now) {
                    self.changed();
                }
            }
        }
        self.draw_panel(menu);
    }

    fn act_dialog(&mut self, a: &Action) {
        // with the hat on no browser or email program is opened; the address can be copied
        let address = match a {
            Action::Website => Some(about::WEBSITE),
            Action::Licence => Some(about::LICENCE),
            Action::WeatherSource => Some(about::WEATHER),
            Action::GetHelp => Some(about::SUPPORT),
            _ => None,
        };
        if let Some(address) = address.filter(|_| self.settings.hat) {
            return system::copy(address);
        }
        match a {
            Action::Website => system::open_page(about::WEBSITE),
            // the installer puts its text beside the program
            Action::Licence => match system::beside("LICENSE.txt") {
                Some(file) => system::open_text(&file),
                None => system::open_page(about::LICENCE),
            },
            Action::WeatherSource => system::open_page(about::WEATHER),
            Action::SettingsFile => {
                self.unsaved |= !self.path.exists();
                self.save();
                system::open_text(&self.path);
            }
            Action::GetHelp => self.write_mail(false),
            Action::CopyDetails => system::copy(&about::details(&system::windows_name())),
            Action::CheckUpdate if !self.settings.hat => {
                self.settings.fresh = false;
                self.set_gate();
                self.show_update(Update::Asking);
                self.reader.find_update();
            }
            Action::GetUpdate if self.settings.hat => {}
            Action::GetUpdate if store::package().is_none() => system::open_page(about::RELEASES),
            Action::GetUpdate => {
                let Some(window) = self.dialog.as_ref().map(|p| p.hwnd) else { return };
                self.show_update(Update::Installing);
                self.reader.install_update(window);
            }
            Action::Measure => self.start_test(),
            Action::StopTest => self.stop_test(),
            Action::Close => self.close_panel(false),
            Action::SaveSpeed => self.save_speed(),
            Action::Hat => {
                self.settings.hat = !self.settings.hat;
                if let Some(ask) = self.dialog.as_mut().and_then(Panel::ask) {
                    ask.hat = self.settings.hat;
                }
                if self.settings.hat && self.dialog.as_ref().is_some_and(Panel::is_testing) {
                    self.stop_test();
                }
                self.changed();
                self.draw_speed();
            }
            // only looks at another network, so the way to the internet stays as closed as it was
            Action::UseAdapter(id) => {
                self.settings.use_adapter(*id, &self.now);
                let speed = self.now.speed_of(self.settings.last_main);
                let Some(ask) = self.dialog.as_mut().and_then(Panel::ask) else { return };
                ask.main = *id;
                let before = ask.way;
                if let Some((network, way)) = speed {
                    (ask.network, ask.way) = (network, way);
                }
                // what it measured so far was another network
                if ask.way != before && self.dialog.as_ref().is_some_and(Panel::is_testing) {
                    self.stop_test();
                }
                self.look_at_wait();
                self.tell_reader();
                self.draw();
                self.save_soon();
                self.draw_speed();
            }
            Action::DownBox | Action::UpBox => {
                let Some(p) = &mut self.dialog else { return };
                *p.focus() = Some(a.clone());
                self.draw_speed();
            }
            _ => {}
        }
    }

    /// Text for the box that has the focus, or nothing to remove the last letter.
    fn typed(&mut self, menu: bool, text: Option<&str>) {
        if !menu {
            if let Some(a) = self.dialog.as_mut().and_then(Panel::ask) {
                a.write(text);
                self.draw_speed();
            }
            return;
        }
        let Some(Kind::Menu(m)) = self.menu.as_mut().map(|p| &mut p.kind) else { return };
        if !m.is_typing() {
            return;
        }
        let changed = m.write(text, &mut self.settings, &self.now);
        if matches!(m.focus, Some(Action::TownBox(_))) {
            if self.cities.is_empty() {
                self.cities = system::cities();
            }
            m.towns = system::find_cities(&self.cities, &m.typed);
        }
        if changed {
            self.changed();
        }
        self.draw_found();
    }

    fn panel_key(&mut self, menu: bool, key: VIRTUAL_KEY) -> Option<LRESULT> {
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
        let p = if menu { self.menu.as_mut()? } else { self.dialog.as_mut()? };
        let focus = p.focus().clone();
        let typing = p.is_typing();
        let role = focus.as_ref().and_then(|f| p.widgets().iter().find(|w| w.action == *f)).map(|w| w.role);
        let next = match key {
            VK_ESCAPE => {
                // first out of a place that is being typed
                if p.menu().is_some_and(Menu::leave) {
                    self.draw_menu();
                } else {
                    self.close_panel(menu);
                }
                return Some(LRESULT(0));
            }
            VK_TAB => widgets::tab(p.widgets(), focus.as_ref(), if held(VK_SHIFT) { Move::Back } else { Move::Next }),
            VK_LEFT | VK_RIGHT | VK_PRIOR | VK_NEXT | VK_HOME | VK_END if role == Some(Role::Slider) => {
                let f = focus?;
                let step = match key {
                    VK_LEFT => Step::Less,
                    VK_RIGHT => Step::More,
                    VK_PRIOR => Step::MuchMore,
                    VK_NEXT => Step::MuchLess,
                    VK_HOME => Step::Least,
                    _ => Step::Most,
                };
                if let Kind::Menu(m) = &mut p.kind
                    && m.nudge(&f, step, &mut self.settings, &self.now)
                {
                    self.changed();
                    self.draw_menu();
                }
                return Some(LRESULT(0));
            }
            VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT if !(typing && matches!(key, VK_LEFT | VK_RIGHT)) => {
                let way = if matches!(key, VK_DOWN | VK_RIGHT) { Move::Next } else { Move::Back };
                match &focus {
                    Some(f) => widgets::arrow(p.widgets(), f, way),
                    None => widgets::tab(p.widgets(), None, way),
                }
            }
            VK_BACK if typing => {
                self.typed(menu, None);
                return Some(LRESULT(0));
            }
            VK_V if typing && held(VK_CONTROL) => {
                if let Some(text) = system::paste() {
                    self.typed(menu, Some(&text));
                }
                return Some(LRESULT(0));
            }
            VK_RETURN | VK_SPACE if !(typing && key == VK_SPACE) => {
                let a = match focus? {
                    Action::TownBox(s) => p.menu()?.enter_town(s),
                    Action::DownBox | Action::UpBox => Action::SaveSpeed,
                    other => other,
                };
                self.act(menu, &a);
                return Some(LRESULT(0));
            }
            _ => return None,
        };
        *p.focus() = next;
        p.by_keyboard();
        self.draw_panel(menu);
        Some(LRESULT(0))
    }
}

/// A small box with one line of text.
pub fn tip(art: &mut Art, text: &str, scale: f32) -> Pixmap {
    let lines = art.fonts.wrap(text, Weight::Regular, 12.0, 380.0);
    let w = lines.iter().map(|l| art.fonts.width(l, Weight::Regular, 12.0)).fold(0.0, f32::max) + 20.0;
    let h = 10.0 + 16.0 * lines.len() as f32;
    let mut c = Canvas::new(art, w, h, scale);
    let area = Area::new(0.0, 0.0, w, h);
    c.fill(area, 8.0, widgets::BACK);
    c.outline(area, 8.0, 1.0, Rgb(0xffffff).alpha(0.2));
    for (i, line) in lines.iter().enumerate() {
        c.text(line, 10.0, 6.0 + 16.0 * i as f32, 12.0, Weight::Regular, widgets::BRIGHT);
    }
    c.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_explanation_takes_more_lines_and_not_more_width() {
        let mut art = Art::new();
        let short = tip(&mut art, "CPU, last minute", 1.0);
        let long = tip(&mut art, &"Quitting a VPN program may leave it on. ".repeat(5), 1.0);
        assert!(short.height() == 26 && long.height() > 40 && long.width() <= 400);
    }
}
