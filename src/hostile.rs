// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Feeds broken and hostile data to everything that reads text from outside. A crash would close
//! the whole app, so each reader has to give an answer or refuse, quickly and without much memory.

use crate::json::Json;
use crate::model::{Internet, SIZES, Spot};
use crate::settings;
use crate::weather::{read_hours, read_places, read_public_ip, read_spot, read_towns, read_weather};
use std::time::Instant;

const FORECAST: &str = r#"{"current":{"temperature_2m":5.6,"weather_code":3,"is_day":0},"daily":{"time":["2026-12-30","2026-12-31","2027-01-01","2027-01-02"],"weather_code":[3,61,2,0],"temperature_2m_max":[7,8.2,7.4,5],"temperature_2m_min":[3,4,1.6,-0.4]}}"#;
const TOWNS: &str = r#"{"results":[{"name":"Sofia","latitude":42.69751,"longitude":23.32415,"country":"България","admin1":"\u0421\ud83d\ude00","feature_code":"PPLC","timezone":"Europe/Sofia"}],"utc_offset_seconds":7200}"#;
const ADDRESS: &str = "fl=1\nh=1.1.1.1\nip=203.0.113.24\nts=1.5\n";
const SETTINGS: &str = "tinfoil-hat = no\nmode = Nightmare\ntheme = Custom\ngraphs = 60\nsize = 120\nadapter = 0000abcd, Wi-Fi\ninternet.0000abcd = 500, 50, 540, 0\ntransparency = 40\nplace = -5, 9\ntown = 47.4, 8.5, Zürich\nzone = FLE Standard Time, Sofia\nzone-place = 42.7, 23.3\ncolour.cpu = #00ff7f\nhide.drive-c = all graph\n";
const RELEASE: &str = r#"{"url":"https://example.com","tag_name":"v1.7.0","draft":false,"assets":[{"name":"a.exe","size":1}],"body":"a\r\nb"}"#;
const SAMPLES: [&str; 5] = [FORECAST, TOWNS, ADDRESS, SETTINGS, RELEASE];
/// Pieces that readers tend to trip over.
const ODD: [&str; 26] = [
    "",
    "\0",
    "\"",
    "\\",
    "\\u",
    "\\ud800",
    "\\udc00\\ud800",
    "{",
    "}",
    "[",
    "]",
    ",",
    ":",
    "=",
    "-",
    "1e999",
    "-1e-999",
    "99999999999999999999",
    "NaN",
    "\u{202e}",
    "\u{feff}",
    "é",
    "😀",
    "\r\n",
    "ip=",
    "2026-02-31",
];

/// The same row of numbers every time, so a failure can be found again.
struct Dice(u64);

impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % below.max(1)
    }

    /// A sample with a few parts changed, cut off, doubled or swapped.
    fn spoil(&mut self, sample: &str) -> String {
        let mut b = sample.as_bytes().to_vec();
        for _ in 0..=self.next(6) {
            let (at, len) = (self.next(b.len() + 1), self.next(24));
            let to = (at + len).min(b.len());
            match self.next(6) {
                0 => b.truncate(at),
                1 => _ = b.drain(at..to),
                2 => _ = b.splice(at..at, ODD[self.next(ODD.len())].bytes()),
                3 => _ = b.splice(at..to, ODD[self.next(ODD.len())].bytes()),
                4 => {
                    let part = b[at..to].to_vec();
                    b.splice(at..at, part.repeat(1 + self.next(4)));
                }
                _ => b.get_mut(at).into_iter().for_each(|x| *x = self.next(256) as u8),
            }
        }
        String::from_utf8_lossy(&b).into_owned()
    }
}

/// Everything at once, and what comes out has to be within its limits.
fn read_all(text: &str) {
    _ = Json::parse(text);
    for w in read_weather(text).into_iter().flatten() {
        assert!((-100.0..=70.0).contains(&w.now) && w.days.len() <= 3);
        assert!(w.days.iter().all(|d| d.weekday < 7 && d.high.is_finite() && d.low.is_finite()));
    }
    for t in read_towns(text, "Sofia").unwrap_or_default() {
        assert!(t.lat.abs() <= 90.0 && t.lon.abs() <= 180.0 && is_plain(&t.name), "{t:?}");
    }
    for p in read_places(text, "Sofia, ", |w| Some(w.to_string())).unwrap_or_default() {
        assert!(is_plain(&p.zone.city) && matches!(p.zone.spot, Spot::At(lat, lon) if lat.abs() <= 90.0 && lon.abs() <= 180.0));
    }
    _ = read_hours(text);
    if let Some(Spot::At(lat, lon)) = read_spot(text, "Sofia", |_| true) {
        assert!(lat.abs() <= 90.0 && lon.abs() <= 180.0);
    }
    if let Some(ip) = read_public_ip(text) {
        assert!(ip.len() <= 45 && ip.bytes().all(|b| b.is_ascii_hexdigit() || b == b'.' || b == b':'), "{ip}");
    }
    _ = crate::update::read(Some(text));
    let s = settings::parse(text);
    assert!(SIZES.contains(&s.size) && s.clear <= 90 && s.internet.len() <= Internet::NETWORKS);
    assert!(s.internet.values().all(|v| v.speed().iter().all(|n| (1..=Internet::MOST).contains(n))));
    assert!(s.town.iter().all(|t| is_plain(&t.name)) && s.zone.iter().all(|z| is_plain(&z.city) && is_plain(&z.id)));
    assert!(s.adapter.iter().all(|a| is_plain(&a.1)) && s.vpns.values().all(|v| is_plain(v)) && s.vpns.len() <= Internet::NETWORKS);
    // what was understood is written and read back the same
    assert_eq!(settings::parse(&settings::write(&s)), s);
}

fn is_plain(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 80 && crate::model::plain(name) == *name
}

#[test]
fn spoiled_answers_and_settings_do_no_harm() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for i in 0..40_000 {
        read_all(&dice.spoil(SAMPLES[i % 5]));
    }
}

#[test]
fn every_cut_off_answer_is_survived() {
    for sample in SAMPLES {
        (0..sample.len()).filter(|i| sample.is_char_boundary(*i)).for_each(|i| read_all(&sample[..i]));
    }
}

#[test]
fn random_bytes_do_no_harm() {
    let mut dice = Dice(42);
    for _ in 0..5_000 {
        let long = dice.next(300);
        let bytes: Vec<u8> = (0..long).map(|_| dice.next(256) as u8).collect();
        read_all(&String::from_utf8_lossy(&bytes));
        let words: String = (0..dice.next(40)).map(|_| ODD[dice.next(ODD.len())]).collect();
        read_all(&words);
    }
}

/// As big as an answer may be, and shaped to cost the most.
#[test]
fn the_biggest_answers_are_read_quickly() {
    const MOST: usize = 256 * 1024;
    for piece in ["[", "{\"a\":", "[[[],[],[]],", "[],", "\"\\u0041", "0,", "internet.1 = 1, 1\n", "ip=1\n", "a", " ", "\n", "hide.cpu = all\n"] {
        for (start, end) in [("", ""), ("[", "0]"), ("{\"results\":[", "]}")] {
            let text = format!("{start}{}{end}", piece.repeat(MOST / piece.len()));
            let from = Instant::now();
            read_all(&text);
            assert!(from.elapsed().as_secs() < 5, "{piece:?} took {:?}", from.elapsed());
        }
    }
}
