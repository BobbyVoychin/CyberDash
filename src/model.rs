// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! What the dashboard shows: sections, their details, the four ready-made modes and the themes.

use crate::ui::canvas::Rgb;
use crate::ui::icons::Icon;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Section {
    Clock,
    Weather,
    Cpu,
    Ram,
    Gpu,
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

    // the clock and the weather have their own
    pub const TIME: u8 = 0;
    pub const DATE: u8 = 1;
    pub const ZONE: u8 = 2;
    pub const THERE: u8 = 3;
    pub const NOW: u8 = 0;
    pub const TOWN: u8 = 1;
    pub const DAYS: u8 = 2;
}

type Names = &'static [(&'static str, &'static str)];

const CLOCK: Names = &[("time", "Time"), ("date", "Date"), ("zone", "Second time zone"), ("there", "Weather there")];
const WEATHER: Names = &[("now", "Now"), ("town", "Town"), ("days", "Next 3 days")];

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
/// Only the adapter that carries the internet traffic has a public address and an internet speed.
const ADAPTER: Names = details!(("speed", "Down and up"), ("name", "Network name"), ("private", "Private IP"), ("link", "Link speed"));

impl Section {
    /// Setting name and label of each detail.
    pub fn details(self) -> Names {
        match self {
            Section::Clock => CLOCK,
            Section::Weather => WEATHER,
            Section::Cpu => CPU,
            Section::Ram => RAM,
            Section::Gpu => GPU,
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
            Section::Weather => "Weather".into(),
            Section::Cpu => "CPU".into(),
            Section::Ram => "RAM".into(),
            Section::Gpu => "GPU".into(),
            Section::Drive(l) | Section::Extra(l) => format!("Drive {l}:"),
            Section::Net => "Network".into(),
            Section::Adapter(_) => "Network adapter".into(),
        }
    }

    pub fn key(self) -> String {
        match self {
            Section::Drive(l) => format!("drive-{}", l.to_ascii_lowercase()),
            Section::Extra(l) => format!("other-drive-{}", l.to_ascii_lowercase()),
            Section::Adapter(id) => format!("adapter-{id:032x}"),
            Section::Net => "network".into(),
            other => other.title().to_lowercase(),
        }
    }

    pub fn from_key(key: &str) -> Option<Section> {
        let letter = |rest: &str| match rest.as_bytes() {
            [l] if l.is_ascii_alphabetic() => Some(l.to_ascii_uppercase() as char),
            _ => None,
        };
        if let Some(rest) = key.strip_prefix("drive-") {
            return letter(rest).map(Section::Drive);
        }
        if let Some(rest) = key.strip_prefix("other-drive-") {
            return letter(rest).map(Section::Extra);
        }
        if let Some(rest) = key.strip_prefix("adapter-") {
            return u128::from_str_radix(rest, 16).ok().map(Section::Adapter);
        }
        [Section::Clock, Section::Weather, Section::Cpu, Section::Ram, Section::Gpu, Section::Net].into_iter().find(|s| s.key() == key)
    }

    pub fn icon(self) -> Icon {
        match self {
            Section::Clock => Icon::Clock,
            Section::Weather => Icon::Cloud,
            Section::Cpu => Icon::Cpu,
            Section::Ram => Icon::Ram,
            Section::Gpu => Icon::Gpu,
            Section::Drive(_) | Section::Extra(_) => Icon::Drive,
            Section::Net | Section::Adapter(_) => Icon::Net,
        }
    }

    pub fn is_hardware(self) -> bool {
        !matches!(self, Section::Clock | Section::Weather)
    }

    /// Off until the user switches it on.
    pub fn is_extra(self) -> bool {
        matches!(self, Section::Extra(_) | Section::Adapter(_))
    }

    pub fn is_net(self) -> bool {
        matches!(self, Section::Net | Section::Adapter(_))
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

    /// Details this mode leaves out, one bit each.
    pub fn hides(self, s: Section) -> u16 {
        use part::*;
        let bit = |b: u8| 1u16 << b;
        let second_line = bit(THIRD) | bit(FOURTH);
        // not every section has all of them
        s.all()
            & match (s, self) {
                (Section::Clock, Mode::Noob) => bit(ZONE),
                (Section::Weather, Mode::Noob) => bit(DAYS),
                (Section::Clock | Section::Weather, _) => 0,
                (_, Mode::Noob) => bit(GRAPH) | bit(TEMPERATURE) | bit(FIRST) | bit(SECOND) | second_line,
                (_, Mode::Player) => bit(GRAPH) | second_line,
                (_, Mode::Tryhard) => second_line,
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
        Section::Weather => 0xdfe6f5,
        Section::Cpu => 0xf5a63c,
        Section::Ram => 0xc8d94a,
        Section::Gpu => 0x46dc6e,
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

#[derive(Clone, PartialEq, Debug)]
pub struct Town {
    pub name: String,
    /// Rounded to one decimal, about 10 km.
    pub lat: f32,
    pub lon: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Zone {
    /// City shown on the dashboard.
    pub city: String,
    /// The operating system's own name for the zone.
    pub id: String,
    pub spot: Spot,
}

/// A town to choose for the second time zone, with how far it is from UTC.
pub type Choice = (Zone, String);

impl Zone {
    /// "Plovdiv" of "Plovdiv, Bulgaria"
    pub fn short(&self) -> &str {
        self.city.split(',').next().unwrap_or_default()
    }
}

/// Where the city of the second time zone is, for its weather.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Spot {
    /// Not looked up yet.
    #[default]
    Unknown,
    /// Looked up, and no town that is certainly the one.
    Nowhere,
    /// Rounded like that of a town.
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

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub mode: Mode,
    pub theme: Theme,
    pub custom: BTreeMap<Section, Rgb>,
    pub span: Span,
    /// Percent, within `SIZES`.
    pub size: u16,
    /// The network adapter to show, with its name; nothing to choose by itself.
    pub adapter: Option<(u128, String)>,
    /// For each network, by the number Windows gave it.
    pub internet: BTreeMap<u128, Internet>,
    /// Names of the VPN adapters on the dashboard. Some are gone while the VPN is off, and are
    /// then still shown as disconnected.
    pub vpns: BTreeMap<u128, String>,
    /// The first start asked for the internet speed, and the user answered or skipped it.
    pub asked: bool,
    /// The tinfoil hat: CyberDash sends nothing over the network.
    pub hat: bool,
    /// 0 to 90 percent.
    pub clear: u8,
    pub on_top: bool,
    pub town: Option<Town>,
    pub zone: Option<Zone>,
    pub place: Option<(i32, i32)>,
    pub shown: BTreeMap<Section, Shown>,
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
            internet: BTreeMap::new(),
            vpns: BTreeMap::new(),
            asked: false,
            hat: false,
            clear: 15,
            on_top: false,
            town: None,
            zone: None,
            place: None,
            shown: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// A section not seen before, such as a new drive, starts as the mode has it.
    pub fn section(&self, s: Section) -> Shown {
        self.shown.get(&s).copied().unwrap_or(Shown { off: s.is_extra(), hidden: self.mode.hides(s) })
    }

    /// The section is on and has something left in it.
    pub fn has(&self, s: Section) -> bool {
        let v = self.section(s);
        !v.off && !Self::is_empty(s, v.hidden)
    }

    /// The weather of the second time zone is nothing without that zone.
    fn is_empty(s: Section, hidden: u16) -> bool {
        let extra = if s == Section::Clock { 1 << part::THERE } else { 0 };
        (hidden | extra) & s.all() == s.all()
    }

    pub fn has_detail(&self, s: Section, detail: u8) -> bool {
        self.section(s).hidden & 1 << detail == 0
    }

    /// Left out by the tinfoil hat, whatever is ticked: what comes from the internet, and the
    /// last line of a network.
    pub fn is_blocked(&self, s: Section, detail: u8) -> bool {
        self.hat && (s == Section::Weather || (s, detail) == (Section::Clock, part::THERE) || s.is_net() && matches!(detail, part::THIRD | part::FOURTH))
    }

    /// Section and detail are both visible.
    pub fn shows(&self, s: Section, detail: u8) -> bool {
        let alone = (s, detail) != (Section::Clock, part::THERE) || self.has_detail(s, part::ZONE);
        self.has(s) && self.has_detail(s, detail) && alone && !self.is_blocked(s, detail)
    }

    /// A town is only looked for while the weather is on.
    pub fn shows_town_box(&self) -> bool {
        !self.hat && self.has(Section::Weather)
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
                v.hidden = self.mode.hides(s);
            }
        }
        self.shown.insert(s, v);
    }

    pub fn toggle_detail(&mut self, s: Section, detail: u8) {
        let mut v = self.section(s);
        v.hidden ^= 1 << detail;
        self.shown.insert(s, v);
    }

    /// Sections switched off as a whole stay off.
    pub fn set_mode(&mut self, mode: Mode, sections: &[Section]) {
        let mut all: Vec<Section> = sections.to_vec();
        all.extend(self.shown.keys());
        for s in all {
            let off = self.section(s).off;
            // an extra that is off is not kept in the settings
            if !(off && s.is_extra()) {
                self.shown.insert(s, Shown { off, hidden: mode.hides(s) });
            }
        }
        self.shown.retain(|s, v| !(v.off && s.is_extra()));
        self.mode = mode;
    }

    /// The mode the ticked details match, or nothing for the user's own mix.
    pub fn matching_mode(&self, sections: &[Section]) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| {
            // an extra that is off says nothing about the mode
            sections.iter().filter(|s| !s.is_extra() || self.has(**s)).all(|&s| (self.section(s).hidden ^ m.hides(s)) & s.all() == 0)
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
        self.vpns.extend(seen.filter(|v| !v.1.is_empty()).map(|(id, name)| (id, name.to_string())));
        let shown = &self.shown;
        self.vpns.retain(|id, _| shown.get(&Section::Adapter(*id)).is_some_and(|v| !v.off));
        self.vpns != before
    }

    /// Anything on the internet that is allowed right now.
    pub fn wants_weather(&self) -> bool {
        !self.hat && self.has(Section::Weather) && self.town.is_some()
    }
    /// The second time zone, when its weather is shown. Without a town for the weather nothing is
    /// asked for the zone either, so adding a time zone alone never goes online.
    pub fn zone_with_weather(&self) -> Option<&Zone> {
        self.zone.as_ref().filter(|_| self.wants_weather() && self.shows(Section::Clock, part::THERE))
    }

    /// Keeps where the city of the second time zone is. True when that is new.
    pub fn place_zone(&mut self, found: Option<&Zone>) -> bool {
        let (Some(z), Some(found)) = (&mut self.zone, found) else { return false };
        let new = z.spot == Spot::Unknown && found.spot != Spot::Unknown && (&z.id, &z.city) == (&found.id, &found.city);
        if new {
            z.spot = found.spot;
        }
        new
    }

    pub fn wants_public_ip(&self) -> bool {
        self.shows(Section::Net, part::FOURTH)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Section; 8] =
        [Section::Clock, Section::Weather, Section::Cpu, Section::Ram, Section::Gpu, Section::Drive('C'), Section::Drive('D'), Section::Net];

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
        assert_eq!(Section::Adapter(7).details().len(), 8, "no public address of its own");
        s.toggle_section(Section::Adapter(7));
        for (mode, count) in [(Mode::Noob, 4), (Mode::Player, 6), (Mode::Tryhard, 7), (Mode::Nightmare, 8)] {
            s.set_mode(mode, &all);
            assert_eq!(s.count(Section::Adapter(7)), count, "link speed only in Nightmare, {mode:?}");
        }
        s.set_mode(Mode::Noob, &all);
        assert_eq!(s.count(Section::Extra('G')), 4);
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
        let s = Settings::default();
        assert!(!s.wants_weather() && !s.wants_public_ip());
    }

    #[test]
    fn with_a_tinfoil_hat_nothing_wants_the_internet() {
        let mut s = Settings { town: Town::new("Sofia", 42.7, 23.3), ..Default::default() };
        s.set_mode(Mode::Nightmare, &ALL);
        let before = s.clone();
        assert!(s.wants_weather() && s.wants_public_ip());
        s.hat = true;
        for mode in Mode::ALL {
            let mut s = s.clone();
            s.set_mode(mode, &ALL);
            s.toggle_section(Section::Adapter(7));
            assert!(!s.wants_weather() && !s.wants_public_ip(), "{mode:?}");
            assert_eq!(s.count(Section::Weather), 0);
            for net in [Section::Net, Section::Adapter(7)] {
                assert!(!s.shows(net, part::THIRD) && !s.shows(net, part::FOURTH), "{mode:?}");
            }
        }
        assert_eq!(s.matching_mode(&ALL), Some(Mode::Nightmare), "the mode stays");
        assert_eq!(s.count(Section::Net), 7);
        s.hat = false;
        assert_eq!(s, before, "and everything comes back");
    }

    #[test]
    fn the_weather_of_the_zone_needs_the_zone_and_the_weather() {
        let zone = Zone { id: "FLE Standard Time".into(), city: "Sofia".into(), spot: Spot::Unknown };
        let on = Settings { town: Town::new("London", 51.5, -0.1), zone: Some(zone.clone()), ..Default::default() };
        assert_eq!(on.zone_with_weather(), Some(&zone));
        let off = |change: &dyn Fn(&mut Settings)| {
            let mut s = on.clone();
            change(&mut s);
            s.zone_with_weather().is_none()
        };
        assert!(off(&|s| s.town = None), "adding a time zone alone never goes online");
        assert!(off(&|s| s.hat = true));
        assert!(off(&|s| s.toggle_section(Section::Weather)));
        assert!(off(&|s| s.toggle_section(Section::Clock)));
        assert!(off(&|s| s.toggle_detail(Section::Clock, part::ZONE)));
        assert!(off(&|s| s.toggle_detail(Section::Clock, part::THERE)));
        assert!(off(&|s| s.set_mode(Mode::Noob, &ALL)));
        // the clock is empty without its own three
        let mut s = on.clone();
        [part::TIME, part::DATE, part::ZONE].iter().for_each(|d| s.toggle_detail(Section::Clock, *d));
        assert!(!s.has(Section::Clock) && s.count(Section::Clock) == 0);
        s.toggle_section(Section::Clock);
        assert_eq!(s.count(Section::Clock), 4, "everything back");
    }

    #[test]
    fn only_the_zone_that_was_looked_up_is_placed() {
        let zone = |city: &str, spot| Zone { id: "FLE Standard Time".into(), city: city.into(), spot };
        let mut s = Settings { zone: Some(zone("Sofia", Spot::Unknown)), ..Default::default() };
        assert!(!s.place_zone(None) && !s.place_zone(Some(&zone("Riga", Spot::At(56.9, 24.1)))), "changed in the meantime");
        assert!(s.place_zone(Some(&zone("Sofia", Spot::At(42.7, 23.3)))));
        assert!(!s.place_zone(Some(&zone("Sofia", Spot::Nowhere))), "once is enough");
        assert_eq!(s.zone.unwrap().spot, Spot::At(42.7, 23.3));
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
        for s in ALL.into_iter().chain([Section::Extra('G'), Section::Adapter(u128::MAX - 5)]) {
            assert_eq!(Section::from_key(&s.key()), Some(s));
        }
        assert_eq!(Section::from_key("adapter-hello"), None);
        assert_eq!(Section::from_key("drive-"), None);
        assert_eq!(Section::from_key("drive-xy"), None);
    }
}
