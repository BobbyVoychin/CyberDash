//! The numbers on the dashboard, and the short history behind the graphs.

use crate::model::{Section, Span};
use crate::ui::icons::Icon;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Limits {
    pub cosy: f32,
    pub spicy: f32,
    pub fried: f32,
}

impl Limits {
    pub const CHIP: Limits = Limits { cosy: 60.0, spicy: 80.0, fried: 90.0 };
    pub const SSD: Limits = Limits { cosy: 45.0, spicy: 60.0, fried: 70.0 };
    pub const HARD_DISK: Limits = Limits { cosy: 40.0, spicy: 50.0, fried: 55.0 };

    fn level(&self, celsius: f32) -> Level {
        let t = celsius.round();
        if t >= self.fried {
            Level::Fried
        } else if t >= self.spicy {
            Level::Spicy
        } else if t >= self.cosy {
            Level::Cosy
        } else {
            Level::Chill
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Chill,
    Cosy,
    Spicy,
    Fried,
}

impl Level {
    pub fn word(self) -> &'static str {
        ["Chill", "Cosy", "Spicy", "Fried"][self as usize]
    }
    /// The same in plain words, so the joke never hides a warning.
    pub fn means(self) -> &'static str {
        ["barely working", "normal and healthy", "hot, keep an eye on it", "too hot, do something"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Temperature {
    pub celsius: f32,
    pub limits: Limits,
    pub level: Level,
}

impl Temperature {
    /// Goes up a level at once, but down only when 2 degrees below it, so the word does not flicker.
    pub fn new(celsius: f32, limits: Limits, before: Option<Temperature>) -> Self {
        let now = limits.level(celsius);
        let level = before.map_or(now, |b| now.max(b.level.min(limits.level(celsius + 1.0))));
        Temperature { celsius, limits, level }
    }
}

/// An app and how much it uses, already written out: ("Chrome", "9%").
pub type TopApp = (String, String);

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Cpu {
    pub used: Option<f32>,
    pub ghz: Option<f32>,
    /// The highest speed the maker promises.
    pub max_ghz: Option<f32>,
    pub temperature: Option<Temperature>,
    pub top: Option<TopApp>,
    pub second: Option<TopApp>,
    /// Real cores, and how many threads they run at once.
    pub cores: Option<(u32, u32)>,
    pub busiest: Option<f32>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Ram {
    pub used: Option<f32>,
    pub used_gb: f32,
    pub total_gb: f32,
    pub free_gb: f32,
    pub top: Option<TopApp>,
    pub second: Option<TopApp>,
    pub kind: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Gpu {
    pub used: Option<f32>,
    pub memory_gb: Option<f32>,
    /// Nothing when the card shares the RAM.
    pub total_gb: Option<f32>,
    pub temperature: Option<Temperature>,
    pub top: Option<TopApp>,
    pub second: Option<TopApp>,
    pub name: Option<String>,
    pub ghz: Option<f32>,
    pub max_ghz: Option<f32>,
}

/// What a drive is, as far as Windows says. Never guessed from its name or speed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Unknown,
    Ssd,
    Nvme,
    HardDisk,
    ExternalSsd,
    ExternalHardDisk,
    External,
    Flash,
    Card,
    Disc,
    Network,
    Cloud,
    Virtual,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Unknown => "Drive",
            Kind::Ssd => "SSD",
            Kind::Nvme => "NVMe SSD",
            Kind::HardDisk => "Hard disk",
            Kind::ExternalSsd => "External SSD",
            Kind::ExternalHardDisk => "External hard disk",
            Kind::External => "External drive",
            Kind::Flash => "USB flash drive",
            Kind::Card => "Memory card",
            Kind::Disc => "CD or DVD",
            Kind::Network => "Network drive",
            Kind::Cloud => "Cloud drive",
            Kind::Virtual => "Virtual disk",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Kind::Unknown => Icon::Drive,
            Kind::Ssd => Icon::Ssd,
            Kind::Nvme => Icon::Nvme,
            Kind::HardDisk => Icon::HardDisk,
            Kind::ExternalSsd | Kind::ExternalHardDisk | Kind::External => Icon::External,
            Kind::Flash => Icon::Flash,
            Kind::Card => Icon::Card,
            Kind::Disc => Icon::Disc,
            Kind::Network => Icon::NetDrive,
            Kind::Cloud => Icon::CloudDrive,
            Kind::Virtual => Icon::Virtual,
        }
    }

    /// SSDs and hard disks are shown by themselves, all others when the user wants them.
    pub fn is_extra(self) -> bool {
        matches!(self, Kind::Flash | Kind::Card | Kind::Disc | Kind::Network | Kind::Cloud | Kind::Virtual)
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Drive {
    pub letter: char,
    pub kind: Kind,
    /// The name of the drive, only read for the extra ones.
    pub name: String,
    pub active: Option<f32>,
    /// Megabytes a second.
    pub read: Option<f32>,
    pub write: Option<f32>,
    /// Milliseconds the drive takes to answer.
    pub response: Option<f32>,
    pub temperature: Option<Temperature>,
    pub free: u64,
    pub size: u64,
}

impl Drive {
    pub fn section(&self) -> Section {
        if self.kind.is_extra() { Section::Extra(self.letter) } else { Section::Drive(self.letter) }
    }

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
    Bluetooth,
    Vpn,
    /// Made by a program such as VMware, for its own use.
    Virtual,
}

impl Link {
    pub fn title(self) -> &'static str {
        match self {
            Link::None => "Network",
            Link::Ethernet => "Ethernet",
            Link::Wifi => "Wi-Fi",
            Link::Mobile => "Mobile",
            Link::Bluetooth => "Bluetooth",
            Link::Vpn => "VPN",
            Link::Virtual => "Virtual",
        }
    }
    pub fn icon(self) -> Icon {
        match self {
            Link::None | Link::Bluetooth => Icon::Net,
            Link::Ethernet => Icon::Ethernet,
            Link::Wifi => Icon::Wifi,
            Link::Mobile => Icon::Mobile,
            Link::Vpn => Icon::Vpn,
            Link::Virtual => Icon::Virtual,
        }
    }
}

/// Only said when something is wrong.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State {
    #[default]
    Online,
    /// Connected, but without internet.
    Offline,
    Disconnected,
}

impl State {
    pub fn word(self) -> &'static str {
        ["", "offline", "disconnected"][self as usize]
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Net {
    /// The number Windows gave this adapter, and its name.
    pub id: u128,
    pub title: String,
    pub state: State,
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
    /// Celsius, like all others here.
    pub high: f32,
    pub low: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Weather {
    pub now: f32,
    pub sky: Sky,
    pub days: Vec<Day>,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Clock {
    pub time: Time,
    /// The long date, written the way the PC writes it.
    pub date: String,
    pub weekday: String,
    pub second: Option<Time>,
    /// Short names of the days in the language of the PC, Sunday first.
    pub days: [String; 7],
    pub fahrenheit: bool,
}

/// The time the way the PC writes it.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Time {
    /// "00:24" or "12:24"
    pub digits: String,
    /// "AM" or "PM" in the language of the PC; empty with 24 hours.
    pub half: String,
    pub half_first: bool,
}

impl Time {
    /// Splits "12:24 PM", so the second part can be written smaller.
    pub fn new(text: &str, half: &str) -> Self {
        let whole = Time { digits: text.trim().into(), ..Time::default() };
        if half.is_empty() || !text.contains(half) {
            return whole;
        }
        Time { digits: text.replacen(half, "", 1).trim().into(), half: half.into(), half_first: whole.digits.starts_with(half) }
    }

    pub fn text(&self) -> String {
        match (self.half.as_str(), self.half_first) {
            ("", _) => self.digits.clone(),
            (half, true) => format!("{half} {}", self.digits),
            (half, false) => format!("{} {half}", self.digits),
        }
    }
}

impl Clock {
    /// Degrees outside, in the unit of the PC's region.
    pub fn outside(&self, celsius: f32) -> String {
        // adding 0 turns "-0" into "0"
        format!("{}°", if self.fahrenheit { celsius * 1.8 + 32.0 } else { celsius }.round() + 0.0)
    }

    pub fn day(&self, weekday: u8) -> &str {
        &self.days[weekday as usize % 7]
    }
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
    /// All other adapters of this PC.
    pub adapters: Vec<Net>,
    pub history: History,
}

impl Readings {
    /// Every section this PC has, in the order they are shown.
    pub fn sections(&self) -> Vec<Section> {
        let mut all = vec![Section::Clock, Section::Weather, Section::Cpu, Section::Ram, Section::Gpu];
        all.extend(self.drives.iter().map(Drive::section));
        all.push(Section::Net);
        all.extend(self.adapters.iter().map(|n| Section::Adapter(n.id)));
        all
    }

    pub fn drive(&self, s: Section) -> Option<&Drive> {
        s.letter().and_then(|l| self.drives.iter().find(|d| d.letter == l))
    }

    pub fn adapter(&self, s: Section) -> Option<&Net> {
        match s {
            Section::Net => Some(&self.net),
            Section::Adapter(id) => self.adapters.iter().find(|n| n.id == id),
            _ => None,
        }
    }

    /// Name, icon and kind of a section, as they are on this PC.
    pub fn label(&self, s: Section) -> (String, Icon, &'static str) {
        match (self.drive(s), self.adapter(s)) {
            (Some(d), _) if d.kind.is_extra() => {
                let name = if d.name.is_empty() { d.kind.word() } else { &d.name };
                (format!("{}: {name}", d.letter), d.kind.icon(), d.kind.word())
            }
            (Some(d), _) => (s.title(), d.kind.icon(), d.kind.word()),
            (_, Some(n)) if s != Section::Net => (n.title.clone(), n.link.icon(), n.link.title()),
            (_, Some(n)) => (s.title(), n.link.icon(), n.link.title()),
            _ => (s.title(), s.icon(), ""),
        }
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
    fn temperatures_have_four_levels_that_do_not_flicker() {
        let mut last = None;
        for (t, want) in [
            (59.0, Level::Chill),
            (60.0, Level::Cosy),
            (59.0, Level::Cosy),
            (58.0, Level::Chill),
            (59.6, Level::Cosy),
            (91.0, Level::Fried),
            (89.0, Level::Fried),
            (88.0, Level::Spicy),
            (30.0, Level::Chill),
        ] {
            let now = Temperature::new(t, Limits::CHIP, last);
            assert_eq!(now.level, want, "{t}");
            last = Some(now);
        }
    }

    #[test]
    fn times_are_split_from_am_and_pm() {
        let t = Time::new("12:59 PM", "PM");
        assert_eq!((t.digits.as_str(), t.half.as_str(), t.half_first, t.text().as_str()), ("12:59", "PM", false, "12:59 PM"));
        let t = Time::new("오후 2:24", "오후");
        assert_eq!((t.digits.as_str(), t.half_first, t.text().as_str()), ("2:24", true, "오후 2:24"));
        assert_eq!(Time::new("00:24", "AM").text(), "00:24");
    }

    #[test]
    fn the_weather_follows_the_unit_of_the_region() {
        let mut c = Clock::default();
        assert_eq!((c.outside(5.6), c.outside(-0.4)), ("6°".into(), "0°".into()));
        c.fahrenheit = true;
        assert_eq!((c.outside(5.6), c.outside(-0.4)), ("42°".into(), "31°".into()));
    }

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
}
