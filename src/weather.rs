// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Weather and town search from Open-Meteo: which address to ask, and how to read the answer.

use crate::json::Json;
use crate::model::Town;
use crate::readings::{Day, Sky, Weather};

pub const WEATHER_HOST: &str = "api.open-meteo.com";
pub const TOWN_HOST: &str = "geocoding-api.open-meteo.com";

pub fn weather_path(t: &Town) -> String {
    format!(
        "/v1/forecast?latitude={:.1}&longitude={:.1}&current=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=4",
        t.lat, t.lon
    )
}

pub fn town_path(name: &str) -> String {
    let mut safe = String::new();
    for b in name.bytes().take(120) {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' => safe.push(b as char),
            _ => safe += &format!("%{b:02X}"),
        }
    }
    format!("/v1/search?name={safe}&count=5&language=en&format=json")
}

pub fn read_towns(text: &str) -> Option<Vec<Town>> {
    let json = Json::parse(text)?;
    let all = json.get("results").map(Json::list).unwrap_or_default();
    let towns = all.iter().take(5).filter_map(|r| {
        let word = |k| r.get(k).and_then(Json::text).filter(|t| !t.is_empty());
        let mut name = word("name")?.to_string();
        for part in [word("admin1"), word("country")].into_iter().flatten() {
            if !name.ends_with(part) {
                name = format!("{name}, {part}");
            }
        }
        Town::new(&name, r.get("latitude")?.number()? as f32, r.get("longitude")?.number()? as f32)
    });
    Some(towns.collect())
}

fn degrees(j: &Json) -> Option<f32> {
    let v = j.number()?;
    (-100.0..=70.0).contains(&v).then_some(v as f32)
}

pub fn read_weather(text: &str) -> Option<Weather> {
    let json = Json::parse(text)?;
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
        .unwrap();
        assert_eq!((w.now, w.sky), (5.6, Sky::Cloud));
        assert_eq!(w.days[0], Day { weekday: 4, sky: Sky::Rain, high: 8.2, low: 4.0 });
        assert_eq!((w.days[2].weekday, w.days[2].low, w.days.len()), (6, -0.4, 3));
    }

    #[test]
    fn strange_forecasts_are_refused() {
        assert_eq!(read_weather("{}"), None);
        assert_eq!(read_weather(r#"{"current":{"temperature_2m":9999,"weather_code":3},"daily":{}}"#), None);
        assert_eq!(weekday("2026-13-01"), None);
    }

    #[test]
    fn towns_are_rounded_and_typed_text_is_made_safe() {
        let t = read_towns(r#"{"results":[{"name":"Sofia","latitude":42.69751,"longitude":23.32415,"country":"Bulgaria","admin1":"Sofia"}]}"#).unwrap();
        assert_eq!(t, vec![Town { name: "Sofia, Bulgaria".into(), lat: 42.7, lon: 23.3 }]);
        assert_eq!(read_towns(r#"{"generationtime_ms":0.5}"#), Some(vec![]));
        assert_eq!(town_path("a&b=ü"), "/v1/search?name=a%26b%3D%C3%BC&count=5&language=en&format=json");
    }

    #[test]
    fn only_a_real_address_is_accepted() {
        assert_eq!(read_public_ip("fl=1\nip=203.0.113.24\nts=1"), Some("203.0.113.24".into()));
        assert_eq!(read_public_ip("ip=<script>"), None);
        assert_eq!(read_public_ip(""), None);
    }
}
