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
    /// A built-in drive and its letter.
    Drive(char),
    Net,
}

/// Details of the hardware sections. The number is the place in the list of nine.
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

    // the clock and the weather have three each
    pub const TIME: u8 = 0;
    pub const DATE: u8 = 1;
    pub const ZONE: u8 = 2;
    pub const NOW: u8 = 0;
    pub const TOWN: u8 = 1;
    pub const DAYS: u8 = 2;
}

const PUBLIC_IP: u16 = 1 << part::FOURTH;

type Names = &'static [(&'static str, &'static str)];

const CLOCK: Names = &[("time", "Time"), ("date", "Date"), ("zone", "Second time zone")];
const WEATHER: Names = &[("now", "Now"), ("town", "Town"), ("days", "Next 3 days")];

macro_rules! nine {
    ($a:expr, $b:expr, $c:expr, $d:expr, $e:expr) => {
        &[("icon", "Icon"), ("number", "Main number"), ("bar", "Bar"), $a, ("graph", "History graph"), $b, $c, $d, $e]
    };
}

const CPU: Names = nine!(("speed", "Speed"), ("temp", "Temperature"), ("top", "Top app"), ("cores", "Number of cores"), ("busiest", "Busiest core"));
const RAM: Names = nine!(("used", "Amount used"), ("free", "Free RAM"), ("top", "Top app"), ("type", "Type and speed"), ("slots", "Slots used"));
const GPU: Names = nine!(("memory", "Memory used"), ("temp", "Temperature"), ("top", "Top app"), ("name", "Card name"), ("speed", "Speed"));
const DRIVE: Names = nine!(("speed", "Read and write"), ("temp", "Temperature"), ("full", "Space used"), ("free", "Free space"), ("size", "Total space"));
const NET: Names = nine!(("speed", "Down and up"), ("name", "Network name"), ("link", "Link speed"), ("private", "Private IP"), ("public", "Public IP"));

impl Section {
    /// Setting name and label of each detail.
    pub fn details(self) -> Names {
        match self {
            Section::Clock => CLOCK,
            Section::Weather => WEATHER,
            Section::Cpu => CPU,
            Section::Ram => RAM,
            Section::Gpu => GPU,
            Section::Drive(_) => DRIVE,
            Section::Net => NET,
        }
    }

    pub fn title(self) -> String {
        match self {
            Section::Clock => "Clock".into(),
            Section::Weather => "Weather".into(),
            Section::Cpu => "CPU".into(),
            Section::Ram => "RAM".into(),
            Section::Gpu => "GPU".into(),
            Section::Drive(l) => format!("Drive {l}:"),
            Section::Net => "Network".into(),
        }
    }

    pub fn key(self) -> String {
        match self {
            Section::Drive(l) => format!("drive-{}", l.to_ascii_lowercase()),
            Section::Net => "network".into(),
            other => other.title().to_lowercase(),
        }
    }

    pub fn from_key(key: &str) -> Option<Section> {
        if let Some(letter) = key.strip_prefix("drive-") {
            let mut c = letter.chars();
            return match (c.next(), c.next()) {
                (Some(l), None) if l.is_ascii_alphabetic() => Some(Section::Drive(l.to_ascii_uppercase())),
                _ => None,
            };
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
            Section::Drive(_) => Icon::Drive,
            Section::Net => Icon::Net,
        }
    }

    pub fn is_hardware(self) -> bool {
        !matches!(self, Section::Clock | Section::Weather)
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
        ["Just the basics", "Adds temperatures, top apps and space used", "Adds history graphs", "Shows everything"][self as usize]
    }
    pub fn icon(self) -> Icon {
        [Icon::Noob, Icon::Player, Icon::Tryhard, Icon::Nightmare][self as usize]
    }

    /// Details this mode leaves out, one bit each.
    pub fn hides(self, s: Section) -> u16 {
        use part::*;
        let bit = |b: u8| 1u16 << b;
        let second_line = bit(THIRD) | bit(FOURTH);
        let mask = match (s, self) {
            (Section::Clock, Mode::Noob) => bit(ZONE),
            (Section::Weather, Mode::Noob) => bit(DAYS),
            (Section::Clock | Section::Weather, _) => 0,
            (_, Mode::Noob) => bit(GRAPH) | bit(FIRST) | bit(SECOND) | second_line,
            (_, Mode::Player) => bit(GRAPH) | second_line,
            (_, Mode::Tryhard) => second_line,
            (_, Mode::Nightmare) => 0,
        };
        // the public IP needs the internet, so no mode switches it on by itself
        if s == Section::Net { mask | PUBLIC_IP } else { mask }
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
        Section::Drive(l) => [0x42c6eb, 0xa084ff, 0x5ff0b4, 0x5a9bff][(l as usize).wrapping_sub('C' as usize) % 4],
        Section::Net => 0xf264cc,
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
    pub fn short(self) -> &'static str {
        ["1 min", "30 min", "1 hour", "2 hours"][self as usize]
    }
    pub fn long(self) -> &'static str {
        ["1 minute", "30 minutes", "1 hour", "2 hours"][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Medium, Size::Large];
    pub fn title(self) -> &'static str {
        ["Small", "Medium", "Large"][self as usize]
    }
    pub fn scale(self) -> f32 {
        [0.85, 1.0, 1.2][self as usize]
    }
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
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub mode: Mode,
    pub theme: Theme,
    pub custom: BTreeMap<Section, Rgb>,
    pub span: Span,
    pub size: Size,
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
            size: Size::Medium,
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
        self.shown.get(&s).copied().unwrap_or(Shown { off: false, hidden: self.mode.hides(s) })
    }

    /// The section is on and has something left in it.
    pub fn has(&self, s: Section) -> bool {
        let v = self.section(s);
        !v.off && v.hidden & s.all() != s.all()
    }

    pub fn has_detail(&self, s: Section, detail: u8) -> bool {
        self.section(s).hidden & 1 << detail == 0
    }

    /// Section and detail are both visible.
    pub fn shows(&self, s: Section, detail: u8) -> bool {
        self.has(s) && self.has_detail(s, detail)
    }

    pub fn count(&self, s: Section) -> usize {
        if self.has(s) { s.details().len() - (self.section(s).hidden & s.all()).count_ones() as usize } else { 0 }
    }

    pub fn toggle_section(&mut self, s: Section) {
        let mut v = self.section(s);
        if self.has(s) {
            v.off = true;
        } else {
            v.off = false;
            if v.hidden & s.all() == s.all() {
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
        let keep_public = mode == Mode::Nightmare && self.has_detail(Section::Net, part::FOURTH);
        let mut all: Vec<Section> = sections.to_vec();
        all.extend(self.shown.keys());
        for s in all {
            let off = self.section(s).off;
            let mut hidden = mode.hides(s);
            if s == Section::Net && keep_public {
                hidden &= !PUBLIC_IP;
            }
            self.shown.insert(s, Shown { off, hidden });
        }
        self.mode = mode;
    }

    /// The mode the ticked details match, or nothing for the user's own mix.
    pub fn matching_mode(&self, sections: &[Section]) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| {
            sections.iter().all(|&s| {
                let ignore = if s == Section::Net { PUBLIC_IP } else { 0 };
                (self.section(s).hidden ^ m.hides(s)) & s.all() & !ignore == 0
            })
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
        self.custom.get(&s).copied().unwrap_or(spectrum(s))
    }

    /// Colour of a section at this level of use.
    pub fn level(&self, s: Section, percent: f32) -> Rgb {
        match (percent.round() as i32, self.theme) {
            (90.., _) => HOT,
            (70.., Theme::Gold) if s != Section::Net => Rgb(0xff8a3d),
            (70.., Theme::Matrix) if s != Section::Net => Rgb(0xffd23f),
            _ => self.colour(s),
        }
    }

    /// Custom starts from the colours in use, and is remembered after that.
    pub fn set_theme(&mut self, theme: Theme, sections: &[Section]) {
        if theme == Theme::Custom && self.custom.is_empty() {
            for &s in sections.iter().filter(|s| s.is_hardware()) {
                self.custom.insert(s, self.colour(s));
            }
        }
        self.theme = theme;
    }

    /// Anything on the internet that is allowed right now.
    pub fn wants_weather(&self) -> bool {
        self.has(Section::Weather) && self.town.is_some()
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
    fn each_mode_shows_the_planned_number_of_details() {
        let mut s = Settings::default();
        for (mode, cpu, net) in [(Mode::Noob, 4, 4), (Mode::Player, 6, 6), (Mode::Tryhard, 7, 7), (Mode::Nightmare, 9, 8)] {
            s.set_mode(mode, &ALL);
            assert_eq!((s.count(Section::Cpu), s.count(Section::Net)), (cpu, net), "{mode:?}");
            assert_eq!(s.matching_mode(&ALL), Some(mode));
        }
    }

    #[test]
    fn no_mode_switches_the_public_ip_on() {
        let mut s = Settings::default();
        for mode in Mode::ALL {
            s.set_mode(mode, &ALL);
            assert!(!s.wants_public_ip(), "{mode:?}");
        }
        s.toggle_detail(Section::Net, part::FOURTH);
        assert!(s.wants_public_ip());
        s.set_mode(Mode::Nightmare, &ALL);
        assert!(s.wants_public_ip(), "Nightmare keeps it when the user ticked it");
        s.set_mode(Mode::Player, &ALL);
        assert!(!s.wants_public_ip());
    }

    #[test]
    fn a_section_with_nothing_left_comes_back_as_the_mode_has_it() {
        let mut s = Settings::default();
        for d in 0..9 {
            if s.has_detail(Section::Cpu, d) {
                s.toggle_detail(Section::Cpu, d);
            }
        }
        assert!(!s.has(Section::Cpu));
        s.toggle_section(Section::Cpu);
        assert_eq!(s.count(Section::Cpu), 6);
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
    fn section_names_survive_a_round_trip() {
        for s in ALL {
            assert_eq!(Section::from_key(&s.key()), Some(s));
        }
        assert_eq!(Section::from_key("drive-"), None);
        assert_eq!(Section::from_key("drive-xy"), None);
    }
}
