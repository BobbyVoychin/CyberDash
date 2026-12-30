// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Asks the optional helper for the temperature of the processor. Without the helper there is none.

use crate::heat::{Answer, unpack};
use crate::win::helper::{NUMBER, WAKE, second};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};

const HOLD: Duration = Duration::from_secs(5);

struct Helper {
    wake: HANDLE,
    memory: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
}

impl Helper {
    fn open() -> Option<Self> {
        unsafe {
            let wake = OpenEventW(EVENT_MODIFY_STATE, false, WAKE).ok()?;
            let Ok(memory) = OpenFileMappingW(FILE_MAP_READ.0, false, NUMBER) else {
                _ = CloseHandle(wake);
                return None;
            };
            let helper = Helper { wake, memory, view: MapViewOfFile(memory, FILE_MAP_READ, 0, 0, size_of::<u64>()) };
            (!helper.view.Value.is_null()).then_some(helper)
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        unsafe {
            if !self.view.Value.is_null() {
                _ = UnmapViewOfFile(self.view);
            }
            _ = CloseHandle(self.memory);
            _ = CloseHandle(self.wake);
        }
    }
}

#[derive(Default)]
pub struct Heat {
    helper: Option<Helper>,
    /// Seconds without an answer.
    silent: u32,
    /// Seconds to skip before the helper is looked for again.
    wait: u32,
    last: Option<(f32, Instant)>,
}

impl Heat {
    /// Degrees. A miss of a few seconds keeps the last ones, so the number does not blink.
    pub fn read(&mut self) -> Option<f32> {
        if let Some(Ok(celsius)) = self.ask() {
            self.last = Some((celsius, Instant::now()));
        }
        self.last.filter(|l| l.1.elapsed() < HOLD).map(|l| l.0)
    }

    /// The helper is on this PC and runs.
    pub fn is_there(&self) -> bool {
        self.helper.is_some()
    }

    /// What the helper wrote after the question of a second ago. Then asks for the next.
    fn ask(&mut self) -> Option<Answer> {
        if self.helper.is_none() {
            if self.wait > 0 {
                self.wait -= 1;
                return None;
            }
            // only two names are looked up, so it may be there a moment after it was installed
            self.wait = 1;
            self.silent = 0;
            self.helper = Helper::open();
        }
        let helper = self.helper.as_ref()?;
        let word = unsafe { &*(helper.view.Value as *const AtomicU64) }.load(Relaxed);
        unsafe { _ = SetEvent(helper.wake) };
        let answer = unpack(word, second());
        self.silent = if answer.is_some() { 0 } else { self.silent + 1 };
        // stopped or removed: let go, so that a new one can start afresh
        if self.silent > 10 {
            self.helper = None;
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::EVENT_ALL_ACCESS;

    /// Run with: cargo test the_helper_answers -- --ignored --nocapture
    #[test]
    #[ignore = "needs the helper"]
    fn the_helper_answers() {
        let mut heat = Heat::default();
        let mut last = None;
        for _ in 0..6 {
            last = heat.ask();
            println!("{last:?}");
            std::thread::sleep(Duration::from_secs(1));
        }
        assert!(last.is_some(), "no answer");
        unsafe {
            assert!(OpenFileMappingW(FILE_MAP_WRITE.0, false, NUMBER).is_err(), "others can write the number");
            assert!(OpenEventW(EVENT_ALL_ACCESS, false, WAKE).is_err(), "others can do more than wake it");
        }
    }
}
