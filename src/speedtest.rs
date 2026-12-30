// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The speed test: how long, how much, and how the speed is worked out. The traffic itself is in
//! `win/speedtest.rs`.

/// Cloudflare's public speed test. The only place that names it, so it can be moved.
pub const HOST: &str = "speed.cloudflare.com";
pub const UP_PATH: &str = "/__up";
/// One request; a new one follows until the time or the limit is reached.
pub const PIECE: u32 = 25_000_000;
pub fn down_path() -> String {
    format!("/__down?bytes={PIECE}")
}

/// Fast lines need more than one connection to be filled.
pub const LINES: usize = 4;
/// Bytes for download and for upload. A little stays free for what is on its way when it stops.
pub const LIMITS: [u64; 2] = [190_000_000, 90_000_000];
/// Seconds for each way.
pub const SECONDS: f64 = 5.0;
/// Seconds to wait for the first byte.
pub const PATIENCE: f64 = 8.0;

/// One way of the test. Counts all bytes so far, at some moments.
#[derive(Default)]
pub struct Meter(Vec<(f64, u64)>);

impl Meter {
    pub fn add(&mut self, seconds: f64, bytes: u64) {
        self.0.push((seconds, bytes));
    }

    /// Megabits a second. The first second does not count, because a connection starts slowly;
    /// on a line so fast that the limit ends it early, the first part does not count.
    pub fn speed(&self) -> Option<u32> {
        let (end, all) = *self.0.last()?;
        let skip = if end >= 2.0 { 1.0 } else { end * 0.4 };
        let (from, before) = *self.0.iter().find(|p| p.0 >= skip)?;
        if end - from < 0.2 || all <= before {
            return None;
        }
        let speed = (all - before) as f64 * 8.0 / 1e6 / (end - from);
        Some((speed.round() as u32).clamp(1, crate::model::Internet::MOST))
    }
}

/// How far the test is. Speeds in megabits a second.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Progress {
    Down(Option<u32>),
    Up(Option<u32>),
    Done([u32; 2]),
    Failed,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steady(seconds: f64, slow_start: f64, bytes_a_second: f64) -> Option<u32> {
        let mut m = Meter::default();
        for i in 0..=(seconds * 10.0) as u32 {
            let t = i as f64 / 10.0;
            m.add(t, ((t - slow_start).max(0.0) * bytes_a_second) as u64);
        }
        m.speed()
    }

    #[test]
    fn the_slow_start_does_not_count() {
        assert_eq!(steady(5.0, 0.0, 62.5e6), Some(500));
        assert_eq!(steady(5.0, 0.8, 62.5e6), Some(500));
        // ended early by the limit
        assert_eq!(steady(1.5, 0.3, 125e6), Some(1000));
        assert_eq!(steady(5.0, 0.0, 20e3), Some(1), "never zero");
    }

    #[test]
    fn nothing_measured_is_no_speed() {
        assert_eq!(Meter::default().speed(), None);
        assert_eq!(steady(5.0, 9.0, 1e6), None);
        assert_eq!(steady(0.1, 0.0, 1e6), None);
    }

    /// The user decides: one place starts the test, for one button, and that button is only in the
    /// panel for the internet speed.
    #[test]
    fn only_the_button_starts_a_test() {
        let sources = [
            ("panel", include_str!("win/panel.rs")),
            ("window", include_str!("win/mod.rs")),
            ("reader", include_str!("win/reader.rs")),
            ("net", include_str!("win/reader/net.rs")),
            ("tray", include_str!("win/tray.rs")),
            ("desktop", include_str!("win/desktop.rs")),
            ("system", include_str!("win/system.rs")),
            ("spoken", include_str!("win/spoken.rs")),
            ("menu", include_str!("ui/menu.rs")),
            ("about", include_str!("ui/about.rs")),
        ];
        let count = |what: &str| sources.iter().map(|(name, text)| (*name, text.matches(what).count())).filter(|c| c.1 > 0).collect::<Vec<_>>();
        assert_eq!(count("Test::start("), [("panel", 1)]);
        assert_eq!(count("start_test("), [("panel", 2)], "the function and its one use");
        assert_eq!(count("Action::Measure"), [("panel", 1)]);
        assert!(sources[0].1.contains("Action::Measure => self.start_test(),"));
        assert_eq!(include_str!("ui/speed.rs").matches("Widget::new(Action::Measure, Role::Button,").count(), 1);
    }
}
