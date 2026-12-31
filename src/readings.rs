// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The numbers on the dashboard, and the short history behind the graphs.

use crate::model::{Section, Seen, Span};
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

/// Counts how long each section has been too hot, so a short spike raises no alarm.
#[derive(Default)]
pub struct Heat(Vec<(Section, u32)>);

impl Heat {
    /// Seconds.
    const AFTER: u32 = 5;

    /// Called once a second. `counts` leaves out what is not measured now.
    pub fn add(&mut self, now: &Readings, counts: impl Fn(Section) -> bool) -> Vec<Section> {
        let hot = now.sections().into_iter().filter(|s| counts(*s) && now.temperature(*s).is_some_and(|t| t.level == Level::Fried));
        self.0 = hot.map(|s| (s, self.0.iter().find(|o| o.0 == s).map_or(0, |o| o.1.saturating_add(1)))).collect();
        self.0.iter().filter(|h| h.1 >= Self::AFTER).map(|h| h.0).collect()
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
    /// The optional helper for the temperature runs on this PC.
    pub helper: bool,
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
    pub total_gb: Option<f32>,
    /// Graphics inside the processor, which use a part of the RAM.
    pub shares_ram: bool,
    /// Whether the driver of this card has given a speed, now or before. Nothing until it was asked.
    pub knows_speed: Option<bool>,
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
    pub const ALL: [Kind; 13] = [
        Kind::Unknown,
        Kind::Ssd,
        Kind::Nvme,
        Kind::HardDisk,
        Kind::ExternalSsd,
        Kind::ExternalHardDisk,
        Kind::External,
        Kind::Flash,
        Kind::Card,
        Kind::Disc,
        Kind::Network,
        Kind::Cloud,
        Kind::Virtual,
    ];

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
    /// Not asked for anything, since that could go over the network.
    pub paused: bool,
}

impl Drive {
    pub fn section(&self) -> Section {
        if self.kind.is_extra() { Section::Extra(self.letter) } else { Section::Drive(self.letter) }
    }

    pub fn full(&self) -> Option<f32> {
        (self.size > 0).then_some((1.0 - self.free as f64 / self.size as f64) as f32 * 100.0)
    }
}

/// The kind of a network, in the order of the menu: how likely it is in daily use.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Link {
    Wifi,
    Ethernet,
    Mobile,
    /// A phone that shares its internet over USB.
    Phone,
    Vpn,
    Bluetooth,
    /// Between this PC and virtual machines: VMware, VirtualBox, Hyper-V.
    Machine,
    Bridge,
    /// Made by some other program.
    Virtual,
    #[default]
    None,
}

impl Link {
    pub const ALL: [Link; 10] =
        [Link::Wifi, Link::Ethernet, Link::Mobile, Link::Phone, Link::Vpn, Link::Bluetooth, Link::Machine, Link::Bridge, Link::Virtual, Link::None];

    /// With hardware of its own, so it has a real speed and leads to a network outside this PC.
    pub fn is_physical(self) -> bool {
        !matches!(self, Link::Vpn | Link::Machine | Link::Bridge | Link::Virtual | Link::None)
    }

    pub fn title(self) -> &'static str {
        match self {
            Link::None => "Network",
            Link::Ethernet => "Ethernet",
            Link::Wifi => "Wi-Fi",
            Link::Mobile => "Mobile",
            Link::Phone => "Phone (USB)",
            Link::Bluetooth => "Bluetooth",
            Link::Vpn => "VPN",
            Link::Machine => "Virtual machine",
            Link::Bridge => "Bridge",
            Link::Virtual => "Virtual",
        }
    }
    pub fn icon(self) -> Icon {
        match self {
            Link::None => Icon::Net,
            Link::Bluetooth | Link::Bridge => Icon::Networks,
            Link::Ethernet => Icon::Ethernet,
            Link::Wifi => Icon::Wifi,
            Link::Mobile | Link::Phone => Icon::Mobile,
            Link::Vpn => Icon::Vpn,
            Link::Machine | Link::Virtual => Icon::Virtual,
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
    /// The number Windows gave the network, for a real adapter only.
    pub network: Option<u128>,
    pub name: Option<String>,
    /// Windows counts how much goes over it, as on a phone.
    pub metered: bool,
    pub private_ip: Option<String>,
    pub public_ip: Option<String>,
    /// What this PC sends to the internet goes over it, also when a VPN lies on top.
    pub in_use: bool,
    /// The public IP is that of a VPN on top of it, which is what websites see.
    pub ip_of_vpn: bool,
    /// It has a way to the internet of its own, and nothing hides this PC that would be gone around.
    pub alone: bool,
}

/// Which way a speed test goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way {
    /// The one Windows takes by itself.
    Usual,
    /// Over this adapter and no other.
    Over(u128),
    /// A test would measure another network.
    None,
}

impl Net {
    /// Its name without the words of Windows that say nothing.
    pub fn label(&self) -> String {
        let name = self.title.replace(" Network Connection", "").replace(" Network Adapter", "");
        let inside = name.strip_prefix("vEthernet (").and_then(|n| n.strip_suffix(')')).map(String::from);
        Some(inside.unwrap_or(name)).filter(|n| !n.trim().is_empty()).unwrap_or(self.link.title().into())
    }

    /// Its place in a list: by kind, then connected before not, then by name.
    pub fn place(&self) -> (Link, bool, String) {
        (self.link, self.state == State::Disconnected, self.title.to_lowercase())
    }

    /// The kind, unless the name says it already.
    pub fn kind_beside_name(&self) -> &'static str {
        let kind = self.link.title();
        if self.label().to_lowercase().starts_with(&kind.to_lowercase()) { "" } else { kind }
    }

    /// Share of the internet speed in use, or of the link when that speed is not known.
    /// Download and upload do not share it, so the fuller one counts.
    pub fn share(&self, internet: Option<[u32; 2]>) -> Option<f32> {
        let link = self.speed.filter(|s| *s > 0)? as f32 / 1e6;
        let [down, up] = internet.map_or([link; 2], |v| v.map(|v| v.max(1) as f32));
        Some((self.down? / down).max(self.up? / up) * 800.0).map(|v| v.min(100.0))
    }
}

/// Finds a speed that is held for some seconds, so one odd second changes nothing.
#[derive(Default)]
pub struct Held {
    network: Option<u128>,
    last: Vec<[f32; 2]>,
}

impl Held {
    const SECONDS: usize = 5;

    /// Takes one second and gives the speed held for the last few, in megabits a second. Never
    /// more than the link carries.
    pub fn add(&mut self, net: &Net) -> Option<[u32; 2]> {
        let now = net.network.and_then(|_| Some(([net.down?, net.up?], net.speed?)));
        let Some((speeds, link)) = now.filter(|_| net.state == State::Online) else {
            self.last.clear();
            return None;
        };
        if self.network != net.network {
            (self.network, self.last) = (net.network, Vec::new());
        }
        if self.last.len() == Self::SECONDS {
            self.last.remove(0);
        }
        self.last.push(speeds);
        let least = |i: usize| self.last.iter().map(|s| s[i]).fold(f32::MAX, f32::min) as f64 * 8.0;
        (self.last.len() == Self::SECONDS).then(|| [0, 1].map(|i| least(i).min(link as f64 / 1e6) as u32))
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
    pub short: ShortDate,
    pub second: Option<Time>,
    /// How many minutes both clocks are ahead of UTC.
    pub from_utc: [i32; 2],
    /// Short names of the days in the language of the PC, Sunday first.
    pub days: [String; 7],
    pub fahrenheit: bool,
}

/// "Wed" and "30 Dec", or "Wed," and "Dec 30": the day of the week stands out, so it is apart.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ShortDate {
    pub weekday: String,
    pub day: String,
    pub weekday_last: bool,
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

/// "UTC+2", "UTC-8" or "UTC+5½"
pub fn utc(minutes: i32) -> String {
    let (whole, sign) = (minutes.abs() / 60, if minutes < 0 { '-' } else { '+' });
    let part = match minutes.abs() % 60 {
        0 => "",
        15 => "¼",
        30 => "½",
        45 => "¾",
        more => return format!("UTC{sign}{whole}:{more:02}"),
    };
    if whole == 0 && !part.is_empty() { format!("UTC{sign}{part}") } else { format!("UTC{sign}{whole}{part}") }
}

impl Clock {
    /// The long date, always with the day of the week, which the PC may leave out.
    pub fn full_date(&self) -> String {
        match (self.date.contains(&self.weekday), self.short.weekday_last) {
            (true, _) => self.date.clone(),
            (false, false) => format!("{}, {}", self.weekday, self.date),
            (false, true) => format!("{} {}", self.date, self.weekday),
        }
    }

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
    /// In the town of the second clock.
    pub there: Option<Weather>,
    /// The towns the clocks and the weather were read for.
    pub towns: [Option<crate::model::Town>; 2],
    /// The towns of the two clocks, just looked up.
    pub completed: [Option<crate::model::Town>; 2],
    pub cpu: Cpu,
    pub ram: Ram,
    pub gpu: Gpu,
    /// All other graphics cards of this PC, from number 2 on.
    pub cards: Vec<Gpu>,
    pub drives: Vec<Drive>,
    pub net: Net,
    /// All other adapters of this PC.
    pub adapters: Vec<Net>,
    pub history: History,
    /// Sections that have been too hot for some seconds.
    pub fried: Vec<Section>,
    /// The network "Automatic" takes as the main one.
    pub automatic: u128,
    /// The VPN that carries what this PC sends to the internet.
    pub vpn_in_use: Option<u128>,
    /// Everything was read at least once.
    pub whole: bool,
    /// What was there the last time, only just after the start and only for drawing.
    pub expected: Vec<Seen>,
}

impl Readings {
    /// Keeps the places of what is not read yet, so that nothing jumps when the numbers come.
    pub fn expect(&mut self, seen: &[Seen]) {
        self.expected = seen.to_vec();
        let (drives, nets) = (self.drives.len(), self.adapters.len());
        for v in seen {
            let link = Link::ALL.get(v.kind as usize).copied().unwrap_or_default();
            match v.section {
                // cards before it may be hidden
                Section::Card(n) if n as usize <= Seen::MOST => self.cards.resize_with(self.cards.len().max(n as usize - 1), Gpu::default),
                Section::Drive(letter) | Section::Extra(letter) if self.drives.iter().all(|d| d.letter != letter) => {
                    self.drives.push(Drive { letter, kind: Kind::ALL.get(v.kind as usize).copied().unwrap_or_default(), ..Drive::default() });
                }
                Section::Net if self.net.id == 0 => self.net.link = link,
                Section::Adapter(id) if self.network(id).is_none() => self.adapters.push(Net { id, link, ..Net::default() }),
                _ => {}
            }
        }
        let place = |s: Section| seen.iter().position(|v| v.section == s);
        if self.drives.len() > drives {
            self.drives.sort_by_key(|d| place(d.section()));
        }
        if self.adapters.len() > nets {
            self.adapters.sort_by_key(|n| place(Section::Adapter(n.id)));
        }
    }

    /// What this section had the last time, and whether nothing is known of it yet now.
    pub fn expected(&self, s: Section) -> Option<(Seen, bool)> {
        let seen = *self.expected.iter().find(|v| v.section == s)?;
        let known = match s {
            Section::Cpu => self.cpu.used.is_some(),
            Section::Ram => self.ram.used.is_some(),
            Section::Drive(_) | Section::Extra(_) => self.drive(s).is_some_and(|d| d.size > 0 || d.paused),
            Section::Net | Section::Adapter(_) => self.adapter(s).is_some_and(|n| !n.title.is_empty()),
            _ => self.graphics(s).is_some_and(|g| g.name.is_some()),
        };
        Some((seen, !known))
    }

    /// True when the clocks are those of other towns than the ones chosen now. Weather of another
    /// place goes at once: it never stands under the name of the new town.
    pub fn leave_old_towns(&mut self, s: &crate::model::Settings) -> bool {
        let chosen = [Section::Clock, Section::Second].map(|c| s.town(c).cloned());
        let place = |t: &Option<crate::model::Town>| t.as_ref().and_then(crate::model::Town::place);
        let moved = [0, 1].map(|i| place(&self.towns[i]) != place(&chosen[i]));
        if moved[0] {
            self.weather = None;
        }
        if moved[1] {
            self.there = None;
        }
        let other = self.towns != chosen;
        self.towns = chosen;
        other
    }

    /// Every section this PC has, in the order they are shown.
    pub fn sections(&self) -> Vec<Section> {
        let mut all = vec![Section::Clock, Section::Second, Section::Cpu, Section::Ram, Section::Gpu];
        all.extend((2..).zip(&self.cards).map(|(n, _)| Section::Card(n)));
        all.extend(self.drives.iter().map(Drive::section));
        all.push(Section::Net);
        all.extend(self.adapters.iter().map(|n| Section::Adapter(n.id)));
        all
    }

    /// The networks in the order of the menu, the main one among them.
    pub fn networks(&self) -> Vec<Section> {
        let mut all: Vec<_> = [(Section::Net, &self.net)].into_iter().chain(self.adapters.iter().map(|n| (Section::Adapter(n.id), n))).collect();
        all.sort_by_cached_key(|(_, n)| n.place());
        all.into_iter().map(|a| a.0).collect()
    }

    pub fn network(&self, id: u128) -> Option<&Net> {
        [&self.net].into_iter().chain(&self.adapters).find(|n| n.id == id)
    }

    /// The real networks to choose the main one from on the first start, by number and name. None
    /// where there is nothing to choose. Every laptop has Bluetooth, so that says nothing.
    pub fn real_networks(&self) -> Vec<(u128, String)> {
        const ROOM: usize = 5;
        let all = self.networks().into_iter().filter_map(|s| self.adapter(s));
        let all: Vec<_> = all.filter(|n| n.link.is_physical() && n.link != Link::Bluetooth).map(|n| (n.id, n.label())).take(ROOM).collect();
        if all.len() > 1 { all } else { Vec::new() }
    }

    /// The network a speed is for when this one is the main one, and how it can be measured.
    /// Without a connection the speed is for the one in use.
    pub fn speed_of(&self, main: u128) -> Option<(u128, Way)> {
        let used = [&self.net].into_iter().chain(&self.adapters).find(|n| n.in_use);
        let way = |n: &Net| match n.alone {
            _ if n.in_use || used.is_none() => Way::Usual,
            true => Way::Over(n.id),
            false => Way::None,
        };
        let own = self.network(main).and_then(|n| Some((n.network?, way(n))));
        own.or_else(|| Some((used?.network?, Way::Usual)))
    }

    /// Where a test comes out on the internet: a number for that network or VPN, and its public IP
    /// where it is known. Networks with the same one share what Cloudflare allows.
    pub fn way_out(&self, way: Way) -> Option<(u128, Option<String>)> {
        let net = match way {
            Way::Usual => match self.vpn_in_use {
                Some(id) => self.network(id)?,
                None => [&self.net].into_iter().chain(&self.adapters).find(|n| n.in_use)?,
            },
            Way::Over(id) => self.network(id)?,
            Way::None => return None,
        };
        Some((net.network.unwrap_or(net.id), net.public_ip.clone()))
    }

    pub fn drive(&self, s: Section) -> Option<&Drive> {
        s.letter().and_then(|l| self.drives.iter().find(|d| d.letter == l))
    }

    pub fn temperature(&self, s: Section) -> Option<Temperature> {
        match s {
            Section::Cpu => self.cpu.temperature,
            Section::Gpu | Section::Card(_) => self.graphics(s)?.temperature,
            _ => self.drive(s)?.temperature,
        }
    }

    pub fn graphics(&self, s: Section) -> Option<&Gpu> {
        match s {
            Section::Gpu => Some(&self.gpu),
            Section::Card(n) => self.cards.get((n as usize).checked_sub(2)?),
            _ => None,
        }
    }

    pub fn adapter(&self, s: Section) -> Option<&Net> {
        match s {
            Section::Net => Some(&self.net),
            Section::Adapter(id) => self.adapters.iter().find(|n| n.id == id),
            _ => None,
        }
    }

    pub fn graphics_mut(&mut self, s: Section) -> Option<&mut Gpu> {
        match s {
            Section::Gpu => Some(&mut self.gpu),
            Section::Card(n) => self.cards.get_mut((n as usize).checked_sub(2)?),
            _ => None,
        }
    }

    /// Name, icon and kind of a section, as they are on this PC.
    pub fn label(&self, s: Section) -> (String, Icon, &'static str) {
        if let (Section::Card(_), Some(g)) = (s, self.graphics(s)) {
            let name = g.name.as_deref().filter(|n| !n.is_empty()).map(|n| format!("{}: {n}", s.title()));
            return (name.unwrap_or(s.title()), s.icon(), if g.shares_ram { "Built in" } else { "Card" });
        }
        match (self.drive(s), self.adapter(s)) {
            (Some(d), _) if d.kind.is_extra() => {
                let name = if d.name.is_empty() { d.kind.word() } else { &d.name };
                (format!("{}: {name}", d.letter), d.kind.icon(), d.kind.word())
            }
            (Some(d), _) => (s.title(), d.kind.icon(), d.kind.word()),
            (_, Some(n)) if s != Section::Net => (n.label(), n.link.icon(), n.link.title()),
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

/// "↓500 ↑50 Mbps", or in Gbps when that is shorter: the public address stands beside it.
pub fn internet([down, up]: [u32; 2]) -> String {
    if down.max(up) < 10_000 && down.min(up) < 1000 {
        return format!("↓{down} ↑{up} Mbps");
    }
    let short = |v: u32| match v {
        ..995 => format!("{:.2}", v.max(10) as f32 / 1000.0).trim_end_matches('0').to_string(),
        995..9950 => trim(format!("{:.1}", v as f32 / 1000.0)),
        _ => format!("{:.0}", v as f32 / 1000.0),
    };
    format!("↓{} ↑{} Gbps", short(down), short(up))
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
    fn only_lasting_heat_raises_the_alarm() {
        let (mut heat, mut now) = (Heat::default(), Readings::default());
        let mut at = |celsius: f32, seconds: u32| {
            let mut last = Vec::new();
            for _ in 0..seconds {
                now.cpu.temperature = Some(Temperature::new(celsius, Limits::CHIP, now.cpu.temperature));
                last = heat.add(&now, |_| true);
            }
            last
        };
        assert!(at(95.0, 5).is_empty(), "a spike");
        assert!(at(70.0, 1).is_empty());
        assert!(at(95.0, 5).is_empty(), "counts from the start again");
        assert_eq!(at(95.0, 1), [Section::Cpu]);
        assert_eq!(at(89.0, 60), [Section::Cpu], "ends 2 degrees below");
        assert!(at(88.0, 1).is_empty());
        at(95.0, 9);
        assert!(heat.add(&now, |_| false).is_empty(), "not measured, so no alarm");
    }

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
        assert_eq!(n.share(None).unwrap().round(), 7.0);
        assert_eq!(Net { speed: Some(0), ..n }.share(None), None);
    }

    #[test]
    fn the_internet_speed_counts_when_it_is_known() {
        // 500 megabits are 62.5 megabytes
        let n = Net { down: Some(62.5), up: Some(0.0), speed: Some(1_000_000_000), ..Default::default() };
        assert_eq!(n.share(Some([500, 50])), Some(100.0));
        assert_eq!(n.share(Some([1000, 50])), Some(50.0));
        assert_eq!(n.share(None), Some(50.0));
        // the upload is nearly full while the download is not
        let n = Net { down: Some(6.25), up: Some(5.0), ..n };
        assert_eq!(n.share(Some([500, 50])).unwrap().round(), 80.0);
        assert_eq!(Net { speed: None, ..n }.share(Some([500, 50])), None, "a VPN has no share");
    }

    #[test]
    fn only_a_speed_that_lasts_is_taken_over() {
        let net = |down: f32| Net { network: Some(1), down: Some(down), up: Some(1.0), speed: Some(1_000_000_000), ..Default::default() };
        let mut h = Held::default();
        for down in [70.0, 70.0, 5.0, 70.0] {
            assert_eq!(h.add(&net(down)), None);
        }
        assert_eq!(h.add(&net(70.0)), Some([40, 8]), "one slow second");
        (0..2).for_each(|_| _ = h.add(&net(70.0)));
        assert_eq!(h.add(&net(70.0)), Some([560, 8]));
        (0..5).for_each(|_| _ = h.add(&net(900.0)));
        assert_eq!(h.add(&net(900.0)), Some([1000, 8]), "never more than the link");
        assert_eq!(h.add(&Net { network: Some(2), ..net(70.0) }), None, "another network starts again");
        assert_eq!(h.add(&Net { network: None, ..net(70.0) }), None);
        assert_eq!(h.add(&net(70.0)), None);
    }

    #[test]
    fn internet_speeds_are_short() {
        for (v, want) in [
            ([500, 50], "↓500 ↑50 Mbps"),
            ([1200, 115], "↓1200 ↑115 Mbps"),
            ([10_000, 10_000], "↓10 ↑10 Gbps"),
            ([25_000, 2500], "↓25 ↑2.5 Gbps"),
            ([1000, 1000], "↓1 ↑1 Gbps"),
            ([9999, 2360], "↓10 ↑2.4 Gbps"),
            ([12_000, 50], "↓12 ↑0.05 Gbps"),
            ([12_000, 500], "↓12 ↑0.5 Gbps"),
            ([100_000, 100_000], "↓100 ↑100 Gbps"),
        ] {
            assert_eq!(internet(v), want);
        }
    }

    #[test]
    fn time_zones_are_short() {
        assert_eq!([0, 120, -480, 330, 345, -30, 20].map(utc), ["UTC+0", "UTC+2", "UTC-8", "UTC+5½", "UTC+5¾", "UTC-½", "UTC+0:20"]);
    }

    #[test]
    fn a_new_town_never_has_the_weather_of_the_old_one() {
        use crate::model::{Settings, Spot, Town};
        let town = |name: &str, zone: &str, lat| Some(Town { name: name.into(), zone: zone.into(), spot: Spot::At(lat, 1.0) });
        let mut s = Settings { town: town("A", "Zone A", 1.0), second: town("B", "", 2.0), ..Default::default() };
        let sky = Weather { now: 1.0, sky: Sky::Sun, days: vec![] };
        let full = Readings { weather: Some(sky.clone()), there: Some(sky.clone()), towns: [s.town.clone(), s.second.clone()], ..Default::default() };
        let left = |s: &Settings| {
            let mut now = full.clone();
            (now.leave_old_towns(s), now.weather.is_some(), now.there.is_some(), now.leave_old_towns(s))
        };
        assert_eq!(left(&s), (false, true, true, false));
        s.second = town("B", "Zone B", 2.0);
        assert_eq!(left(&s), (true, true, true, false), "only its time zone was looked up");
        s.second = town("C", "Zone C", 3.0);
        assert_eq!(left(&s), (true, true, false, false));
        s.town = None;
        assert_eq!(left(&s), (true, false, false, false));
    }
}
