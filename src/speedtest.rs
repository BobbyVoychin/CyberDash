// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The speed test: how long, how much, and how the speed is worked out. The traffic itself is in
//! `win/speedtest.rs`.

use std::time::{Duration, Instant};

/// Cloudflare's public speed test. The only place that names it, so it can be moved.
pub const HOST: &str = "speed.cloudflare.com";
pub const UP_PATH: &str = "/__up";
pub fn down_path(bytes: u32) -> String {
    format!("/__down?bytes={bytes}")
}

/// The most in one request; a new one follows until the time or the limit is reached.
const PIECE: u32 = 25_000_000;
/// One small request comes first and shows how much is worth asking for, as in Cloudflare's own test.
pub const FIRST: u32 = 1_000_000;

/// Upload asks for no less than this. A small piece can wait on this PC as a whole, and then there
/// is nothing to see until all of it has arrived.
pub const LEAST_UP: u32 = 5_000_000;

/// How much one line asks for at this many bytes a second: enough for the whole time, twice over
/// because a short look is too low. Asking a slow line for more only uses up what Cloudflare allows.
pub fn piece(speed: f64) -> u32 {
    (speed * SECONDS * 2.0 / LINES as f64).clamp(FIRST as f64, PIECE as f64) as u32
}

/// The next one of a line that already needs another.
pub fn next_piece(last: u32) -> u32 {
    last.saturating_mul(2).min(PIECE)
}

/// Fast lines need more than one connection to be filled.
pub const LINES: usize = 4;
/// Bytes for download and for upload. A little stays free for what is on its way when it stops.
/// Nearly the same for both, or the upload of a fast line is over before it shows what it keeps up.
pub const LIMITS: [u64; 2] = [155_000_000, 125_000_000];
/// Seconds for each way, at most.
pub const SECONDS: f64 = 5.0;
/// Seconds after which it may end early, once the speed stays the same.
const EARLY: f64 = 2.5;
/// Seconds that must have gone well before a line broke, or what was measured does not count.
const ENOUGH: f64 = 2.0;
/// Seconds to wait for the first byte.
pub const PATIENCE: f64 = 8.0;

/// Seconds of one slice when the speed is worked out.
const SLICE: f64 = 0.5;

/// One way of the test: all bytes that had arrived at some moments, not those only on their way.
#[derive(Default)]
pub struct Meter(Vec<(f64, u64)>);

impl Meter {
    pub fn add(&mut self, seconds: f64, bytes: u64) {
        self.0.push((seconds, bytes));
    }

    /// Megabits a second. The first second does not count, because a connection starts slowly;
    /// on a line so fast that the limit ends it early, the first part does not count.
    ///
    /// What the line keeps up counts, not its best moment: the middle one of all slices when a
    /// burst makes the average too good, and the average when the line has gaps.
    pub fn speed(&self) -> Option<u32> {
        let (end, all) = *self.0.last()?;
        let skip = if end >= 2.0 { 1.0 } else { end * 0.4 };
        let (from, before) = *self.0.iter().find(|p| p.0 >= skip)?;
        if end - from < 0.2 || all <= before {
            return None;
        }
        let average = (all - before) as f64 / (end - from);
        let count = ((end - from) / SLICE + 0.01) as usize;
        let long = (end - from) / count.max(1) as f64;
        let mut slices: Vec<f64> = (0..count).map(|i| (self.at(from + (i + 1) as f64 * long) - self.at(from + i as f64 * long)) / long).collect();
        slices.sort_by(f64::total_cmp);
        let middle = if count < 3 { average } else { (slices[(count - 1) / 2] + slices[count / 2]) / 2.0 };
        let speed = average.min(middle) * 8.0 / 1e6;
        Some((speed.round() as u32).clamp(1, crate::model::Internet::MOST))
    }

    /// The last three slices are within a tenth of each other, so more of the same shows nothing new.
    pub fn is_steady(&self) -> bool {
        let end = self.0.last().map_or(0.0, |p| p.0);
        if end < EARLY {
            return false;
        }
        let slices = [3.0, 2.0, 1.0].map(|i| self.at(end - (i - 1.0) * SLICE) - self.at(end - i * SLICE));
        let (least, most) = slices.iter().fold((f64::MAX, 0.0), |(a, b): (f64, f64), s| (a.min(*s), b.max(*s)));
        most > 0.0 && most - least <= slices.iter().sum::<f64>() / 3.0 * 0.1
    }

    /// The speed up to where a line broke. With one line less the rest looks slower than it is, so
    /// what came later does not count, and too little before it is no speed.
    pub fn speed_until(mut self, broke: Option<f64>) -> Option<u32> {
        if let Some(at) = broke {
            self.0.retain(|p| p.0 <= at);
            if self.0.last()?.0 < ENOUGH - 0.1 {
                return None;
            }
        }
        self.speed()
    }

    /// Bytes at this moment, also between two looks.
    fn at(&self, seconds: f64) -> f64 {
        let next = self.0.partition_point(|p| p.0 < seconds);
        let (Some(b), Some(a)) = (self.0.get(next).or(self.0.last()), self.0.get(next.saturating_sub(1))) else { return 0.0 };
        if b.0 <= a.0 { b.1 as f64 } else { a.1 as f64 + (b.1 - a.1) as f64 * (seconds - a.0) / (b.0 - a.0) }
    }
}

/// How far the test is. Speeds in megabits a second.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Progress {
    Down(Option<u32>),
    Up(Option<u32>),
    Done([u32; 2]),
    Failed(Trouble),
}

/// Why there is no speed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trouble {
    /// Too many tests from this public IP. The seconds to wait, where the server says so.
    Busy(Option<u32>),
    NoInternet,
    NotReached,
    /// An answer that is no good, or a connection that broke.
    NoAnswer,
    /// The way to the internet was closed, or a VPN came on.
    Stopped,
}

/// The public IPs no test may come from for now, until the app ends.
#[derive(Default)]
pub struct Waits(Vec<Waiting>);

struct Waiting {
    out: (u128, Option<String>),
    until: Instant,
    /// The server said how long.
    said: bool,
}

/// How long the button stays off when the server does not say.
const UNSAID: Duration = Duration::from_secs(5 * 60);

impl Waits {
    pub fn add(&mut self, out: (u128, Option<String>), seconds: Option<u32>, now: Instant) {
        self.0.retain(|w| w.until > now && w.out != out);
        let wait = seconds.map_or(UNSAID, |s| Duration::from_secs(s as u64));
        self.0.push(Waiting { out, until: now + wait, said: seconds.is_some() });
    }

    /// Minutes left for a test that comes out there, 0 when nobody knows.
    pub fn minutes(&self, (network, ip): &(u128, Option<String>), now: Instant) -> Option<u32> {
        let same = |w: &&Waiting| w.out.0 == *network || ip.is_some() && w.out.1 == *ip;
        let last = self.0.iter().filter(|w| w.until > now).filter(same).max_by_key(|w| w.until)?;
        Some(if last.said { (last.until - now).as_secs().div_ceil(60).max(1) as u32 } else { 0 })
    }
}

/// Nobody has to wait longer than this, whatever the answer says.
const DAY: u64 = 24 * 60 * 60;

/// What the start of an answer says that is not "200, here it is". `now` as in `wait`.
pub fn turned_away(head: &str, now: u64) -> Trouble {
    let mut lines = head.lines();
    if lines.next().and_then(|l| l.split(' ').nth(1)) != Some("429") {
        return Trouble::NoAnswer;
    }
    let after = lines.take_while(|l| !l.is_empty()).filter_map(|l| l.split_once(':')).find(|(name, _)| name.eq_ignore_ascii_case("retry-after"));
    Trouble::Busy(after.and_then(|(_, v)| wait(v, now)))
}

/// Seconds to wait from "Retry-After": a number, or a day and time in UTC. `now` is in seconds since
/// 1970. Comes from outside, so anything odd is unknown, and nothing is longer than a day.
pub fn wait(after: &str, now: u64) -> Option<u32> {
    let after = after.trim();
    let seconds = if after.bytes().all(|b| b.is_ascii_digit()) { after.parse().ok()? } else { moment(after)?.checked_sub(now)? };
    (seconds > 0).then_some(seconds.min(DAY) as u32)
}

/// "Thu, 31 Dec 2026 05:03:00 GMT" in seconds since 1970.
fn moment(text: &str) -> Option<u64> {
    let mut parts = text.split_once(", ")?.1.split(' ');
    let number = |t: &str, most: u64| t.parse::<u64>().ok().filter(|n| *n <= most);
    let day = number(parts.next()?, 31).filter(|d| *d > 0)?;
    let month = parts.next()?;
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| *m == month)? as u64;
    let year = number(parts.next()?, 9999).filter(|y| *y >= 1970)?;
    let mut clock = parts.next()?.split(':');
    let [h, m, s] = [number(clock.next()?, 23)?, number(clock.next()?, 59)?, number(clock.next()?, 60)?];
    if (parts.next(), parts.next(), clock.next()) != (Some("GMT"), None, None) {
        return None;
    }
    // a year that starts in March has its odd day at the end
    let (y, m0) = if month < 2 { (year - 1, month + 10) } else { (year, month - 2) };
    let days = y * 365 + y / 4 - y / 100 + y / 400 + (m0 * 153 + 2) / 5 + day - 1;
    Some((days - 719_468) * DAY + h * 3600 + m * 60 + s)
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

    /// The speed at each moment, in megabits a second.
    fn line(speed: impl Fn(f64) -> f64) -> u32 {
        let (mut m, mut all) = (Meter::default(), 0.0);
        for i in 0..=100 {
            let t = i as f64 * 0.05;
            m.add(t, all as u64);
            all += speed(t) * 0.05 * 1e6 / 8.0;
        }
        m.speed().unwrap()
    }

    #[test]
    fn what_a_line_keeps_up_counts_not_its_best_moment() {
        let near = |got: u32, want: f64| (got as f64 - want).abs() <= want * 0.02 + 1.0;
        for speed in [2.0, 20.0, 324.0, 2_500.0] {
            assert!(near(line(|_| speed), speed), "steady {speed}: {}", line(|_| speed));
            // some lines are faster for the first seconds
            assert!(near(line(|t| if t < 2.4 { speed * 3.0 } else { speed }), speed), "burst {speed}");
            // up and down around it
            let uneven = line(|t| speed * if (t * 4.0) as u32 % 2 == 0 { 1.4 } else { 0.6 });
            assert!(near(uneven, speed), "uneven {speed}: {uneven}");
            // half of the time nothing comes, so the average is the truth
            let gaps = line(|t| if (t * 10.0) as u32 % 10 < 3 { 0.0 } else { speed });
            assert!(gaps as f64 <= speed * 0.75 + 1.0, "gaps {speed}: {gaps}");
        }
    }

    #[test]
    fn nothing_measured_is_no_speed() {
        assert_eq!(Meter::default().speed(), None);
        assert_eq!(steady(5.0, 9.0, 1e6), None);
        assert_eq!(steady(0.1, 0.0, 1e6), None);
    }

    /// The bytes one way takes on a line that keeps this speed, in megabits a second.
    fn used(speed: f64, limit: u64) -> f64 {
        let (mut m, mut t) = (Meter::default(), 0.0);
        loop {
            let all = t * speed * 1e6 / 8.0;
            m.add(t, all as u64);
            if m.is_steady() || t >= SECONDS || all >= limit as f64 {
                assert!((m.speed().unwrap() as f64 - speed).abs() <= speed * 0.02 + 1.0, "{speed}");
                return all / 1e6;
            }
            t += 0.05;
        }
    }

    #[test]
    fn a_steady_line_uses_less() {
        for (speed, most) in [(50.0, 34.0), (300.0, 194.0), (1000.0, 294.0)] {
            let all = LIMITS.map(|l| used(speed, l)).iter().sum::<f64>() + FIRST as f64 / 1e6;
            println!("{speed} Mbps: {all:.0} MB");
            assert!(all <= most, "{speed}: {all}");
        }
    }

    #[test]
    fn only_a_line_that_stays_the_same_ends_early() {
        let steady = |speed: &dyn Fn(f64) -> f64, end: f64| {
            let (mut m, mut all) = (Meter::default(), 0.0);
            for i in 0..=(end * 20.0) as u32 {
                m.add(i as f64 * 0.05, all as u64);
                all += speed(i as f64 * 0.05) * 1e5;
            }
            m.is_steady()
        };
        assert!(!steady(&|_| 300.0, 2.4) && steady(&|_| 300.0, 2.5));
        // a burst at the start does not pass for the speed
        assert!(!steady(&|t| if t < 2.4 { 900.0 } else { 300.0 }, 2.5));
        assert!(!steady(&|t| t * 100.0, 4.0), "still getting faster");
        assert!(!steady(&|_| 0.0, 4.0) && !Meter::default().is_steady());
    }

    #[test]
    fn nobody_is_asked_for_more_than_the_line_needs() {
        let mbps = |v: f64| piece(v * 1e6 / 8.0);
        assert_eq!([0.0, 2.0, 40.0, 300.0, 9e9].map(mbps), [FIRST, FIRST, 12_500_000, PIECE, PIECE]);
        assert_eq!(piece(f64::INFINITY), PIECE);
        assert_eq!([FIRST, 20_000_000, PIECE].map(next_piece), [2_000_000, PIECE, PIECE]);
    }

    #[test]
    fn a_line_that_breaks_gives_no_speed_that_is_too_low() {
        // four lines, and from `at` on only one of them
        let broken = |at: f64| {
            let (mut m, mut all) = (Meter::default(), 0.0);
            for i in 0..=100 {
                let t = i as f64 * 0.05;
                m.add(t, all as u64);
                all += if t < at { 400.0 } else { 100.0 } * 0.05 * 1e6 / 8.0;
            }
            m.speed_until(Some(at))
        };
        for (at, speed) in [(0.0, None), (1.0, None), (1.8, None), (2.0, Some(400)), (3.7, Some(400)), (5.0, Some(400))] {
            assert_eq!(broken(at), speed, "{at}");
        }
        assert_eq!(Meter::default().speed_until(Some(3.0)), None);
    }

    #[test]
    fn how_long_to_wait_comes_from_outside() {
        let now = 1_798_691_400; // Thu, 31 Dec 2026 04:30:00
        for (said, seconds) in [
            ("1904", Some(1904)),
            (" 60 ", Some(60)),
            ("999999999", Some(86_400)),
            ("Thu, 31 Dec 2026 05:03:00 GMT", Some(1980)),
            ("Fri, 01 Jan 2027 00:00:00 GMT", Some(70_200)),
            ("Wed, 29 Feb 2040 00:00:00 GMT", Some(86_400)),
            // already over, or nonsense
            ("0", None),
            ("Thu, 31 Dec 2026 04:29:00 GMT", None),
            ("", None),
            ("-5", None),
            ("1.5", None),
            ("99999999999999999999999", None),
            ("soon", None),
            ("Thu, 00 Dec 2026 05:03:00 GMT", None),
            ("Thu, 31 Dec 2026 05:03:00 GMT GMT", None),
            ("Thu, 31 Dec 2026 05:03 GMT", None),
            ("Thu, 31 Dez 2026 05:03:00 GMT", None),
            ("Thu, 31 Dec 1899 05:03:00 GMT", None),
        ] {
            assert_eq!(wait(said, now), seconds, "{said:?}");
        }
        assert_eq!(moment("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
        assert_eq!(moment("Tue, 29 Feb 2000 23:59:59 GMT"), Some(951_868_799));
    }

    #[test]
    fn a_refusal_holds_for_all_networks_with_the_same_way_out() {
        let (now, ip) = (Instant::now(), |t: &str| Some(t.to_string()));
        let later = |s: u64| now + Duration::from_secs(s);
        let mut waits = Waits::default();
        assert_eq!(waits.minutes(&(1, None), now), None);
        waits.add((1, ip("192.0.2.1")), Some(1904), now);
        assert_eq!(waits.minutes(&(1, None), now), Some(32));
        assert_eq!(waits.minutes(&(2, ip("192.0.2.1")), later(1800)), Some(2), "another adapter behind the same router");
        assert_eq!(waits.minutes(&(1, None), later(1903)), Some(1));
        assert_eq!(waits.minutes(&(1, None), later(1904)), None);
        for other in [(2, None), (2, ip("192.0.2.2"))] {
            assert_eq!(waits.minutes(&other, now), None);
        }
        waits.add((2, None), None, now);
        assert_eq!([(1, None), (2, None), (3, None)].map(|o| waits.minutes(&o, now)), [Some(32), Some(0), None]);
        assert_eq!(waits.minutes(&(2, None), later(300)), None);
    }

    #[test]
    fn a_refusal_is_told_from_a_bad_answer() {
        let of = |head: &str| turned_away(head, 0);
        assert_eq!(of("HTTP/1.1 429 Too Many Requests\r\nServer: x\r\nretry-AFTER: 1904\r\n\r\n"), Trouble::Busy(Some(1904)));
        assert_eq!(of("HTTP/1.1 429 Too Many Requests\r\n\r\nRetry-After: 5"), Trouble::Busy(None), "that is not the head");
        assert_eq!(of("HTTP/1.1 429 Too Many Requests\r\nRetry-After: later\r\n\r\n"), Trouble::Busy(None));
        for bad in ["", "429", "HTTP/1.1 503 Busy\r\nRetry-After: 9\r\n\r\n", "HTTP/1.1 4290 x\r\n\r\n"] {
            assert_eq!(of(bad), Trouble::NoAnswer, "{bad:?}");
        }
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
