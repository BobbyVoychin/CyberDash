// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Drives: what kind, how busy, how fast, how full and how warm.

#![allow(non_upper_case_globals)] // Microsoft's own names

use super::{Want, in_background, open};
use crate::model::{part, plain};
use crate::readings::{Drive, Kind, Limits, Temperature};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Power::GetDevicePowerState;
use windows::Win32::System::SystemInformation::GetWindowsDirectoryW;
use windows::Win32::System::WindowsProgramming::*;
use windows::core::{BOOL, HSTRING};

struct Known {
    letter: char,
    kind: Kind,
    last: Option<DISK_PERFORMANCE>,
    warmth: Option<Temperature>,
}

/// Name and room of a drive, asked away from the other readings: a network drive that does not
/// answer can take half a minute.
#[derive(Default)]
struct Slow {
    /// Free and full size, and the name.
    answers: HashMap<char, (u64, u64, String)>,
    /// Asked and not answered yet.
    busy: Vec<char>,
}

#[derive(Default)]
pub struct Drives {
    known: Vec<Known>,
    letters: u32,
    tick: u32,
    slow: Arc<Mutex<Slow>>,
}

/// An open drive that is closed again by itself. Opened without rights to read what is on it.
struct Open(HANDLE);

impl Open {
    fn volume(letter: char) -> Option<Self> {
        Self::path(&format!("\\\\.\\{letter}:"))
    }

    fn path(path: &str) -> Option<Self> {
        unsafe { CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }
            .ok()
            .map(Open)
    }

    /// Asks the drive something; the answer is a plain structure of numbers.
    fn ask<Q, A: Default>(&self, code: u32, question: Option<&Q>) -> Option<A> {
        let mut answer = A::default();
        let mut size = 0;
        let (q, n) = question.map_or((None, 0), |q| (Some(q as *const Q as *const c_void), size_of::<Q>() as u32));
        unsafe { DeviceIoControl(self.0, code, q, n, Some(&mut answer as *mut A as *mut c_void), size_of::<A>() as u32, Some(&mut size), None) }.ok()?;
        Some(answer)
    }

    fn property<A: Default>(&self, id: STORAGE_PROPERTY_ID) -> Option<A> {
        self.ask(IOCTL_STORAGE_QUERY_PROPERTY, Some(&STORAGE_PROPERTY_QUERY { PropertyId: id, ..Default::default() }))
    }

    fn is_awake(&self) -> bool {
        let mut on = BOOL(1);
        // drives that cannot say are on
        !unsafe { GetDevicePowerState(self.0, &mut on) }.as_bool() || on.as_bool()
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        unsafe { _ = CloseHandle(self.0) };
    }
}

fn root(letter: char) -> HSTRING {
    HSTRING::from(format!("{letter}:\\"))
}

/// The drive Windows itself is on.
fn system_letter() -> Option<char> {
    let mut path = [0u16; 260];
    let n = unsafe { GetWindowsDirectoryW(Some(&mut path)) };
    (n > 0).then(|| char::from_u32(path[0] as u32)).flatten().map(|c| c.to_ascii_uppercase())
}

/// The kind, from what Windows reports about the drive and the way it is connected.
fn kind_of(letter: char) -> Kind {
    let what = unsafe { GetDriveTypeW(&root(letter)) };
    if what == DRIVE_REMOTE {
        return Kind::Network; // not opened, since that waits for the other computer
    }
    let Some(d) = Open::volume(letter) else { return from_facts(what, None, None, false) };
    let bus = d.property::<STORAGE_DEVICE_DESCRIPTOR>(StorageDeviceProperty).map(|p| p.BusType);
    let spins = d.property::<DEVICE_SEEK_PENALTY_DESCRIPTOR>(StorageDeviceSeekPenaltyProperty).map(|p| p.IncursSeekPenalty != 0);
    let counts = d.ask::<(), DISK_PERFORMANCE>(IOCTL_DISK_PERFORMANCE, None).is_some();
    from_facts(what, bus, spins, counts)
}

/// `counts` means Windows counts what is read and written, which it does for every real disk.
fn from_facts(what: u32, bus: Option<STORAGE_BUS_TYPE>, spins: Option<bool>, counts: bool) -> Kind {
    let removable = what == DRIVE_REMOVABLE;
    match (what, bus) {
        (DRIVE_REMOTE, _) => Kind::Network,
        (DRIVE_CDROM, _) => Kind::Disc,
        (DRIVE_RAMDISK, _) => Kind::Virtual,
        (_, Some(BusTypeiScsi)) => Kind::Network,
        (_, Some(BusTypeVirtual | BusTypeFileBackedVirtual)) => Kind::Virtual,
        // small laptops have their fixed storage on the same bus as a memory card
        (_, Some(BusTypeSd | BusTypeMmc)) => {
            if removable {
                Kind::Card
            } else {
                Kind::Unknown
            }
        }
        (_, Some(BusTypeUsb | BusType1394)) => match spins {
            _ if removable => Kind::Flash,
            Some(true) => Kind::ExternalHardDisk,
            Some(false) => Kind::ExternalSsd,
            None => Kind::External,
        },
        // no disk behind it: made by a program
        (_, None) if !counts => Kind::Virtual,
        (_, Some(BusTypeNvme)) => Kind::Nvme,
        _ => match spins {
            Some(true) => Kind::HardDisk,
            Some(false) => Kind::Ssd,
            None => Kind::Unknown,
        },
    }
}

/// A drive made by a program says who made it only in its name.
fn is_cloud(name: &str) -> bool {
    name == "Box" || ["Google Drive", "OneDrive", "Dropbox", "pCloud", "iCloud"].iter().any(|n| name.starts_with(n))
}

fn space(letter: char) -> Option<(u64, u64)> {
    let (mut size, mut free) = (0, 0);
    unsafe { GetDiskFreeSpaceExW(&root(letter), None, Some(&mut size), Some(&mut free)) }.ok()?;
    Some((free, size))
}

fn name_of(letter: char) -> String {
    let mut name = [0u16; 64];
    let ok = unsafe { GetVolumeInformationW(&root(letter), Some(&mut name), None, None, None, None) }.is_ok();
    let n = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    if ok { plain(&String::from_utf16_lossy(&name[..n])) } else { String::new() }
}

/// Asks again in the background, unless the last question is still open.
fn ask_slowly(slow: &Arc<Mutex<Slow>>, letter: char) {
    let mut s = open(slow);
    if s.busy.contains(&letter) {
        return;
    }
    s.busy.push(letter);
    drop(s);
    let all = slow.clone();
    let slow = slow.clone();
    let started = in_background(move || {
        let answer = space(letter).map_or((0, 0, name_of(letter)), |(free, size)| (free, size, name_of(letter)));
        let mut s = open(&slow);
        s.busy.retain(|l| *l != letter);
        s.answers.insert(letter, answer);
    });
    if !started {
        open(&all).busy.retain(|l| *l != letter);
    }
}

/// Has room for a few sensors; some drives refuse to answer when only one fits.
#[repr(C)]
#[derive(Default)]
struct Warmth {
    first: STORAGE_TEMPERATURE_DATA_DESCRIPTOR,
    more: [STORAGE_TEMPERATURE_INFO; 31],
}

fn warmth(d: &Open, usual: Limits, before: Option<Temperature>) -> Option<Temperature> {
    let t = d.property::<Warmth>(StorageDeviceTemperatureProperty)?.first;
    let v = t.TemperatureInfo[0].Temperature;
    // a drive without a sensor answers 0 or a value far outside
    (t.InfoCount > 0 && (1..=120).contains(&v)).then(|| Temperature::new(v as f32, own_limits(t.WarningTemperature, t.CriticalTemperature, usual), before))
}

/// The limits of the maker, when they make sense.
fn own_limits(warm: i16, hot: i16, usual: Limits) -> Limits {
    if (50..=100).contains(&warm) && (warm + 1..=110).contains(&hot) { Limits { spicy: warm as f32, fried: hot as f32, ..usual } } else { usual }
}

/// Busy share, megabytes read and written a second, and milliseconds for one answer.
fn between(a: &DISK_PERFORMANCE, b: &DISK_PERFORMANCE) -> Option<[f32; 4]> {
    let time = (b.QueryTime - a.QueryTime) as f64;
    if time <= 0.0 {
        return None;
    }
    let busy = (1.0 - (b.IdleTime - a.IdleTime) as f64 / time) * 100.0;
    let speed = |from: i64, to: i64| ((to - from).max(0) as f64 / (time / 1e7) / 1e6) as f32;
    // these two counts start again from 0 when they are full
    let answers = b.ReadCount.wrapping_sub(a.ReadCount) as f64 + b.WriteCount.wrapping_sub(a.WriteCount) as f64;
    let waited = ((b.ReadTime - a.ReadTime) + (b.WriteTime - a.WriteTime)).max(0) as f64 / 1e4;
    let response = if answers > 0.0 { waited / answers } else { 0.0 };
    Some([busy.clamp(0.0, 100.0) as f32, speed(a.BytesRead, b.BytesRead), speed(a.BytesWritten, b.BytesWritten), response as f32])
}

impl Drives {
    pub fn read(&mut self, want: &Want, out: &mut Vec<Drive>) {
        let letters = unsafe { GetLogicalDrives() };
        // a drive may need a moment after its letter appears, so look again now and then
        if letters != self.letters || self.tick.is_multiple_of(60) {
            self.look(letters, want.settings.hat);
        }
        let slow = open(&self.slow);
        let mut all: Vec<Drive> = Vec::with_capacity(self.known.len());
        for k in &self.known {
            let mut d = out.iter().position(|d| d.letter == k.letter).map(|i| out.swap_remove(i)).unwrap_or_default();
            (d.letter, d.kind) = (k.letter, k.kind);
            // asking such a drive for its space can go over the network. One made by a program is
            // only known to be a cloud drive after asking its name, so it waits too.
            d.paused = want.settings.hat && matches!(k.kind, Kind::Network | Kind::Virtual);
            if d.paused {
                (d.free, d.size) = (0, 0);
            } else if k.kind.is_extra()
                && let Some((free, size, name)) = slow.answers.get(&k.letter)
            {
                (d.free, d.size, d.name) = (*free, *size, name.clone());
            }
            if d.kind == Kind::Virtual && is_cloud(&d.name) {
                d.kind = Kind::Cloud;
            }
            all.push(d);
        }
        drop(slow);
        *out = all;
        for (k, d) in self.known.iter_mut().zip(out) {
            let s = d.section();
            if !want.main(s) {
                k.last = None;
                (d.active, d.read, d.write, d.response) = (None, None, None, None);
                continue;
            }
            if d.paused {
                k.last = None;
                (d.active, d.read, d.write, d.response) = (None, None, None, None);
                continue;
            }
            if d.kind.is_extra() && (self.tick.is_multiple_of(60) || !open(&self.slow).answers.contains_key(&k.letter)) {
                ask_slowly(&self.slow, k.letter);
            }
            // nothing more to ask when there is no disk behind it
            if matches!(d.kind, Kind::Network | Kind::Cloud | Kind::Disc) {
                continue;
            }
            let Some(open) = Open::volume(k.letter) else { continue };
            if let Some(now) = open.ask::<(), DISK_PERFORMANCE>(IOCTL_DISK_PERFORMANCE, None) {
                if let Some([busy, read, write, response]) = k.last.as_ref().and_then(|last| between(last, &now)) {
                    (d.active, d.read, d.write, d.response) = (Some(busy), Some(read), Some(write), Some(response));
                }
                k.last = Some(now);
            }
            // a hard disk that went to sleep is not woken up
            let slowly = self.tick.is_multiple_of(10) || d.size == 0 || k.warmth.is_none() && self.tick < 3;
            if slowly && !d.kind.is_extra() && open.is_awake() {
                if want.part(s, part::TEMPERATURE) {
                    let spins = matches!(d.kind, Kind::HardDisk | Kind::ExternalHardDisk);
                    k.warmth = warmth(&open, if spins { Limits::HARD_DISK } else { Limits::SSD }, k.warmth);
                }
                if let Some((free, size)) = space(k.letter) {
                    (d.free, d.size) = (free, size);
                }
            }
            d.temperature = k.warmth;
        }
        self.tick = self.tick.wrapping_add(1);
    }

    fn look(&mut self, letters: u32, hat: bool) {
        self.letters = letters;
        let old = std::mem::take(&mut self.known);
        for letter in ('A'..='Z').filter(|c| letters >> (*c as u32 - 65) & 1 == 1) {
            let mut kind = kind_of(letter);
            // in a virtual PC the drive of Windows is made by a program too, but it is still the main one
            if kind.is_extra() && system_letter() == Some(letter) {
                kind = Kind::Unknown;
            }
            let before = old.iter().find(|k| k.letter == letter && k.kind == kind);
            if kind.is_extra() && before.is_none() {
                open(&self.slow).answers.remove(&letter);
                // one made by a program has its own name in the menu; a network drive is left alone
                // until it is shown
                if !hat && kind != Kind::Network {
                    ask_slowly(&self.slow, letter);
                }
            }
            self.known.push(Known { letter, kind, last: before.and_then(|k| k.last), warmth: before.and_then(|k| k.warmth) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_come_from_two_readings() {
        let a = DISK_PERFORMANCE { QueryTime: 10_000_000, IdleTime: 5_000_000, BytesRead: 0, BytesWritten: 7, ..Default::default() };
        let b = DISK_PERFORMANCE {
            QueryTime: 20_000_000,
            IdleTime: 12_500_000,
            BytesRead: 10_000_000,
            BytesWritten: 7,
            ReadCount: 4,
            ReadTime: 30_000,
            WriteTime: 2_000,
            ..Default::default()
        };
        assert_eq!(between(&a, &b), Some([25.0, 10.0, 0.0, 0.8]));
        assert_eq!(between(&a, &a), None);
    }

    #[test]
    fn the_system_drive_is_found() {
        let mut out = Vec::new();
        let s = crate::model::Settings::default();
        Drives::default().read(&Want::from(&s, false), &mut out);
        assert!(out.iter().any(|d| d.size > 0 && d.free < d.size));
    }

    #[test]
    fn kinds_come_from_facts_only() {
        let ssd = Some(false);
        for (what, bus, spins, counts, want) in [
            (DRIVE_FIXED, Some(BusTypeNvme), ssd, true, Kind::Nvme),
            // a RAID driver can hide how an SSD is connected
            (DRIVE_FIXED, Some(BusTypeRAID), ssd, true, Kind::Ssd),
            (DRIVE_FIXED, Some(BusTypeSpaces), ssd, true, Kind::Ssd),
            (DRIVE_FIXED, Some(BusTypeSata), Some(true), true, Kind::HardDisk),
            (DRIVE_FIXED, Some(BusTypeSata), None, true, Kind::Unknown),
            (DRIVE_FIXED, Some(BusTypeUsb), ssd, true, Kind::ExternalSsd),
            (DRIVE_FIXED, Some(BusTypeUsb), None, true, Kind::External),
            (DRIVE_REMOVABLE, Some(BusTypeUsb), None, true, Kind::Flash),
            (DRIVE_REMOVABLE, Some(BusTypeSd), None, true, Kind::Card),
            (DRIVE_FIXED, Some(BusTypeMmc), None, true, Kind::Unknown),
            (DRIVE_FIXED, Some(BusTypeFileBackedVirtual), None, true, Kind::Virtual),
            (DRIVE_FIXED, None, None, false, Kind::Virtual),
            (DRIVE_REMOTE, None, None, false, Kind::Network),
            (DRIVE_CDROM, Some(BusTypeSata), None, false, Kind::Disc),
        ] {
            assert_eq!(from_facts(what, bus, spins, counts), want, "{what} {bus:?}");
        }
        assert!(is_cloud("Google Drive") && !is_cloud("NVMe 2TB"));
    }

    #[test]
    fn limits_of_the_maker_are_used_when_they_make_sense() {
        assert_eq!(own_limits(80, 85, Limits::SSD), Limits { cosy: 45.0, spicy: 80.0, fried: 85.0 });
        assert_eq!(own_limits(0, 0, Limits::SSD), Limits::SSD);
        assert_eq!(own_limits(80, 70, Limits::SSD), Limits::SSD);
    }

    /// Run with: cargo test drives_here -- --ignored --nocapture
    #[test]
    #[ignore = "prints the drives of this PC"]
    fn drives_here() {
        let (mut d, mut out) = (Drives::default(), Vec::new());
        let want = Want::from(&crate::model::Settings::default(), false);
        for _ in 0..2 {
            d.read(&want, &mut out);
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        for x in &out {
            println!("{} {:?} {:?} {:.0} GB, {:?}", x.letter, x.kind, x.name, x.size as f64 / 1e9, x.active);
        }
    }

    /// Run with: cargo test response_matches -- --ignored --nocapture
    #[test]
    #[ignore = "writes and reads a file for a few seconds, and compares with Windows' own counter"]
    fn response_matches_windows() {
        use super::super::counters::Counters;
        use std::io::{Read, Write};
        let path = std::env::temp_dir().join("cyberdash-response.tmp");
        let work = path.clone();
        let busy = std::thread::spawn(move || {
            for i in 0..60u8 {
                let mut f = std::fs::File::create(&work).unwrap();
                f.write_all(&vec![i; 4 << 20]).unwrap();
                f.sync_all().unwrap();
                let mut all = Vec::new();
                std::fs::File::open(&work).unwrap().read_to_end(&mut all).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
        });
        let letter = path.to_string_lossy().chars().next().unwrap();
        let mut c = Counters::new(&["\\LogicalDisk(*)\\Avg. Disk sec/Transfer"]).unwrap();
        c.collect();
        let open = Open::volume(letter).unwrap();
        let read = || open.ask::<(), DISK_PERFORMANCE>(IOCTL_DISK_PERFORMANCE, None).unwrap();
        let mut last = read();
        for _ in 0..5 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            c.collect();
            let now = read();
            let mut windows = 0.0;
            c.each(0, |name, v| {
                if name.starts_with(letter) {
                    windows = v * 1000.0;
                }
            });
            println!("{letter}: ours {:.3} ms, Windows {windows:.3} ms", between(&last, &now).unwrap()[3]);
            last = now;
        }
        busy.join().unwrap();
        std::fs::remove_file(path).unwrap();
    }
}
