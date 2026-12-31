// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The About window.

use super::canvas::*;
use super::text::Weight::*;
use super::widgets::*;
use crate::update::Update;
use tiny_skia::Pixmap;

pub const WIDTH: f32 = 400.0;
pub const HEIGHT: f32 = 367.6;
pub const MARGIN: f32 = super::menu::MARGIN;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// When this copy was made, from `build.rs`. Empty when that is not known.
pub const UPDATED: &str = env!("CYBERDASH_UPDATED");
pub const WEBSITE: &str = "https://github.com/BobbyVoychin/CyberDash";
pub const RELEASES: &str = "https://github.com/BobbyVoychin/CyberDash/releases/latest";
pub const LICENCE: &str = "https://github.com/BobbyVoychin/CyberDash/blob/main/LICENSE";
/// What the GPL wants every copy to say. A changed version adds "Based on CyberDash by Bobby Voychin".
pub const NOTICE: [&str; 2] =
    ["Copyright \u{a9} 2026 Bobby Voychin. It comes with no warranty.", "Free software: share and change it under the GPL, version 3."];
pub const WEATHER: &str = "https://open-meteo.com/";
/// Where questions and ideas go.
pub const SUPPORT: &str = "cyberdash@voychin.pro";
const LINK: Rgb = Rgb(0x42c6eb);

/// Program version and system only: never names, addresses or networks.
pub fn details(system: &str) -> String {
    let version = format!("CyberDash {VERSION} (64-bit)");
    [&version, UPDATED, system].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\r\n")
}

/// A link that starts an email in the user's own program. It holds the version, the system and the
/// mode, and nothing about the user, the network or the drives. The user sees it all before sending.
pub fn mail(idea: bool, system: &str, mode: &str) -> String {
    let subject = if idea { "CyberDash: an idea" } else { "CyberDash: I need help" };
    let ask = if idea { "What would you like CyberDash to do?" } else { "What happened, and what did you expect?" };
    let body = format!("{ask}\r\n\r\n\r\n\r\nCyberDash {VERSION}, {system}, {mode} mode");
    format!("mailto:{SUPPORT}?subject={}&body={}", encode(subject), encode(&body))
}

fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// With the `hat` on, links are not opened. They show their address, and a click copies it.
pub fn draw(art: &mut Art, system: &str, hat: bool, update: Update, hover_on: Option<&Action>, focus: Option<&Action>, scale: f32) -> (Pixmap, Vec<Widget>) {
    let mut c = Canvas::new(art, WIDTH + 2.0 * MARGIN, HEIGHT + 2.0 * MARGIN, scale);
    let mut widgets = Vec::new();
    let area = Area::new(MARGIN, MARGIN, WIDTH, HEIGHT);
    c.glow(area, 14.0, 34.0, 8.0, Rgb(0).alpha(0.6));
    c.fill(area, 14.0, BACK);
    c.outline(area, 14.0, 1.0, Rgb(0xffffff).alpha(0.14));
    c.offset = (MARGIN, MARGIN);
    logo(&mut c, 23.0, 23.0, 56.0);
    c.text(&format!("CyberDash {VERSION} (64-bit)"), 95.0, 22.0, 19.0, Medium, BRIGHT);
    for (i, line) in [UPDATED, "Developed by Bobby Voychin"].into_iter().filter(|l| !l.is_empty()).enumerate() {
        c.text(line, 95.0, 48.7 + i as f32 * 20.2, 14.0, Regular, Rgb(0xb9b3d6));
    }
    let (news, press) = match update {
        _ if hat => ("off: Tinfoil hat".into(), None),
        Update::NotAsked => ("Check for updates".into(), Some(Action::CheckUpdate)),
        Update::Asking => ("Checking...".into(), None),
        Update::Newest => ("You have the newest version".into(), None),
        Update::Found([a, b, c]) => (format!("Get version {a}.{b}.{c}"), Some(Action::GetUpdate)),
        Update::Ready => ("Update now".into(), Some(Action::GetUpdate)),
        Update::Installing => ("Windows is updating CyberDash".into(), None),
        Update::Failed => ("Not updated. Try again or use the Store".into(), Some(Action::CheckUpdate)),
        Update::NoAnswer => ("Could not check. Try again or write to us".into(), Some(Action::CheckUpdate)),
    };
    let rows = [
        ("Updates", news.as_str(), press),
        ("Website", if hat { &WEBSITE[8..] } else { "CyberDash on GitHub" }, Some(Action::Website)),
        ("Licence", if hat { &LICENCE[8..] } else { "GPL version 3" }, Some(Action::Licence)),
        ("System", system, None),
        ("Settings", "Open the settings file", Some(Action::SettingsFile)),
        ("Weather", "Open-Meteo.com", Some(Action::WeatherSource)),
        ("Contact", SUPPORT, Some(Action::GetHelp)),
    ];
    for (i, (name, value, action)) in rows.into_iter().enumerate() {
        let y = 103.1 + i as f32 * 22.17;
        c.text(name, 23.0, y, 14.0, Regular, DIM);
        let copies = hat && action.is_some() && action != Some(Action::SettingsFile);
        let value = c.art.fonts.fit(value, Regular, 14.0, WIDTH - 91.7 - 23.0 - if copies { 44.0 } else { 0.0 });
        let end = c.text(&value, 91.7, y, 14.0, Regular, if action.is_some() && !copies { LINK } else { BRIGHT });
        if let Some(a) = action.clone().filter(|_| copies) {
            let area = Area::new(WIDTH - 23.0 - 32.0, y - 1.0, 34.0, 19.0);
            c.text("Copy", area.x, y, 14.0, Regular, if hover_on == Some(&a) { BRIGHT } else { DIM });
            widgets.push(Widget::new(a, Role::Button, format!("Copy the address: {name}"), area));
        } else if let Some(a) = action {
            let thick = if hover_on == Some(&a) { 2.0 } else { 1.0 };
            c.fill(Area::new(91.7, y + 15.0, end - 91.7, thick), 0.0, LINK);
            let role = if a == Action::CheckUpdate || update == Update::Ready && a == Action::GetUpdate { Role::Button } else { Role::Link };
            widgets.push(Widget::new(a, role, value, Area::new(91.7, y - 1.0, end - 91.7, 19.0)));
        }
    }
    for (i, line) in NOTICE.into_iter().enumerate() {
        c.text(line, 23.0, 269.0 + i as f32 * 17.5, 12.5, Regular, DIM);
    }
    for (a, label, x, w) in [(Action::CopyDetails, "Copy details", 192.6, 109.6), (Action::Close, "Close", 310.2, 66.8)] {
        let area = Area::new(x, 316.4, w, 30.2);
        c.fill(area, 8.0, Rgb(0xffffff).alpha(if hover_on == Some(&a) { 0.18 } else { 0.09 }));
        c.text(label, x + 16.0, 323.4, 14.0, Regular, BRIGHT);
        widgets.push(Widget::new(a, Role::Button, label, area));
    }
    if action_less(update, hat) {
        widgets.push(Widget::new(Action::CheckUpdate, Role::Text, format!("Updates: {news}"), Area::new(91.7, 102.1, WIDTH - 114.7, 19.0)));
    }
    if let Some(w) = widgets.iter().find(|w| Some(&w.action) == focus) {
        focus_ring(&mut c, w.area);
    }
    (c.finish(), widgets)
}

/// The answer has nothing to press then, so it is said as a text.
fn action_less(update: Update, hat: bool) -> bool {
    hat || matches!(update, Update::Asking | Update::Newest | Update::Installing)
}

/// Same shapes as `assets/logo.svg`, on its grid of 512.
pub fn logo(c: &mut Canvas, x: f32, y: f32, size: f32) {
    let k = size / 512.0;
    c.fill_gradient(Area::new(x, y, size, size), 116.0 * k, false, &[(0.0, Rgb(0x262040)), (1.0, Rgb(0x0f0c1c))]);
    let stops = [(0.0, 0xf5a63c), (0.22, 0xc8d94a), (0.42, 0x46dc6e), (0.6, 0x42c6eb), (0.8, 0xa084ff), (1.0, 0xf264cc)];
    // the open ring: 138 around (249, 256), from its upper to its lower right
    let (cx, cy, r) = (249.0f32, 256.0f32, 138.0f32);
    let from = (149.0f32 - cy).atan2(352.0 - cx);
    let turn = std::f32::consts::TAU + 2.0 * from;
    let points: Vec<(f32, f32)> = (0..=96)
        .map(|i| {
            let a = from - turn * i as f32 / 96.0;
            (x + (cx + r * a.cos()) * k, y + (cy + r * a.sin()) * k)
        })
        .collect();
    c.curve_down(&points, 58.0 * k, (y + 96.0 * k, y + 416.0 * k), &stops.map(|(at, c)| (at, Rgb(c))));
    c.curve(&[(x + 262.0 * k, y + 256.0 * k), (x + 400.0 * k, y + 256.0 * k)], Rgb(0xffffff).into(), 50.0 * k, None, None);
}

/// Belongs to the build, so only its tests are here.
#[cfg(test)]
#[path = "../../updated.rs"]
mod updated;

#[cfg(test)]
mod tests {
    use super::super::widgets::all_differ;
    use super::updated::line;
    use crate::update::Update;

    #[test]
    fn a_screen_reader_can_tell_all_lines_apart() {
        let mut art = super::Art::new();
        for hat in [false, true] {
            let all = [
                Update::NotAsked,
                Update::Asking,
                Update::Newest,
                Update::Found([2, 0, 0]),
                Update::NoAnswer,
                Update::Ready,
                Update::Installing,
                Update::Failed,
            ];
            for update in all {
                let widgets = super::draw(&mut art, "Windows", hat, update, None, None, 1.0).1;
                assert!(all_differ(&widgets) && widgets.iter().all(|w| w.action != super::Action::About), "About is the text above them");
                // with the hat on there is nothing to press, whatever was found before
                assert!(!hat || !widgets.iter().any(|w| w.action == super::Action::GetUpdate));
                assert!(widgets.iter().all(|w| !w.label.contains('…')), "every answer fits: {update:?}");
            }
        }
    }

    #[test]
    fn copied_details_hold_nothing_private() {
        let d = super::details("Windows 11 Pro 26H2, 64-bit");
        let updated = if super::UPDATED.is_empty() { String::new() } else { format!("{}\r\n", super::UPDATED) };
        assert_eq!(d, format!("CyberDash 1.6.10 (64-bit)\r\n{updated}Windows 11 Pro 26H2, 64-bit"));
    }

    #[test]
    fn only_a_local_copy_says_so() {
        assert_eq!(line(Some("31 Dec 2026, 00:35"), Some("2026-12-30")), "Local version, updated 31 Dec 2026, 00:35");
        assert_eq!(line(None, Some("2026-12-31\n")), "Updated 31 Dec 2026");
        assert_eq!(line(Some(" "), Some("2027-01-04")), "Updated 4 Jan 2027");
        for unknown in [None, Some(""), Some("today"), Some("2026-13-01"), Some("2026-00-01")] {
            assert_eq!(line(None, unknown), "");
        }
        let long = super::Art::new().fonts.width(&line(Some("30 Mar 2026, 00:00"), None), super::Regular, 14.0);
        assert!(95.0 + long < super::WIDTH - 23.0, "it fits beside the logo");
    }

    #[test]
    fn an_email_only_says_version_system_and_mode() {
        let m = super::mail(true, "Windows 11 Pro 26H2, 64-bit", "Player");
        assert_eq!(
            m,
            "mailto:cyberdash@voychin.pro?subject=CyberDash%3A%20an%20idea&body=What%20would%20you%20like%20CyberDash%20to%20do%3F%0D%0A%0D%0A%0D%0A%0D%0A\
             CyberDash%201.6.10%2C%20Windows%2011%20Pro%2026H2%2C%2064-bit%2C%20Player%20mode"
        );
        assert!(super::mail(false, "", "").contains("I%20need%20help"));
    }
}
