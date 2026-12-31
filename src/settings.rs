// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Keeps the settings in one plain text file. The file is not trusted: bad lines are ignored.

use crate::cities::with_country;
use crate::model::*;
use crate::ui::canvas::Rgb;
use std::fmt::Write;
use std::path::Path;

/// Far more than the app ever writes.
const MOST_BYTES: u64 = 64 * 1024;
/// No screen is further away than this.
const FAR: i32 = 100_000;

/// Another network than the main one shows its public IP.
const WITH_IP: &str = "with-public-ip";

pub fn load(path: &Path) -> Settings {
    use std::io::Read;
    for round in 0..3 {
        let mut data = Vec::new();
        match std::fs::File::open(path).and_then(|f| f.take(MOST_BYTES).read_to_end(&mut data)) {
            Ok(_) => return parse(&decode(&data)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Settings::first_start(),
            // a virus scanner or a backup may hold the file for a moment
            Err(_) if round < 2 => std::thread::sleep(std::time::Duration::from_millis(150)),
            // keep what is there, since the next change writes a new file
            Err(_) => _ = std::fs::copy(path, path.with_extension("old")),
        }
    }
    // it is there but cannot be read, so nobody knows whether going online is allowed
    Settings { hat: true, ..Settings::default() }
}

/// Notepad can also save a text in other ways than the app does.
fn decode(data: &[u8]) -> String {
    match data {
        [0xff, 0xfe, rest @ ..] => String::from_utf16_lossy(&rest.as_chunks().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>()),
        _ => String::from_utf8_lossy(data).into_owned(),
    }
}

/// Writes a second file first, all the way to the disk, so a crash, a power cut or a full disk
/// never leaves half a file.
pub fn save(path: &Path, s: &Settings) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let fresh = path.with_extension("new");
    let mut file = std::fs::File::create(&fresh)?;
    std::io::Write::write_all(&mut file, write(s).as_bytes())?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&fresh, path)
}

fn index_of<T: Copy>(all: &[T], title: impl Fn(T) -> String, text: &str) -> Option<T> {
    all.iter().copied().find(|&v| title(v).eq_ignore_ascii_case(text))
}

pub fn parse(text: &str) -> Settings {
    let mut s = Settings::default();
    let mut hidden = Vec::new();
    // a damaged file must never take the hat off: only a clear "no" does
    let (mut on, mut off) = (false, false);
    let mut spots = [Spot::Unknown; 2];
    let mut old = Old::default();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "mode" => s.mode = index_of(&Mode::ALL, |m| m.title().into(), value).unwrap_or_default(),
            "theme" => s.theme = index_of(&Theme::ALL, |t| t.title().into(), value).unwrap_or_default(),
            "graphs" => s.span = index_of(&Span::ALL, |v| v.minutes().to_string(), value).unwrap_or_default(),
            "size" => s.size = value.parse::<u16>().map_or(100, |v| v.clamp(*SIZES.start(), *SIZES.end())),
            "adapter" => s.adapter = pair(value).and_then(|(id, title)| Some((u128::from_str_radix(id, 16).ok()?, name(title)))).filter(|a| !a.1.is_empty()),
            "last-main-network" => s.last_main = u128::from_str_radix(value, 16).unwrap_or(0),
            "tinfoil-hat" if value == "no" => off = true,
            "tinfoil-hat" => on = true,
            "nothing-chosen-yet" => s.fresh = value == "yes",
            "internet-asked" => s.asked = value == "yes",
            "transparency" => s.clear = value.parse::<u8>().map_or(15, |v| v.min(90)),
            "on-top" => s.on_top = value == "yes",
            "cpu-temperature-found" => s.met_helper = value == "yes",
            "place" => s.place = pair(value).and_then(|(x, y)| Some((x.parse::<i32>().ok()?.clamp(-FAR, FAR), y.parse::<i32>().ok()?.clamp(-FAR, FAR)))),
            "first-clock" => s.town = town(value),
            "second-clock" => s.second = town(value),
            "first-clock-place" => spots[0] = spot(value),
            // both had another name before 1.6.1
            "second-clock-place" | "zone-place" => spots[1] = spot(value),
            "town" => old.town = old_town(value),
            "zone" => old.zone = town(value).filter(|t| !t.zone.is_empty()),
            "hide.clock" => old.clock = Some(value.to_string()),
            "hide.weather" => old.weather = Some(value.to_string()),
            _ => {
                if let Some(section) = key.strip_prefix("colour.").and_then(Section::from_key) {
                    if let Some(c) = colour(value).filter(|_| section.is_hardware()) {
                        s.custom.insert(section, c);
                    }
                } else if let Some(network) = key.strip_prefix("internet.").and_then(|id| u128::from_str_radix(id, 16).ok()) {
                    s.set_internet(network, internet(value));
                } else if let Some(id) = key.strip_prefix("vpn.").and_then(|id| u128::from_str_radix(id, 16).ok()) {
                    if !name(value).is_empty() && s.vpns.len() < Internet::NETWORKS {
                        s.vpns.insert(id, name(value));
                    }
                } else if key == "seen" {
                    // only clocks
                    s.seen.get_or_insert_default();
                } else if let Some(section) = key.strip_prefix("seen.").and_then(Section::from_key) {
                    let known = pair(value).and_then(|(kind, has)| Some(Seen { section, kind: kind.parse().ok()?, has: has.parse().ok()? }));
                    let all = s.seen.get_or_insert_default();
                    all.extend(known.filter(|_| all.len() < Seen::MOST && all.iter().all(|v| v.section != section)));
                } else if let Some(section) = key.strip_prefix("hide.").and_then(Section::from_key) {
                    hidden.push((section, value.to_string()));
                }
            }
        }
    }
    s.hat = on || !off;
    old.take_over(&mut s);
    // a town without a zone is only kept for its place
    let with =
        |t: Option<Town>, spot| t.map(|t| if t.spot == Spot::Unknown { Town { spot, ..t } } else { t }).filter(|t| !t.zone.is_empty() || t.place().is_some());
    s.town = with(s.town.take(), spots[0]);
    s.second = with(s.second.take(), spots[1]).filter(|t| !t.zone.is_empty());
    // before 1.6.7 only the main network had a public IP, so another one has it only when the file
    // says so, or when it is a VPN: that shows what the main one showed until then
    let as_before = s.mode == Mode::Nightmare && !hidden.iter().any(|(at, v)| *at == Section::Net && v.split_whitespace().any(|w| w == "public" || w == "all"));
    for (section, value) in hidden {
        let mut v = Shown::default();
        if let Section::Adapter(id) = section
            && !value.split_whitespace().any(|w| w == WITH_IP)
            && !(as_before && s.is_vpn(id))
        {
            v.hidden = 1 << part::FOURTH;
        }
        for word in value.split_whitespace() {
            // space used was in this place before it became the main number
            let word = if word == "full" { "active" } else { word };
            match section.details().iter().position(|(key, _)| *key == word) {
                Some(i) => v.hidden |= 1 << i,
                None => v.off |= word == "all",
            }
        }
        s.shown.insert(section, v);
    }
    s
}

pub fn write(s: &Settings) -> String {
    let mut t = String::from("# CyberDash settings. Close CyberDash before changing this file.\n");
    let mut line = |k: &str, v: &str| _ = writeln!(t, "{k} = {v}");
    line("tinfoil-hat", if s.hat { "yes" } else { "no" });
    line("mode", s.mode.title());
    line("theme", s.theme.title());
    line("graphs", &s.span.minutes().to_string());
    line("size", &s.size.to_string());
    if let Some((id, title)) = &s.adapter {
        line("adapter", &format!("{id:032x}, {title}"));
    }
    if s.last_main != 0 {
        line("last-main-network", &format!("{:x}", s.last_main));
    }
    if s.fresh {
        // the file may be written before anybody answered, such as when the window is moved
        line("nothing-chosen-yet", "yes");
    }
    line("internet-asked", if s.asked { "yes" } else { "no" });
    line("transparency", &s.clear.to_string());
    line("on-top", if s.on_top { "yes" } else { "no" });
    if s.met_helper {
        line("cpu-temperature-found", "yes");
    }
    if let Some((x, y)) = s.place {
        line("place", &format!("{x}, {y}"));
    }
    for section in [Section::Clock, Section::Second] {
        let Some(town) = s.town(section) else { continue };
        let key = section.key();
        line(&key, &format!("{}, {}", town.zone, town.name));
        match town.spot {
            Spot::Unknown => (),
            Spot::Nowhere => line(&format!("{key}-place"), "none"),
            Spot::At(lat, lon) => line(&format!("{key}-place"), &format!("{lat:.1}, {lon:.1}")),
        }
    }
    for (network, v) in &s.internet {
        let [[down, up], [fast_down, fast_up]] = [v.typed, v.seen];
        line(&format!("internet.{network:032x}"), &format!("{down}, {up}, {fast_down}, {fast_up}"));
    }
    for (id, title) in &s.vpns {
        line(&format!("vpn.{id:032x}"), title);
    }
    for (section, c) in &s.custom {
        line(&format!("colour.{}", section.key()), &format!("#{:06x}", c.0));
    }
    for (section, v) in &s.shown {
        let mut words: Vec<&str> = if v.off { vec!["all"] } else { vec![] };
        let own_ip = |i: usize| matches!(section, Section::Adapter(_)) && i == part::FOURTH as usize;
        let is_vpn = matches!(section, Section::Adapter(id) if s.is_vpn(*id));
        words.extend(section.details().iter().enumerate().filter(|(i, _)| v.hidden & 1 << i != 0 && (is_vpn || !own_ip(*i))).map(|(_, d)| d.0));
        if own_ip(part::FOURTH as usize) && v.hidden & 1 << part::FOURTH == 0 {
            words.push(WITH_IP);
        }
        line(&format!("hide.{}", section.key()), &words.join(" "));
    }
    if s.seen.as_ref().is_some_and(Vec::is_empty) {
        line("seen", "nothing");
    }
    for v in s.seen.iter().flatten() {
        line(&format!("seen.{}", v.section.key()), &format!("{}, {}", v.kind, v.has));
    }
    t
}

fn pair(v: &str) -> Option<(&str, &str)> {
    v.split_once(',').map(|(a, b)| (a.trim(), b.trim()))
}

fn name(v: &str) -> String {
    plain(v).trim().to_string()
}

/// "500, 50, 523, 0": download and upload as typed, then the fastest seen.
fn internet(v: &str) -> Option<Internet> {
    let all: Vec<u32> = v.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?;
    let mut speed = Internet::new([*all.first()?, *all.get(1)?])?;
    if let [_, _, down, up] = all[..] {
        speed.correct([down, up]);
    }
    Some(speed)
}

/// "FLE Standard Time, Sofia, Bulgaria": the zone, then the name.
fn town(v: &str) -> Option<Town> {
    let (zone, town) = pair(v)?;
    let (zone, town) = (name(zone), name(town));
    // before 1.6.5 a city out of the list of Windows had no country
    let town = if zone.is_empty() { town } else { with_country(&town, &zone) };
    Some(Town { name: town, zone, spot: Spot::Unknown }).filter(|t| !t.name.is_empty())
}

/// "51.5, -0.1, London, England": from before 1.6.1.
fn old_town(v: &str) -> Option<Town> {
    let (lat, rest) = pair(v)?;
    let (lon, town) = pair(rest)?;
    let (lat, lon) = place(lat.parse().ok()?, lon.parse().ok()?)?;
    Some(Town { name: name(town), zone: String::new(), spot: Spot::At(lat, lon) }).filter(|t| !t.name.is_empty())
}

fn spot(v: &str) -> Spot {
    let at = || pair(v).and_then(|(lat, lon)| place(lat.parse().ok()?, lon.parse().ok()?));
    if v == "none" { Spot::Nowhere } else { at().map_or(Spot::Unknown, |(lat, lon)| Spot::At(lat, lon)) }
}

/// Rounds a place on Earth, so the weather service never gets an exact location.
pub fn place(lat: f32, lon: f32) -> Option<(f32, f32)> {
    let ok = lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 180.0;
    let round = |v: f32| (v * 10.0).round() / 10.0;
    ok.then(|| (round(lat), round(lon)))
}

/// Before 1.6.1 the weather was a section of its own, with the town, and the second time zone a
/// detail of the clock.
#[derive(Default)]
struct Old {
    town: Option<Town>,
    zone: Option<Town>,
    /// What was hidden, in words.
    clock: Option<String>,
    weather: Option<String>,
}

impl Old {
    /// Everything that was on the dashboard stays there, and nothing new goes online.
    fn take_over(self, s: &mut Settings) {
        if self.town.is_none() && self.zone.is_none() && self.clock.is_none() && self.weather.is_none() {
            return;
        }
        let shows = |hidden: &Option<String>, word: &str, by_itself: bool| {
            hidden.as_ref().map_or(by_itself, |all| !all.split_whitespace().any(|w| w == word || w == "all"))
        };
        let more = s.mode != Mode::Noob;
        let weather = self.town.is_some();
        let clock = [
            shows(&self.clock, "time", true),
            shows(&self.clock, "date", true),
            weather && shows(&self.weather, "now", true),
            weather && shows(&self.weather, "days", more),
        ];
        let bits = |all: &[bool]| all.iter().enumerate().filter(|(_, on)| !**on).fold(0, |v, (i, _)| v | 1 << i);
        // all hidden is the same as off, and then it comes back as it starts
        let off = !clock.contains(&true);
        s.shown.insert(Section::Clock, Shown { off, hidden: if off { s.mode.hides(Section::Clock) } else { bits(&clock) } });
        // the second time zone had weather only beside the first
        let there = clock[2..].contains(&true) && shows(&self.clock, "there", true);
        s.shown.insert(Section::Second, Shown { off: !shows(&self.clock, "zone", more), hidden: bits(&[there]) });
        (s.town, s.second) = (self.town, self.zone);
    }
}

/// Reads "#42c6eb" or "42c6eb".
pub fn colour(v: &str) -> Option<Rgb> {
    let v = v.strip_prefix('#').unwrap_or(v);
    if v.len() != 6 || !v.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(v, 16).ok().map(Rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_city_saved_without_its_country_gets_it() {
        let s = parse("first-clock = GMT Standard Time, London\nfirst-clock-place = 51.5, -0.1\nsecond-clock = Mountain Standard Time (Mexico), La Paz");
        assert_eq!(s.town, Some(Town { name: "London, United Kingdom".into(), zone: "GMT Standard Time".into(), spot: Spot::At(51.5, -0.1) }));
        assert!(!s.town.as_ref().unwrap().is_lost(), "nothing to look up again");
        assert_eq!(s.second.as_ref().unwrap().name, "La Paz, Mexico");
        assert_eq!(parse(&write(&s)), s);
        for whole in ["London, Ontario, Canada", "Fiji", "Londres"] {
            assert_eq!(parse(&format!("first-clock = GMT Standard Time, {whole}")).town.unwrap().name, whole);
        }
    }

    #[test]
    fn everything_survives_a_round_trip() {
        let mut s = Settings { theme: Theme::Custom, span: Span::Hour, size: 137, clear: 40, on_top: true, met_helper: true, ..Default::default() };
        s.place = Some((-1200, 35));
        s.town = Some(Town { name: "Stoke-on-Trent, England".into(), zone: "GMT Standard Time".into(), spot: Spot::At(53.0, -2.2) });
        s.second = Some(Town { name: "София, България".into(), zone: "FLE Standard Time".into(), spot: Spot::Nowhere });
        s.toggle_detail(Section::Clock, part::SKY);
        s.toggle_detail(Section::Second, part::THERE);
        s.custom.insert(Section::Drive('D'), Rgb(0x00ff7f));
        s.seen = Some(vec![]);
        assert_eq!(parse(&write(&s)), s, "only clocks");
        s.seen = Some([Section::Cpu, Section::Drive('D'), Section::Drive('C'), Section::Net].map(|section| Seen { section, kind: 2, has: 0x30f0 }).to_vec());
        s.toggle_detail(Section::Cpu, part::GRAPH);
        s.toggle_section(Section::Drive('C'));
        s.toggle_section(Section::Extra('G'));
        s.toggle_section(Section::Adapter(0x1234));
        s.toggle_section(Section::Adapter(0x1235));
        s.toggle_detail(Section::Adapter(0x1235), part::FOURTH);
        (s.adapter, s.last_main) = (Some((0xabcd, "Ethernet 2, spare".into())), 0xabcd);
        s.asked = true;
        s.fresh = true;
        s.set_internet(0x77, Internet::new([500, 50]));
        s.set_internet(0x78, Some(Internet { typed: [900, 900], seen: [940, 0] }));
        assert_eq!(parse(&write(&s)), s);
        // a town whose zone is still to be found
        s.town.as_mut().unwrap().zone.clear();
        assert_eq!(parse(&write(&s)), s);
    }

    #[test]
    fn a_public_ip_of_another_network_is_never_there_unasked() {
        let shows = |line: &str| {
            let s = parse(&format!("tinfoil-hat = no\nmode = Nightmare\nhide.adapter-7 = {line}"));
            assert_eq!(parse(&write(&s)), s, "{line}");
            assert!(s.has(Section::Adapter(7)), "{line}");
            s.shows(Section::Adapter(7), part::FOURTH)
        };
        // as versions before 1.6.7 wrote it
        assert!(!shows("") && !shows("graph link"));
        assert!(shows("with-public-ip") && shows("graph with-public-ip"));
        // the main network showed that of a VPN, so in Nightmare it now stands at the VPN
        let vpn = |lines: &str| {
            let s = parse(&format!("tinfoil-hat = no\nvpn.7 = Windscribe\n{lines}"));
            assert_eq!(parse(&write(&s)), s, "{lines}");
            s.shows(Section::Adapter(7), part::FOURTH)
        };
        assert!(vpn("mode = Nightmare\nhide.adapter-7 =") && !vpn("mode = Player\nhide.adapter-7 ="));
        assert!(!vpn("mode = Nightmare\nhide.network = public\nhide.adapter-7 =") && !vpn("mode = Nightmare\nhide.adapter-7 = public"));
        assert!(vpn("mode = Player\nhide.adapter-7 = with-public-ip"));
        // switched off and on again, it is as it was
        let mut s = parse("tinfoil-hat = no\nhide.adapter-7 = with-public-ip");
        s.toggle_section(Section::Adapter(7));
        let mut s = parse(&write(&s));
        assert!(!s.shows(Section::Adapter(7), part::FOURTH));
        s.toggle_section(Section::Adapter(7));
        assert!(s.shows(Section::Adapter(7), part::FOURTH));
    }

    #[test]
    fn the_place_of_a_town_is_kept_and_may_be_missing() {
        let spot = |more: &str| parse(&format!("second-clock = FLE Standard Time, Sofia, Bulgaria\n{more}")).second.unwrap().spot;
        assert_eq!(spot(""), Spot::Unknown);
        assert_eq!(spot("second-clock-place = 42.71, 23.32"), Spot::At(42.7, 23.3));
        assert_eq!(spot("second-clock-place = none"), Spot::Nowhere);
        assert_eq!((spot("second-clock-place = 99, 0"), spot("second-clock-place = x")), (Spot::Unknown, Spot::Unknown));
        assert_eq!(parse("second-clock-place = 42.7, 23.3").second, None);
        // written by the first copies of 1.6.1, which could show the hours between the clocks
        let s = parse("second-clock = FLE Standard Time, Sofia\nhide.second-clock = apart");
        assert!(s.has(Section::Second) && s.has_detail(Section::Second, part::THERE) && !write(&s).contains("apart"));
        // without a zone and without a place there is nothing to go by
        assert_eq!((parse("first-clock = , London").town, parse("second-clock = , Sofia\nsecond-clock-place = 42.7, 23.3").second), (None, None));
    }

    #[test]
    fn settings_from_before_two_clocks_are_taken_over() {
        const BOTH: &str = "tinfoil-hat = no\ntown = 51.5, -0.1, London, England\nzone = FLE Standard Time, Sofia\nzone-place = 42.7, 23.3\n";
        let ticks = |more: &str| {
            let s = parse(&format!("{BOTH}{more}"));
            assert_eq!(parse(&write(&s)), s, "{more}");
            let on = |x, d| s.has(x) && s.has_detail(x, d);
            let clock = [part::TIME, part::DATE, part::SKY, part::DAYS].map(|d| on(Section::Clock, d) as u8);
            (clock, [s.has(Section::Second) as u8, on(Section::Second, part::THERE) as u8])
        };
        let s = parse(BOTH);
        assert_eq!(s.town, Some(Town { name: "London, England".into(), zone: String::new(), spot: Spot::At(51.5, -0.1) }));
        assert_eq!(s.second, Some(Town { name: "Sofia, Bulgaria".into(), zone: "FLE Standard Time".into(), spot: Spot::At(42.7, 23.3) }));
        assert_eq!(s.matching_mode(&[Section::Clock, Section::Second, Section::Cpu]), Some(Mode::Player));
        for (more, want) in [
            ("", ([1, 1, 1, 1], [1, 1])),
            ("mode = Noob", ([1, 1, 1, 0], [0, 0])),
            ("hide.weather = now", ([1, 1, 0, 1], [1, 1])),
            ("hide.weather = town days", ([1, 1, 1, 0], [1, 1])),
            ("hide.weather = all", ([1, 1, 0, 0], [1, 0])),
            ("hide.weather = now town days", ([1, 1, 0, 0], [1, 0])),
            ("hide.clock = there", ([1, 1, 1, 1], [1, 0])),
            ("hide.clock = zone date", ([1, 0, 1, 1], [0, 0])),
            ("hide.clock = all", ([0, 0, 1, 1], [0, 0])),
            ("hide.clock = all\nhide.weather = all", ([0, 0, 0, 0], [0, 0])),
        ] {
            assert_eq!(ticks(more), want, "{more}");
        }
        // without a town for the weather nothing went online, and nothing does now
        let s = parse("tinfoil-hat = no\nzone = FLE Standard Time, Sofia\nhide.clock = \nhide.weather = ");
        assert!(s.has(Section::Second) && s.weather_town(Section::Second).is_none() && !s.has_detail(Section::Clock, part::SKY));
        assert!(parse("tinfoil-hat = yes\ntown = 51.5, -0.1, London").weather_town(Section::Clock).is_none());
    }

    #[test]
    fn bad_lines_are_ignored() {
        let s = parse(
            "\u{feff}mode = Tryhard\nsize = 5000\nadapter = x, Wi-Fi\nmode\n= =\ntransparency = 9999\nplace = a, 1\ntown = 999, 0, X\nfirst-clock = X\nsecond-clock = , \ncolour.cpu = #12\ncolour.clock = #123456\nhide.cpu = nothing graph\nhide.drive-zz = all\ninternet.zz = 1, 1\ninternet.1 = 0, 5\ninternet.2 = 5\ninternet.3 = 5, 5, 4294967296, 1\ninternet.4 = 9999999, 1\nvpn.x = A\nvpn.1 = \n\0",
        );
        assert_eq!(s.mode, Mode::Tryhard);
        assert_eq!((s.clear, s.place, s.town.clone(), s.second.clone()), (15, None, None, None));
        assert!(s.custom.is_empty() && s.internet.is_empty() && s.vpns.is_empty());
        assert_eq!((s.size, s.adapter.clone()), (200, None));
        assert!(!s.has_detail(Section::Cpu, part::GRAPH));
        assert_eq!(s.shown.len(), 1);
    }

    #[test]
    fn only_a_clear_no_takes_the_tinfoil_hat_off() {
        assert!(!parse("tinfoil-hat = no").hat && !parse(&write(&Settings::default())).hat);
        for text in ["", "tinfoil-hat = yes", "tinfoil-hat = n", "tinfoil-ha", "mode = Noob", "tinfoil-hat =", "tinfoil-hat = no\ntinfoil-hat = yes"] {
            assert!(parse(text).hat, "{text:?}");
        }
        assert!(parse(&write(&Settings { hat: true, ..Default::default() })).hat);
    }

    #[test]
    fn older_settings_have_not_met_the_helper_yet() {
        for old in ["mode = Noob\nhide.cpu = temp graph", "mode = Player", ""] {
            assert!(!parse(old).met_helper);
        }
        let mut s = parse("tinfoil-hat = no\nmode = Player\nhide.cpu = temp graph");
        assert!(s.meet_helper() && !s.has_detail(Section::Cpu, part::TEMPERATURE), "it was hidden on purpose");
        assert!(parse(&write(&s)).met_helper);
    }

    #[test]
    fn a_missing_file_gives_the_first_start() {
        let new = load(Path::new("no such file"));
        assert_eq!((new.mode, new.hat), (Mode::Noob, false));
        assert_eq!(Settings { mode: Mode::default(), ..new.clone() }, Settings::default());
        assert_eq!(parse(&write(&new)), new);
        // whoever has a file keeps the mode it always gave, also an empty, old or damaged one
        for file in ["", "mode =", "mode = Expert", "size = 90", "\u{fffd}\u{fffd}", "hide.cpu = temp"] {
            assert_eq!(parse(file).mode, Mode::Player, "{file}");
        }
    }

    #[test]
    fn a_file_saved_by_another_program_is_read_too() {
        let wide: Vec<u8> = "\u{feff}first-clock = W. Europe Standard Time, Zürich".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(parse(&decode(&wide)).town.unwrap().name, "Zürich");
        // the old Windows way of writing: one letter is lost, the rest is kept
        let s = parse(&decode(b"mode = Tryhard\nfirst-clock = W. Europe Standard Time, Z\xfcrich\non-top = yes"));
        assert!(s.on_top && s.mode == Mode::Tryhard && s.town.is_some());
    }
}
