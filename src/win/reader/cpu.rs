// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! CPU use, per core and in total.

use super::Want;
use super::counters::Counters;
use super::firmware;
use super::heat::Heat;
use crate::model::{Section, part};
use crate::readings::{self, Limits, Temperature};
use windows::Wdk::System::SystemInformation::*;
use windows::Win32::Foundation::NTSTATUS;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::GetActiveProcessorGroupCount;
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION;

#[derive(Default)]
pub struct Cpu {
    /// Busy and total time of each core at the last reading.
    last: Vec<(i64, i64)>,
    cores: Option<(u32, u32)>,
    max_ghz: Option<Option<f32>>,
    speed: Option<Counters>,
    heat: Heat,
    /// Seconds until the counters for the speed are looked for again.
    wait: u32,
}

// not in Microsoft's bindings; the same call as the one without "Ex", for one group of 64 threads
windows_core::link!("ntdll.dll" "system" fn NtQuerySystemInformationEx(class: SYSTEM_INFORMATION_CLASS, input: *const core::ffi::c_void, inputsize: u32, output: *mut core::ffi::c_void, outputsize: u32, size: *mut u32) -> NTSTATUS);

fn times() -> Vec<(i64, i64)> {
    let one = size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>();
    let mut all = Vec::new();
    for group in 0..unsafe { GetActiveProcessorGroupCount() } {
        let mut some = [SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION::default(); 64];
        let mut size = 0;
        let (input, output) = (&group as *const u16 as _, some.as_mut_ptr() as _);
        let status = unsafe { NtQuerySystemInformationEx(SystemProcessorPerformanceInformation, input, 2, output, size_of_val(&some) as u32, &mut size) };
        if status.is_err() {
            return Vec::new();
        }
        // the kernel time includes the idle time
        all.extend(some.iter().take(size as usize / one).map(|c| (c.KernelTime + c.UserTime - c.IdleTime, c.KernelTime + c.UserTime)));
    }
    all
}

fn used(from: (i64, i64), to: (i64, i64)) -> Option<f32> {
    let total = to.1 - from.1;
    (total > 0).then(|| ((to.0 - from.0) as f32 / total as f32 * 100.0).clamp(0.0, 100.0))
}

impl Cpu {
    /// Number of threads the processor can run at once.
    pub fn threads(&self) -> usize {
        self.last.len()
    }

    pub fn read(&mut self, want: &Want, out: &mut readings::Cpu) {
        let now = times();
        if self.last.len() == now.len() {
            let sum = |v: &[(i64, i64)]| v.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            out.used = used(sum(&self.last), sum(&now)).or(out.used);
            out.busiest = self.last.iter().zip(&now).filter_map(|(a, b)| used(*a, *b)).reduce(f32::max).or(out.busiest);
        }
        let first = self.last.is_empty();
        self.last = now;
        if want.part(Section::Cpu, part::FIGURE) && !first {
            // Windows needs over a second to load these, so the first numbers do not wait for it
            if self.speed.is_none() && self.wait > 0 {
                self.wait -= 1;
            } else if self.speed.is_none() {
                self.wait = 30;
                self.speed =
                    Counters::new(&["\\Processor Information(_Total)\\% Processor Performance", "\\Processor Information(_Total)\\Processor Frequency"]);
            } else if let Some(c) = &mut self.speed
                && c.collect()
            {
                // the share of the normal speed; more than 100% when it speeds itself up
                out.ghz = c.value(0).zip(c.value(1)).map(|(share, mhz)| (share / 100.0 * mhz / 1000.0) as f32).filter(|v| *v > 0.0);
            }
        }
        if want.part(Section::Cpu, part::FIGURE) {
            out.max_ghz = *self.max_ghz.get_or_insert_with(|| highest(&firmware::table()));
        }
        let shown = want.part(Section::Cpu, part::TEMPERATURE);
        // while the helper was never seen it is looked for, also where the temperature is hidden
        if shown || !want.settings.met_helper {
            let celsius = self.heat.read().filter(|_| shown);
            out.helper = self.heat.is_there();
            out.temperature = celsius.map(|c| Temperature::new(c, Limits::CHIP, out.temperature));
        }
        if want.part(Section::Cpu, part::SECOND) {
            out.cores = Some(*self.cores.get_or_insert_with(cores_of_this_pc)).filter(|n| n.0 > 0);
        }
    }
}

/// The highest speed the maker gives, in GHz. The PC keeps it with the description of its processor.
fn highest(data: &[u8]) -> Option<f32> {
    let all = firmware::entries(data);
    let mhz = all.iter().filter(|e| e.what == 4).map(|e| e.short(0x14)).max()?;
    // some makers fill in nothing, or a number that makes no sense
    (500..=12_000).contains(&mhz).then_some(mhz as f32 / 1000.0)
}

/// Real cores, and the threads they run at once. Not every core runs two.
fn cores_of_this_pc() -> (u32, u32) {
    let mut size = 0;
    unsafe {
        _ = GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut size);
        // each entry has a different size, written in its second number
        let mut data = vec![0u64; (size as usize).div_ceil(8)];
        if GetLogicalProcessorInformationEx(RelationProcessorCore, Some(data.as_mut_ptr() as _), &mut size).is_err() {
            return (0, 0);
        }
        let (mut at, mut cores, mut threads) = (0, 0, 0);
        while at + 8 + size_of::<PROCESSOR_RELATIONSHIP>() <= size as usize {
            // kind and size come first; the entry is shorter than the general one, so only its own part is read
            let entry = (data.as_ptr() as *const u8).add(at) as *const u32;
            let step = *entry.add(1) as usize;
            if step == 0 {
                break;
            }
            let core = &*(entry.add(2) as *const PROCESSOR_RELATIONSHIP);
            // each thread is one bit; a core is always in one group
            threads += core.GroupMask[0].Mask.count_ones();
            cores += 1;
            at += step;
        }
        (cores, threads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cpu_can_be_read() {
        let (cores, threads) = cores_of_this_pc();
        assert!(cores > 0 && threads >= cores);
        let a = times();
        assert_eq!(a.len() as u32, threads);
        std::thread::sleep(std::time::Duration::from_millis(200));
        let b = times();
        let v = used(a[0], b[0]).unwrap();
        assert!((0.0..=100.0).contains(&v));
        assert_eq!(used((1, 5), (2, 5)), None);
    }

    #[test]
    fn the_highest_speed_is_checked() {
        let cpu = |mhz: u16| {
            let mut v = vec![0u8; 0x1a];
            (v[0], v[1]) = (4, 0x1a);
            v[0x14..0x16].copy_from_slice(&mhz.to_le_bytes());
            v.extend(b"AM4\0\0");
            v
        };
        assert_eq!(highest(&cpu(4400)), Some(4.4));
        assert_eq!(highest(&cpu(0)), None);
        assert_eq!(highest(&cpu(0xffff)), None);
        assert_eq!(highest(&[]), None);
    }
}
