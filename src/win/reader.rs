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
pub use net::is_hidden;
mod ram;

use super::system::{CLOCKS, Clocks, ahead_of_utc, is_same_zone, languages, zone_of};
use super::{WM_READINGS, WM_TOWNS, WM_UPDATE, store, web};
use crate::model::*;
use crate::readings::{Heat, Readings, State, Weather, gigabytes};
use crate::update::{self, Update};
use crate::weather;
use net::Road;
use std::collections::HashMap;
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
    towns: Mutex<Option<Option<Vec<Choice>>>>,
    /// The last search; answers to older ones are dropped.
    search: Mutex<String>,
    update: Mutex<Update>,
    weather: Arc<Online<Forecasts>>,
    /// What is still missing of the towns of the two clocks.
    lost: [Arc<Online<Town>>; 2],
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

    fn updated(&self, now: Update) {
        *open(&self.update) = now;
        self.tell(WM_UPDATE);
    }
}

pub struct Reader(Arc<Shared>);

impl Reader {
    pub fn start(window: HWND) -> Self {
        let shared = Arc::new(Shared {
            want: Mutex::default(),
            now: Mutex::default(),
            towns: Mutex::default(),
            search: Mutex::default(),
            update: Mutex::default(),
            weather: Arc::default(),
            lost: Default::default(),
            public_ip: Arc::default(),
            wake: Condvar::new(),
            window: window.0 as isize,
        });
        Reader(shared)
    }

    /// Starts reading.
    pub fn begin(&self) {
        let shared = self.0.clone();
        _ = std::thread::Builder::new().name("readings".into()).stack_size(256 * 1024).spawn(move || work(&shared));
    }

    /// Starts reading and waits a moment for the first numbers, where nobody knows yet what the
    /// dashboard will look like.
    pub fn first(&self) -> Readings {
        self.begin();
        let (now, _) = self.0.wake.wait_timeout_while(open(&self.0.now), Duration::from_secs(2), |n| !n.whole).unwrap_or_else(|e| e.into_inner());
        now.clone()
    }

    pub fn want(&self, want: Want) {
        *open(&self.0.want) = want;
    }

    pub fn latest(&self) -> Readings {
        open(&self.0.now).clone()
    }

    /// Finds towns, each with its own zone. `language` is the one the name is written in.
    pub fn find_town(&self, name: String, language: &'static str) {
        let shared = self.0.clone();
        *open(&shared.search) = name.clone();
        in_background(move || {
            let found = towns(&name, language);
            if *open(&shared.search) == name {
                *open(&shared.towns) = Some(found);
                shared.tell(WM_TOWNS);
            }
        });
    }

    /// Asks once whether a newer version is out: the Microsoft Store if it came from there, else GitHub.
    pub fn find_update(&self) {
        let shared = self.0.clone();
        in_background(move || {
            let found = match store::package() {
                Some(_) => store::find_update(shared.window),
                None => update::read(web::get(update::HOST, update::PATH).as_deref()),
            };
            shared.updated(found);
        });
    }

    /// Only for a copy from the Microsoft Store, after it said that it has a newer one.
    pub fn install_update(&self, window: HWND) {
        *open(&self.0.update) = Update::Installing;
        let shared = self.0.clone();
        store::install_update(window.0 as isize, move |now| shared.updated(now));
    }

    pub fn update(&self) -> Update {
        *open(&self.0.update)
    }

    /// The answer to the last search; nothing inside means it failed.
    pub fn towns(&self) -> Option<Option<Vec<Choice>>> {
        open(&self.0.towns).take()
    }
}

/// Only towns where Windows has the same time as the weather service: a country may have changed its
/// time while the PC still has the old one. Nothing when there was no answer.
pub fn towns(name: &str, language: &str) -> Option<Vec<Choice>> {
    let found = weather::read_towns(&web::get(weather::TOWN_HOST, &weather::town_path(name, language))?, name, zone_of)?;
    if found.is_empty() {
        return Some(Vec::new());
    }
    let hours = weather::read_hours(&web::get(weather::WEATHER_HOST, &weather::hours_path(&found))?);
    if hours.len() != found.len() || hours.iter().all(Option::is_none) {
        return None;
    }
    let sure = found.into_iter().zip(hours).filter_map(|(f, h)| {
        let h = h.filter(|h| ahead_of_utc(&f.town.zone) == Some(*h))?;
        Some((f.town, crate::readings::utc(h)))
    });
    Some(sure.collect())
}

/// Looks up what is missing of a town: the zone of one from before 1.6.1, or the place of a city out
/// of the list of Windows. A town that is not found stays as it was, or has no place.
fn complete(town: Town) -> Option<Town> {
    if town.zone.is_empty() {
        let all = towns(&town.name, weather::language(&town.name, &languages()))?;
        return Some(all.into_iter().map(|c| c.0).find(|t| t.spot == town.spot).map_or(town.clone(), |t| Town { zone: t.zone, ..town }));
    }
    let city = weather::searched(town.short());
    let answer = web::get(weather::TOWN_HOST, &weather::town_path(city, weather::language(city, &languages())))?;
    let spot = weather::read_spot(&answer, city, |world| is_same_zone(world, &town.zone))?;
    Some(Town { spot, ..town })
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
    /// Asks for this key in a row that nothing came of.
    tries: u32,
}

impl Due {
    /// The internet is back, as some seconds after the PC started: what failed is asked again now.
    fn soon(&mut self) {
        if self.tries > 0 {
            (self.next, self.tries) = (None, 0);
        }
    }
}

/// How often to ask, how much longer an answer is kept when the next one fails, and how long to
/// wait after the second failure in a row. After the first it is a minute.
#[derive(Clone, Copy)]
struct Often {
    every: Duration,
    old: Duration,
    failing: Duration,
}

const fn seconds(every: u64, old: u64, failing: u64) -> Often {
    Often { every: Duration::from_secs(every), old: Duration::from_secs(old), failing: Duration::from_secs(failing) }
}

impl<T: Clone + Send + 'static> Online<T> {
    /// The newest answer, and whether it is for this key: the one before stays until then. Asks again
    /// when it is time to, without waiting for it. Nothing goes online when `key` is empty.
    fn read(
        self: &Arc<Self>,
        due: &mut Due,
        key: Option<String>,
        Often { every, old, failing }: Often,
        ask: impl FnOnce() -> Option<T> + Send + 'static,
    ) -> Option<(bool, T)> {
        let Some(key) = key else {
            *due = Due::default();
            *open(&self.answer) = None;
            return None;
        };
        let now = Instant::now();
        if due.key != key {
            *due = Due { key: key.clone(), ..Due::default() };
        }
        if due.next.is_none_or(|t| t <= now) && !self.busy.swap(true, Relaxed) {
            // a good answer moves this further away
            due.next = Some(now + if due.tries == 0 { Duration::from_secs(60) } else { failing });
            due.tries += 1;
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
            (due.next, due.tries) = (Some(*when + every), 0);
        }
        Some((same, v.clone()))
    }
}

const WEATHER_EVERY: Often = seconds(30 * 60, 2 * 3600, 60);
/// An address that could not be checked is hidden soon; two minutes leave time for a second try.
const PUBLIC_IP_EVERY: Often = seconds(3600, 120, 60);
/// Over one adapter: not again and again where it does not work, and hardly ever where it costs.
const OWN_IP_EVERY: Often = seconds(3600, 120, 3600);
const METERED_IP_EVERY: Often = seconds(24 * 3600, 120, 24 * 3600);
/// A town stays where it is. What was looked up is kept in the settings as soon as it is known.
const LOST_EVERY: Often = seconds(24 * 3600, 0, 60);
/// Says which address the question came from.
const IP_HOST: &str = "1.1.1.1";
const IP_PATH: &str = "/cdn-cgi/trace";
/// Seconds between two looks at all running apps.
const APPS_EVERY: u32 = 5;

fn work(shared: &Shared) {
    // the network name comes from a COM service
    _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut clocks = Clocks::default();
    let (mut cpu, mut gpu, mut net) = (cpu::Cpu::default(), gpu::Gpu::default(), net::Net::default());
    let (mut drives, mut apps) = (drives::Drives::default(), apps::Apps::default());
    let (mut weather_due, mut lost_due, mut ip_due) = (Due::default(), [Due::default(), Due::default()], Due::default());
    let mut own_ips: HashMap<u128, (Arc<Online<String>>, Due)> = HashMap::new();
    let mut heat = Heat::default();
    let mut fitted = None;
    let mut tick = 0u32;
    let mut was_online = true;
    let mut next = Instant::now();
    loop {
        let want = open(&shared.want).clone();
        let mut new = open(&shared.now).clone();
        new.clock = clocks.of(&want.settings);
        new.towns = CLOCKS.map(|c| want.settings.town(c).cloned());
        if want.main(Section::Cpu) {
            cpu.read(&want, &mut new.cpu);
        }
        if want.main(Section::Ram) {
            ram::read(&mut new.ram);
            if want.part(Section::Ram, part::FOURTH) {
                new.ram.kind = fitted.get_or_insert_with(ram::fitted).clone();
            }
        }
        // On a PC that is just starting each of these can take seconds, so what is there is shown
        // already. The graphics take the longest and come last.
        let so_far = |new: &Readings| {
            if !new.whole {
                *open(&shared.now) = new.clone();
                shared.tell(WM_READINGS);
            }
        };
        so_far(&new);
        drives.read(&want, &mut new.drives);
        so_far(&new);
        net.read(&want, &mut new);
        so_far(&new);
        let online = new.net.state == State::Online && new.net.id != 0;
        if online && !std::mem::replace(&mut was_online, online) {
            let own = own_ips.values_mut().map(|v| &mut v.1);
            [&mut weather_due, &mut ip_due].into_iter().chain(&mut lost_due).chain(own).for_each(Due::soon);
        }
        was_online = online;
        gpu.read(&want, &mut new);
        let top = |s| want.part(s, part::FIRST) || want.part(s, part::THIRD);
        if new.sections().into_iter().any(|s| matches!(s, Section::Cpu | Section::Ram | Section::Gpu | Section::Card(_)) && top(s))
            && (tick < 3 || tick.is_multiple_of(APPS_EVERY))
        {
            apps.read();
            let share = |v: f32| if v > 0.0 && v < 0.5 { "<1%".into() } else { format!("{}%", v.round()) };
            let percent = |(name, v)| (name, share(v));
            [new.cpu.top, new.cpu.second] = apps.most_cpu(cpu.threads()).map(|a| a.map(percent));
            [new.ram.top, new.ram.second] = apps.most_ram().map(|a| a.map(|(name, v)| (name, format!("{} GB", gigabytes(v)))));
            gpu.top(&want, &apps, |s, two| {
                if let Some(g) = new.graphics_mut(s) {
                    [g.top, g.second] = two.map(|a| a.map(percent));
                }
            });
        }

        // one request for both clocks
        let wanted = CLOCKS.map(|c| want.settings.weather_town(c));
        let at = wanted.map(|t| t.and_then(Town::place));
        let places: Vec<_> = at.into_iter().flatten().collect();
        let key = (!places.is_empty()).then(|| weather::weather_path(&places));
        let path = key.clone().unwrap_or_default();
        let answer = shared.weather.read(&mut weather_due, key, WEATHER_EVERY, move || {
            let all = weather::read_weather(&web::get(weather::WEATHER_HOST, &path)?);
            // the first place counts; the other one may fail
            all.first()?.as_ref()?;
            Some(places.into_iter().zip(all).filter_map(|(p, w)| Some((p, w?))).collect())
        });
        let of = |place: Option<(f32, f32)>| answer.as_ref()?.1.iter().find(|(p, _)| Some(*p) == place).map(|(_, w)| w.clone());
        [new.weather, new.there] = at.map(of);
        for (i, due) in lost_due.iter_mut().enumerate() {
            let lost = wanted[i].filter(|t| t.is_lost()).cloned();
            let key = lost.as_ref().map(|t| format!("{}, {}", t.zone, t.name));
            let found = shared.lost[i].read(due, key, LOST_EVERY, move || complete(lost?));
            new.completed[i] = found.filter(|f| f.0).map(|f| f.1);
        }
        // asked again when the connection changes, since the address then changes too
        let (mut usual, mut usual_at) = (None, 0);
        // a VPN that carries the traffic shows its address itself, or else the main network does
        let shows = |s| want.settings.shows(s, part::FOURTH);
        let below = !new.vpn_in_use.is_some_and(|id| new.net.id != id && shows(Section::Adapter(id)));
        for (n, main) in [(&mut new.net, true)].into_iter().chain(new.adapters.iter_mut().map(|n| (n, false))) {
            let section = if main { Section::Net } else { Section::Adapter(n.id) };
            let road = if shows(section) { net.road(n, main && below) } else { Road::Closed };
            let mut key = None;
            match road {
                Road::Closed => {}
                Road::Usual(way) => (usual, usual_at) = (Some(way), n.id),
                Road::Own(way) => key = Some(way),
            }
            if key.is_none() && !own_ips.contains_key(&n.id) {
                continue;
            }
            let (online, due) = own_ips.entry(n.id).or_default();
            let (id, often) = (n.id, if n.metered { METERED_IP_EVERY } else { OWN_IP_EVERY });
            let ip = online.read(due, key, often, move || weather::read_public_ip(&web::get_over(id, IP_HOST, IP_PATH, || !net::is_hidden())?));
            n.public_ip = ip.filter(|a| a.0).map(|a| a.1);
        }
        own_ips.retain(|id, _| new.net.id == *id || new.adapters.iter().any(|n| n.id == *id));
        let asked = usual.is_some();
        let same_way = net.same_way();
        // an answer that came as the way changed could be of the one or of the other
        let ip = shared.public_ip.read(&mut ip_due, usual, PUBLIC_IP_EVERY, || weather::read_public_ip(&web::get(IP_HOST, IP_PATH)?).filter(|_| same_way()));
        if let Some(n) = [&mut new.net].into_iter().chain(&mut new.adapters).find(|n| asked && n.id == usual_at) {
            n.public_ip = ip.filter(|a| a.0).map(|a| a.1);
        }

        new.whole = true;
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
    lines.extend((2..).zip(&new.cards).map(|(n, g)| (Section::Card(n), g.used, None)));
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
            time("clock", &mut || r.clock = clocks.read([None, Some("FLE Standard Time")]));
            time("cpu", &mut || cpu.read(&want, &mut r.cpu));
            time("ram", &mut || ram::read(&mut r.ram));
            time("gpu", &mut || gpu.read(&want, &mut r));
            time("drives", &mut || drives.read(&want, &mut r.drives));
            time("net", &mut || net.read(&want, &mut r));
            time("apps", &mut || apps.read());
            time("graphs", &mut || remember(&want, &mut r));
            println!("{line}");
            std::thread::sleep(Duration::from_millis(300));
        }
    }
}
