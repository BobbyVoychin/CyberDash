//! Small jobs that ask Windows itself: folders, time zones, starting with the computer, the clipboard.

use crate::model::Zone;
use crate::readings::Clock;
use std::path::PathBuf;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Time::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

pub fn settings_path() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_RoamingAppData, KF_FLAG_DEFAULT, None).ok()?;
        let folder = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        Some(PathBuf::from(folder?).join("CyberDash").join("settings.txt"))
    }
}

fn text(v: &[u16]) -> String {
    String::from_utf16_lossy(&v[..v.iter().position(|c| *c == 0).unwrap_or(v.len())])
}

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn time_zones() -> impl Iterator<Item = DYNAMIC_TIME_ZONE_INFORMATION> {
    (0..1000).map_while(|i| {
        let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
        (unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } == 0).then_some(z)
    })
}

/// Tells the time here and in one other zone. Summer time comes from Windows.
#[derive(Default)]
pub struct Clocks {
    id: String,
    zone: Option<DYNAMIC_TIME_ZONE_INFORMATION>,
}

impl Clocks {
    pub fn read(&mut self, zone: Option<&str>) -> Clock {
        if self.id != zone.unwrap_or_default() {
            self.id = zone.unwrap_or_default().to_string();
            self.zone = time_zones().find(|z| text(&z.TimeZoneKeyName) == self.id);
        }
        let now = unsafe { GetLocalTime() };
        let second = self.zone.as_ref().and_then(|z| {
            let mut there = SYSTEMTIME::default();
            unsafe { SystemTimeToTzSpecificLocalTimeEx(Some(z), &GetSystemTime(), &mut there) }.ok()?;
            Some((there.wHour, there.wMinute))
        });
        let date = format!("{} {} {}", DAYS[now.wDayOfWeek as usize % 7], now.wDay, MONTHS[(now.wMonth as usize + 11) % 12]);
        Clock { hour: now.wHour, minute: now.wMinute, date, second }
    }
}

/// Every city Windows names in its list of time zones, plus a few big ones it leaves out.
pub fn cities() -> Vec<Zone> {
    let mut all: Vec<Zone> = Vec::new();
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
        let names = shown.split_once(") ").map_or(shown.as_str(), |p| p.1);
        all.extend(names.split(',').map(str::trim).filter(|c| !c.is_empty()).map(|c| Zone { city: c.into(), id: id.clone() }));
        let more: &[&str] = match id.as_str() {
            "Eastern Standard Time" => &["New York", "Toronto", "Miami", "Boston"],
            "Central Standard Time" => &["Chicago", "Dallas", "Houston"],
            "Mountain Standard Time" => &["Denver"],
            "Pacific Standard Time" => &["Los Angeles", "San Francisco", "Seattle", "Vancouver"],
            "Arabian Standard Time" => &["Dubai"],
            "India Standard Time" => &["Delhi", "Bangalore"],
            "China Standard Time" => &["Shanghai"],
            "GMT Standard Time" => &["Manchester"],
            "W. Europe Standard Time" => &["Zurich", "Frankfurt", "Munich"],
            "Romance Standard Time" => &["Barcelona", "Lyon"],
            _ => &[],
        };
        all.extend(more.iter().filter(|c| !names.contains(**c)).map(|c| Zone { city: c.to_string(), id: id.clone() }));
    }
    all.sort_by(|a, b| a.city.cmp(&b.city));
    all.dedup();
    all
}

/// Cities that match the typed text, best first.
pub fn find_cities(all: &[Zone], typed: &str) -> Vec<Zone> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let starts = |z: &&Zone| z.city.to_lowercase().starts_with(&typed);
    let holds = |z: &&Zone| !starts(z) && z.city.to_lowercase().contains(&typed);
    all.iter().filter(starts).chain(all.iter().filter(holds)).take(5).cloned().collect()
}

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Where Task Manager notes that the user switched a start-up app off.
const APPROVED: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const NAME: PCWSTR = w!("CyberDash");

pub fn starts_with_computer() -> bool {
    unsafe {
        let set = RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS;
        let mut state = [0u8; 12];
        let mut size = 12;
        let noted = RegGetValueW(HKEY_CURRENT_USER, APPROVED, NAME, RRF_RT_REG_BINARY, None, Some(state.as_mut_ptr() as _), Some(&mut size));
        set && !(noted == ERROR_SUCCESS && state[0] & 1 == 1)
    }
}

/// For this user only, so no admin rights are needed. Returns whether it worked.
pub fn start_with_computer(on: bool) -> bool {
    unsafe {
        if !on {
            return matches!(RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME), ERROR_SUCCESS | ERROR_FILE_NOT_FOUND);
        }
        let Ok(exe) = std::env::current_exe() else { return false };
        let command: Vec<u16> = format!("\"{}\"", exe.display()).encode_utf16().chain([0]).collect();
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

/// Opens a page or a file with the user's own program for it.
pub fn open(what: &str) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL) };
}

const UNICODE_TEXT: u32 = 13;

pub fn copy(what: &str) {
    let text: Vec<u16> = what.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        _ = EmptyClipboard();
        if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2) {
            let to = GlobalLock(memory) as *mut u16;
            if !to.is_null() {
                std::ptr::copy_nonoverlapping(text.as_ptr(), to, text.len());
                _ = GlobalUnlock(memory);
                _ = SetClipboardData(UNICODE_TEXT, Some(HANDLE(memory.0)));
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
        assert_eq!(found[0].city, "Sofia");
        let mut c = Clocks::default();
        let sofia = c.read(Some(&found[0].id)).second.unwrap();
        let london = c.read(Some("GMT Standard Time")).second.unwrap();
        // both change to summer time on the same day, so it is always two hours
        let minutes = |t: (u16, u16)| (t.0 * 60 + t.1) as i32;
        let gap = (minutes(sofia) - minutes(london)).rem_euclid(1440);
        assert!((119..=121).contains(&gap), "{gap}");
        assert_eq!(c.read(Some("no such zone")).second, None);
        assert!(!find_cities(&all, "new york").is_empty());
    }

    #[test]
    fn the_system_has_a_name() {
        let n = windows_name();
        assert!(n.starts_with("Windows 1") && n.ends_with(", 64-bit"), "{n}");
    }
}
