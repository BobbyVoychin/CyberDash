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
    /// The server allows no more tests for now, and the seconds to wait if it says so.
    busy: Mutex<Option<Option<u32>>>,
}

/// What went wrong with a line first, and when it was last known to run.
type Broken = Mutex<Option<(Instant, Trouble)>>;

impl Drop for Test {
    fn drop(&mut self) {
        self.0.stop.store(true, Relaxed);
    }
}

impl Test {
    pub fn start(window: HWND, over: Option<u128>) -> Option<Self> {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            progress: Mutex::new(Progress::Down(None)),
            window: window.0 as isize,
            over,
            busy: Mutex::new(None),
        });
        let me = shared.clone();
        in_background(move || {
            me.tell(me.both_ways().map_or_else(Progress::Failed, Progress::Done));
        })
        .then_some(Test(shared))
    }

    pub fn progress(&self) -> Progress {
        *self.0.progress.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The server allows no more for now. Also when enough was measured before it said so.
    pub fn busy(&self) -> Option<Option<u32>> {
        *self.0.busy.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Shared {
    fn tell(&self, now: Progress) {
        let old = std::mem::replace(&mut *self.progress.lock().unwrap_or_else(|e| e.into_inner()), now);
        if old != now && !self.stop.load(Relaxed) {
            unsafe { _ = PostMessageW(Some(HWND(self.window as _)), WM_SPEED_TEST, WPARAM(0), LPARAM(0)) };
        }
    }

    fn both_ways(&self) -> Result<[u32; 2], Trouble> {
        let down = self.one_way(false, piece(self.first_look()?))?;
        Ok([down, self.one_way(true, piece(down as f64 * 1e6 / 8.0).max(LEAST_UP))?])
    }

    fn heard(&self, trouble: Trouble) -> Trouble {
        if let Trouble::Busy(wait) = trouble {
            *self.busy.lock().unwrap_or_else(|e| e.into_inner()) = Some(wait);
        }
        trouble
    }

    /// Bytes a second of one small request, only to know how much to ask for. Takes no longer than
    /// a second once something comes.
    fn first_look(&self) -> Result<f64, Trouble> {
        let hidden = || self.over.is_some() && is_hidden();
        if hidden() {
            return Err(Trouble::Stopped);
        }
        let (mut from, mut all) = (None, 0);
        let mut count = |n: usize| {
            match from {
                // the time before the first bytes says nothing about the speed
                None => from = Some(Instant::now()),
                Some(_) => all += n,
            }
            !self.stop.load(Relaxed) && from.is_none_or(|f| f.elapsed().as_secs_f64() < 1.0)
        };
        let path = down_path(FIRST);
        match self.over {
            None => web::receive(HOST, &path, &mut count),
            Some(id) => web::receive_over(id, HOST, &path, &mut count, &|| !hidden()),
        }
        .map_err(|t| self.heard(t))?;
        let took = from.map_or(0.0, |f| f.elapsed().as_secs_f64());
        Ok(if all == 0 { f64::INFINITY } else { all as f64 / took })
    }

    /// `first` is how much each line asks for.
    fn one_way(&self, up: bool, first: u32) -> Result<u32, Trouble> {
        // what was given away for the limit, and what is on the other side for the speed
        let (given, there, over) = (AtomicU64::new(0), AtomicU64::new(0), AtomicBool::new(false));
        // one look for all lines, before anything goes out and four times a second after that
        let hidden = || self.over.is_some() && is_hidden();
        if hidden() {
            return Err(Trouble::Stopped);
        }
        let broken = Broken::new(None);
        let around = AtomicBool::new(false);
        let alone = || !around.load(Relaxed);
        let mut meter = Meter::default();
        let progress = |v| if up { Progress::Up(v) } else { Progress::Down(v) };
        self.tell(progress(None));
        let begin = std::thread::scope(|s| {
            let line = || {
                let go_on = || !over.load(Relaxed) && !self.stop.load(Relaxed);
                let mut count = |n: usize| {
                    if !up {
                        there.fetch_add(n as u64, Relaxed);
                    }
                    if given.fetch_add(n as u64, Relaxed) + n as u64 >= LIMITS[up as usize] {
                        over.store(true, Relaxed);
                    }
                    go_on()
                };
                let mut ask = |bytes| {
                    let before = Cell::new(0);
                    let arrived = |all: u64| {
                        there.fetch_add(all.saturating_sub(before.get()), Relaxed);
                        before.set(all.max(before.get()));
                        go_on()
                    };
                    let may = || alone() && go_on();
                    match self.over {
                        None if up => web::send(HOST, UP_PATH, bytes, &mut count, &arrived),
                        None => web::receive(HOST, &down_path(bytes), &mut count),
                        Some(id) if up => web::send_over(id, HOST, UP_PATH, bytes, &mut count, &arrived, &may),
                        Some(id) => web::receive_over(id, HOST, &down_path(bytes), &mut count, &may),
                    }
                };
                let mut size = first;
                while go_on() {
                    let from = Instant::now();
                    if let Err(trouble) = ask(size) {
                        // one line less and the rest looks slower than it is, so all of them end
                        if go_on() {
                            let trouble = self.heard(trouble);
                            let mut broken = broken.lock().unwrap_or_else(|e| e.into_inner());
                            *broken = Some(match *broken {
                                Some((at, before)) => (at.min(from), if matches!(before, Trouble::Busy(_)) { before } else { trouble }),
                                None => (from, trouble),
                            });
                            over.store(true, Relaxed);
                        }
                        break;
                    }
                    size = next_piece(size);
                }
            };
            let lines: Vec<_> =
                (0..LINES).filter_map(|_| std::thread::Builder::new().name("web".into()).stack_size(256 * 1024).spawn_scoped(s, line).ok()).collect();
            let start = Instant::now();
            let mut begin = None;
            for i in 1u32.. {
                std::thread::sleep(Duration::from_millis(50));
                let all = there.load(Relaxed);
                let begun = *begin.get_or_insert_with(Instant::now);
                if all == 0 {
                    begin = None;
                } else {
                    meter.add(begun.elapsed().as_secs_f64(), all);
                }
                let late = if begin.is_some() { begun.elapsed().as_secs_f64() >= SECONDS } else { start.elapsed().as_secs_f64() >= PATIENCE };
                if late || given.load(Relaxed) >= LIMITS[up as usize] || over.load(Relaxed) || self.stop.load(Relaxed) || lines.iter().all(|l| l.is_finished())
                {
                    break;
                }
                if i.is_multiple_of(5) {
                    if hidden() {
                        around.store(true, Relaxed);
                        break;
                    }
                    self.tell(progress(meter.speed()));
                    // more of the same shows nothing new, and Cloudflare allows only so much
                    if meter.is_steady() {
                        break;
                    }
                }
            }
            over.store(true, Relaxed);
            begin
        });
        // a gate that closed or a server that refused halfway gives no half answer
        if self.stop.load(Relaxed) || !web::is_open() || around.load(Relaxed) || hidden() {
            return Err(Trouble::Stopped);
        }
        let broken = broken.into_inner().unwrap_or_else(|e| e.into_inner());
        let at = broken.map(|(at, _)| begin.map_or(0.0, |b| at.saturating_duration_since(b).as_secs_f64()));
        meter.speed_until(at).ok_or(broken.map_or(Trouble::NoAnswer, |b| b.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run with: cargo test --release real_speed -- --ignored --nocapture
    /// Not often: Cloudflare refuses after several in a row.
    #[test]
    #[ignore = "goes online and uses up to 300 MB"]
    fn real_speed() {
        measure(None);
    }

    #[test]
    #[ignore = "goes online and uses up to 300 MB"]
    fn real_way_over_one_adapter() {
        measure(web::first_adapter());
    }

    fn measure(over: Option<u128>) {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        web::allow(true);
        let from = Instant::now();
        let test = Test::start(HWND::default(), over).unwrap();
        while !matches!(test.progress(), Progress::Done(_) | Progress::Failed(_)) {
            std::thread::sleep(Duration::from_millis(250));
            println!("{:.2} s  {:?}", from.elapsed().as_secs_f32(), test.progress());
        }
        println!("busy: {:?}", test.busy());
        assert!(matches!(test.progress(), Progress::Done(_)));
    }
}
