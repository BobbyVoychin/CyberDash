// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Takes the readings once a second, away from the windows, so nothing on the screen ever waits.

mod apps;
mod counters;
mod cpu;
mod drives;
mod firmware;
mod gpu;
mod heat;
mod net;
mod ram;

use super::system::{Clocks, ahead_of_utc, is_same_zone, utc, zone_of};
use super::{WM_READINGS, WM_TOWNS, WM_UPDATE, web};
use crate::model::*;
use crate::readings::{Heat, Readings, State, Weather, gigabytes};
use crate::update::{self, Update};
use crate::weather;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// What has to be measured. Hidden things are left out.
#[derive(Clone, PartialEq, Default)]
pub struct Want {
    settings: Settings,
    covered: bool,
}

impl Want {
    pub fn from(settings: &Settings, covered: bool) -> Self {
        Want { settings: settings.clone(), covered }
    }

    fn part(&self, s: Section, d: u8) -> bool {
        !self.covered && self.settings.shows(s, d)
    }

    fn graph(&self, s: Section) -> bool {
        self.settings.shows(s, part::GRAPH)
    }

    /// The main number is needed for the number, the bar, the colour of the icon and the graph.
    fn main(&self, s: Section) -> bool {
        self.graph(s) || (!self.covered && self.settings.has(s))
    }
}

struct Shared {
    want: Mutex<Want>,
    now: Mutex<Readings>,
    towns: Mutex<Option<Option<Vec<Town>>>>,
    zones: Mutex<Option<Option<Vec<Choice>>>>,
    /// The last search; answers to older ones are dropped.
    search: Mutex<String>,
    update: Mutex<Update>,
    weather: Arc<Online<Forecasts>>,
    spot: Arc<Online<Spot>>,
    public_ip: Arc<Online<String>>,
    wake: Condvar,
    window: isize,
}

/// A thread that stopped halfway leaves its numbers behind; they are still usable.
fn open<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Shared {
    fn tell(&self, msg: u32) {
        unsafe { _ = PostMessageW(Some(HWND(self.window as _)), msg, WPARAM(0), LPARAM(0)) };
    }
}

pub struct Reader(Arc<Shared>);

impl Reader {
    pub fn start(window: HWND) -> Self {
        let shared = Arc::new(Shared {
            want: Mutex::default(),
            now: Mutex::default(),
            towns: Mutex::default(),
            zones: Mutex::default(),
            search: Mutex::default(),
            update: Mutex::default(),
            weather: Arc::default(),
            spot: Arc::default(),
            public_ip: Arc::default(),
            wake: Condvar::new(),
            window: window.0 as isize,
        });
        Reader(shared)
    }

    /// Starts reading and waits a moment for the first numbers.
    pub fn first(&self) -> Readings {
        let shared = self.0.clone();
        _ = std::thread::Builder::new().name("readings".into()).stack_size(256 * 1024).spawn(move || work(&shared));
        let (now, _) =
            self.0.wake.wait_timeout_while(open(&self.0.now), Duration::from_secs(2), |n| n.clock.date.is_empty()).unwrap_or_else(|e| e.into_inner());
        now.clone()
    }

    pub fn want(&self, want: Want) {
        *open(&self.0.want) = want;
    }

    pub fn latest(&self) -> Readings {
        open(&self.0.now).clone()
    }

    pub fn find_town(&self, name: String) {
        let shared = self.0.clone();
        *open(&shared.search) = name.clone();
        in_background(move || {
            let found = web::get(weather::TOWN_HOST, &weather::town_path(&name)).and_then(|t| weather::read_towns(&t, &name));
            if *open(&shared.search) == name {
                *open(&shared.towns) = Some(found);
                shared.tell(WM_TOWNS);
            }
        });
    }

    /// Finds towns for the second time zone, each with its own zone.
    pub fn find_zone(&self, name: String) {
        let shared = self.0.clone();
        // marked, so it is never taken for a search of the weather
        let search = format!("zone {name}");
        *open(&shared.search) = search.clone();
        in_background(move || {
            let found = places(&name);
            if *open(&shared.search) == search {
                *open(&shared.zones) = Some(found);
                shared.tell(WM_TOWNS);
            }
        });
    }

    pub fn zones(&self) -> Option<Option<Vec<Choice>>> {
        open(&self.0.zones).take()
    }

    /// Asks once whether a newer version is out.
    pub fn find_update(&self) {
        let shared = self.0.clone();
        in_background(move || {
            *open(&shared.update) = update::read(web::get(update::HOST, update::PATH).as_deref());
            shared.tell(WM_UPDATE);
        });
    }

    pub fn update(&self) -> Update {
        *open(&self.0.update)
    }

    /// The answer to the last search; nothing inside means it failed.
    pub fn towns(&self) -> Option<Option<Vec<Town>>> {
        open(&self.0.towns).take()
    }
}

/// Only towns where Windows has the same time as the weather service: a country may have changed its
/// time while the PC still has the old one. Nothing when there was no answer.
pub fn places(name: &str) -> Option<Vec<Choice>> {
    let found = weather::read_places(&web::get(weather::TOWN_HOST, &weather::town_path(name))?, name, zone_of)?;
    if found.is_empty() {
        return Some(Vec::new());
    }
    let hours = weather::read_hours(&web::get(weather::WEATHER_HOST, &weather::hours_path(&found))?);
    if hours.len() != found.len() || hours.iter().all(Option::is_none) {
        return None;
    }
    let sure = found.into_iter().zip(hours).filter_map(|(p, h)| {
        let h = h.filter(|h| ahead_of_utc(&p.zone.id) == Some(*h))?;
        Some((p.zone, utc(h)))
    });
    Some(sure.collect())
}

/// False when Windows could not start another thread.
pub fn in_background(f: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new().name("web".into()).stack_size(256 * 1024).spawn(f).is_ok()
}

/// The weather with the place it is for.
type Forecasts = Vec<((f32, f32), Weather)>;

/// Something from the internet that is asked again now and then.
struct Online<T> {
    /// What it was asked for, such as the town, with the answer and its time.
    answer: Mutex<Option<(String, T, Instant)>>,
    busy: AtomicBool,
}

impl<T> Default for Online<T> {
    fn default() -> Self {
        Online { answer: Mutex::default(), busy: AtomicBool::new(false) }
    }
}

/// When to ask again.
#[derive(Default)]
struct Due {
    key: String,
    next: Option<Instant>,
}

impl<T: Clone + Send + 'static> Online<T> {
    /// The newest answer, and whether it is for this key: the one before stays until then. Asks again
    /// when it is time to, without waiting for it. Nothing goes online when `key` is empty.
    fn read(
        self: &Arc<Self>,
        due: &mut Due,
        key: Option<String>,
        [every, old]: [Duration; 2],
        ask: impl FnOnce() -> Option<T> + Send + 'static,
    ) -> Option<(bool, T)> {
        let Some(key) = key else {
            *due = Due::default();
            *open(&self.answer) = None;
            return None;
        };
        let now = Instant::now();
        if due.key != key {
            *due = Due { key: key.clone(), next: None };
        }
        if due.next.is_none_or(|t| t <= now) && !self.busy.swap(true, Relaxed) {
            // tried again after a minute; a good answer moves this further away
            due.next = Some(now + Duration::from_secs(60));
            let (me, key) = (self.clone(), key.clone());
            let started = in_background(move || {
                if let Some(v) = ask() {
                    *open(&me.answer) = Some((key, v, Instant::now()));
                }
                me.busy.store(false, Relaxed);
            });
            if !started {
                self.busy.store(false, Relaxed);
            }
        }
        let answer = open(&self.answer);
        // an old forecast is better than none for a while, for example on a train
        let (k, v, when) = answer.as_ref().filter(|a| now.duration_since(a.2) < every + old)?;
        let same = *k == key;
        if same && now.duration_since(*when) < Duration::from_secs(60) {
            due.next = Some(*when + every);
        }
        Some((same, v.clone()))
    }
}

/// How often to ask, and how much longer an answer is kept when the next one fails.
const WEATHER_EVERY: [Duration; 2] = [Duration::from_secs(30 * 60), Duration::from_secs(2 * 3600)];
/// An address that could not be checked is hidden soon; two minutes leave time for a second try.
const PUBLIC_IP_EVERY: [Duration; 2] = [Duration::from_secs(3600), Duration::from_secs(120)];
/// A city stays where it is. Its place is kept in the settings as soon as it is known.
const SPOT_EVERY: [Duration; 2] = [Duration::from_secs(24 * 3600), Duration::ZERO];
/// Seconds between two looks at all running apps.
const APPS_EVERY: u32 = 5;

fn work(shared: &Shared) {
    // the network name comes from a COM service
    _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut clocks = Clocks::default();
    let (mut cpu, mut gpu, mut net) = (cpu::Cpu::default(), gpu::Gpu::default(), net::Net::default());
    let (mut drives, mut apps) = (drives::Drives::default(), apps::Apps::default());
    let (mut weather_due, mut spot_due, mut ip_due) = (Due::default(), Due::default(), Due::default());
    let mut heat = Heat::default();
    let mut fitted = None;
    let mut tick = 0u32;
    let mut next = Instant::now();
    loop {
        let want = open(&shared.want).clone();
        let mut new = open(&shared.now).clone();
        new.clock = clocks.read(want.settings.zone.as_ref().map(|z| z.id.as_str()));
        if want.main(Section::Cpu) {
            cpu.read(&want, &mut new.cpu);
        }
        if want.main(Section::Ram) {
            ram::read(&mut new.ram);
            if want.part(Section::Ram, part::FOURTH) {
                new.ram.kind = fitted.get_or_insert_with(ram::fitted).clone();
            }
        }
        if want.main(Section::Gpu) {
            gpu.read(&want, &mut new.gpu);
        }
        drives.read(&want, &mut new.drives);
        net.read(&want, &mut new);
        let top = |s| want.part(s, part::FIRST) || want.part(s, part::THIRD);
        if (top(Section::Cpu) || top(Section::Ram) || top(Section::Gpu)) && (tick < 3 || tick.is_multiple_of(APPS_EVERY)) {
            apps.read();
            let percent = |(name, v): (String, f32)| (name, if v < 0.5 { "<1%".into() } else { format!("{}%", v.round()) });
            [new.cpu.top, new.cpu.second] = apps.most_cpu(cpu.threads()).map(|a| a.map(percent));
            [new.ram.top, new.ram.second] = apps.most_ram().map(|a| a.map(|(name, v)| (name, format!("{} GB", gigabytes(v)))));
            [new.gpu.top, new.gpu.second] = gpu.top(&apps).map(|a| a.map(percent));
        }

        let town = want.settings.town.clone().filter(|_| want.settings.wants_weather());
        let here = town.map(|t| (t.lat, t.lon));
        let zone = want.settings.zone_with_weather().cloned();
        let there = zone.as_ref().and_then(|z| if let Spot::At(lat, lon) = z.spot { Some((lat, lon)) } else { None });
        let places: Vec<_> = here.into_iter().chain(there).collect();
        let key = here.map(|_| weather::weather_path(&places));
        let path = key.clone().unwrap_or_default();
        let answer = shared.weather.read(&mut weather_due, key, WEATHER_EVERY, move || {
            let all = weather::read_weather(&web::get(weather::WEATHER_HOST, &path)?);
            // the town counts; the other place may fail
            all.first()?.as_ref()?;
            Some(places.into_iter().zip(all).filter_map(|(p, w)| Some((p, w?))).collect())
        });
        let at = |place: Option<(f32, f32)>| answer.as_ref()?.1.iter().find(|(p, _)| Some(*p) == place).map(|(_, w)| w.clone());
        (new.weather, new.there) = (at(here), at(there));
        let lost = zone.filter(|z| z.spot == Spot::Unknown);
        let key = lost.as_ref().map(|z| format!("{}, {}", z.id, z.city));
        let ask = lost.clone();
        let spot = shared.spot.read(&mut spot_due, key, SPOT_EVERY, move || {
            let z = ask?;
            let city = weather::searched(&z.city);
            weather::read_spot(&web::get(weather::TOWN_HOST, &weather::town_path(city))?, city, |world| is_same_zone(world, &z.id))
        });
        new.placed = lost.zip(spot.filter(|s| s.0)).map(|(z, (_, spot))| Zone { spot, ..z });
        // asked again when the connection changes, since the address then changes too
        let key = (want.settings.wants_public_ip() && new.net.state == State::Online).then(|| net.changes.to_string());
        let ip = shared.public_ip.read(&mut ip_due, key, PUBLIC_IP_EVERY, || weather::read_public_ip(&web::get("1.1.1.1", "/cdn-cgi/trace")?));
        new.net.public_ip = ip.filter(|a| a.0).map(|a| a.1);

        new.fried = heat.add(&new, |s| want.part(s, part::TEMPERATURE));
        remember(&want, &mut new);
        *open(&shared.now) = new;
        shared.wake.notify_all();
        shared.tell(WM_READINGS);
        tick = tick.wrapping_add(1);
        next += Duration::from_secs(1);
        let now = Instant::now();
        if next < now {
            next = now; // after sleep, do not catch up on missed seconds
        }
        std::thread::sleep(next - now);
    }
}

/// Adds this second to the graphs that are switched on.
fn remember(want: &Want, new: &mut Readings) {
    new.history.keep(|s| want.graph(s));
    let mut lines = vec![
        (Section::Cpu, new.cpu.used, None),
        (Section::Ram, new.ram.used, None),
        (Section::Gpu, new.gpu.used, None),
        (Section::Net, new.net.down, new.net.up),
    ];
    lines.extend(new.drives.iter().map(|d| (d.section(), d.read, d.write)));
    lines.extend(new.adapters.iter().map(|n| (Section::Adapter(n.id), n.down, n.up)));
    for (s, first, second) in lines {
        for (line, v) in [(false, first), (true, second)] {
            if let Some(v) = v.filter(|_| want.graph(s)) {
                new.history.add(s, line, v);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run with: cargo test --release timings -- --ignored --nocapture
    #[test]
    #[ignore = "prints how long each reading takes on this PC"]
    fn timings() {
        let mut s = Settings::default();
        s.set_mode(Mode::Nightmare, &[Section::Cpu, Section::Ram, Section::Gpu, Section::Drive('C'), Section::Drive('D'), Section::Net]);
        let want = Want::from(&s, false);
        let mut r = Readings::default();
        let (mut cpu, mut gpu, mut net) = (cpu::Cpu::default(), gpu::Gpu::default(), net::Net::default());
        let (mut drives, mut apps, mut clocks) = (drives::Drives::default(), apps::Apps::default(), Clocks::default());
        for round in 0..12 {
            let mut line = format!("{round:2}");
            let mut time = |name: &str, f: &mut dyn FnMut()| {
                let t = Instant::now();
                f();
                line += &format!("  {name} {:.2}", t.elapsed().as_secs_f64() * 1000.0);
            };
            time("clock", &mut || r.clock = clocks.read(Some("FLE Standard Time")));
            time("cpu", &mut || cpu.read(&want, &mut r.cpu));
            time("ram", &mut || ram::read(&mut r.ram));
            time("gpu", &mut || gpu.read(&want, &mut r.gpu));
            time("drives", &mut || drives.read(&want, &mut r.drives));
            time("net", &mut || net.read(&want, &mut r));
            time("apps", &mut || apps.read());
            time("graphs", &mut || remember(&want, &mut r));
            println!("{line}");
            std::thread::sleep(Duration::from_millis(300));
        }
    }
}
