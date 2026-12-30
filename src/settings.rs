// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Keeps the settings in one plain text file. The file is not trusted: bad lines are ignored.

use crate::model::*;
use crate::ui::canvas::Rgb;
use std::fmt::Write;
use std::path::Path;

/// Far more than the app ever writes.
const MOST_BYTES: u64 = 64 * 1024;
/// No screen is further away than this.
const FAR: i32 = 100_000;

pub fn load(path: &Path) -> Settings {
    use std::io::Read;
    for round in 0..3 {
        let mut data = Vec::new();
        match std::fs::File::open(path).and_then(|f| f.take(MOST_BYTES).read_to_end(&mut data)) {
            Ok(_) => return parse(&decode(&data)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Settings::default(),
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
    let mut spot = Spot::Unknown;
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
            "tinfoil-hat" if value == "no" => off = true,
            "tinfoil-hat" => on = true,
            "internet-asked" => s.asked = value == "yes",
            "transparency" => s.clear = value.parse::<u8>().map_or(15, |v| v.min(90)),
            "on-top" => s.on_top = value == "yes",
            "place" => s.place = pair(value).and_then(|(x, y)| Some((x.parse::<i32>().ok()?.clamp(-FAR, FAR), y.parse::<i32>().ok()?.clamp(-FAR, FAR)))),
            "town" => s.town = town(value),
            "zone" => {
                s.zone = pair(value)
                    .map(|(id, city)| Zone { id: name(id), city: name(city), spot: Spot::Unknown })
                    .filter(|z| !z.id.is_empty() && !z.city.is_empty())
            }
            "zone-place" if value == "none" => spot = Spot::Nowhere,
            "zone-place" => {
                spot = pair(value).and_then(|(lat, lon)| place(lat.parse().ok()?, lon.parse().ok()?)).map_or(Spot::Unknown, |(lat, lon)| Spot::At(lat, lon))
            }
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
                } else if let Some(section) = key.strip_prefix("hide.").and_then(Section::from_key) {
                    hidden.push((section, value.to_string()));
                }
            }
        }
    }
    s.hat = on || !off;
    s.zone.iter_mut().for_each(|z| z.spot = spot);
    for (section, value) in hidden {
        let mut v = Shown::default();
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
    line("internet-asked", if s.asked { "yes" } else { "no" });
    line("transparency", &s.clear.to_string());
    line("on-top", if s.on_top { "yes" } else { "no" });
    if let Some((x, y)) = s.place {
        line("place", &format!("{x}, {y}"));
    }
    if let Some(v) = &s.town {
        line("town", &format!("{:.1}, {:.1}, {}", v.lat, v.lon, v.name));
    }
    if let Some(z) = &s.zone {
        line("zone", &format!("{}, {}", z.id, z.city));
        match z.spot {
            Spot::Unknown => (),
            Spot::Nowhere => line("zone-place", "none"),
            Spot::At(lat, lon) => line("zone-place", &format!("{lat:.1}, {lon:.1}")),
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
        words.extend(section.details().iter().enumerate().filter(|(i, _)| v.hidden & 1 << i != 0).map(|(_, d)| d.0));
        line(&format!("hide.{}", section.key()), &words.join(" "));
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

fn town(v: &str) -> Option<Town> {
    let (lat, rest) = pair(v)?;
    let (lon, town) = pair(rest)?;
    Town::new(&name(town), lat.parse().ok()?, lon.parse().ok()?)
}

/// Rounds a place on Earth, so the weather service never gets an exact location.
pub fn place(lat: f32, lon: f32) -> Option<(f32, f32)> {
    let ok = lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 180.0;
    let round = |v: f32| (v * 10.0).round() / 10.0;
    ok.then(|| (round(lat), round(lon)))
}

impl Town {
    pub fn new(town: &str, lat: f32, lon: f32) -> Option<Town> {
        let (lat, lon) = place(lat, lon)?;
        let town = name(town);
        (!town.is_empty()).then_some(Town { name: town, lat, lon })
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
    fn everything_survives_a_round_trip() {
        let mut s = Settings { theme: Theme::Custom, span: Span::Hour, size: 137, clear: 40, on_top: true, ..Default::default() };
        s.place = Some((-1200, 35));
        s.town = Town::new("Stoke-on-Trent, England", 53.0042, -2.1854);
        s.zone = Some(Zone { id: "FLE Standard Time".into(), city: "Sofia".into(), spot: Spot::At(42.7, 23.3) });
        s.custom.insert(Section::Drive('D'), Rgb(0x00ff7f));
        s.toggle_detail(Section::Cpu, part::GRAPH);
        s.toggle_section(Section::Drive('C'));
        s.toggle_section(Section::Extra('G'));
        s.toggle_section(Section::Adapter(0x1234));
        s.adapter = Some((0xabcd, "Ethernet 2, spare".into()));
        s.asked = true;
        s.set_internet(0x77, Internet::new([500, 50]));
        s.set_internet(0x78, Some(Internet { typed: [900, 900], seen: [940, 0] }));
        assert_eq!(parse(&write(&s)), s);
        assert_eq!(s.town.unwrap().lat, 53.0);
    }

    #[test]
    fn the_place_of_the_zone_is_kept_and_may_be_missing() {
        let spot = |more: &str| parse(&format!("zone = FLE Standard Time, Sofia\n{more}")).zone.unwrap().spot;
        assert_eq!(spot(""), Spot::Unknown, "from before there was one");
        assert_eq!(spot("zone-place = 42.71, 23.32"), Spot::At(42.7, 23.3));
        assert_eq!(spot("zone-place = none"), Spot::Nowhere);
        assert_eq!((spot("zone-place = 99, 0"), spot("zone-place = x")), (Spot::Unknown, Spot::Unknown));
        assert_eq!(parse("zone-place = 42.7, 23.3").zone, None);
    }

    #[test]
    fn bad_lines_are_ignored() {
        let s = parse(
            "\u{feff}mode = Tryhard\nsize = 5000\nadapter = x, Wi-Fi\nmode\n= =\ntransparency = 9999\nplace = a, 1\ntown = 999, 0, X\ncolour.cpu = #12\ncolour.clock = #123456\nhide.cpu = nothing graph\nhide.drive-zz = all\ninternet.zz = 1, 1\ninternet.1 = 0, 5\ninternet.2 = 5\ninternet.3 = 5, 5, 4294967296, 1\ninternet.4 = 9999999, 1\nvpn.x = A\nvpn.1 = \n\0",
        );
        assert_eq!(s.mode, Mode::Tryhard);
        assert_eq!((s.clear, s.place, s.town.clone()), (15, None, None));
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
    fn a_missing_file_gives_the_first_start() {
        assert_eq!(load(Path::new("no such file")), Settings::default());
    }

    #[test]
    fn a_file_saved_by_another_program_is_read_too() {
        let wide: Vec<u8> = "\u{feff}town = 47.4, 8.5, Zürich".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(parse(&decode(&wide)).town.unwrap().name, "Zürich");
        // the old Windows way of writing: one letter is lost, the rest is kept
        let s = parse(&decode(b"mode = Tryhard\ntown = 47.4, 8.5, Z\xfcrich\non-top = yes"));
        assert!(s.on_top && s.mode == Mode::Tryhard && s.town.is_some());
    }
}
