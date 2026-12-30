// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Weather and town search from Open-Meteo: which address to ask, and how to read the answer.

use crate::json::Json;
use crate::model::{Spot, Town, plain};
use crate::readings::{Day, Sky, Weather};

pub const WEATHER_HOST: &str = "api.open-meteo.com";
pub const TOWN_HOST: &str = "geocoding-api.open-meteo.com";

/// One request for all places.
pub fn weather_path(places: &[(f32, f32)]) -> String {
    let all = |v: fn(&(f32, f32)) -> f32| places.iter().map(|p| format!("{:.1}", v(p))).collect::<Vec<_>>().join(",");
    format!(
        "/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=4",
        all(|p| p.0),
        all(|p| p.1)
    )
}

fn safe(name: &str) -> String {
    let mut safe = String::new();
    for b in name.bytes().take(120) {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' => safe.push(b as char),
            _ => safe += &format!("%{b:02X}"),
        }
    }
    safe
}

/// "Springfield, Ohio" asks for every Springfield, since the search only knows the first name.
pub fn town_path(name: &str, language: &str) -> String {
    let (town, count) = name.split_once(',').map_or((name, 10), |(town, _)| (town, 100));
    format!("/v1/search?name={}&count={count}&language={language}&format=json", safe(town.trim()))
}

/// Its letters, and the languages with those they have to themselves.
type Script = (&'static [(char, char)], &'static [(&'static str, &'static str)]);

/// The search only finds a name in the language it is asked for, so that has to be told from the
/// letters: which languages write with them, and the letters only some of these have. The first one
/// is asked when nothing says which.
const WRITING: [Script; 14] = [
    (&[('\u{3040}', '\u{30ff}')], &[("ja", "")]),
    (&[('\u{2e80}', '\u{2fdf}'), ('\u{3400}', '\u{9fff}'), ('\u{f900}', '\u{faff}')], &[("zh", ""), ("ja", "")]),
    (&[('\u{1100}', '\u{11ff}'), ('\u{3130}', '\u{318f}'), ('\u{ac00}', '\u{d7af}')], &[("ko", "")]),
    (
        &[('\u{400}', '\u{52f}')],
        &[
            ("ru", "йщъыьэюяё"),
            ("uk", "йщьюяґєії"),
            ("bg", "йщъьюя"),
            ("sr", "ђјљњћџ"),
            ("mk", "ѓјљњќџѕ"),
            ("be", "йыьэюяёіў"),
            ("kk", "йщъыьэюяёәғқңөұүһі"),
            ("mn", "йщъыьэюяёөү"),
        ],
    ),
    (&[('\u{370}', '\u{3ff}'), ('\u{1f00}', '\u{1fff}')], &[("el", "")]),
    (&[('\u{600}', '\u{6ff}'), ('\u{750}', '\u{77f}'), ('\u{fb50}', '\u{fdff}')], &[("ar", ""), ("fa", "پچژگکی"), ("ur", "پچژگکیٹڈڑںےہھ")]),
    (&[('\u{590}', '\u{5ff}')], &[("he", "")]),
    (&[('\u{e00}', '\u{e7f}')], &[("th", "")]),
    (&[('\u{10a0}', '\u{10ff}')], &[("ka", "")]),
    (&[('\u{530}', '\u{58f}')], &[("hy", "")]),
    (&[('\u{900}', '\u{97f}')], &[("hi", ""), ("mr", ""), ("ne", "")]),
    (&[('\u{980}', '\u{9ff}')], &[("bn", "")]),
    (&[('\u{b80}', '\u{bff}')], &[("ta", "")]),
    (&[('\u{c00}', '\u{c7f}')], &[("te", "")]),
];

/// The language to search in. `known` are those the PC is used with, the likeliest first.
pub fn language(typed: &str, known: &[String]) -> &'static str {
    let typed: Vec<char> = typed.split(',').next().unwrap_or_default().to_lowercase().chars().collect();
    let is_in = |ranges: &[(char, char)], c: &char| ranges.iter().any(|(from, to)| (from..=to).contains(&c));
    let Some((_, all)) = WRITING.iter().find(|(ranges, _)| typed.iter().any(|c| is_in(ranges, c))) else { return "en" };
    let special: String = all.iter().map(|(_, own)| *own).collect();
    let fits = |(language, own): &&(&str, &str)| {
        let letters = typed.iter().all(|c| !special.contains(*c) || own.contains(*c));
        // Bulgarian has "ъ" as a vowel and "ь" only before "о"; elsewhere "ъ" only stands before a few vowels
        let signs = typed.iter().enumerate().all(|(i, c)| {
            let next = typed.get(i + 1);
            match (c, *language) {
                ('ъ', "bg") => true,
                ('ъ', _) => next.is_some_and(|n| "еёюя".contains(*n)),
                ('ь', "bg") => next == Some(&'о'),
                _ => true,
            }
        });
        letters && signs
    };
    let fitting: Vec<&str> = all.iter().filter(fits).map(|(language, _)| *language).collect();
    let used = known.iter().find_map(|k| fitting.iter().find(|f| *f == k));
    used.or(fitting.first()).copied().unwrap_or(all[0].0)
}

/// Whether this is in the region or country typed after the comma, if any.
fn is_asked(r: &Json, typed: &str) -> bool {
    let word = |k| r.get(k).and_then(Json::text).unwrap_or_default().to_lowercase();
    typed.split(',').skip(1).map(|p| p.trim().to_lowercase()).filter(|p| !p.is_empty()).all(|part| {
        let code = match part.as_str() {
            "uk" => "gb",
            "usa" => "us",
            other => other,
        };
        word("country_code") == code || ["admin1", "admin2", "country"].iter().any(|k| word(k).starts_with(&part))
    })
}

/// A town with the name the world has for its zone. The zone always comes with the town and is never
/// picked apart from it.
#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub town: Town,
    pub world: String,
}

/// Towns out of the answer to a search. `zone_of` gives the name the operating system has for a
/// zone such as "Europe/Sofia". Without one its time is not known, so the town is left out, like
/// everything that is not a town.
pub fn read_towns(text: &str, typed: &str, zone_of: impl Fn(&str) -> Option<String>) -> Option<Vec<Found>> {
    let json = Json::parse(text)?;
    if !matches!(json, Json::Object(_)) || json.get("error").is_some() {
        return None;
    }
    let word = |r: &Json, k: &str| r.get(k).and_then(Json::text).filter(|t| !t.is_empty()).map(String::from);
    // the name and its region, then what tells two of them apart
    let name = |r: &Json, more: &[&str]| {
        let mut name = word(r, "name")?;
        for part in more.iter().chain(&["admin1", "country"]).filter_map(|k| word(r, k)) {
            if !name.ends_with(&part) {
                name = format!("{name}, {part}");
            }
        }
        Some(name)
    };
    let all = json.get("results").map(Json::list).unwrap_or_default();
    let read = |r: &Json| -> Option<Found> {
        let world = word(r, "timezone").filter(|_| word(r, "feature_code").is_some_and(|c| c.starts_with("PPL")) && is_asked(r, typed))?;
        let (lat, lon) = crate::settings::place(r.get("latitude")?.number()? as f32, r.get("longitude")?.number()? as f32)?;
        let world = official(&world).to_string();
        let town = Town { name: name(r, &[])?, zone: zone_of(&world)?, spot: Spot::At(lat, lon) };
        Some(Found { town, world })
    };
    let mut found: Vec<(&Json, Found)> = all.iter().filter_map(|r| Some((r, read(r)?))).take(5).collect();
    for more in [&["admin2"][..], &["admin3", "admin2"]] {
        let names: Vec<String> = found.iter().map(|f| f.1.town.name.clone()).collect();
        for (r, f) in &mut found {
            if names.iter().filter(|n| **n == f.town.name).count() > 1 {
                f.town.name = name(r, more).unwrap_or_default();
            }
        }
    }
    // two villages with one name in one region: their place, or one of them when even that is the same
    let names: Vec<String> = found.iter().map(|f| f.1.town.name.clone()).collect();
    for (_, f) in &mut found {
        if let (true, Some((lat, lon))) = (names.iter().filter(|n| **n == f.town.name).count() > 1, f.town.place()) {
            f.town.name = format!("{} ({lat:.1}°, {lon:.1}°)", f.town.name);
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    found.retain(|f| seen.insert(f.1.town.name.clone()));
    found.iter_mut().for_each(|(_, f)| f.town.name = plain(&f.town.name).trim().to_string());
    Some(found.into_iter().map(|f| f.1).filter(|f| !f.town.name.is_empty()).collect())
}

/// Xinjiang has a time of its own next to the official one of China. Windows only knows the official.
pub fn official(world: &str) -> &str {
    if world == "Asia/Urumqi" { "Asia/Shanghai" } else { world }
}

/// Asks what time it is in these towns, in the same order.
pub fn hours_path(all: &[Found]) -> String {
    let at = |v: fn((f32, f32)) -> f32| all.iter().map(|f| format!("{:.1}", v(f.town.place().unwrap_or_default()))).collect::<Vec<_>>().join(",");
    let zones: Vec<String> = all.iter().map(|f| safe(&f.world)).collect();
    format!("/v1/forecast?latitude={}&longitude={}&timezone={}&forecast_days=1", at(|s| s.0), at(|s| s.1), zones.join(","))
}

/// How many minutes each place is ahead of UTC.
pub fn read_hours(text: &str) -> Vec<Option<i32>> {
    let one = |j: &Json| Some((j.get("utc_offset_seconds")?.number()? / 60.0) as i32);
    match Json::parse(text) {
        Some(Json::List(all)) => all.iter().map(one).collect(),
        json => vec![json.as_ref().and_then(one)],
    }
}

/// What the search calls the cities that Windows spells differently.
pub fn searched(city: &str) -> &str {
    match city {
        "Bangalore" => "Bengaluru",
        "City of Buenos Aires" => "Buenos Aires",
        "Ekaterinburg" => "Yekaterinburg",
        "Kuwait" => "Kuwait City",
        "St. Petersburg" => "Saint Petersburg",
        "Yangon (Rangoon)" => "Yangon",
        _ => city,
    }
}

/// Where the city of a time zone is, out of the answer to a search for its name. `in_zone` tells
/// whether a zone such as "Europe/Sofia" is the one the user picked. The names Windows uses are not
/// all cities: "Alaska" finds Anchorage, and that would be a guess. So only a town counts, and only
/// the first answer or one with exactly that name.
pub fn read_spot(text: &str, city: &str, in_zone: impl Fn(&str) -> bool) -> Option<Spot> {
    let json = Json::parse(text)?;
    if !matches!(json, Json::Object(_)) || json.get("error").is_some() {
        return None;
    }
    let all = json.get("results").map(Json::list).unwrap_or_default();
    let found = all.iter().take(5).enumerate().find_map(|(i, r)| {
        let word = |k| r.get(k).and_then(Json::text);
        let named = i == 0 || word("name")?.to_lowercase() == city.to_lowercase();
        if !named || !word("feature_code")?.starts_with("PPL") || !in_zone(word("timezone")?) {
            return None;
        }
        crate::settings::place(r.get("latitude")?.number()? as f32, r.get("longitude")?.number()? as f32)
    });
    Some(found.map_or(Spot::Nowhere, |(lat, lon)| Spot::At(lat, lon)))
}

fn degrees(j: &Json) -> Option<f32> {
    let v = j.number()?;
    (-100.0..=70.0).contains(&v).then_some(v as f32)
}

/// The answer for one place is a forecast, for more places a list of them, in the order asked.
pub fn read_weather(text: &str) -> Vec<Option<Weather>> {
    match Json::parse(text) {
        Some(Json::List(all)) => all.iter().map(forecast).collect(),
        one => vec![one.as_ref().and_then(forecast)],
    }
}

fn forecast(json: &Json) -> Option<Weather> {
    let now = json.get("current")?;
    let daily = json.get("daily")?;
    let column = |k| daily.get(k).map(Json::list).unwrap_or_default();
    let (dates, codes, highs, lows) = (column("time"), column("weather_code"), column("temperature_2m_max"), column("temperature_2m_min"));
    // the first day is today, the next three are shown
    let days = (1..4).filter_map(|i| {
        Some(Day {
            weekday: weekday(dates.get(i)?.text()?)?,
            sky: sky(codes.get(i)?.number()? as i64, true),
            high: degrees(highs.get(i)?)?,
            low: degrees(lows.get(i)?)?,
        })
    });
    Some(Weather {
        now: degrees(now.get("temperature_2m")?)?,
        sky: sky(now.get("weather_code")?.number()? as i64, now.get("is_day").and_then(Json::number) != Some(0.0)),
        days: days.collect(),
    })
}

/// World Meteorological Organization codes, as Open-Meteo uses them.
fn sky(code: i64, day: bool) -> Sky {
    match code {
        0 | 1 if day => Sky::Sun,
        0 | 1 => Sky::Moon,
        2 if day => Sky::Partly,
        45 | 48 => Sky::Fog,
        51..=67 | 80..=82 => Sky::Rain,
        71..=77 | 85 | 86 => Sky::Snow,
        95..=99 => Sky::Storm,
        _ => Sky::Cloud,
    }
}

/// Day of the week of "2026-12-30"; 0 is Sunday.
fn weekday(date: &str) -> Option<u8> {
    let mut parts = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    if parts.next().is_some() || !(1970..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m < 3 { y - 1 } else { y };
    let shift = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][m as usize - 1];
    Some(((y + y / 4 - y / 100 + y / 400 + shift + d) % 7) as u8)
}

/// The public address out of Cloudflare's answer, which has lines such as "ip=203.0.113.24".
pub fn read_public_ip(text: &str) -> Option<String> {
    let ip = text.lines().find_map(|l| l.strip_prefix("ip="))?.trim();
    ip.parse::<std::net::IpAddr>().ok().map(|ip| ip.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_forecast() {
        let w = read_weather(
            r#"{"current":{"temperature_2m":5.6,"weather_code":3,"is_day":0},"daily":{"time":["2026-12-30","2026-12-31","2027-01-01","2027-01-02"],
            "weather_code":[3,61,2,0],"temperature_2m_max":[7,8.2,7.4,5],"temperature_2m_min":[3,4,1.6,-0.4]}}"#,
        )
        .remove(0)
        .unwrap();
        assert_eq!((w.now, w.sky), (5.6, Sky::Cloud));
        assert_eq!(w.days[0], Day { weekday: 4, sky: Sky::Rain, high: 8.2, low: 4.0 });
        assert_eq!((w.days[2].weekday, w.days[2].low, w.days.len()), (6, -0.4, 3));
    }

    #[test]
    fn strange_forecasts_are_refused() {
        assert_eq!((read_weather("{}"), read_weather("<html>")), (vec![None], vec![None]));
        assert_eq!(read_weather(r#"{"current":{"temperature_2m":9999,"weather_code":3},"daily":{}}"#), vec![None]);
        assert_eq!(weekday("2026-13-01"), None);
    }

    /// One town in an answer, with its regions from small to large.
    fn one(name: &str, regions: [&str; 3], zone: &str, code: &str) -> String {
        let [admin3, admin2, admin1] = regions;
        format!(
            r#"{{"name":"{name}","admin3":"{admin3}","admin2":"{admin2}","admin1":"{admin1}","country":"Land","country_code":"GB",
            "latitude":42.69751,"longitude":23.32415,"feature_code":"{code}","timezone":"{zone}"}}"#
        )
    }

    fn found(all: &[String], typed: &str) -> Vec<Found> {
        let id = |w: &str| (w != "No/Where").then(|| format!("id of {w}"));
        read_towns(&format!(r#"{{"results":[{}]}}"#, all.join(",")), typed, id).unwrap()
    }

    #[test]
    fn a_town_brings_its_own_time_zone_and_its_rounded_place() {
        let none = ["", "", ""];
        let all = [
            one("Plovdiv", none, "Europe/Sofia", "PPLA"),
            one("Plovdiv Airport", none, "Europe/Sofia", "AIRP"),
            one("Nowhere", none, "No/Where", "PPL"),
            one("Kashgar", none, "Asia/Urumqi", "PPL"),
        ];
        let found = found(&all, "p");
        let seen: Vec<_> = found.iter().map(|f| (f.town.name.as_str(), f.town.short(), f.town.zone.as_str())).collect();
        assert_eq!(seen, [("Plovdiv, Land", "Plovdiv", "id of Europe/Sofia"), ("Kashgar, Land", "Kashgar", "id of Asia/Shanghai")]);
        assert_eq!(found[0].town.spot, Spot::At(42.7, 23.3));
        assert!(hours_path(&found).ends_with("&timezone=Europe%2FSofia,Asia%2FShanghai&forecast_days=1"), "{}", hours_path(&found));
        assert_eq!(read_hours(r#"[{"utc_offset_seconds":7200},{"utc_offset_seconds":-12600},{}]"#), [Some(120), Some(-210), None]);
        assert_eq!((read_hours(r#"{"utc_offset_seconds":0}"#), read_hours("<html>")), (vec![Some(0)], vec![None]));
        let read = |text: &str| read_towns(text, "p", |w| Some(w.into()));
        assert_eq!((read("<html>"), read(r#"{"error":true}"#), read(r#"{"generationtime_ms":0.5}"#)), (None, None, Some(vec![])));
        assert_eq!(town_path("a&b=ü", "en"), "/v1/search?name=a%26b%3D%C3%BC&count=10&language=en&format=json");
    }

    #[test]
    fn towns_with_the_same_name_get_their_county() {
        let town = |county: &str, district: &str| one("Richmond", [district, county, "England"], "Europe/London", "PPL");
        let names = |all: &[String]| found(all, "richmond").into_iter().map(|f| f.town.name).collect::<Vec<_>>();
        assert_eq!(names(&[town("Surrey", "A")]), ["Richmond, England, Land"], "short while there is only one");
        assert_eq!(names(&[town("Surrey", "A"), town("York", "B")]), ["Richmond, Surrey, England, Land", "Richmond, York, England, Land"]);
        assert_eq!(names(&[town("York", "A"), town("York", "B")]), ["Richmond, A, York, England, Land", "Richmond, B, York, England, Land"]);
        assert_eq!(names(&[town("", ""), town("York", "")]), ["Richmond, England, Land", "Richmond, York, England, Land"]);
    }

    #[test]
    fn villages_that_share_even_their_region_are_told_apart_by_their_place() {
        let one = |lat: &str| one("Newton", ["", "", "Ohio"], "A/B", "PPL").replace("42.69751", lat);
        let names: Vec<String> = found(&[one("42.69751"), one("40.01"), one("40.03")], "newton").into_iter().map(|f| f.town.name).collect();
        assert_eq!(names, ["Newton, Ohio, Land (42.7°, 23.3°)", "Newton, Ohio, Land (40.0°, 23.3°)"]);
    }

    #[test]
    fn a_region_or_country_after_a_comma_picks_the_right_one() {
        let all = [one("Richmond", ["", "", "Ohio"], "A/B", "PPL").replace("GB", "US"), one("Richmond", ["", "Surrey", "England"], "A/B", "PPL")];
        let find = |typed: &str| found(&all, typed).len();
        assert_eq!(
            [find("richmond"), find("Richmond,"), find("Richmond, UK"), find("richmond, eng"), find("Richmond, surrey, GB"), find("Richmond, Texas")],
            [2, 2, 1, 1, 1, 0]
        );
        assert_eq!(town_path("Richmond, UK", "en"), "/v1/search?name=Richmond&count=100&language=en&format=json");
    }

    #[test]
    fn the_letters_and_the_pc_say_which_language() {
        let ask = |typed: &str, known: &[&str]| language(typed, &known.iter().map(|k| k.to_string()).collect::<Vec<_>>());
        for (typed, want) in [
            ("London", "en"),
            ("Zürich", "en"),
            ("", "en"),
            ("123", "en"),
            ("Москва", "ru"),
            ("Мытищи", "ru"),
            ("Подъячево", "ru"),
            ("Търговище", "bg"),
            ("Київ", "uk"),
            ("Магілёў", "be"),
            ("Краљево", "sr"),
            ("Ќафа", "mk"),
            ("Қарағанды", "kk"),
            ("Αθήνα", "el"),
            ("القاهرة", "ar"),
            ("گرگان", "fa"),
            ("ٹھٹہ", "ur"),
            ("חיפה", "he"),
            ("東京", "zh"),
            ("さいたま", "ja"),
            ("서울", "ko"),
            ("ภูเก็ต", "th"),
            ("ბათუმი", "ka"),
            ("Գյումրի", "hy"),
            ("दिल्ली", "hi"),
            ("ঢাকা", "bn"),
        ] {
            assert_eq!(ask(typed, &[]), want, "{typed}");
            // languages with other letters say nothing
            assert_eq!(ask(typed, &["en", "de"]), want, "{typed}");
        }
        assert_eq!([ask("Лещен", &["en", "bg"]), ask("Лещен", &["ru", "bg"]), ask("Лещен, България", &["bg"])], ["bg", "ru", "bg"]);
        // letters or signs the language of the PC does not have
        assert_eq!(
            [ask("Мытищи", &["bg"]), ask("Харьков", &["bg"]), ask("Ковачовци", &["mk"]), ask("東京", &["ja"]), ask("Өлгий", &["mn"])],
            ["ru", "ru", "mk", "ja", "mn"]
        );
        // from more than one language: still an answer
        assert_eq!(ask("ўљ", &["bg"]), "ru");
    }

    #[test]
    fn two_places_are_one_request() {
        let path = weather_path(&[(51.5, -0.1), (42.7, 23.3)]);
        assert!(path.starts_with("/v1/forecast?latitude=51.5,42.7&longitude=-0.1,23.3&"), "{path}");
        let now = |t: f32, day: u8| format!(r#"{{"current":{{"temperature_2m":{t},"weather_code":0,"is_day":{day}}},"daily":{{}}}}"#);
        let both = read_weather(&format!("[{},{}]", now(9.7, 0), now(-1.3, 1)));
        let sky: Vec<_> = both.iter().flatten().map(|w| (w.now, w.sky)).collect();
        assert_eq!(sky, [(9.7, Sky::Moon), (-1.3, Sky::Sun)], "night here, day there");
        // one that cannot be read leaves the other
        let half = read_weather(&format!("[{},{{}}]", now(9.7, 0)));
        assert!(half[0].is_some() && half[1].is_none());
    }

    #[test]
    fn the_city_of_a_zone_is_certain_or_nowhere() {
        let town = |name: &str, zone: &str, code: &str| {
            format!(r#"{{"name":"{name}","latitude":42.69,"longitude":23.32,"feature_code":"{code}","timezone":"{zone}"}}"#)
        };
        let find = |city: &str, all: &[String]| read_spot(&format!(r#"{{"results":[{}]}}"#, all.join(",")), city, |z| z == "Right/Zone").unwrap();
        let right = Spot::At(42.7, 23.3);
        assert_eq!(find("Sofia", &[town("Sofia", "Right/Zone", "PPLC")]), right);
        assert_eq!(find("София", &[town("Sofia", "Right/Zone", "PPLC")]), right, "in the language of the PC");
        let abroad = town("La Paz", "Other/Zone", "PPLA");
        assert_eq!(find("La Paz", &[abroad.clone(), town("La Paz", "Right/Zone", "PPLG")]), right);
        assert_eq!(find("La Paz", &[abroad]), Spot::Nowhere);
        assert_eq!(find("Alaska", &[town("Alaska", "Other/Zone", "PPL"), town("Anchorage", "Right/Zone", "PPLA2")]), Spot::Nowhere);
        assert_eq!(find("Azores", &[town("Azores", "Right/Zone", "ISLS")]), Spot::Nowhere, "not a town");
        assert_eq!(read_spot(r#"{"generationtime_ms":0.5}"#, "Central America", |_| true), Some(Spot::Nowhere));
        // no answer, so it is asked again
        assert_eq!(read_spot("<html>", "Sofia", |_| true), None);
        assert_eq!(read_spot(r#"{"error":true}"#, "Sofia", |_| true), None);
    }

    #[test]
    fn only_a_real_address_is_accepted() {
        assert_eq!(read_public_ip("fl=1\nip=203.0.113.24\nts=1"), Some("203.0.113.24".into()));
        assert_eq!(read_public_ip("ip=<script>"), None);
        assert_eq!(read_public_ip(""), None);
    }
}
