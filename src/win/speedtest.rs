// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Runs the speed test in the background. The bytes are only counted: nothing is kept or read.

use super::reader::in_background;
use super::{WM_SPEED_TEST, web};
use crate::speedtest::*;
use crate::win::reader::is_hidden;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Stops when it is let go.
pub struct Test(Arc<Shared>);

struct Shared {
    stop: AtomicBool,
    progress: Mutex<Progress>,
    window: isize,
    /// Over this adapter and no other; nothing for the way Windows goes by itself.
    over: Option<u128>,
}

impl Drop for Test {
    fn drop(&mut self) {
        self.0.stop.store(true, Relaxed);
    }
}

impl Test {
    pub fn start(window: HWND, over: Option<u128>) -> Option<Self> {
        let shared = Arc::new(Shared { stop: AtomicBool::new(false), progress: Mutex::new(Progress::Down(None)), window: window.0 as isize, over });
        let me = shared.clone();
        in_background(move || {
            let speeds = me.one_way(false).and_then(|down| Some([down, me.one_way(true)?]));
            me.tell(speeds.map_or(Progress::Failed, Progress::Done));
        })
        .then_some(Test(shared))
    }

    pub fn progress(&self) -> Progress {
        *self.0.progress.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Shared {
    fn tell(&self, now: Progress) {
        let old = std::mem::replace(&mut *self.progress.lock().unwrap_or_else(|e| e.into_inner()), now);
        if old != now && !self.stop.load(Relaxed) {
            unsafe { _ = PostMessageW(Some(HWND(self.window as _)), WM_SPEED_TEST, WPARAM(0), LPARAM(0)) };
        }
    }

    fn one_way(&self, up: bool) -> Option<u32> {
        // what was given away for the limit, and what is on the other side for the speed
        let (given, bytes, over) = (AtomicU64::new(0), AtomicU64::new(0), AtomicBool::new(false));
        // one look for all lines, before anything goes out and four times a second after that
        let hidden = || self.over.is_some() && is_hidden();
        if hidden() {
            return None;
        }
        let around = AtomicBool::new(false);
        let alone = || !around.load(Relaxed);
        let mut meter = Meter::default();
        let progress = |v| if up { Progress::Up(v) } else { Progress::Down(v) };
        self.tell(progress(None));
        std::thread::scope(|s| {
            let line = || {
                let go_on = || !over.load(Relaxed) && !self.stop.load(Relaxed);
                let mut count = |n: usize| {
                    if !up {
                        bytes.fetch_add(n as u64, Relaxed);
                    }
                    if given.fetch_add(n as u64, Relaxed) + n as u64 >= LIMITS[up as usize] {
                        over.store(true, Relaxed);
                    }
                    go_on()
                };
                let mut piece = || {
                    let before = Cell::new(0);
                    let arrived = |all: u64| {
                        bytes.fetch_add(all.saturating_sub(before.get()), Relaxed);
                        before.set(all.max(before.get()));
                    };
                    match self.over {
                        None if up => web::send(HOST, UP_PATH, PIECE, &mut count, &arrived),
                        None => web::receive(HOST, &down_path(), &mut count),
                        Some(id) if up => web::send_over(id, HOST, UP_PATH, PIECE, &mut count, &arrived, &alone),
                        Some(id) => web::receive_over(id, HOST, &down_path(), &mut count, &alone),
                    }
                };
                // a line that gets an error ends; it does not try again
                while go_on() {
                    if piece().is_err() {
                        break;
                    }
                }
            };
            let lines: Vec<_> =
                (0..LINES).filter_map(|_| std::thread::Builder::new().name("web".into()).stack_size(256 * 1024).spawn_scoped(s, line).ok()).collect();
            let start = Instant::now();
            let mut first = None;
            for i in 1u32.. {
                std::thread::sleep(Duration::from_millis(50));
                let all = bytes.load(Relaxed);
                let begun = *first.get_or_insert_with(Instant::now);
                if all == 0 {
                    first = None;
                } else {
                    meter.add(begun.elapsed().as_secs_f64(), all);
                }
                let late = if first.is_some() { begun.elapsed().as_secs_f64() >= SECONDS } else { start.elapsed().as_secs_f64() >= PATIENCE };
                if late || given.load(Relaxed) >= LIMITS[up as usize] || self.stop.load(Relaxed) || lines.iter().all(|l| l.is_finished()) {
                    break;
                }
                if i.is_multiple_of(5) {
                    if hidden() {
                        around.store(true, Relaxed);
                        break;
                    }
                    self.tell(progress(meter.speed()));
                }
            }
            over.store(true, Relaxed);
        });
        // a gate that closed or a server that refused halfway gives no half answer
        if self.stop.load(Relaxed) || !web::is_open() || around.load(Relaxed) || hidden() { None } else { meter.speed() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run with: cargo test --release real_speed -- --ignored --nocapture
    /// Once the usual way, and once over the adapter in use.
    #[test]
    #[ignore = "goes online and uses up to 600 MB"]
    fn real_speed() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        web::allow(true);
        for over in [None, web::first_adapter()] {
            let from = Instant::now();
            let test = Test::start(HWND::default(), over).unwrap();
            while !matches!(test.progress(), Progress::Done(_) | Progress::Failed) {
                std::thread::sleep(Duration::from_millis(500));
                println!("{:.1} s  {:?}", from.elapsed().as_secs_f32(), test.progress());
            }
            assert!(matches!(test.progress(), Progress::Done(_)), "over one adapter: {}", over.is_some());
        }
    }
}
