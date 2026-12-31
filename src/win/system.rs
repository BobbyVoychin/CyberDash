// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Small jobs that ask Windows itself: folders, time zones, starting with the computer, the clipboard.

use crate::cities::with_country;
use crate::model::{Choice, Section, Settings, Spot, Town};
use crate::readings::{Clock, ShortDate, Time, utc};
use crate::win::store;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Time::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, s, w};

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let folder = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        folder.map(PathBuf::from)
    }
}

pub fn settings_path() -> Option<PathBuf> {
    let usual = known_folder(&FOLDERID_RoamingAppData)?.join("CyberDash").join("settings.txt");
    match store::package() {
        Some(package) => Some(store::settings_file(usual, package, &known_folder(&FOLDERID_LocalAppData)?)),
        None => Some(usual),
    }
}

/// One spelling for each file: the whole path, without shortcuts in it. The file itself need not
/// be there yet.
pub fn full_path(file: &Path) -> PathBuf {
    let whole = std::path::absolute(file).unwrap_or_else(|_| file.into());
    let (Some(folder), Some(name)) = (whole.parent(), whole.file_name()) else { return whole };
    let Ok(folder) = folder.canonicalize() else { return whole };
    // Windows answers in a form that not every program understands
    let folder = folder.to_string_lossy();
    let folder = match folder.strip_prefix(r"\\?\UNC\") {
        Some(server) => format!(r"\\{server}"),
        None => folder.strip_prefix(r"\\?\").unwrap_or(&folder).to_string(),
    };
    Path::new(&folder).join(name)
}

/// A number that stands for this file, however it is written.
pub fn file_id(file: &Path) -> u64 {
    let name = full_path(file).to_string_lossy().to_lowercase();
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |id, b| (id ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

fn text(v: &[u16]) -> String {
    String::from_utf16_lossy(&v[..v.iter().position(|c| *c == 0).unwrap_or(v.len())])
}

/// One of Windows' regional settings, with the user's own changes. No name means the user's language.
fn regional(locale: PCWSTR, what: u32) -> String {
    let mut out = [0u16; 128];
    unsafe { GetLocaleInfoEx(locale, what, Some(&mut out)) };
    text(&out)
}

/// Marks for the writing direction are not letters, and a thin space is a space.
fn plain(v: &[u16]) -> String {
    text(v).chars().filter(|c| !matches!(c, '\u{200e}' | '\u{200f}')).map(|c| if matches!(c, '\u{a0}' | '\u{202f}') { ' ' } else { c }).collect()
}

/// The time as the clock on the taskbar writes it.
fn write_time(locale: PCWSTR, at: &SYSTEMTIME) -> Time {
    let format = HSTRING::from(regional(locale, LOCALE_SSHORTTIME));
    let mut out = [0u16; 96];
    unsafe { GetTimeFormatEx(locale, TIME_FORMAT_FLAGS(0), Some(at), &format, Some(&mut out)) };
    Time::new(&plain(&out), &regional(locale, if at.wHour < 12 { LOCALE_S1159 } else { LOCALE_S2359 }))
}

fn date_as(locale: PCWSTR, at: &SYSTEMTIME, flags: ENUM_DATE_FORMATS_FLAGS, format: PCWSTR) -> String {
    let mut out = [0u16; 128];
    unsafe { GetDateFormatEx(locale, flags, Some(at), format, Some(&mut out), None) };
    plain(&out)
}

/// The long date, and the day of the week.
fn write_date(locale: PCWSTR, at: &SYSTEMTIME) -> (String, String) {
    (date_as(locale, at, DATE_LONGDATE, PCWSTR::null()), date_as(locale, at, ENUM_DATE_FORMATS_FLAGS(0), w!("dddd")))
}

/// The day of the week, the day and the month, without the year. Order and commas are those of the region.
fn write_short_date(locale: PCWSTR, at: &SYSTEMTIME) -> ShortDate {
    let write = |format: &str| date_as(locale, at, ENUM_DATE_FORMATS_FLAGS(0), PCWSTR(HSTRING::from(format).as_ptr()));
    let mut weekday = write("ddd");
    let day = regional(locale, LOCALE_SMONTHDAY);
    // where an ending is joined to the month, only the whole month reads well
    let day = if day.contains("MMMM'") { day } else { day.replace("MMMM", "MMM") };
    let east = day.contains(['月', '월']);
    // Swedish says "den 30 december", but "ons 30 dec"
    let mut day = write(day.trim_start_matches("'den '"));
    let long = regional(locale, LOCALE_SLONGDATE);
    let (before, after) = long.split_once("dddd").unwrap_or_default();
    let weekday_last = east || before.contains('M');
    if weekday_last && before.trim_end().ends_with(',') {
        day.push(',');
    } else if !weekday_last && after.starts_with(',') {
        weekday.push(',');
    }
    // "12月30日 (水)"
    if east && weekday.chars().count() == 1 {
        weekday = format!("({weekday})");
    }
    ShortDate { weekday, day, weekday_last }
}

/// The user's own language and region.
const USER: PCWSTR = PCWSTR::null();

fn time_zones() -> impl Iterator<Item = DYNAMIC_TIME_ZONE_INFORMATION> {
    (0..1000).map_while(|i| {
        let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
        (unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } == 0).then_some(z)
    })
}

/// The time in a zone, or on this PC.
fn local(zone: Option<&DYNAMIC_TIME_ZONE_INFORMATION>, utc: &SYSTEMTIME) -> Option<SYSTEMTIME> {
    let mut there = SYSTEMTIME::default();
    unsafe { SystemTimeToTzSpecificLocalTimeEx(zone.map(|z| z as *const _), utc, &mut there) }.ok()?;
    Some(there)
}

/// Counted from long ago, only to tell how far two times are apart.
fn minutes(at: &SYSTEMTIME) -> i32 {
    let mut t = FILETIME::default();
    _ = unsafe { SystemTimeToFileTime(at, &mut t) };
    (((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) / 600_000_000) as i32
}

/// How many minutes a zone is ahead of UTC right now, as Windows has it.
pub fn ahead_of_utc(id: &str) -> Option<i32> {
    ahead(&time_zones().find(|z| text(&z.TimeZoneKeyName) == id)?)
}

fn ahead(zone: &DYNAMIC_TIME_ZONE_INFORMATION) -> Option<i32> {
    let utc = unsafe { GetSystemTime() };
    Some(minutes(&local(Some(zone), &utc)?) - minutes(&utc))
}

/// Tells the time in the zones of the two clocks. Summer time comes from Windows.
#[derive(Default)]
pub struct Clocks([(String, Option<DYNAMIC_TIME_ZONE_INFORMATION>); 2]);

/// The two clocks, in the order of their readings.
pub const CLOCKS: [Section; 2] = [Section::Clock, Section::Second];

impl Clocks {
    pub fn of(&mut self, s: &Settings) -> Clock {
        self.read(CLOCKS.map(|c| s.town(c).map(|t| t.zone.as_str())))
    }

    /// The first clock has the time of the PC without a zone, or when Windows does not know it.
    pub fn read(&mut self, zones: [Option<&str>; 2]) -> Clock {
        for ((id, zone), want) in self.0.iter_mut().zip(zones) {
            if id != want.unwrap_or_default() {
                *id = want.unwrap_or_default().to_string();
                *zone = time_zones().find(|z| text(&z.TimeZoneKeyName) == *id);
            }
        }
        let utc = unsafe { GetSystemTime() };
        let [first, second] = [0, 1].map(|i| self.0[i].1.as_ref().and_then(|z| local(Some(z), &utc)));
        let now = first.or_else(|| local(None, &utc)).unwrap_or_else(|| unsafe { GetLocalTime() });
        let from_utc = [Some(now), second].map(|t| t.map_or(0, |t| minutes(&t) - minutes(&utc)));
        let second = second.map(|t| write_time(USER, &t));
        let (date, weekday) = write_date(USER, &now);
        let short = write_short_date(USER, &now);
        // Windows starts its list with Monday
        let days = std::array::from_fn(|i| regional(USER, LOCALE_SABBREVDAYNAME1 + (i as u32 + 6) % 7));
        // 1 is the American way of measuring
        let fahrenheit = regional(USER, LOCALE_IMEASURE) == "1";
        Clock { time: write_time(USER, &now), date, weekday, short, second, from_utc, days, fahrenheit }
    }
}

/// The languages the PC is used with, such as "bg": of the keyboard in use now, then of all
/// keyboards, then of Windows itself. They stay on this PC.
pub fn languages() -> Vec<String> {
    let mut all = Vec::new();
    unsafe {
        let mut keyboards = [HKL::default(); 32];
        let n = GetKeyboardLayoutList(Some(&mut keyboards)).clamp(0, 32) as usize;
        let ids = [GetKeyboardLayout(0)].into_iter().chain(keyboards[..n].iter().copied()).map(|k| k.0 as u32 & 0xffff);
        for id in ids.chain([GetUserDefaultUILanguage() as u32]) {
            let mut name = [0u16; 85];
            LCIDToLocaleName(id, Some(&mut name), 0);
            let name = text(&name);
            let short = name.split('-').next().unwrap_or_default().to_string();
            if !short.is_empty() && !all.contains(&short) {
                all.push(short);
            }
        }
    }
    all
}

/// Every city Windows names in its list of time zones, plus a few big ones it leaves out.
/// Each with how far it is from UTC.
pub fn cities() -> Vec<Choice> {
    let mut all: Vec<Choice> = Vec::new();
    for z in time_zones() {
        let id = text(&z.TimeZoneKeyName);
        // "(UTC+02:00) Helsinki, Kyiv, Riga, Sofia", in the language of the PC
        let mut shown = [0u16; 256];
        let mut size = size_of_val(&shown) as u32;
        let key = HSTRING::from(format!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Time Zones\\{id}"));
        let read = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &key, w!("Display"), RRF_RT_REG_SZ, None, Some(shown.as_mut_ptr() as _), Some(&mut size)) };
        if read != ERROR_SUCCESS {
            continue;
        }
        let shown = text(&shown);
        let from = utc(ahead(&z).unwrap_or_default());
        let new = |c: &str| (Town { name: with_country(c, &id), zone: id.clone(), spot: Spot::Unknown }, from.clone());
        let names = shown.split_once(") ").map_or(shown.as_str(), |p| p.1);
        all.extend(names.split(',').map(str::trim).filter(|c| !c.is_empty()).map(new));
        let more: &[&str] = match id.as_str() {
            "Eastern Standard Time" => &["New York", "Toronto", "Miami", "Boston"],
            "Central Standard Time" => &["Chicago", "Dallas", "Houston"],
            "Mountain Standard Time" => &["Denver"],
            "Pacific Standard Time" => &["Los Angeles", "San Francisco", "Seattle"],
            "British Columbia Standard Time" => &["Vancouver"],
            "Alberta Standard Time" => &["Calgary", "Edmonton"],
            "Manitoba Standard Time" => &["Winnipeg"],
            "Arabian Standard Time" => &["Dubai"],
            "India Standard Time" => &["Delhi", "Bangalore"],
            "China Standard Time" => &["Shanghai"],
            "GMT Standard Time" => &["Manchester"],
            "W. Europe Standard Time" => &["Zurich", "Frankfurt", "Munich"],
            "Romance Standard Time" => &["Barcelona", "Lyon"],
            _ => &[],
        };
        all.extend(more.iter().filter(|c| !names.contains(**c)).map(|c| new(c)));
    }
    all.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    all.dedup();
    all
}

/// Zones that changed their time, where the library of Windows still gives the name of the old one.
/// Run `cargo test towns_have_the_right_time -- --ignored` to see whether they still hold.
pub const MOVED: [(&str, &str); 13] = [
    ("America/Chihuahua", "Central Standard Time (Mexico)"),
    ("America/Ciudad_Juarez", "Mountain Standard Time"),
    ("America/Coyhaique", "Magallanes Standard Time"),
    ("America/Edmonton", "Alberta Standard Time"),
    ("America/Inuvik", "Alberta Standard Time"),
    ("America/Ojinaga", "Central Standard Time"),
    ("America/Scoresbysund", "Greenland Standard Time"),
    ("America/Vancouver", "British Columbia Standard Time"),
    ("America/Winnipeg", "Manitoba Standard Time"),
    ("Antarctica/Casey", "W. Australia Standard Time"),
    ("Antarctica/Vostok", "West Asia Standard Time"),
    ("Asia/Almaty", "Qyzylorda Standard Time"),
    ("Asia/Qostanay", "Qyzylorda Standard Time"),
];

/// Whether "Europe/Sofia", as the rest of the world calls it, is what Windows calls "FLE Standard Time".
pub fn is_same_zone(world: &str, id: &str) -> bool {
    zone_of(world).is_some_and(|z| z == id)
}

/// What Windows calls "Europe/Sofia": "FLE Standard Time".
/// The library of Windows that knows is large, so it is only there while it is asked.
pub fn zone_of(world: &str) -> Option<String> {
    let world = crate::weather::official(world);
    // a PC without the latest updates may not have the new one
    let has = |id: &str| time_zones().any(|z| text(&z.TimeZoneKeyName) == id);
    if let Some((_, id)) = MOVED.iter().find(|(w, id)| *w == world && has(id)) {
        return Some(id.to_string());
    }
    type Ask = unsafe extern "C" fn(*const u16, i32, *mut u16, i32, *mut i32) -> i32;
    unsafe {
        let Ok(library) = LoadLibraryExW(w!("icu.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return None };
        let id = GetProcAddress(library, s!("ucal_getWindowsTimeZoneID")).and_then(|f| {
            let ask: Ask = std::mem::transmute(f);
            let (mut name, mut error) = ([0u16; 128], 0);
            let n = ask(HSTRING::from(world).as_ptr(), -1, name.as_mut_ptr(), name.len() as i32, &mut error);
            (error <= 0 && n > 0).then(|| text(&name)).filter(|id| has(id))
        });
        _ = FreeLibrary(library);
        id
    }
}

/// Cities that match the typed text, best first.
pub fn find_cities(all: &[Choice], typed: &str) -> Vec<Choice> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let starts = |z: &&Choice| z.0.name.to_lowercase().starts_with(&typed);
    let holds = |z: &&Choice| !starts(z) && z.0.short().to_lowercase().contains(&typed);
    all.iter().filter(starts).chain(all.iter().filter(holds)).take(5).cloned().collect()
}

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Where Task Manager notes that the user switched a start-up app off.
const APPROVED: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const NAME: PCWSTR = w!("CyberDash");

pub fn starts_with_computer() -> bool {
    if store::package().is_some() {
        return store::starts_with_computer();
    }
    unsafe {
        let mut command = [0u16; 1024];
        let mut size = size_of_val(&command) as u32;
        let set = RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, Some(command.as_mut_ptr() as _), Some(&mut size)) == ERROR_SUCCESS;
        // an entry for a copy that was moved or replaced would start nothing
        let ours = own_command().is_some_and(|c| c.eq_ignore_ascii_case(&text(&command)));
        let mut state = [0u8; 12];
        let mut size = 12;
        let noted = RegGetValueW(HKEY_CURRENT_USER, APPROVED, NAME, RRF_RT_REG_BINARY, None, Some(state.as_mut_ptr() as _), Some(&mut size));
        set && ours && !(noted == ERROR_SUCCESS && state[0] & 1 == 1)
    }
}

/// The settings file this copy was started with, when it is not the usual one.
pub static OWN_SETTINGS: OnceLock<PathBuf> = OnceLock::new();

/// What Windows has to start.
fn own_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(command(&exe, OWN_SETTINGS.get().map(PathBuf::as_path)))
}

fn command(exe: &Path, settings: Option<&Path>) -> String {
    let settings = settings.map_or(String::new(), |s| format!(" --settings \"{}\"", s.display()));
    format!("\"{}\"{settings}", exe.display())
}

/// For this user only, so no admin rights are needed. Returns whether it worked.
pub fn start_with_computer(on: bool) -> bool {
    if store::package().is_some() {
        let done = store::start_with_computer(on);
        if on && !done {
            // switched off in Task Manager or Windows Settings: only the user can undo that
            open("ms-settings:startupapps");
        }
        return done;
    }
    unsafe {
        if !on {
            return matches!(RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME), ERROR_SUCCESS | ERROR_FILE_NOT_FOUND);
        }
        // Windows starts nothing longer than this
        let Some(command) = own_command().filter(|c| c.encode_utf16().count() <= 260) else { return false };
        let command: Vec<u16> = command.encode_utf16().chain([0]).collect();
        _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, NAME);
        RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(command.as_ptr() as _), command.len() as u32 * 2) == ERROR_SUCCESS
    }
}

/// "Windows 11 Pro 26H2, 64-bit"
pub fn windows_name() -> String {
    const KEY: PCWSTR = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let read = |name: PCWSTR| unsafe {
        let mut v = [0u16; 128];
        let mut size = size_of_val(&v) as u32;
        let ok = RegGetValueW(HKEY_LOCAL_MACHINE, KEY, name, RRF_RT_REG_SZ, None, Some(v.as_mut_ptr() as _), Some(&mut size)) == ERROR_SUCCESS;
        if ok { text(&v) } else { String::new() }
    };
    let build: u32 = read(w!("CurrentBuildNumber")).parse().unwrap_or(0);
    let mut name = read(w!("ProductName"));
    if build >= 22000 {
        // Windows 11 still calls itself Windows 10 here
        name = name.replace("Windows 10", "Windows 11");
    }
    format!("{name} {}, 64-bit", read(w!("DisplayVersion"))).replace(" ,", ",")
}

/// Opens one of our own pages. The address is written in the program itself, never made from
/// something read or typed.
pub fn open_page(address: &'static str) {
    if address.starts_with("https://") {
        open(address);
    }
}

/// Starts an email in the user's own program.
pub fn write_mail(link: &str) {
    if link.starts_with("mailto:") {
        open(link);
    }
}

/// A file that was installed with the program.
pub fn beside(name: &str) -> Option<PathBuf> {
    std::env::current_exe().ok().map(|p| p.with_file_name(name)).filter(|p| p.is_file())
}

/// Opens the settings file or the licence, and only if it is a text file.
pub fn open_text(file: &Path) {
    if file.is_file() && file.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
        open(&file.to_string_lossy());
    }
}

fn open(what: &str) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL) };
}

const UNICODE_TEXT: u32 = 13;

pub fn copy(what: &str) {
    let text: Vec<u16> = what.encode_utf16().chain([0]).collect();
    unsafe {
        // Windows wants to know whose text it is
        if OpenClipboard(Some(super::dash_window())).is_err() {
            return;
        }
        _ = EmptyClipboard();
        if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2) {
            let to = GlobalLock(memory) as *mut u16;
            if !to.is_null() {
                std::ptr::copy_nonoverlapping(text.as_ptr(), to, text.len());
                _ = GlobalUnlock(memory);
                if SetClipboardData(UNICODE_TEXT, Some(HANDLE(memory.0))).is_err() {
                    _ = GlobalFree(Some(memory));
                }
            }
        }
        _ = CloseClipboard();
    }
}

/// Short text from the clipboard, for the town and colour boxes.
pub fn paste() -> Option<String> {
    unsafe {
        OpenClipboard(None).ok()?;
        let text = GetClipboardData(UNICODE_TEXT).ok().and_then(|h| {
            let memory = HGLOBAL(h.0);
            let from = GlobalLock(memory) as *const u16;
            if from.is_null() {
                return None;
            }
            let most = (GlobalSize(memory) / 2).min(200);
            let all = std::slice::from_raw_parts(from, most);
            let t = self::text(all);
            _ = GlobalUnlock(memory);
            Some(t)
        });
        _ = CloseClipboard();
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_knows_the_time_in_sofia() {
        let all = cities();
        let found = find_cities(&all, "sof");
        assert_eq!(found[0].0.name, "Sofia, Bulgaria");
        let mut c = Clocks::default();
        let both = c.read([Some("GMT Standard Time"), Some(&found[0].0.zone)]);
        let (london, sofia) = (both.time.clone(), both.second.clone().unwrap());
        // both change to summer time on the same day, so it is always two hours
        let minutes = |t: Time| {
            let all: Vec<i32> = t.digits.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
            all[0] * 60 + all[1]
        };
        // with a 12-hour clock the difference can look 12 hours off
        let gap = (minutes(sofia) - minutes(london)).rem_euclid(720);
        assert!((119..=121).contains(&gap), "{gap}");
        assert_eq!(both.from_utc[1] - both.from_utc[0], 120);
        assert_eq!(c.read([Some("Tokyo Standard Time"), Some("India Standard Time")]).from_utc, [540, 330]);
        // without a zone, or with one Windows does not know, the first clock is that of the PC
        let utc = unsafe { GetSystemTime() };
        let pc = super::minutes(&local(None, &utc).unwrap()) - super::minutes(&utc);
        for zone in [None, Some(""), Some("no such zone")] {
            let none = c.read([zone, zone]);
            assert_eq!((none.second, none.from_utc), (None, [pc, 0]));
        }
        let gap = |a: &str, b: &str| ahead_of_utc(a).unwrap() - ahead_of_utc(b).unwrap();
        assert_eq!(gap("FLE Standard Time", "GMT Standard Time"), 120);
        assert_eq!((ahead_of_utc("India Standard Time"), ahead_of_utc("Tokyo Standard Time"), ahead_of_utc("no such zone")), (Some(330), Some(540), None));
        // the date is that of the town, which can be a day ahead
        let [west, east] = ["Dateline Standard Time", "Line Islands Standard Time"].map(|z| c.read([Some(z), None]));
        assert!(west.date != east.date && west.weekday != east.weekday, "26 hours apart");
        for (world, id) in [("Europe/Sofia", "FLE Standard Time"), ("Europe/London", "GMT Standard Time"), ("America/New_York", "Eastern Standard Time")] {
            assert!(is_same_zone(world, id) && !is_same_zone(world, "Tokyo Standard Time"), "{world}");
        }
        assert!(!is_same_zone("", "") && !is_same_zone("No/Where", "FLE Standard Time"));
        assert!(!find_cities(&all, "new york").is_empty());
    }

    #[test]
    fn every_city_of_windows_has_its_country() {
        let all = cities();
        // another language has other names, which stand alone
        if !["Athens", "Cairo", "Warsaw"].iter().all(|c| all.iter().any(|(t, _)| t.short() == *c)) {
            return;
        }
        // countries and islands of their own, and what is no place at all
        let own = [
            "Cabo Verde Is.",
            "Central America",
            "Fiji",
            "Greenland",
            "Guam",
            "Haiti",
            "Hong Kong",
            "International Date Line West",
            "Kuwait",
            "Mid-Atlantic - Old",
            "New Caledonia",
            "Norfolk Island",
            "Saint Pierre and Miquelon",
            "Samoa",
            "Singapore",
            "Solomon Is.",
            "Turks and Caicos",
            "West Central Africa",
        ];
        let is_known = |name: &str| name.contains(',') || own.contains(&name) || name.contains(" Time");
        let missing: Vec<_> = all.iter().map(|(t, _)| t.name.as_str()).filter(|n| !is_known(n)).collect();
        assert!(missing.is_empty(), "add the country of these to src/cities.rs: {missing:?}");
        // the name alone is what is looked up for the weather, as before there were countries
        for (t, _) in &all {
            assert_eq!(with_country(t.short(), &t.zone), t.name);
        }
        let list = |typed: &str| find_cities(&all, typed).into_iter().map(|c| c.0.name).collect::<Vec<_>>();
        assert_eq!(list("London")[0], "London, United Kingdom");
        assert_eq!(list("la paz"), ["La Paz, Bolivia", "La Paz, Mexico"]);
        assert!(list("London, C").is_empty() && list("kingdom").is_empty(), "the country alone finds nothing");
    }

    #[test]
    fn time_and_date_are_written_the_way_of_the_region() {
        let at = SYSTEMTIME { wYear: 2026, wMonth: 9, wDay: 30, wDayOfWeek: 3, wHour: 14, wMinute: 5, ..Default::default() };
        for (locale, time, date, weekday) in [
            (w!("en-US"), "2:05 PM", "Wednesday, September 30, 2026", "Wednesday"),
            (w!("en-GB"), "14:05", "30 September 2026", "Wednesday"),
            (w!("de-DE"), "14:05", "Mittwoch, 30. September 2026", "Mittwoch"),
            (w!("ko-KR"), "오후 2:05", "2026년 9월 30일 수요일", "수요일"),
        ] {
            let (d, day) = write_date(locale, &at);
            // the user may have changed the format of their own language, so only the main parts are compared
            assert_eq!((write_time(locale, &at).text().as_str(), day.as_str()), (time, weekday));
            assert!(d == date || d.contains("2026"), "{d}");
        }
    }

    #[test]
    fn the_short_date_is_written_the_way_of_the_region() {
        let at = SYSTEMTIME { wYear: 2026, wMonth: 12, wDay: 30, wDayOfWeek: 3, ..Default::default() };
        for (locale, first, last) in [
            (w!("en-GB"), "Wed", "30 Dec"),
            (w!("en-US"), "Wed,", "Dec 30"),
            (w!("de-DE"), "Mi,", "30. Dez"),
            (w!("fr-FR"), "mer.", "30 déc."),
            (w!("bg-BG"), "ср", "30 дек"),
            (w!("sv-SE"), "ons", "30 dec"),
            (w!("ja-JP"), "12月30日", "(水)"),
            (w!("ko-KR"), "12월 30일", "(수)"),
            (w!("zh-CN"), "12月30日", "周三"),
            (w!("hu-HU"), "dec. 30.,", "Sze"),
            (w!("tr-TR"), "30 Ara", "Çar"),
        ] {
            let d = write_short_date(locale, &at);
            let (a, b) = if d.weekday_last { (d.day, d.weekday) } else { (d.weekday, d.day) };
            // capitals and points differ between versions of Windows
            let same = |a: &str, b: &str| a.to_lowercase().replace('.', "") == b.to_lowercase().replace('.', "");
            assert!(same(&a, first) && same(&b, last), "{a} {b}");
        }
    }

    #[test]
    fn windows_starts_this_copy_with_its_own_settings() {
        let exe = Path::new(r"C:\Some Folder\CyberDash.exe");
        assert_eq!(command(exe, None), r#""C:\Some Folder\CyberDash.exe""#);
        assert_eq!(command(exe, Some(Path::new(r"D:\My files\try.txt"))), r#""C:\Some Folder\CyberDash.exe" --settings "D:\My files\try.txt""#);
    }

    #[test]
    fn a_file_is_the_same_however_it_is_written() {
        let here = std::env::current_dir().unwrap();
        // it is not there, as on the first start
        let file = here.join("src").join("No Such Settings.txt");
        assert_eq!(full_path(&file), file, "no odd start");
        for other in ["src/no such settings.TXT", r".\SRC\..\src\No Such Settings.txt", r"src\.\No Such Settings.txt"] {
            assert_eq!(file_id(Path::new(other)), file_id(&file), "{other}");
        }
        assert_eq!(file_id(Path::new(&format!(r"\\?\{}", file.display()))), file_id(&file));
        for other in ["No Such Settings.txt", "src/No Such Settings.txt.txt", r"nowhere\No Such Settings.txt"] {
            assert_ne!(file_id(Path::new(other)), file_id(&file), "{other}");
        }
    }

    #[test]
    fn the_pc_is_used_with_some_language() {
        let all = languages();
        assert!(!all.is_empty() && all.iter().all(|l| (2..=3).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_lowercase())), "{all:?}");
    }

    #[test]
    fn the_system_has_a_name() {
        let n = windows_name();
        assert!(n.starts_with("Windows ") && n.ends_with(", 64-bit"), "{n}");
    }
}
