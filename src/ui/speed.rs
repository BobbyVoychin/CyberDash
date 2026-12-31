// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The small panel that asks for the internet speed: on the first start, and from the menu.

use super::canvas::*;
use super::icons::Icon;
use super::text::Weight::*;
use super::widgets::*;
use crate::model::Internet;
use crate::readings::{self, Way};
use crate::speedtest::{Progress, Trouble};
use tiny_skia::Pixmap;

pub const WIDTH: f32 = 316.0;
pub const MARGIN: f32 = super::menu::MARGIN;
const X: f32 = 18.0;
const W: f32 = WIDTH - 2.0 * X;
const LINE: f32 = 17.0;

const HOW: &str = "Give your internet speed once and CyberDash shows how much of it you are using; if it ever sees a faster speed, it uses that instead.";
const QUICK: &str = "All of it is optional. With your internet speed, CyberDash shows how much of it you are using.";
const ITS: &str = "Give the speed of this network once and CyberDash shows how much of it you are using.";
const WHERE: &str = "Or type it: it is on your broadband contract.";
const TEST: &str = "5 to 10 seconds, up to 300 MB, only when you press it. Cloudflare answers and sees your public IP.";
const ELSEWHERE: &str = "A test cannot go over this network alone now, or it would go around a VPN or a proxy. Please type its speed.";
const METERED: &str = "This connection is metered and a test can use up to 300 MB. It is better to type it.";

const AMBER: Rgb = Rgb(0xffb340);

pub struct Ask {
    pub network: u128,
    /// Asked by itself on the first start, not from the menu.
    pub first: bool,
    /// The tinfoil hat, offered on the first start before anything can go online.
    pub hat: bool,
    /// The networks the main one can be chosen from, on the first start of a PC with several.
    pub networks: Vec<(u128, String)>,
    /// The chosen one; nothing for the one in use.
    pub main: Option<u128>,
    /// How a test would go.
    pub way: Way,
    /// Cloudflare allows no more tests for now: the minutes left, 0 when nobody knows.
    pub wait: Option<u32>,
    /// Its name, when it is not the main network.
    pub name: Option<String>,
    known: Option<Internet>,
    down: String,
    up: String,
    note: &'static str,
    /// The note is good news.
    good: bool,
    /// Windows says data costs something here.
    metered: bool,
    test: Option<Progress>,
    pub hover: Option<Action>,
    pub focus: Option<Action>,
    /// The ring around the focus only shows once the keyboard is used.
    pub keyboard: bool,
    pub widgets: Vec<Widget>,
    pub height: f32,
}

/// What "Save" found in the boxes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    Speed(Internet),
    /// Both boxes were emptied: forget the speed.
    Nothing,
}

impl Ask {
    pub fn new(network: u128, known: Option<Internet>, first: bool, hat: bool, metered: bool) -> Self {
        let [down, up] = known.map_or([String::new(), String::new()], |k| k.typed.map(|v| v.to_string()));
        // nothing is chosen on the first start, so it does not look like something is wrong
        let focus = (!first).then_some(Action::DownBox);
        Ask {
            network,
            first,
            hat,
            networks: Vec::new(),
            main: None,
            way: Way::Usual,
            wait: None,
            name: None,
            known,
            down,
            up,
            note: "",
            good: false,
            metered,
            test: None,
            hover: None,
            focus,
            keyboard: false,
            widgets: Vec::new(),
            height: 0.0,
        }
    }

    /// The speed test is a step further, or stopped.
    pub fn tested(&mut self, now: Option<Progress>) {
        (self.note, self.good, self.test) = ("", false, None);
        match now {
            Some(Progress::Done(speeds)) => {
                [self.down, self.up] = speeds.map(|v| v.to_string());
                (self.note, self.good) = ("Measured. Press Save to use it.", true);
            }
            Some(Progress::Failed(why)) => {
                self.note = match why {
                    // said beside the button, with the time that is left
                    Trouble::Busy(_) => "",
                    Trouble::NoInternet => "No internet now. Try again later, or type it.",
                    Trouble::NotReached => "Cloudflare did not answer. Try later.",
                    Trouble::NoAnswer => "No good answer. Try again later, or type it.",
                    Trouble::Stopped => "The network changed. Please measure again.",
                }
            }
            running => self.test = running,
        }
        // the button and "Stop" take each other's place
        if matches!(self.focus, Some(Action::Measure | Action::StopTest)) {
            self.focus = Some(if self.test.is_some() { Action::StopTest } else { Action::Measure });
        }
    }

    fn line(&mut self) -> Option<&mut String> {
        match self.focus {
            Some(Action::DownBox) => Some(&mut self.down),
            Some(Action::UpBox) => Some(&mut self.up),
            _ => None,
        }
    }

    pub fn is_typing(&self) -> bool {
        matches!(self.focus, Some(Action::DownBox | Action::UpBox))
    }

    /// A typed or pasted text; `None` removes the last letter.
    pub fn write(&mut self, text: Option<&str>) {
        (self.note, self.good) = ("", false);
        let Some(line) = self.line() else { return };
        match text {
            None => _ = line.pop(),
            // a point is kept and refused later, so 67.5 never turns into 675
            Some(t) => line.extend(t.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',')).take(8 - line.len().min(8))),
        }
    }

    pub fn clear_box(&mut self) {
        if let Some(line) = self.line() {
            line.clear();
        }
    }

    pub fn save(&mut self) -> Option<Answer> {
        if self.down.is_empty() && self.up.is_empty() && self.known.is_some() {
            return Some(Answer::Nothing);
        }
        let number = |t: &str| t.parse::<u32>().ok();
        let speed = number(&self.down).zip(number(&self.up)).and_then(|(d, u)| Internet::new([d, u]));
        if speed.is_none() {
            self.good = false;
            self.note = if self.down.is_empty() || self.up.is_empty() { "Please fill in both boxes." } else { "Whole numbers from 1 to 100000, please." };
        }
        speed.map(Answer::Speed)
    }

    pub fn draw(&mut self, art: &mut Art, scale: f32) -> Pixmap {
        // the first time it asks for more than the speed
        let (title, says) = match &self.name {
            _ if self.first => ("Quick setup".into(), QUICK),
            Some(name) => (format!("How fast is {}?", art.fonts.fit(name, Medium, 16.0, W - 110.0)), ITS),
            None => ("How fast is your internet?".into(), HOW),
        };
        let how = art.fonts.wrap(says, Regular, 12.5, W);
        let seen = self.known.filter(Internet::is_corrected).map(|k| {
            let text = format!("In use now: {}, the fastest seen here. Save goes back to your own numbers.", readings::internet(k.speed()));
            art.fonts.wrap(&text, Regular, 12.0, W)
        });
        let button = 46.0 + how.len() as f32 * LINE + 9.0;
        let busy = self.wait.filter(|_| !self.hat && self.way != Way::None && self.test.is_none());
        let left = |hour: &str, minute: &str| match busy {
            Some(m @ 91..) => format!("{} {hour}", m.div_ceil(60)),
            Some(1) => format!("1 {}", minute.trim_end_matches('s')),
            Some(m) => format!("{m} {minute}"),
            None => String::new(),
        };
        let again = if busy == Some(0) { "in a while".into() } else { format!("in {}", left("hours", "minutes")) };
        let about = art.fonts.wrap(
            &match () {
                _ if self.way == Way::None => ELSEWHERE.into(),
                _ if busy.is_some() => format!("Cloudflare allows only so many tests. Try again {again}, or type it."),
                _ if self.metered => METERED.into(),
                _ => String::from(TEST),
            },
            Regular,
            12.0,
            W,
        );
        let off = match () {
            _ if self.hat => Some("off: Tinfoil hat".to_string()),
            _ if self.way == Way::None => Some("off: not possible".into()),
            _ if busy == Some(0) => Some("off for now".into()),
            _ if busy.is_some() => Some(format!("off: {}", left("hours", "min"))),
            _ => None,
        };
        let below = button + 37.0 + about.len() as f32 * 15.0 + 12.0;
        let notes = seen.unwrap_or_else(|| vec![WHERE.into()]);
        let list = below + 58.0 + notes.len() as f32 * LINE + 8.0;
        let hat = list + if self.networks.is_empty() { 0.0 } else { 41.0 + 25.0 * (self.networks.len() + 1) as f32 };
        let buttons = hat + if self.first { 58.0 } else { 2.0 };
        self.height = buttons + 30.0 + 18.0;

        let mut c = Canvas::new(art, WIDTH + 2.0 * MARGIN, self.height + 2.0 * MARGIN, scale);
        let area = Area::new(MARGIN, MARGIN, WIDTH, self.height);
        c.glow(area, 14.0, 34.0, 8.0, Rgb(0).alpha(0.6));
        c.fill(area, 14.0, BACK);
        c.outline(area, 14.0, 1.0, Rgb(0xffffff).alpha(0.14));
        c.offset = (MARGIN, MARGIN);
        c.text(&title, X, 17.0, 16.0, Medium, BRIGHT);
        for (i, line) in how.iter().enumerate() {
            c.text(line, X, 46.0 + i as f32 * LINE, 12.5, Regular, SOFT);
        }
        let mut widgets =
            vec![Widget::new(Action::InternetSpeed, Role::Text, format!("{title}. {says} {}", notes.join(" ")), Area::new(X, 46.0, W, button - 56.0))];
        let area = Area::new(X, button, W, 30.0);
        if let Some(now) = self.test {
            let (what, speed) = match now {
                Progress::Up(v) => ("Uploading", v),
                Progress::Down(v) => ("Downloading", v),
                _ => ("", None),
            };
            c.fill(area, 8.0, Rgb(0xffffff).alpha(0.05));
            c.icon(Icon::Speed, X + 9.0, button + 6.0, 18.0, GOLD);
            let end = c.text(what, X + 35.0, button + 7.0, 13.5, Regular, BRIGHT);
            if let Some(v) = speed {
                c.text(&format!("{v} Mbps"), end + 7.0, button + 8.0, 12.5, Regular, SOFT);
            }
            let stop = Area::new(X + W - 58.0, button + 3.0, 55.0, 24.0);
            c.fill(stop, 6.0, Rgb(0xffffff).alpha(if self.hover == Some(Action::StopTest) { 0.18 } else { 0.09 }));
            c.text_middle("Stop", stop.middle().0, button + 7.5, 13.0, Medium, BRIGHT);
            widgets.push(Widget::new(Action::StopTest, Role::Button, format!("Stop measuring, {what}"), stop));
        } else {
            let label = if self.known.is_some() || self.good { "Measure again" } else { "Measure for me" };
            let over = self.hover == Some(Action::Measure) && off.is_none();
            c.fill(
                area,
                8.0,
                Rgb(0xffffff).alpha(if off.is_some() {
                    0.04
                } else if over {
                    0.18
                } else {
                    0.09
                }),
            );
            c.icon(Icon::Speed, X + 9.0, button + 6.0, 18.0, if off.is_some() { DIM } else { GOLD });
            c.text(label, X + 35.0, button + 7.0, 13.5, Medium, if off.is_some() { DIM } else { BRIGHT });
            if let Some(off) = &off {
                c.text_right(off, X + W - 11.0, button + 8.5, 12.0, Regular, DIM);
                widgets.push(Widget::new(Action::Measure, Role::Text, format!("{label}, {off}. {}", about.join(" ")), area));
            } else {
                widgets.push(Widget::new(Action::Measure, Role::Button, format!("{label}. {}", about.join(" ")), area));
            }
        }
        for (i, line) in about.iter().enumerate() {
            c.text(line, X, button + 37.0 + i as f32 * 15.0, 12.0, Regular, if self.metered || busy.is_some() { AMBER.alpha(1.0) } else { DIM.alpha(1.0) });
        }
        let w = (W - 12.0) / 2.0;
        for (i, (a, label, text)) in [(Action::DownBox, "Download", &self.down), (Action::UpBox, "Upload", &self.up)].into_iter().enumerate() {
            let x = X + i as f32 * (w + 12.0);
            c.text(label, x, below, 12.0, Medium, DIM);
            let area = Area::new(x, below + 19.0, w - 40.0, 28.0);
            text_box(&mut c, area, text, "", self.focus.as_ref() == Some(&a));
            c.text("Mbps", x + w - 33.0, below + 26.0, 12.5, Regular, SOFT);
            widgets.push(Widget::new(a, Role::Edit, format!("{label}, in Mbps"), area).value(text.as_str()));
        }
        for (i, line) in notes.iter().enumerate() {
            c.text(line, X, below + 56.0 + i as f32 * LINE, 12.0, Regular, DIM);
        }
        if !self.networks.is_empty() {
            c.fill(Area::new(X, list, W, 1.0), 0.0, Rgb(0xffffff).alpha(0.11));
            c.icon(Icon::Networks, X - 1.0, list + 10.0, 19.0, DIM);
            c.text("Main network", X + 26.0, list + 9.0, 13.5, Regular, BRIGHT);
            let all = [(None, "Automatic: the one in use")].into_iter().chain(self.networks.iter().map(|(id, name)| (Some(*id), name.as_str())));
            for (i, (id, name)) in all.enumerate() {
                let area = Area::new(X + 22.0, list + 32.0 + i as f32 * 25.0, W - 22.0, 24.0);
                let action = Action::UseAdapter(id);
                if self.hover.as_ref() == Some(&action) {
                    hover(&mut c, area);
                }
                choice(&mut c, area, name, "", self.main == id);
                widgets.push(Widget::new(action, Role::Radio, format!("Main network: {name}"), area).checked(self.main == id));
            }
        }
        if self.first {
            c.fill(Area::new(X, hat, W, 1.0), 0.0, Rgb(0xffffff).alpha(0.11));
            c.icon(Icon::Hat, X - 1.0, hat + 12.0, 19.0, DIM);
            c.text("Tinfoil hat", X + 26.0, hat + 9.0, 13.5, Regular, BRIGHT);
            c.text(super::menu::HAT_SAYS, X + 26.0, hat + 28.0, 12.0, Regular, SOFT);
            let area = Area::new(X + W - 37.0, hat + 2.0, 42.0, 28.0);
            if self.hover == Some(Action::Hat) {
                hover(&mut c, area);
            }
            toggle(&mut c, area, self.hat);
            widgets.push(Widget::new(Action::Hat, Role::Switch, format!("Tinfoil hat: {}", super::menu::HAT_SAYS), area).checked(self.hat));
        }
        let skip = if self.first { "Skip" } else { "Cancel" };
        for (a, label, x, w) in [(Action::Close, skip, WIDTH - X - 150.0, 70.0), (Action::SaveSpeed, "Save", WIDTH - X - 70.0, 70.0)] {
            let area = Area::new(x, buttons, w, 30.0);
            let (on, over) = (a == Action::SaveSpeed, self.hover.as_ref() == Some(&a));
            c.fill(area, 8.0, if on { GOLD.alpha(if over { 1.0 } else { 0.92 }) } else { Rgb(0xffffff).alpha(if over { 0.18 } else { 0.09 }) });
            c.text_middle(label, area.middle().0, buttons + 7.0, 13.5, Medium, if on { ON_GOLD } else { BRIGHT });
            widgets.push(Widget::new(a, Role::Button, label, area));
        }
        if !self.note.is_empty() {
            let area = Area::new(X, buttons + 1.0, W - 156.0, 30.0);
            for (i, line) in c.art.fonts.wrap(self.note, Regular, 11.5, area.w).iter().enumerate() {
                c.text(line, X, area.y + i as f32 * 14.0, 11.5, Regular, if self.good { SOFT } else { AMBER });
            }
            // last, so a screen reader finds it after the buttons
            widgets.push(Widget::new(Action::About, Role::Text, self.note, area));
        }
        if self.keyboard
            && let Some(w) = widgets.iter().find(|w| Some(&w.action) == self.focus.as_ref())
        {
            focus_ring(&mut c, w.area);
        }
        self.widgets = widgets;
        c.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(known: Option<Internet>, down: &str, up: &str) -> (Option<Answer>, &'static str) {
        let mut a = Ask::new(1, known, true, false, false);
        for (which, text) in [(Action::DownBox, down), (Action::UpBox, up)] {
            a.focus = Some(which);
            a.clear_box();
            a.write(Some(text));
        }
        (a.save(), a.note)
    }

    #[test]
    fn only_whole_numbers_are_saved() {
        let speed = |d, u| Some(Answer::Speed(Internet::new([d, u]).unwrap()));
        assert_eq!(typed(None, "500", "50"), (speed(500, 50), ""));
        assert_eq!(typed(None, " 500 Mbps\r\n", "1"), (speed(500, 1), ""));
        for (d, u) in [("67.5", "20"), ("0", "5"), ("100001", "5"), ("99999999999999999999", "5"), ("1,000", "5"), ("-", "5"), ("5", "")] {
            let (answer, note) = typed(None, d, u);
            assert!(answer.is_none() && !note.is_empty(), "{d} {u}");
        }
    }

    #[test]
    fn a_test_fills_the_boxes_and_the_user_saves() {
        let mut a = Ask::new(1, None, true, false, false);
        a.tested(Some(Progress::Down(Some(300))));
        assert!(a.save().is_none(), "nothing yet");
        a.tested(Some(Progress::Done([512, 48])));
        assert_eq!(a.save(), Some(Answer::Speed(Internet::new([512, 48]).unwrap())));
        let mut b = Ask::new(1, Internet::new([500, 50]), false, false, false);
        for why in [Trouble::NoInternet, Trouble::NotReached, Trouble::NoAnswer, Trouble::Stopped] {
            b.tested(Some(Progress::Failed(why)));
            assert!(!b.note.is_empty(), "{why:?}");
        }
        assert_eq!(b.save(), Some(Answer::Speed(Internet::new([500, 50]).unwrap())), "what was there stays");
    }

    #[test]
    fn a_refusal_says_when_to_try_again() {
        let mut art = Art::new();
        let known = Internet::new([500, 50]);
        for (wait, words) in [
            (Some(32), "Measure again, off: 32 min. Cloudflare allows only so many tests. Try again in 32 minutes, or type it."),
            (Some(1), "Measure again, off: 1 min. Cloudflare allows only so many tests. Try again in 1 minute, or type it."),
            (Some(121), "Measure again, off: 3 hours. Cloudflare allows only so many tests. Try again in 3 hours, or type it."),
            (Some(0), "Measure again, off for now. Cloudflare allows only so many tests. Try again in a while, or type it."),
        ] {
            let mut a = Ask::new(1, known, false, false, false);
            a.tested(Some(Progress::Failed(Trouble::Busy(None))));
            a.wait = wait;
            a.draw(&mut art, 1.0);
            let button = a.widgets.iter().find(|w| w.action == Action::Measure).unwrap();
            assert_eq!((button.role, button.label.as_str()), (Role::Text, words));
            assert_eq!(a.save(), Some(Answer::Speed(known.unwrap())), "what was there stays");
            a.wait = None;
            a.draw(&mut art, 1.0);
            assert!(a.widgets.iter().any(|w| w.action == Action::Measure && w.role == Role::Button), "and it comes back by itself");
        }
    }

    #[test]
    fn with_the_hat_on_there_is_nothing_to_press() {
        let mut art = Art::new();
        let has = |a: &Ask| a.widgets.iter().any(|w| w.action == Action::Measure && w.role == Role::Button);
        for hat in [false, true] {
            let mut a = Ask::new(1, None, true, hat, false);
            a.draw(&mut art, 1.0);
            assert_eq!(has(&a), !hat);
            for now in [None, Some(Progress::Up(None)), Some(Progress::Done([5, 5])), Some(Progress::Failed(Trouble::NoAnswer))] {
                a.tested(now);
                a.draw(&mut art, 1.0);
                assert!(all_differ(&a.widgets), "{now:?}");
            }
        }
    }

    #[test]
    fn the_first_start_offers_the_main_network_where_there_are_several() {
        use crate::readings::{Link, Net, Readings};
        let net =
            |id, link: Link, used: bool| Net { id, title: link.title().into(), link, network: used.then_some(id + 10), in_use: used, ..Default::default() };
        let mut now = Readings { net: net(2, Link::Ethernet, true), automatic: 2, ..Default::default() };
        now.adapters = vec![net(3, Link::Bluetooth, false), net(4, Link::Vpn, false)];
        assert_eq!(now.real_networks(), [], "one real adapter: nothing to choose");
        now.adapters.push(Net { network: Some(11), ..net(1, Link::Wifi, false) });
        assert_eq!(now.real_networks(), [(1, "Wi-Fi".into()), (2, "Ethernet".into())]);
        // the speed belongs to the chosen one, and a test measures that one or is not there
        assert_eq!((now.speed_of(2), now.speed_of(1), now.speed_of(3)), (Some((12, Way::Usual)), Some((11, Way::None)), Some((12, Way::Usual))));
        now.adapters[2].alone = true;
        // where a test comes out: its own network, or the VPN on top of the one in use
        now.net.public_ip = Some("192.0.2.1".into());
        let out = |now: &Readings, way| now.way_out(way).map(|o| o.0);
        assert_eq!(now.way_out(Way::Usual), Some((12, Some("192.0.2.1".into()))));
        assert_eq!([Way::Over(1), Way::Over(99), Way::None].map(|w| out(&now, w)), [Some(11), None, None]);
        now.vpn_in_use = Some(4);
        assert_eq!((out(&now, Way::Usual), out(&now, Way::Over(1))), (Some(4), Some(11)));
        now.vpn_in_use = None;
        assert_eq!((now.speed_of(2), now.speed_of(1)), (Some((12, Way::Usual)), Some((11, Way::Over(1)))));
        let mut art = Art::new();
        let mut a = Ask::new(12, None, true, false, false);
        a.draw(&mut art, 1.0);
        let short = a.height;
        a.networks = now.real_networks();
        for (main, way) in [(None, Way::Usual), (Some(1), Way::None), (Some(1), Way::Over(1))] {
            (a.main, a.way) = (main, way);
            a.draw(&mut art, 1.0);
            assert!(all_differ(&a.widgets) && a.height > short);
            let chosen: Vec<_> = a.widgets.iter().filter(|w| w.role == Role::Radio && w.checked == Some(true)).map(|w| w.action.clone()).collect();
            assert_eq!(chosen, [Action::UseAdapter(main)]);
            assert_eq!(a.widgets.iter().any(|w| w.action == Action::Measure && w.role == Role::Button), way != Way::None);
        }
    }

    #[test]
    fn empty_boxes_forget_a_known_speed() {
        assert_eq!(typed(Internet::new([500, 50]), "", "").0, Some(Answer::Nothing));
        assert_eq!(typed(None, "", "").0, None);
    }
}
