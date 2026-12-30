//! Keeps the settings in one plain text file. The file is not trusted: bad lines are ignored.

use crate::model::*;
use crate::ui::canvas::Rgb;
use std::fmt::Write;
use std::path::Path;

/// Far more than the app ever writes.
const MOST_BYTES: u64 = 64 * 1024;
/// Longest town, city or zone name that is kept.
const LONGEST_NAME: usize = 80;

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
    Settings::default()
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
            "transparency" => s.clear = value.parse::<u8>().map_or(15, |v| v.min(90)),
            "on-top" => s.on_top = value == "yes",
            "place" => s.place = pair(value).and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))),
            "town" => s.town = town(value),
            "zone" => s.zone = pair(value).map(|(id, city)| Zone { id: name(id), city: name(city) }).filter(|z| !z.id.is_empty() && !z.city.is_empty()),
            _ => {
                if let Some(section) = key.strip_prefix("colour.").and_then(Section::from_key) {
                    if let Some(c) = colour(value).filter(|_| section.is_hardware()) {
                        s.custom.insert(section, c);
                    }
                } else if let Some(section) = key.strip_prefix("hide.").and_then(Section::from_key) {
                    hidden.push((section, value.to_string()));
                }
            }
        }
    }
    for (section, value) in hidden {
        let mut v = Shown::default();
        for word in value.split_whitespace() {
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
    line("mode", s.mode.title());
    line("theme", s.theme.title());
    line("graphs", &s.span.minutes().to_string());
    line("size", &s.size.to_string());
    if let Some((id, title)) = &s.adapter {
        line("adapter", &format!("{id:032x}, {title}"));
    }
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
    v.chars().filter(|c| !c.is_control()).take(LONGEST_NAME).collect::<String>().trim().to_string()
}

fn town(v: &str) -> Option<Town> {
    let (lat, rest) = pair(v)?;
    let (lon, town) = pair(rest)?;
    Town::new(&name(town), lat.parse().ok()?, lon.parse().ok()?)
}

impl Town {
    /// Rounds the place, so the weather service never gets an exact location.
    pub fn new(town: &str, lat: f32, lon: f32) -> Option<Town> {
        let ok = lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 180.0;
        let round = |v: f32| (v * 10.0).round() / 10.0;
        let town = name(town);
        (ok && !town.is_empty()).then(|| Town { name: town, lat: round(lat), lon: round(lon) })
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
        s.zone = Some(Zone { id: "FLE Standard Time".into(), city: "Sofia".into() });
        s.custom.insert(Section::Drive('D'), Rgb(0x00ff7f));
        s.toggle_detail(Section::Cpu, part::GRAPH);
        s.toggle_section(Section::Drive('C'));
        s.toggle_section(Section::Extra('G'));
        s.toggle_section(Section::Adapter(0x1234));
        s.adapter = Some((0xabcd, "Ethernet 2, spare".into()));
        assert_eq!(parse(&write(&s)), s);
        assert_eq!(s.town.unwrap().lat, 53.0);
    }

    #[test]
    fn bad_lines_are_ignored() {
        let s = parse(
            "\u{feff}mode = Tryhard\nsize = 5000\nadapter = x, Wi-Fi\nmode\n= =\ntransparency = 9999\nplace = a, 1\ntown = 999, 0, X\ncolour.cpu = #12\ncolour.clock = #123456\nhide.cpu = nothing graph\nhide.drive-zz = all\n\0",
        );
        assert_eq!(s.mode, Mode::Tryhard);
        assert_eq!((s.clear, s.place, s.town.clone()), (15, None, None));
        assert!(s.custom.is_empty());
        assert_eq!((s.size, s.adapter.clone()), (200, None));
        assert!(!s.has_detail(Section::Cpu, part::GRAPH));
        assert_eq!(s.shown.len(), 1);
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
