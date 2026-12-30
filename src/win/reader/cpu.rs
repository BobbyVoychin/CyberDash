//! CPU use, per core and in total.

use super::Want;
use super::counters::Counters;
use crate::model::{Section, part};
use crate::readings;
use windows::Wdk::System::SystemInformation::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION;

#[derive(Default)]
pub struct Cpu {
    /// Busy and total time of each core at the last reading.
    last: Vec<(i64, i64)>,
    cores: Option<u32>,
    speed: Option<Counters>,
    /// Whether the counters for the speed were looked for.
    looked: bool,
}

fn times() -> Vec<(i64, i64)> {
    let one = size_of::<SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION>();
    let mut all = vec![SYSTEM_PROCESSOR_PERFORMANCE_INFORMATION::default(); 256];
    let mut size = 0;
    let status = unsafe { NtQuerySystemInformation(SystemProcessorPerformanceInformation, all.as_mut_ptr() as _, (all.len() * one) as u32, &mut size) };
    if status.is_err() {
        return Vec::new();
    }
    all.truncate(size as usize / one);
    // the kernel time includes the idle time
    all.iter().map(|c| (c.KernelTime + c.UserTime - c.IdleTime, c.KernelTime + c.UserTime)).collect()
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
            if !self.looked {
                self.looked = true;
                self.speed =
                    Counters::new(&["\\Processor Information(_Total)\\% Processor Performance", "\\Processor Information(_Total)\\Processor Frequency"]);
            } else if let Some(c) = &mut self.speed
                && c.collect()
            {
                // the share of the normal speed; more than 100% when it speeds itself up
                out.ghz = c.value(0).zip(c.value(1)).map(|(share, mhz)| (share / 100.0 * mhz / 1000.0) as f32).filter(|v| *v > 0.0);
            }
        }
        if want.part(Section::Cpu, part::THIRD) {
            out.cores = Some(*self.cores.get_or_insert_with(cores_of_this_pc)).filter(|n| *n > 0);
        }
    }
}

/// Real cores, not threads.
fn cores_of_this_pc() -> u32 {
    let mut size = 0;
    unsafe {
        _ = GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut size);
        // each entry has a different size, written in its second number
        let mut data = vec![0u64; (size as usize).div_ceil(8)];
        if GetLogicalProcessorInformationEx(RelationProcessorCore, Some(data.as_mut_ptr() as _), &mut size).is_err() {
            return 0;
        }
        let (mut at, mut n) = (0, 0);
        while at + 8 <= size as usize {
            let entry = (data.as_ptr() as *const u8).add(at) as *const u32;
            let step = *entry.add(1) as usize;
            if step == 0 {
                break;
            }
            at += step;
            n += 1;
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cpu_can_be_read() {
        assert!(cores_of_this_pc() > 0);
        let a = times();
        assert!(a.len() as u32 >= cores_of_this_pc());
        std::thread::sleep(std::time::Duration::from_millis(200));
        let b = times();
        let v = used(a[0], b[0]).unwrap();
        assert!((0.0..=100.0).contains(&v));
        assert_eq!(used((1, 5), (2, 5)), None);
    }
}
