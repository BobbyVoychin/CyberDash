//! The numbers on the dashboard, and the short history behind the graphs.

use crate::model::{Section, Span};
use crate::ui::icons::Icon;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Limits {
    pub warm: f32,
    pub hot: f32,
}

impl Limits {
    pub const CHIP: Limits = Limits { warm: 80.0, hot: 90.0 };
    pub const SSD: Limits = Limits { warm: 60.0, hot: 70.0 };
    pub const HARD_DISK: Limits = Limits { warm: 50.0, hot: 55.0 };
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Temperature {
    pub celsius: f32,
    pub limits: Limits,
}

impl Temperature {
    pub fn word(&self) -> &'static str {
        let t = self.celsius.round();
        if t >= self.limits.hot {
            "too hot"
        } else if t >= self.limits.warm {
            "warm"
        } else {
            "healthy"
        }
    }
}

/// An app and how much it uses, already written out: ("Chrome", "9%").
pub type TopApp = (String, String);

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Cpu {
    pub used: Option<f32>,
    pub ghz: Option<f32>,
    pub temperature: Option<Temperature>,
    pub top: Option<TopApp>,
    pub cores: Option<u32>,
    pub busiest: Option<f32>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ram {
    pub used: Option<f32>,
    pub used_gb: f32,
    pub total_gb: f32,
    pub free_gb: f32,
    pub top: Option<TopApp>,
    pub kind: Option<String>,
    pub slots: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Gpu {
    pub used: Option<f32>,
    pub memory_gb: Option<f32>,
    /// Nothing when the card shares the RAM.
    pub total_gb: Option<f32>,
    pub temperature: Option<Temperature>,
    pub top: Option<TopApp>,
    pub name: Option<String>,
    pub ghz: Option<f32>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Drive {
    pub letter: char,
    pub active: Option<f32>,
    /// Megabytes a second.
    pub read: Option<f32>,
    pub write: Option<f32>,
    pub temperature: Option<Temperature>,
    pub free: u64,
    pub size: u64,
}

impl Drive {
    pub fn full(&self) -> Option<f32> {
        (self.size > 0).then_some((1.0 - self.free as f64 / self.size as f64) as f32 * 100.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Link {
    #[default]
    None,
    Ethernet,
    Wifi,
    Mobile,
    Vpn,
}

impl Link {
    pub fn title(self) -> &'static str {
        match self {
            Link::None => "Offline",
            Link::Ethernet => "Ethernet",
            Link::Wifi => "Wi-Fi",
            Link::Mobile => "Mobile",
            Link::Vpn => "VPN",
        }
    }
    pub fn icon(self) -> Icon {
        if self == Link::Wifi { Icon::Wifi } else { Icon::Net }
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Net {
    pub link: Link,
    /// Megabytes a second.
    pub down: Option<f32>,
    pub up: Option<f32>,
    /// Bits a second the link can carry.
    pub speed: Option<u64>,
    pub name: Option<String>,
    pub private_ip: Option<String>,
    pub public_ip: Option<String>,
}

impl Net {
    /// Share of the link in use. Both directions have the full speed, so the busier one counts.
    pub fn share(&self) -> Option<f32> {
        let speed = self.speed.filter(|s| *s > 0)? as f32;
        Some((self.down?.max(self.up?) * 8e6 / speed * 100.0).min(100.0))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sky {
    Sun,
    Moon,
    Partly,
    Cloud,
    Fog,
    Rain,
    Snow,
    Storm,
}

impl Sky {
    pub fn word(self) -> &'static str {
        match self {
            Sky::Sun => "sunny",
            Sky::Moon => "clear",
            Sky::Partly => "partly cloudy",
            Sky::Cloud => "cloudy",
            Sky::Fog => "fog",
            Sky::Rain => "rain",
            Sky::Snow => "snow",
            Sky::Storm => "thunderstorm",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Sky::Sun => Icon::Sun,
            Sky::Moon => Icon::Moon,
            Sky::Partly => Icon::Partly,
            Sky::Cloud => Icon::Cloud,
            Sky::Fog => Icon::Fog,
            Sky::Rain => Icon::Rain,
            Sky::Snow => Icon::Snow,
            Sky::Storm => Icon::Storm,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Day {
    /// 0 is Sunday.
    pub weekday: u8,
    pub sky: Sky,
    pub high: i32,
    pub low: i32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Weather {
    pub now: i32,
    pub sky: Sky,
    pub days: Vec<Day>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Clock {
    pub hour: u16,
    pub minute: u16,
    /// "Wednesday 30 December"
    pub date: String,
    pub second: Option<(u16, u16)>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Readings {
    pub clock: Clock,
    pub weather: Option<Weather>,
    pub cpu: Cpu,
    pub ram: Ram,
    pub gpu: Gpu,
    pub drives: Vec<Drive>,
    pub net: Net,
    pub history: History,
}

impl Readings {
    /// Every section this PC has, in the order they are shown.
    pub fn sections(&self) -> Vec<Section> {
        let mut all = vec![Section::Clock, Section::Weather, Section::Cpu, Section::Ram, Section::Gpu];
        all.extend(self.drives.iter().map(|d| Section::Drive(d.letter)));
        all.push(Section::Net);
        all
    }
}

pub const POINTS: usize = 60;

/// The last 60 points of one line, for one of the four ranges.
#[derive(Clone, PartialEq, Debug)]
struct Ring {
    average: [f32; POINTS],
    highest: [f32; POINTS],
    next: u8,
    filled: u8,
    // the point being collected
    sum: f32,
    top: f32,
    count: u16,
}

impl Ring {
    const EMPTY: Ring = Ring { average: [0.0; POINTS], highest: [0.0; POINTS], next: 0, filled: 0, sum: 0.0, top: 0.0, count: 0 };

    fn add(&mut self, v: f32, seconds_per_point: u32) {
        self.sum += v;
        self.top = self.top.max(v);
        self.count += 1;
        if self.count as u32 >= seconds_per_point {
            self.average[self.next as usize] = self.sum / self.count as f32;
            self.highest[self.next as usize] = self.top;
            self.next = (self.next + 1) % POINTS as u8;
            self.filled = (self.filled + 1).min(POINTS as u8);
            (self.sum, self.top, self.count) = (0.0, 0.0, 0);
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct History {
    /// Second lines, such as write and upload, have `true`.
    lines: HashMap<(Section, bool), Box<[Ring; 4]>>,
}

impl History {
    /// Call once a second for each line that is switched on.
    pub fn add(&mut self, section: Section, second: bool, value: f32) {
        let rings = self.lines.entry((section, second)).or_insert_with(|| Box::new([Ring::EMPTY; 4]));
        for (ring, span) in rings.iter_mut().zip(Span::ALL) {
            // 60 points: one a second, or one every 30, 60 or 120 seconds
            ring.add(value, span.minutes());
        }
    }

    /// Forgets graphs that are switched off, so an old line never joins a new one.
    pub fn keep(&mut self, on: impl Fn(Section) -> bool) {
        self.lines.retain(|(s, _), _| on(*s));
    }

    /// Oldest first.
    pub fn line(&self, section: Section, second: bool, span: Span) -> Vec<f32> {
        let Some(rings) = self.lines.get(&(section, second)) else { return Vec::new() };
        let r = &rings[span as usize];
        let start = POINTS + r.next as usize - r.filled as usize;
        (0..r.filled as usize).map(|i| r.average[(start + i) % POINTS]).collect()
    }

    /// The highest value of both lines in this range, short bursts included.
    pub fn peak(&self, section: Section, span: Span) -> f32 {
        let of = |second| self.lines.get(&(section, second)).map_or(0.0, |r| r[span as usize].highest.iter().copied().fold(0.0, f32::max));
        of(false).max(of(true))
    }
}

/// Always in MB/s: "120", "8.5", "<0.1", "0".
pub fn speed(v: f32) -> String {
    if v > 0.0 && v < 0.1 {
        "<0.1".into()
    } else if v < 9.95 && (v * 10.0).round() % 10.0 != 0.0 {
        format!("{v:.1}")
    } else {
        format!("{}", v.round())
    }
}

/// "26 GB", "6.2 GB": one decimal below 10.
pub fn gigabytes(v: f32) -> String {
    if v < 9.95 { trim(format!("{v:.1}")) } else { format!("{}", v.round()) }
}

/// "1.8 TB", "476 GB". Counted as Windows does, 1024 at a time.
pub fn space(bytes: u64) -> String {
    let gb = bytes as f64 / (1u64 << 30) as f64;
    if gb >= 999.5 { format!("{} TB", trim(format!("{:.1}", gb / 1024.0))) } else { format!("{} GB", gigabytes(gb as f32)) }
}

/// "1 Gbps", "2.5 Gbps", "866 Mbps".
pub fn link(bits: u64) -> String {
    let m = bits as f64 / 1e6;
    if m >= 999.5 { format!("{} Gbps", trim(format!("{:.1}", m / 1000.0))) } else { format!("{} Mbps", m.round()) }
}

fn trim(s: String) -> String {
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_follow_the_plan() {
        for (v, want) in [(0.0, "0"), (0.04, "<0.1"), (0.4, "0.4"), (1.0, "1"), (8.5, "8.5"), (9.96, "10"), (120.3, "120"), (7400.0, "7400")] {
            assert_eq!(speed(v), want);
        }
    }

    #[test]
    fn sizes_read_well() {
        assert_eq!(space(1_979_120_929_996), "1.8 TB");
        assert_eq!(space(476 << 30), "476 GB");
        assert_eq!((link(1_000_000_000), link(2_500_000_000), link(866_700_000)), ("1 Gbps".into(), "2.5 Gbps".into(), "867 Mbps".into()));
        assert_eq!((gigabytes(6.2), gigabytes(8.0), gigabytes(38.4)), ("6.2".into(), "8".into(), "38".into()));
    }

    #[test]
    fn history_keeps_sixty_points_and_short_bursts() {
        let mut h = History::default();
        for i in 0..90 {
            h.add(Section::Cpu, false, if i == 40 { 100.0 } else { 10.0 });
        }
        assert_eq!(h.line(Section::Cpu, false, Span::Minute).len(), 60);
        let half_hour = h.line(Section::Cpu, false, Span::HalfHour);
        assert_eq!(half_hour, vec![10.0, 13.0, 10.0]);
        assert_eq!(h.peak(Section::Cpu, Span::HalfHour), 100.0);
        for _ in 0..60 {
            h.add(Section::Cpu, false, 10.0);
        }
        assert_eq!(h.peak(Section::Cpu, Span::Minute), 10.0);
        h.keep(|_| false);
        assert!(h.line(Section::Cpu, false, Span::Minute).is_empty());
    }

    #[test]
    fn the_newest_point_is_last() {
        let mut h = History::default();
        for i in 0..75 {
            h.add(Section::Net, true, i as f32);
        }
        let l = h.line(Section::Net, true, Span::Minute);
        assert_eq!((l[0], l[59]), (15.0, 74.0));
    }

    #[test]
    fn the_busier_direction_counts_for_the_link() {
        let n = Net { down: Some(8.5), up: Some(1.2), speed: Some(1_000_000_000), ..Default::default() };
        assert_eq!(n.share().unwrap().round(), 7.0);
        assert_eq!(Net { speed: Some(0), ..n }.share(), None);
    }

    #[test]
    fn temperature_words() {
        let t = |celsius| Temperature { celsius, limits: Limits::SSD }.word();
        assert_eq!((t(41.0), t(60.0), t(70.0)), ("healthy", "warm", "too hot"));
    }
}
