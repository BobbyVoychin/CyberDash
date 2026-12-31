// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! What the dashboard shows: sections, their details, the four ready-made modes and the themes.

use crate::ui::canvas::Rgb;
use crate::ui::icons::Icon;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Section {
    /// The time in the user's town, or of the PC, with the date and the weather.
    Clock,
    /// The time in another town.
    Second,
    Cpu,
    Ram,
    /// The main graphics card, or the busiest one while no other has a section of its own.
    Gpu,
    /// Another graphics card, from 2 on. Only shown when asked for.
    Card(u8),
    /// An SSD or hard disk and its letter.
    Drive(char),
    /// Any other drive, such as a USB stick or a cloud drive. Only shown when asked for.
    Extra(char),
    Net,
    /// Another network adapter, by the number Windows gave it. Only shown when asked for.
    Adapter(u128),
}

/// Details of the hardware sections. The number is the place in the list of a section.
pub mod part {
    pub const ICON: u8 = 0;
    pub const NUMBER: u8 = 1;
    pub const BAR: u8 = 2;
    pub const FIGURE: u8 = 3;
    pub const GRAPH: u8 = 4;
    pub const FIRST: u8 = 5;
    pub const SECOND: u8 = 6;
    pub const THIRD: u8 = 7;
    pub const FOURTH: u8 = 8;
    /// Last, because a network has none.
    pub const TEMPERATURE: u8 = 9;

    // the clocks have their own
    pub const TIME: u8 = 0;
    pub const DATE: u8 = 1;
    pub const SKY: u8 = 2;
    pub const DAYS: u8 = 3;
    // and the second one
    pub const THERE: u8 = 0;
}

type Names = &'static [(&'static str, &'static str)];

const CLOCK: Names = &[("time", "Time"), ("date", "Date"), ("weather", "Weather"), ("days", "Next 3 days")];
const SECOND_CLOCK: Names = &[("weather", "Weather")];

macro_rules! details {
    ($a:expr, $b:expr, $c:expr, $d:expr $(, $more:expr)*) => {
        &[("icon", "Icon"), ("number", "Main number"), ("bar", "Bar"), $a, ("graph", "History graph"), $b, $c, $d $(, $more)*]
    };
}

const TOP: (&str, &str) = ("top", "Top app");
const SECOND: (&str, &str) = ("second", "Second app");
const TEMPERATURE: (&str, &str) = ("temp", "Temperature");

const CPU: Names = details!(("speed", "Speed"), TOP, ("busiest", "Busiest core"), SECOND, ("cores", "Cores and threads"), TEMPERATURE);
// memory tells its temperature only through a driver, so there is no box for it yet
const RAM: Names = details!(("used", "Amount used"), TOP, ("free", "Free RAM"), SECOND, ("type", "Type and speed"));
const GPU: Names = details!(("memory", "Memory used"), TOP, ("free", "Free memory"), SECOND, ("speed", "Speed"), TEMPERATURE);
/// How full a drive is matters all day; how busy it is, seldom. So the first is the big number.
const DRIVE: Names = &[
    ("icon", "Icon"),
    ("number", "Space used"),
    ("bar", "Bar"),
    ("speed", "Read and write"),
    ("graph", "History graph"),
    ("active", "Activity"),
    ("free", "Free space"),
    ("response", "Response time"),
    ("size", "Total space"),
    TEMPERATURE,
];
const NET: Names = details!(("speed", "Down and up"), ("name", "Network name"), ("private", "Private IP"), ("link", "Internet speed"), ("public", "Public IP"));
/// The menu says "Internet speed" here too once that is known.
const ADAPTER: Names = details!(("speed", "Down and up"), ("name", "Network name"), ("private", "Private IP"), ("link", "Link speed"), ("public", "Public IP"));

impl Section {
    /// Setting name and label of each detail.
    pub fn details(self) -> Names {
        match self {
            Section::Clock => CLOCK,
            Section::Second => SECOND_CLOCK,
            Section::Cpu => CPU,
            Section::Ram => RAM,
            Section::Gpu | Section::Card(_) => GPU,
            Section::Drive(_) | Section::Extra(_) => DRIVE,
            Section::Net => NET,
            Section::Adapter(_) => ADAPTER,
        }
    }

    /// The details in the order the menu lists them: the temperature before the lines.
    pub fn listed(self) -> impl Iterator<Item = u8> {
        let n = self.details().len() as u8;
        let temperature = (n > part::TEMPERATURE).then_some(part::TEMPERATURE);
        (0..part::FIRST.min(n)).chain(temperature).chain(part::FIRST..n.min(part::TEMPERATURE))
    }

    pub fn title(self) -> String {
        match self {
            Section::Clock => "Clock".into(),
            Section::Second => "Second clock".into(),
            Section::Cpu => "CPU".into(),
            Section::Ram => "RAM".into(),
            Section::Gpu => "GPU".into(),
            Section::Card(n) => format!("GPU {n}"),
            Section::Drive(l) | Section::Extra(l) => format!("Drive {l}:"),
            Section::Net => "Network".into(),
            Section::Adapter(_) => "Network adapter".into(),
        }
    }

    pub fn key(self) -> String {
        match self {
            Section::Card(n) => format!("gpu-{n}"),
            Section::Drive(l) => format!("drive-{}", l.to_ascii_lowercase()),
            Section::Extra(l) => format!("other-drive-{}", l.to_ascii_lowercase()),
            Section::Adapter(id) => format!("adapter-{id:032x}"),
            Section::Net => "network".into(),
            // "clock" alone was something else before 1.6.1
            Section::Clock => "first-clock".into(),
            Section::Second => "second-clock".into(),
            other => other.title().to_lowercase(),
        }
    }

    pub fn from_key(key: &str) -> Option<Section> {
        let letter = |rest: &str| match rest.as_bytes() {
            [l] if l.is_ascii_alphabetic() => Some(l.to_ascii_uppercase() as char),
            _ => None,
        };
        if let Some(rest) = key.strip_prefix("gpu-") {
            return rest.parse().ok().filter(|n| *n > 1).map(Section::Card);
        }
        if let Some(rest) = key.strip_prefix("drive-") {
            return letter(rest).map(Section::Drive);
        }
        if let Some(rest) = key.strip_prefix("other-drive-") {
            return letter(rest).map(Section::Extra);
        }
        if let Some(rest) = key.strip_prefix("adapter-") {
            return u128::from_str_radix(rest, 16).ok().map(Section::Adapter);
        }
        [Section::Clock, Section::Second, Section::Cpu, Section::Ram, Section::Gpu, Section::Net].into_iter().find(|s| s.key() == key)
    }

    pub fn icon(self) -> Icon {
        match self {
            Section::Clock => Icon::Clock,
            Section::Second => Icon::Net,
            Section::Cpu => Icon::Cpu,
            Section::Ram => Icon::Ram,
            Section::Gpu | Section::Card(_) => Icon::Gpu,
            Section::Drive(_) | Section::Extra(_) => Icon::Drive,
            Section::Net | Section::Adapter(_) => Icon::Net,
        }
    }

    pub fn is_hardware(self) -> bool {
        !matches!(self, Section::Clock | Section::Second)
    }

    /// Off until the user switches it on.
    pub fn is_extra(self) -> bool {
        matches!(self, Section::Card(_) | Section::Extra(_) | Section::Adapter(_))
    }

    pub fn is_net(self) -> bool {
        matches!(self, Section::Net | Section::Adapter(_))
    }

    /// This detail comes from the weather service.
    pub fn is_weather(self, detail: u8) -> bool {
        matches!((self, detail), (Section::Clock, part::SKY | part::DAYS) | (Section::Second, part::THERE))
    }

    pub fn letter(self) -> Option<char> {
        match self {
            Section::Drive(l) | Section::Extra(l) => Some(l),
            _ => None,
        }
    }

    fn all(self) -> u16 {
        (1 << self.details().len()) - 1
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    Noob,
    #[default]
    Player,
    Tryhard,
    Nightmare,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Noob, Mode::Player, Mode::Tryhard, Mode::Nightmare];

    pub fn title(self) -> &'static str {
        ["Noob", "Player", "Tryhard", "Nightmare"][self as usize]
    }
    pub fn adds(self) -> &'static str {
        ["Just the basics", "Adds temperatures, top apps and free space", "Adds history graphs", "Shows everything"][self as usize]
    }
    pub fn icon(self) -> Icon {
        [Icon::Noob, Icon::Player, Icon::Tryhard, Icon::Nightmare][self as usize]
    }

    /// Details this mode leaves out, one bit each. No mode switches on the weather or the public IP
    /// of another network than the main one: they go online, so that is up to the user. For that of
    /// a VPN see `Settings::hides`.
    pub fn hides(self, s: Section) -> u16 {
        use part::*;
        let bit = |b: u8| 1u16 << b;
        let second_line = bit(THIRD) | bit(FOURTH);
        // not every section has all of them
        s.all()
            & match (s, self) {
                (Section::Clock, _) => bit(SKY) | bit(DAYS),
                (Section::Second, _) => bit(THERE),
                (_, Mode::Noob) => bit(GRAPH) | bit(TEMPERATURE) | bit(FIRST) | bit(SECOND) | second_line,
                (_, Mode::Player) => bit(GRAPH) | second_line,
                (_, Mode::Tryhard) => second_line,
                (Section::Adapter(_), Mode::Nightmare) => bit(FOURTH),
                (_, Mode::Nightmare) => 0,
            }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Theme {
    #[default]
    Spectrum,
    Gold,
    Matrix,
    Custom,
}

impl Theme {
    pub const ALL: [Theme; 4] = [Theme::Spectrum, Theme::Gold, Theme::Matrix, Theme::Custom];
    pub fn title(self) -> &'static str {
        ["Spectrum", "Gold", "Matrix", "Custom"][self as usize]
    }
}

pub const HOT: Rgb = Rgb(0xff4d6a);
const GOLD: Rgb = Rgb(0xe2b04a);
const GREEN: Rgb = Rgb(0x2bff6a);

/// Colour of each section in Spectrum. Further drives take turns.
pub fn spectrum(s: Section) -> Rgb {
    Rgb(match s {
        Section::Clock => 0xe9e6ff,
        Section::Second => 0x8fb8ff,
        Section::Cpu => 0xf5a63c,
        Section::Ram => 0xc8d94a,
        Section::Gpu | Section::Card(_) => 0x46dc6e,
        Section::Drive(l) | Section::Extra(l) => [0x42c6eb, 0xa084ff, 0x5ff0b4, 0x5a9bff][(l as usize).wrapping_sub('C' as usize) % 4],
        Section::Net | Section::Adapter(_) => 0xf264cc,
    })
}

pub struct Look {
    pub panel: Rgb,
    pub text: Rgb,
    pub muted: Rgb,
}

/// Colours offered in Custom. No red: red means 90% or more.
pub const PALETTE: [(&str, Rgb); 13] = [
    ("Orange", Rgb(0xff8a3d)),
    ("Amber", Rgb(0xf5a63c)),
    ("Gold", Rgb(0xe2b04a)),
    ("Yellow", Rgb(0xffe14d)),
    ("Lime", Rgb(0xc8d94a)),
    ("Green", Rgb(0x46dc6e)),
    ("Mint", Rgb(0x5ff0b4)),
    ("Teal", Rgb(0x2de2e6)),
    ("Sky", Rgb(0x42c6eb)),
    ("Blue", Rgb(0x5a9bff)),
    ("Violet", Rgb(0xa084ff)),
    ("Pink", Rgb(0xf264cc)),
    ("White", Rgb(0xf2f0fa)),
];

/// How far back the graphs go.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Span {
    #[default]
    Minute,
    HalfHour,
    Hour,
    TwoHours,
}

impl Span {
    pub const ALL: [Span; 4] = [Span::Minute, Span::HalfHour, Span::Hour, Span::TwoHours];
    pub fn minutes(self) -> u32 {
        [1, 30, 60, 120][self as usize]
    }
    pub fn button(self) -> &'static str {
        ["1 min", "30 min", "1 h", "2 h"][self as usize]
    }
    pub fn long(self) -> &'static str {
        ["1 minute", "30 minutes", "1 hour", "2 hours"][self as usize]
    }
}

/// How small and how large the dashboard can be, in percent of its normal size.
pub const SIZES: std::ops::RangeInclusive<u16> = 80..=200;

/// Dragging sticks a little to round sizes, and a bit more to the normal one.
pub fn round_size(v: f32) -> u16 {
    let ten = (v / 10.0).round() * 10.0;
    let v = if (v - 100.0).abs() <= 4.0 {
        100.0
    } else if (v - ten).abs() <= 2.0 {
        ten
    } else {
        v.round()
    };
    (v as u16).clamp(*SIZES.start(), *SIZES.end())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Shown {
    /// The whole section is switched off.
    pub off: bool,
    /// Details that are hidden, one bit each.
    pub hidden: u16,
}

/// The one place a clock is set to. It gives both the time and the weather, so they never differ.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Town {
    /// As it was found, such as "Plovdiv, Bulgaria". A few stand without a country, such as "Fiji".
    pub name: String,
    /// The operating system's own name for its time zone. Empty for a town from before 1.6.1, until
    /// that is looked up: then the clock has the time of the PC.
    pub zone: String,
    pub spot: Spot,
}

/// A town to choose, with how far it is from UTC.
pub type Choice = (Town, String);

impl Town {
    /// "Plovdiv" of "Plovdiv, Bulgaria"
    pub fn short(&self) -> &str {
        self.name.split(',').next().unwrap_or_default()
    }

    /// "Richmond, United Kingdom" of "Richmond, Greater London, England, United Kingdom"
    pub fn in_country(&self) -> String {
        // a place may stand behind it, to tell two villages apart
        let name = self.name.rsplit_once(" (").filter(|(_, place)| place.ends_with("°)")).map_or(self.name.as_str(), |(name, _)| name);
        name.rsplit_once(',').map_or(name.to_string(), |(_, last)| format!("{}, {}", self.short(), last.trim()))
    }

    pub fn place(&self) -> Option<(f32, f32)> {
        if let Spot::At(lat, lon) = self.spot { Some((lat, lon)) } else { None }
    }

    /// Its zone or its place still has to be looked up.
    pub fn is_lost(&self) -> bool {
        self.zone.is_empty() || self.spot == Spot::Unknown
    }
}

/// Where a town is, for its weather.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Spot {
    /// Not looked up yet, for a city out of the list of the operating system.
    #[default]
    Unknown,
    /// Looked up, and no town that is certainly the one.
    Nowhere,
    /// Rounded to one decimal, about 10 km.
    At(f32, f32),
}

/// How fast the internet is behind one network, in megabits a second: download, then upload.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Internet {
    /// What the user typed.
    pub typed: [u32; 2],
    /// The fastest seen since then, when that was more. Else 0.
    pub seen: [u32; 2],
}

impl Internet {
    pub const MOST: u32 = 100_000;
    /// Networks that are remembered.
    pub const NETWORKS: usize = 100;

    pub fn new(typed: [u32; 2]) -> Option<Self> {
        typed.iter().all(|v| (1..=Self::MOST).contains(v)).then_some(Internet { typed, seen: [0; 2] })
    }

    /// The speed that counts as 100%.
    pub fn speed(&self) -> [u32; 2] {
        [0, 1].map(|i| self.typed[i].max(self.seen[i]))
    }

    pub fn is_corrected(&self) -> bool {
        self.speed() != self.typed
    }

    /// Takes over a speed that is clearly faster. Never goes down.
    pub fn correct(&mut self, held: [u32; 2]) -> bool {
        let now = self.speed();
        let faster = [0, 1].map(|i| held[i] <= Self::MOST && held[i] as u64 * 100 > now[i] as u64 * 102);
        (0..2).filter(|i| faster[*i]).for_each(|i| self.seen[i] = held[i]);
        faster.contains(&true)
    }
}

/// Letters in a name from outside: of an app, a drive, a network or a town.
pub const LONGEST_NAME: usize = 80;

/// Text from outside without the letters that are not seen but change how the rest looks,
/// such as the ones that turn the direction of writing around, and never longer than a line can be.
pub fn plain(text: &str) -> String {
    let odd = |c: char| {
        c.is_control() || matches!(c, '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    text.chars().filter(|c| !odd(*c)).take(LONGEST_NAME).collect()
}

/// What a section had on the dashboard the last time. With it the next start has its size at once,
/// before anything is read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Seen {
    pub section: Section,
    /// Of a drive or a network, as a number.
    pub kind: u8,
    /// One bit for each detail, as in `part`, and for the three below.
    pub has: u16,
}

impl Seen {
    pub const TEMPERATURE: u16 = 1 << 12;
    pub const BAR: u16 = 1 << 13;
    pub const GRAPH: u16 = 1 << 14;
    /// More than fit on any screen.
    pub const MOST: usize = 60;
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub mode: Mode,
    pub theme: Theme,
    pub custom: BTreeMap<Section, Rgb>,
    pub span: Span,
    /// Percent, within `SIZES`.
    pub size: u16,
    /// The main network, with its name; nothing for the one that is in use.
    pub adapter: Option<(u128, String)>,
    /// The one that was the main network last; 0 before 1.6.7.
    pub last_main: u128,
    /// For each network, by the number Windows gave it.
    pub internet: BTreeMap<u128, Internet>,
    /// Names of the VPN adapters on the dashboard. Some are gone while the VPN is off, and are
    /// then still shown as disconnected.
    pub vpns: BTreeMap<u128, String>,
    /// The adapters of this PC that are a VPN. Not saved.
    pub tunnels: BTreeSet<u128>,
    /// The first start, and nothing chosen yet: until then nothing may go online.
    pub fresh: bool,
    /// The first start asked for the internet speed, and the user answered or skipped it.
    pub asked: bool,
    /// The tinfoil hat: CyberDash sends nothing over the network.
    pub hat: bool,
    /// 0 to 90 percent.
    pub clear: u8,
    pub on_top: bool,
    /// Of the clock. Without one it has the time of the PC.
    pub town: Option<Town>,
    /// Of the second clock, which is nothing without one.
    pub second: Option<Town>,
    pub place: Option<(i32, i32)>,
    /// The helper for the CPU temperature was found once, and the temperature shown because of it.
    pub met_helper: bool,
    pub shown: BTreeMap<Section, Shown>,
    /// The hardware on the dashboard the last time, in its order. None before the first time.
    pub seen: Option<Vec<Seen>>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            mode: Mode::Player,
            theme: Theme::Spectrum,
            custom: BTreeMap::new(),
            span: Span::Minute,
            size: 100,
            adapter: None,
            last_main: 0,
            internet: BTreeMap::new(),
            vpns: BTreeMap::new(),
            tunnels: BTreeSet::new(),
            fresh: false,
            asked: false,
            hat: false,
            clear: 15,
            on_top: false,
            town: None,
            second: None,
            place: None,
            met_helper: false,
            shown: BTreeMap::new(),
            seen: None,
        }
    }
}

impl Settings {
    /// What somebody new sees. The default has another mode: that is for a file without a clear one.
    pub fn first_start() -> Self {
        Settings { mode: Mode::Noob, ..Self::default() }
    }

    /// What a mode leaves out of a section. The public IP of a VPN costs no request of its own, as
    /// it is the one the main network would show, so Nightmare has it too.
    pub fn hides(&self, mode: Mode, s: Section) -> u16 {
        let free = matches!(s, Section::Adapter(id) if mode == Mode::Nightmare && self.is_vpn(id));
        mode.hides(s) & !(if free { 1 << part::FOURTH } else { 0 })
    }

    pub fn is_vpn(&self, id: u128) -> bool {
        self.tunnels.contains(&id) || self.vpns.contains_key(&id)
    }

    /// A section not seen before, such as a new drive, starts as the mode has it.
    pub fn section(&self, s: Section) -> Shown {
        self.shown.get(&s).copied().unwrap_or(Shown { off: s.is_extra(), hidden: self.hides(self.mode, s) })
    }

    /// The section is on and has something left in it.
    pub fn has(&self, s: Section) -> bool {
        let v = self.section(s);
        !v.off && !Self::is_empty(s, v.hidden) && (s != Section::Second || self.second.is_some())
    }

    /// The second clock always has its time, whatever is ticked.
    fn is_empty(s: Section, hidden: u16) -> bool {
        s != Section::Second && hidden & s.all() == s.all()
    }

    /// The town of one of the two clocks.
    pub fn town(&self, s: Section) -> Option<&Town> {
        match s {
            Section::Clock => self.town.as_ref(),
            Section::Second => self.second.as_ref(),
            _ => None,
        }
    }

    /// Choosing a town for the second clock is asking to see it. The weather stays as it is ticked.
    pub fn set_town(&mut self, s: Section, town: Option<Town>) {
        if s == Section::Second {
            let v = self.section(s);
            self.shown.insert(s, Shown { off: town.is_none(), ..v });
            self.second = town;
        } else {
            self.town = town;
        }
    }

    pub fn has_detail(&self, s: Section, detail: u8) -> bool {
        self.section(s).hidden & 1 << detail == 0
    }

    /// Left out by the tinfoil hat, whatever is ticked: what comes from the internet, and the
    /// last line of a network.
    pub fn is_blocked(&self, s: Section, detail: u8) -> bool {
        self.hat && (s.is_weather(detail) || s.is_net() && matches!(detail, part::THIRD | part::FOURTH))
    }

    /// Section and detail are both visible.
    pub fn shows(&self, s: Section, detail: u8) -> bool {
        let known = !s.is_weather(detail) || self.town(s).is_some_and(|t| t.spot != Spot::Nowhere);
        self.has(s) && self.has_detail(s, detail) && known && !self.is_blocked(s, detail)
    }

    pub fn count(&self, s: Section) -> usize {
        (0..s.details().len() as u8).filter(|d| self.shows(s, *d)).count()
    }

    pub fn toggle_section(&mut self, s: Section) {
        let mut v = self.section(s);
        if self.has(s) {
            v.off = true;
        } else {
            v.off = false;
            if Self::is_empty(s, v.hidden) {
                v.hidden = self.hides(self.mode, s);
            }
        }
        self.shown.insert(s, v);
    }

    pub fn toggle_detail(&mut self, s: Section, detail: u8) {
        let mut v = self.section(s);
        v.hidden ^= 1 << detail;
        self.shown.insert(s, v);
    }

    /// Sections switched off as a whole stay off. The second clock is as its own switch and ticks
    /// say, and so is the weather, but where that is on, Noob leaves the next days out.
    pub fn set_mode(&mut self, mode: Mode, sections: &[Section]) {
        let mut all: Vec<Section> = sections.to_vec();
        all.extend(self.shown.keys());
        for s in all {
            let Shown { off, hidden } = self.section(s);
            let weather = 1 << part::SKY | 1 << part::DAYS;
            let hidden = match s {
                Section::Second => hidden,
                Section::Clock if hidden & weather == weather => weather,
                Section::Clock => 0,
                _ => {
                    let own = self.leaves_alone(mode, s);
                    self.hides(mode, s) & !own | hidden & own
                }
            };
            // an extra that is off is not kept in the settings
            if !(off && s.is_extra()) {
                self.shown.insert(s, Shown { off, hidden });
            }
        }
        self.shown.retain(|s, v| !(v.off && s.is_extra()));
        self.mode = mode;
    }

    /// Noob has no temperatures. But who installed the helper wants to see that of the CPU, so
    /// from then on it stays as it is when Noob is chosen.
    fn leaves_alone(&self, mode: Mode, s: Section) -> u16 {
        if self.met_helper && mode == Mode::Noob && s == Section::Cpu { 1 << part::TEMPERATURE } else { 0 }
    }

    /// The helper for the CPU temperature is there. The first time, that shows the temperature in
    /// every mode, unless the user had hidden it. True when that was the first time.
    pub fn meet_helper(&mut self) -> bool {
        if std::mem::replace(&mut self.met_helper, true) {
            return false;
        }
        let (v, bit) = (self.section(Section::Cpu), 1 << part::TEMPERATURE);
        let by_mode = self.mode.hides(Section::Cpu) & bit != 0;
        if v.hidden & bit != 0 && by_mode && !Self::is_empty(Section::Cpu, v.hidden) {
            self.shown.insert(Section::Cpu, Shown { hidden: v.hidden & !bit, ..v });
        }
        true
    }

    /// The mode the ticked details of the hardware match, or nothing for the user's own mix.
    pub fn matching_mode(&self, sections: &[Section]) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| {
            // an extra that is off says nothing about the mode
            sections
                .iter()
                .filter(|s| s.is_hardware() && (!s.is_extra() || self.has(**s)))
                .all(|&s| (self.section(s).hidden ^ self.hides(*m, s)) & s.all() & !self.leaves_alone(*m, s) == 0)
        })
    }

    pub fn look(&self) -> Look {
        match self.theme {
            Theme::Gold => Look { panel: Rgb(0x120e08), text: Rgb(0xf8f5ee), muted: Rgb(0xb8ab8d) },
            Theme::Matrix => Look { panel: Rgb(0x040e08), text: Rgb(0xe2ffe9), muted: Rgb(0x7fb08c) },
            _ => Look { panel: Rgb(0x0f0d18), text: Rgb(0xf4f2fa), muted: Rgb(0xaea9c0) },
        }
    }

    pub fn colour(&self, s: Section) -> Rgb {
        match self.theme {
            Theme::Spectrum => spectrum(s),
            Theme::Gold => GOLD,
            Theme::Matrix => GREEN,
            Theme::Custom => self.custom_colour(s),
        }
    }

    pub fn custom_colour(&self, s: Section) -> Rgb {
        self.custom.get(&s).copied().unwrap_or_else(|| {
            // something new joins in when all the others have one colour
            let mut all = self.custom.values();
            let first = all.next();
            first.filter(|c| all.all(|v| v == *c)).copied().unwrap_or(spectrum(s))
        })
    }

    /// Colour of a section at this level of use.
    pub fn level(&self, s: Section, percent: f32) -> Rgb {
        match (percent.round() as i32, self.theme) {
            (90.., _) => HOT,
            (70.., Theme::Gold) if !s.is_net() => Rgb(0xff8a3d),
            (70.., Theme::Matrix) if !s.is_net() => Rgb(0xffd23f),
            _ => self.colour(s),
        }
    }

    /// Custom starts from the colours in use, and is remembered after that.
    pub fn set_theme(&mut self, theme: Theme, sections: &[Section]) {
        if theme == Theme::Custom && self.custom.is_empty() {
            for &s in sections.iter().filter(|s| s.is_hardware() && !s.is_extra()) {
                self.custom.insert(s, self.colour(s));
            }
        }
        self.theme = theme;
    }

    /// The internet speed behind a network, when it is known.
    pub fn internet(&self, network: Option<u128>) -> Option<[u32; 2]> {
        self.internet.get(&network?).map(Internet::speed)
    }

    pub fn set_internet(&mut self, network: u128, speed: Option<Internet>) {
        self.internet.remove(&network);
        if let Some(v) = speed {
            while self.internet.len() >= Internet::NETWORKS {
                self.internet.pop_first();
            }
            self.internet.insert(network, v);
        }
    }

    /// Remembers the names of the VPN adapters that are shown, and only of those. True when that
    /// changed something.
    pub fn keep_vpns<'a>(&mut self, seen: impl Iterator<Item = (u128, &'a str)>) -> bool {
        let before = self.vpns.clone();
        let seen: Vec<_> = seen.collect();
        self.tunnels = seen.iter().map(|v| v.0).collect();
        self.vpns.extend(seen.into_iter().filter(|v| !v.1.is_empty()).map(|(id, name)| (id, name.to_string())));
        let shown = &self.shown;
        self.vpns.retain(|id, _| shown.get(&Section::Adapter(*id)).is_some_and(|v| !v.off));
        self.vpns != before
    }

    /// The town of a clock, when its weather is shown. Only then anything is asked for it.
    pub fn weather_town(&self, s: Section) -> Option<&Town> {
        self.town(s).filter(|_| (0..s.details().len() as u8).any(|d| s.is_weather(d) && self.shows(s, d)))
    }

    /// Keeps what was looked up for a town. True when that is new.
    pub fn complete_town(&mut self, s: Section, found: Option<&Town>) -> bool {
        let town = if s == Section::Second { &mut self.second } else { &mut self.town };
        let (Some(t), Some(found)) = (town, found) else { return false };
        let new = t.is_lost() && t.name == found.name && (t.zone.is_empty() || t.zone == found.zone) && t != found;
        if new {
            *t = found.clone();
        }
        new
    }

    pub fn wants_public_ip(&self) -> bool {
        self.shows(Section::Net, part::FOURTH)
    }

    /// Makes `to` the main network: always when it is given with a name, else for as long as it is
    /// the one in use. `from` is the main one until now.
    pub fn set_main(&mut self, from: u128, to: u128, always: Option<String>) {
        self.adapter = always.map(|name| (to, name));
        self.last_main = to;
        self.swap_main(from, to);
    }

    /// A choice in the menu or on the first start; nothing for the one in use.
    pub fn use_adapter(&mut self, id: Option<u128>, now: &crate::readings::Readings) {
        let title = id.and_then(|id| Some(now.network(id)?.title.clone()));
        // two choices can come between two readings
        let from = if self.last_main == 0 { now.net.id } else { self.last_main };
        self.set_main(from, id.filter(|_| title.is_some()).unwrap_or(now.automatic), title);
    }

    /// The same networks stay on the dashboard when one that was there already becomes the main one.
    fn swap_main(&mut self, from: u128, to: u128) {
        if from == to || !self.has(Section::Adapter(to)) {
            return;
        }
        let left_out = if self.has(Section::Net) { Section::Adapter(from) } else { Section::Net };
        if from != 0 && !self.has(left_out) {
            self.toggle_section(left_out);
        }
    }

    /// When the main network is the one in use, it changes by itself, for example as a cable is
    /// plugged in. The same networks stay on the dashboard then. True when there is something to save.
    pub fn follow_main(&mut self, now: &crate::readings::Readings) -> bool {
        use crate::readings::State;
        let to = now.net.id;
        if self.adapter.is_some() || to == 0 || to == self.last_main || now.net.state != State::Online {
            return false;
        }
        let from = match self.last_main {
            // before 1.6.7 it was the Wi-Fi, even when a cable was in use
            0 => {
                let all = [&now.net].into_iter().chain(&now.adapters);
                all.filter(|n| n.link.is_physical() && n.state == State::Online).min_by_key(|n| n.link).map_or(0, |n| n.id)
            }
            last => last,
        };
        self.last_main = to;
        self.swap_main(from, to);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_town_is_written_with_its_country() {
        for (whole, short) in [
            ("London, United Kingdom", "London, United Kingdom"),
            ("Richmond, Greater London, England, United Kingdom", "Richmond, United Kingdom"),
            ("Berezovka, Smolensk Oblast, Russia (55.0°, 34.3°)", "Berezovka, Russia"),
            ("Yangon (Rangoon), Myanmar", "Yangon (Rangoon), Myanmar"),
            ("Fiji", "Fiji"),
        ] {
            assert_eq!(Town { name: whole.into(), ..Town::default() }.in_country(), short);
        }
    }

    const ALL: [Section; 8] =
        [Section::Clock, Section::Second, Section::Cpu, Section::Ram, Section::Gpu, Section::Drive('C'), Section::Drive('D'), Section::Net];

    fn town(name: &str, zone: &str, spot: Spot) -> Option<Town> {
        Some(Town { name: name.into(), zone: zone.into(), spot })
    }

    /// Both clocks with a town, and all their weather ticked.
    fn two_clocks() -> Settings {
        let mut s = Settings { town: town("London, England", "GMT Standard Time", Spot::At(51.5, -0.1)), ..Default::default() };
        s.set_town(Section::Second, town("Sofia, Bulgaria", "FLE Standard Time", Spot::At(42.7, 23.3)));
        [(Section::Clock, part::SKY), (Section::Clock, part::DAYS), (Section::Second, part::THERE)].iter().for_each(|(x, d)| s.toggle_detail(*x, *d));
        s
    }

    #[test]
    fn the_internet_speed_is_only_corrected_upwards() {
        for bad in [[0, 50], [50, 0], [100_001, 50], [1, u32::MAX]] {
            assert_eq!(Internet::new(bad), None);
        }
        let mut v = Internet::new([500, 50]).unwrap();
        assert!(!v.correct([400, 50]) && !v.correct([510, 51]), "about the same");
        assert!(v.correct([540, 20]) && v.is_corrected());
        assert_eq!((v.speed(), v.typed), ([540, 50], [500, 50]));
        assert!(!v.correct([530, 50]) && !v.correct([200_000, 50]));
        assert!(v.correct([1, 70]));
        assert_eq!(v.speed(), [540, 70]);
    }

    #[test]
    fn each_network_keeps_its_own_speed() {
        let mut s = Settings::default();
        for n in 0..150u128 {
            s.set_internet(n, Internet::new([n as u32 + 1, 1]));
        }
        assert_eq!(s.internet.len(), Internet::NETWORKS);
        assert_eq!(s.internet(Some(149)), Some([150, 1]));
        assert_eq!((s.internet(None), s.internet(Some(999))), (None, None));
        s.set_internet(149, None);
        assert_eq!(s.internet(Some(149)), None);
    }

    #[test]
    fn the_cpu_temperature_comes_up_once_with_its_helper() {
        let shows = |s: &Settings| s.shows(Section::Cpu, part::TEMPERATURE);
        for mode in Mode::ALL {
            let mut s = Settings::default();
            s.set_mode(mode, &ALL);
            assert!(s.meet_helper() && shows(&s) && s.matching_mode(&ALL) == Some(mode), "{mode:?}");
            // hidden by the user after that, it stays hidden
            s.toggle_detail(Section::Cpu, part::TEMPERATURE);
            assert!(!s.meet_helper() && !shows(&s), "{mode:?}");
        }
        // a new user, also in Noob, where nothing is written down for the CPU yet
        for mode in [Mode::Noob, Mode::Player] {
            let mut s = Settings { mode, ..Default::default() };
            assert!(s.meet_helper() && shows(&s));
        }
        // Player had it, so somebody hid it on purpose
        let mut s = Settings::default();
        s.toggle_detail(Section::Cpu, part::TEMPERATURE);
        assert!(s.meet_helper() && !shows(&s));
        // a CPU that is switched off is not brought back
        for hide_all in [false, true] {
            let mut s = Settings { mode: Mode::Noob, ..Default::default() };
            if hide_all {
                s.shown.insert(Section::Cpu, Shown { off: false, hidden: Section::Cpu.all() });
            } else {
                s.toggle_section(Section::Cpu);
            }
            assert!(s.meet_helper() && !s.has(Section::Cpu));
        }
        // choosing Noob takes nothing away from who installed the helper, and no other temperature comes
        let mut s = Settings::default();
        s.meet_helper();
        s.set_mode(Mode::Noob, &ALL);
        assert!(shows(&s) && !s.shows(Section::Gpu, part::TEMPERATURE) && s.matching_mode(&ALL) == Some(Mode::Noob));
        // without the helper Noob is as it always was
        let mut s = Settings::default();
        s.set_mode(Mode::Noob, &ALL);
        assert!(!shows(&s));
    }

    #[test]
    fn only_shown_vpns_are_remembered() {
        let mut s = Settings::default();
        s.toggle_section(Section::Adapter(7));
        assert!(s.keep_vpns([(7, "Tailscale"), (8, "OpenVPN")].into_iter()));
        assert_eq!(s.vpns.len(), 1);
        assert!(!s.keep_vpns([].into_iter()), "stays while it is gone");
        s.toggle_section(Section::Adapter(7));
        assert!(s.keep_vpns([(7, "Tailscale")].into_iter()) && s.vpns.is_empty());
    }

    #[test]
    fn hidden_letters_are_taken_out() {
        assert_eq!(plain("Chr\u{202e}exe.\u{2066}om\u{200f}e\r\n\0"), "Chrexe.ome");
        assert_eq!(plain("София 東京 café"), "София 東京 café");
        assert_eq!(plain(&"長".repeat(30_000)).chars().count(), LONGEST_NAME);
    }

    #[test]
    fn each_mode_shows_the_planned_number_of_details() {
        let mut s = Settings::default();
        for (mode, cpu, net) in [(Mode::Noob, 4, 4), (Mode::Player, 7, 6), (Mode::Tryhard, 8, 7), (Mode::Nightmare, 10, 9)] {
            s.set_mode(mode, &ALL);
            assert_eq!((s.count(Section::Cpu), s.count(Section::Net)), (cpu, net), "{mode:?}");
            assert_eq!(s.matching_mode(&ALL), Some(mode));
        }
    }

    #[test]
    fn only_nightmare_shows_the_public_ip_by_itself() {
        let mut s = Settings::default();
        for mode in Mode::ALL {
            s.set_mode(mode, &ALL);
            assert_eq!(s.wants_public_ip(), mode == Mode::Nightmare, "{mode:?}");
        }
        s.toggle_detail(Section::Net, part::FOURTH);
        assert!(!s.wants_public_ip(), "unticked stays off");
        s.set_mode(Mode::Player, &ALL);
        s.toggle_detail(Section::Net, part::FOURTH);
        assert!(s.wants_public_ip(), "ticked in another mode");
    }

    #[test]
    fn other_drives_and_adapters_wait_to_be_asked_for() {
        let mut s = Settings::default();
        let all = [Section::Drive('C'), Section::Extra('G'), Section::Net, Section::Adapter(7)];
        assert!(!s.has(Section::Extra('G')) && !s.has(Section::Adapter(7)));
        assert_eq!(s.matching_mode(&all), Some(Mode::Player));
        s.set_mode(Mode::Nightmare, &all);
        assert!(!s.has(Section::Extra('G')) && !s.shown.contains_key(&Section::Extra('G')));
        s.toggle_section(Section::Extra('G'));
        assert_eq!(s.count(Section::Extra('G')), 10);
        s.toggle_section(Section::Adapter(7));
        for (mode, count) in [(Mode::Noob, 4), (Mode::Player, 6), (Mode::Tryhard, 7), (Mode::Nightmare, 8)] {
            s.set_mode(mode, &all);
            assert_eq!(s.count(Section::Adapter(7)), count, "link speed only in Nightmare, {mode:?}");
            assert!(!s.shows(Section::Adapter(7), part::FOURTH), "no mode asks for the public IP, {mode:?}");
        }
        s.toggle_detail(Section::Adapter(7), part::FOURTH);
        assert!(s.shows(Section::Adapter(7), part::FOURTH));
        // but a VPN shows it in Nightmare, as that is no request more
        s.keep_vpns([(7, "Windscribe"), (8, "Tailscale")].into_iter());
        for mode in Mode::ALL {
            s.set_mode(mode, &all);
            assert_eq!(s.shows(Section::Adapter(7), part::FOURTH), mode == Mode::Nightmare, "{mode:?}");
            assert_eq!(s.matching_mode(&all), Some(mode));
        }
        s.toggle_section(Section::Adapter(8));
        assert!(s.shows(Section::Adapter(8), part::FOURTH), "one that is added");
        s.toggle_detail(Section::Adapter(8), part::FOURTH);
        s.toggle_section(Section::Adapter(8));
        s.toggle_section(Section::Adapter(8));
        assert!(!s.shows(Section::Adapter(8), part::FOURTH), "unticked stays so");
        s.set_mode(Mode::Noob, &all);
        assert_eq!(s.count(Section::Extra('G')), 4);
    }

    fn networks(main: u128, others: &[u128]) -> crate::readings::Readings {
        use crate::readings::*;
        let one = |id| Net { id, link: if id == 1 { Link::Wifi } else { Link::Ethernet }, state: State::Online, ..Default::default() };
        Readings { net: one(main), adapters: others.iter().map(|id| one(*id)).collect(), ..Default::default() }
    }

    #[test]
    fn the_same_networks_stay_when_another_becomes_the_main_one() {
        let (net, wifi, cable) = (Section::Net, Section::Adapter(1), Section::Adapter(2));
        let on = |s: &Settings, main: u128| [1, 2].map(|id| s.has(if id == main { net } else { Section::Adapter(id) }));
        // 1.6.6 had the Wi-Fi as the main one, with the cable beside it; now it is the cable
        let mut s = Settings::default();
        s.toggle_section(cable);
        assert!(s.follow_main(&networks(2, &[1])) && !s.follow_main(&networks(2, &[1])));
        assert_eq!(on(&s, 2), [true, true]);
        // unplugged, and plugged in again
        assert!(s.follow_main(&networks(1, &[2])));
        assert_eq!(on(&s, 1), [true, true]);
        assert!(s.follow_main(&networks(2, &[1])));
        assert_eq!(on(&s, 2), [true, true]);
        // with only the main one shown, it stays one
        let mut s = Settings::default();
        assert!(s.follow_main(&networks(2, &[1])) && s.follow_main(&networks(1, &[2])));
        assert!(!s.has(wifi) && !s.has(cable) && s.has(net));
        // chosen in the menu
        let mut s = Settings::default();
        s.toggle_section(cable);
        s.set_main(1, 2, Some("Ethernet".into()));
        assert_eq!((on(&s, 2), s.adapter.clone()), ([true, true], Some((2, "Ethernet".into()))));
        assert!(!s.follow_main(&networks(2, &[1])), "a chosen one stays");
        s.set_main(2, 1, None);
        assert_eq!((on(&s, 1), s.adapter.clone()), ([true, true], None));
        // the main one was hidden, the other one not: it still shows
        let mut s = Settings::default();
        s.toggle_section(net);
        s.toggle_section(cable);
        s.set_main(1, 2, Some("Ethernet".into()));
        assert_eq!(on(&s, 2), [false, true]);
    }

    #[test]
    fn sizes_stick_to_round_numbers() {
        for (v, want) in [(96.5, 100), (104.0, 100), (105.0, 105), (118.2, 120), (123.4, 123), (20.0, 80), (999.0, 200)] {
            assert_eq!(round_size(v), want, "{v}");
        }
    }

    #[test]
    fn a_section_with_nothing_left_comes_back_as_the_mode_has_it() {
        let mut s = Settings::default();
        for d in 0..10 {
            if s.has_detail(Section::Cpu, d) {
                s.toggle_detail(Section::Cpu, d);
            }
        }
        assert!(!s.has(Section::Cpu));
        s.toggle_section(Section::Cpu);
        assert_eq!(s.count(Section::Cpu), 7);
        assert_eq!(s.matching_mode(&ALL), Some(Mode::Player));
    }

    #[test]
    fn switching_a_section_off_and_on_keeps_its_ticks() {
        let mut s = Settings::default();
        s.toggle_detail(Section::Ram, part::GRAPH);
        s.toggle_section(Section::Ram);
        assert_eq!(s.count(Section::Ram), 0);
        s.toggle_section(Section::Ram);
        assert_eq!(s.count(Section::Ram), 7);
        assert_eq!(s.matching_mode(&ALL), None, "own mix");
    }

    #[test]
    fn nothing_goes_online_until_the_user_asks() {
        let mut s = Settings::default();
        let quiet = |s: &Settings| s.weather_town(Section::Clock).is_none() && s.weather_town(Section::Second).is_none() && !s.wants_public_ip();
        assert!(quiet(&s));
        // a town alone does not switch the weather on, and neither does a mode
        let some = two_clocks();
        s.set_town(Section::Clock, some.town.clone());
        s.set_town(Section::Second, some.second.clone());
        for mode in [Mode::Noob, Mode::Player, Mode::Tryhard] {
            s.set_mode(mode, &ALL);
            assert!(quiet(&s) && s.has(Section::Second), "{mode:?}");
            assert_eq!(s.matching_mode(&ALL), Some(mode));
        }
    }

    #[test]
    fn with_a_tinfoil_hat_nothing_wants_the_internet() {
        let mut s = two_clocks();
        s.set_mode(Mode::Nightmare, &ALL);
        let before = s.clone();
        assert!(s.weather_town(Section::Clock).is_some() && s.weather_town(Section::Second).is_some() && s.wants_public_ip());
        s.hat = true;
        for mode in Mode::ALL {
            let mut s = s.clone();
            s.set_mode(mode, &ALL);
            s.toggle_section(Section::Adapter(7));
            for clock in [Section::Clock, Section::Second] {
                assert!(s.weather_town(clock).is_none(), "{mode:?}");
                assert!((0..4).all(|d| !clock.is_weather(d) || !s.shows(clock, d) && s.is_blocked(clock, d)));
                // the clocks themselves go on, each in its own town
                assert!(s.has(clock) && s.town(clock).is_some_and(|t| !t.zone.is_empty()));
            }
            assert!(!s.wants_public_ip() && s.shows(Section::Clock, part::TIME));
            for net in [Section::Net, Section::Adapter(7)] {
                assert!(!s.shows(net, part::THIRD) && !s.shows(net, part::FOURTH), "{mode:?}");
            }
            // ticking or choosing something does not open a way out
            s.toggle_detail(Section::Clock, part::SKY);
            s.toggle_detail(Section::Clock, part::DAYS);
            s.set_town(Section::Second, town("Riga", "FLE Standard Time", Spot::Unknown));
            assert!(s.weather_town(Section::Clock).is_none() && s.weather_town(Section::Second).is_none());
        }
        assert_eq!(s.matching_mode(&ALL), Some(Mode::Nightmare), "the mode stays");
        assert_eq!(s.count(Section::Net), 7);
        s.hat = false;
        assert_eq!(s, before, "and everything comes back");
    }

    #[test]
    fn each_clock_has_its_own_weather() {
        let on = two_clocks();
        let wants = |change: &dyn Fn(&mut Settings)| {
            let mut s = on.clone();
            change(&mut s);
            [Section::Clock, Section::Second].map(|c| s.weather_town(c).is_some())
        };
        assert_eq!(wants(&|_| ()), [true, true]);
        assert_eq!(wants(&|s| s.town = None), [false, true], "the second does not need the first");
        assert_eq!(wants(&|s| s.toggle_section(Section::Clock)), [false, true]);
        assert_eq!(wants(&|s| s.second = None), [true, false]);
        assert_eq!(wants(&|s| s.toggle_section(Section::Second)), [true, false]);
        assert_eq!(wants(&|s| s.toggle_detail(Section::Second, part::THERE)), [true, false]);
        assert_eq!(wants(&|s| s.toggle_detail(Section::Clock, part::SKY)), [true, true], "the next days are weather too");
        assert_eq!(wants(&|s| [part::SKY, part::DAYS].iter().for_each(|d| s.toggle_detail(Section::Clock, *d))), [false, true]);
        assert_eq!(wants(&|s| s.town.as_mut().unwrap().spot = Spot::Nowhere), [false, true]);
        assert_eq!(wants(&|s| s.town.as_mut().unwrap().spot = Spot::Unknown), [true, true], "to look it up");
    }

    #[test]
    fn modes_leave_the_second_clock_alone_and_show_the_next_days() {
        let mut s = two_clocks();
        s.toggle_detail(Section::Second, part::THERE);
        let second = s.section(Section::Second);
        for mode in Mode::ALL {
            s.set_mode(mode, &ALL);
            assert_eq!((s.shows(Section::Clock, part::SKY), s.shows(Section::Clock, part::DAYS)), (true, true), "{mode:?}");
            assert_eq!((s.section(Section::Second), s.matching_mode(&ALL)), (second, Some(mode)));
        }
    }

    #[test]
    fn the_second_clock_needs_a_town_and_keeps_it_while_off() {
        let mut s = Settings::default();
        assert!(!s.has(Section::Second));
        s.set_town(Section::Second, two_clocks().second);
        assert!(s.has(Section::Second));
        s.toggle_section(Section::Second);
        assert!(!s.has(Section::Second) && s.second.is_some());
        s.toggle_section(Section::Second);
        // nothing ticked is still a clock
        assert!(s.has(Section::Second) && s.count(Section::Second) == 0);
    }

    #[test]
    fn only_the_town_that_was_looked_up_is_completed() {
        let mut s = Settings { second: town("Sofia", "FLE Standard Time", Spot::Unknown), ..Default::default() };
        let at = Spot::At(42.7, 23.3);
        let mut give = |found: Option<Town>| s.complete_town(Section::Second, found.as_ref());
        assert!(!give(None) && !give(town("Riga", "FLE Standard Time", at)), "changed in the meantime");
        assert!(give(town("Sofia", "FLE Standard Time", at)));
        assert!(!give(town("Sofia", "FLE Standard Time", Spot::Nowhere)), "once is enough");
        // one from before 1.6.1 has a place and no zone
        s.town = town("London, England", "", Spot::At(51.5, -0.1));
        assert!(!s.complete_town(Section::Clock, s.town.clone().as_ref()), "nothing found");
        assert!(s.complete_town(Section::Clock, town("London, England", "GMT Standard Time", Spot::At(51.5, -0.1)).as_ref()));
        assert_eq!((s.town.unwrap().zone.as_str(), s.second.unwrap().spot), ("GMT Standard Time", at));
    }

    #[test]
    fn red_means_90_in_every_theme() {
        for theme in Theme::ALL {
            let s = Settings { theme, ..Default::default() };
            for section in &ALL[2..] {
                assert_eq!(s.level(*section, 90.0), HOT);
                assert_ne!(s.level(*section, 89.0), HOT);
            }
        }
        assert!(PALETTE.iter().all(|(_, c)| *c != HOT));
    }

    #[test]
    fn every_detail_is_listed_once() {
        for s in ALL.into_iter().chain([Section::Adapter(1)]) {
            let mut all: Vec<u8> = s.listed().collect();
            all.sort_unstable();
            assert_eq!(all, (0..s.details().len() as u8).collect::<Vec<_>>(), "{s:?}");
        }
        assert_eq!(Section::Cpu.listed().nth(5), Some(part::TEMPERATURE));
    }

    #[test]
    fn section_names_survive_a_round_trip() {
        for s in ALL.into_iter().chain([Section::Card(2), Section::Extra('G'), Section::Adapter(u128::MAX - 5)]) {
            assert_eq!(Section::from_key(&s.key()), Some(s));
        }
        assert_eq!(Section::from_key("adapter-hello"), None);
        assert_eq!(Section::from_key("gpu-2"), Some(Section::Card(2)));
        for wrong in ["gpu-", "gpu-1", "gpu-0", "gpu-999", "gpu-x"] {
            assert_eq!(Section::from_key(wrong), None, "{wrong}");
        }
        assert_eq!(Section::from_key("drive-"), None);
        assert_eq!(Section::from_key("drive-xy"), None);
    }
}
