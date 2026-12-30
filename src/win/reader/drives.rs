//! Built-in drives: how busy, how fast, how full and how warm. USB sticks and network drives are left out.

use super::Want;
use crate::model::{Section, part};
use crate::readings::{Drive, Limits, Temperature};
use std::ffi::c_void;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::WindowsProgramming::DRIVE_FIXED;
use windows::core::HSTRING;

struct Known {
    letter: char,
    last: Option<DISK_PERFORMANCE>,
    limits: Limits,
    warmth: Option<f32>,
}

#[derive(Default)]
pub struct Drives {
    known: Vec<Known>,
    letters: u32,
    tick: u32,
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
}

impl Drop for Open {
    fn drop(&mut self) {
        unsafe { _ = CloseHandle(self.0) };
    }
}

fn is_built_in(letter: char) -> bool {
    if unsafe { GetDriveTypeW(&HSTRING::from(format!("{letter}:\\"))) } != DRIVE_FIXED {
        return false;
    }
    let Some(d) = Open::volume(letter) else { return false };
    let bus = d.property::<STORAGE_DEVICE_DESCRIPTOR>(StorageDeviceProperty).map(|p| p.BusType);
    let outside = [BusTypeUsb, BusType1394, BusTypeSd, BusTypeMmc, BusTypeVirtual, BusTypeFileBackedVirtual, BusTypeiScsi];
    // Google Drive and other made-up drives cannot answer this
    bus.is_none_or(|b| !outside.contains(&b)) && d.ask::<(), DISK_PERFORMANCE>(IOCTL_DISK_PERFORMANCE, None).is_some()
}

fn warmth(d: &Open) -> Option<f32> {
    let t: STORAGE_TEMPERATURE_DATA_DESCRIPTOR = d.property(StorageDeviceTemperatureProperty)?;
    let v = t.TemperatureInfo[0].Temperature;
    // a drive without a sensor answers 0 or a value far outside
    (t.InfoCount > 0 && (1..=120).contains(&v)).then_some(v as f32)
}

/// Busy share, and megabytes read and written a second.
fn between(a: &DISK_PERFORMANCE, b: &DISK_PERFORMANCE) -> Option<(f32, f32, f32)> {
    let time = (b.QueryTime - a.QueryTime) as f64;
    if time <= 0.0 {
        return None;
    }
    let busy = (1.0 - (b.IdleTime - a.IdleTime) as f64 / time) * 100.0;
    let speed = |from: i64, to: i64| ((to - from).max(0) as f64 / (time / 1e7) / (1u32 << 20) as f64) as f32;
    Some((busy.clamp(0.0, 100.0) as f32, speed(a.BytesRead, b.BytesRead), speed(a.BytesWritten, b.BytesWritten)))
}

impl Drives {
    pub fn read(&mut self, want: &Want, out: &mut Vec<Drive>) {
        let letters = unsafe { GetLogicalDrives() };
        // a drive may need a moment after its letter appears, so look again now and then
        if letters != self.letters || self.tick.is_multiple_of(60) {
            self.letters = letters;
            let now: Vec<char> = ('A'..='Z').filter(|c| letters >> (*c as u32 - 65) & 1 == 1 && is_built_in(*c)).collect();
            self.known.retain(|k| now.contains(&k.letter));
            for letter in now {
                if !self.known.iter().any(|k| k.letter == letter) {
                    let spins = Open::volume(letter)
                        .and_then(|d| d.property::<DEVICE_SEEK_PENALTY_DESCRIPTOR>(StorageDeviceSeekPenaltyProperty))
                        .is_some_and(|p| p.IncursSeekPenalty != 0);
                    let limits = if spins { Limits::HARD_DISK } else { Limits::SSD };
                    self.known.push(Known { letter, last: None, limits, warmth: None });
                }
            }
            self.known.sort_by_key(|k| k.letter);
            out.retain(|d| self.known.iter().any(|k| k.letter == d.letter));
        }
        for (i, k) in self.known.iter_mut().enumerate() {
            if out.get(i).map(|d| d.letter) != Some(k.letter) {
                out.insert(i, Drive { letter: k.letter, ..Drive::default() });
            }
            let d = &mut out[i];
            let s = Section::Drive(k.letter);
            if !want.main(s) {
                k.last = None;
                continue;
            }
            let Some(open) = Open::volume(k.letter) else { continue };
            if let Some(now) = open.ask::<(), DISK_PERFORMANCE>(IOCTL_DISK_PERFORMANCE, None) {
                if let Some((busy, read, write)) = k.last.as_ref().and_then(|last| between(last, &now)) {
                    (d.active, d.read, d.write) = (Some(busy), Some(read), Some(write));
                }
                k.last = Some(now);
            }
            if self.tick.is_multiple_of(10) || k.warmth.is_none() && self.tick < 3 {
                if want.part(s, part::FIRST) {
                    k.warmth = warmth(&open);
                }
                let (mut size, mut free) = (0, 0);
                if unsafe { GetDiskFreeSpaceExW(&HSTRING::from(format!("{}:\\", k.letter)), None, Some(&mut size), Some(&mut free)) }.is_ok() {
                    (d.size, d.free) = (size, free);
                }
            }
            d.temperature = k.warmth.map(|celsius| Temperature { celsius, limits: k.limits });
        }
        self.tick = self.tick.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_come_from_two_readings() {
        let a = DISK_PERFORMANCE { QueryTime: 10_000_000, IdleTime: 5_000_000, BytesRead: 0, BytesWritten: 7, ..Default::default() };
        let b = DISK_PERFORMANCE { QueryTime: 20_000_000, IdleTime: 12_500_000, BytesRead: 10 << 20, BytesWritten: 7, ..Default::default() };
        assert_eq!(between(&a, &b), Some((25.0, 10.0, 0.0)));
        assert_eq!(between(&a, &a), None);
    }

    #[test]
    fn the_system_drive_is_found() {
        let mut out = Vec::new();
        let s = crate::model::Settings::default();
        Drives::default().read(&Want::from(&s, false), &mut out);
        assert!(out.iter().any(|d| d.size > 0 && d.free < d.size));
    }
}
