// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The graphics cards: use, memory, temperature and speed. The main section shows the one with the
//! most work, until another one gets a section of its own: then each keeps its card.

use super::Want;
use super::apps::{Apps, nice_name, two_most};
use super::counters::Counters;
use crate::model::{Section, part, plain};
use crate::readings::{self, Limits, Readings, Temperature};
use std::collections::HashMap;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::DXCore::{DXCoreCreateAdapterFactory, IDXCoreAdapter, IDXCoreAdapterFactory, IsIntegrated};
use windows::Win32::Graphics::Dxgi::*;

/// Less than this is never a real card, only a small part of the RAM set aside.
const HALF_A_GB: usize = 512 << 20;

struct Card {
    luid: LUID,
    name: String,
    memory: Memory,
    /// It has given a speed at least once, so after a missed reading the name does not take its place.
    knows_speed: Option<bool>,
    busy: Busy,
}

/// In bytes.
struct Memory {
    /// Of the card itself. For graphics inside the processor: the RAM set aside as the PC starts.
    own: usize,
    /// The most it may take of the rest of the RAM.
    ram: usize,
    /// It has no memory of its own.
    shares: bool,
}

impl Memory {
    /// `integrated` is what Windows says, if it knows.
    fn new(own: usize, ram: usize, integrated: Option<bool>) -> Self {
        Memory { own, ram, shares: integrated == Some(true) || own < HALF_A_GB }
    }

    /// Used and at most, in GB. A card counts only its own memory. Graphics that share the RAM count
    /// what was set aside and what they borrow, so it does not matter how the maker divided the two.
    fn count(&self, used_own: f64, used_ram: f64) -> (f32, Option<f32>) {
        let gb = |v: f64| (v / (1u64 << 30) as f64) as f32;
        let (used, most) = if self.shares { (used_own + used_ram, self.own + self.ram) } else { (used_own, self.own) };
        let (used, most) = (gb(used), gb(most as f64));
        // makers say 8 GB when it is a little less
        let most = Some(if most >= 1.0 { most.round() } else { most }).filter(|m| *m > 0.0);
        (most.map_or(used, |m| used.min(m)), most)
    }
}

/// Whether Windows says that these graphics are inside the processor.
fn is_integrated(luid: LUID) -> Option<bool> {
    let mut yes = 0u8;
    unsafe {
        let all: IDXCoreAdapterFactory = DXCoreCreateAdapterFactory().ok()?;
        let one: IDXCoreAdapter = all.GetAdapterByLuid(&luid).ok()?;
        one.GetProperty(IsIntegrated, size_of_val(&yes), &mut yes as *mut _ as _).ok()?;
    }
    Some(yes != 0)
}

#[derive(Default)]
pub struct Gpu {
    counters: Option<Counters>,
    /// Tells when a card came or went, or its driver was updated.
    factory: Option<IDXGIFactory1>,
    /// The main one first.
    cards: Vec<Card>,
    /// Which card the main section shows, kept until another one is clearly busier.
    shown: usize,
    /// Wait this many seconds before looking for a card again.
    wait: u32,
}

/// Which apps used a card since the last look at them.
#[derive(Default)]
struct Busy {
    /// Added up over the seconds, by process and part of the card: with little to draw, most apps use
    /// nothing in any one second.
    used: HashMap<(u32, String), f32>,
    seconds: u32,
    /// The apps shown last.
    shown: Vec<String>,
}

impl Busy {
    /// The two busiest on average, then starts anew. On a quiet PC often only one app draws, or none.
    /// Then the apps shown before keep their place at 0 while they run, and after them come those that
    /// used the card the longest so far.
    fn two(&mut self, name: impl Fn(u32) -> Option<String>, runs: impl Fn(&str) -> bool, longest: impl FnOnce() -> Vec<String>) -> [Option<(String, f32)>; 2] {
        let seconds = std::mem::take(&mut self.seconds).max(1) as f64;
        // like the card itself, an app counts with its busiest part, so it never has more than the card
        let mut parts: HashMap<(String, String), f64> = HashMap::new();
        for ((id, engine), v) in self.used.drain() {
            if let Some(app) = name(id) {
                *parts.entry((app, engine)).or_default() += v as f64 / seconds;
            }
        }
        let mut used: HashMap<String, f64> = HashMap::new();
        for ((app, _), v) in parts {
            let most = used.entry(app).or_default();
            *most = most.max(v);
        }
        let mut all: Vec<_> = two_most(used.into_iter()).into_iter().flatten().map(|(n, v)| (n, (v as f32).min(100.0))).collect();
        if all.len() < 2 {
            let shown = std::mem::take(&mut self.shown).into_iter().filter(|app| runs(app)).collect();
            for app in [shown, longest()].concat() {
                if all.len() < 2 && all.iter().all(|(n, _)| *n != app) {
                    all.push((app, 0.0));
                }
            }
        }
        self.shown = all.iter().map(|(n, _)| n.clone()).collect();
        let mut all = all.into_iter();
        [all.next(), all.next()]
    }
}

/// "pid_1234_luid_0x00000000_0x0000D1B2_phys_0_eng_3_engtype_3D"
fn parts(name: &str) -> Option<(u32, LUID, &str)> {
    let mut p = name.split('_');
    let mut pid = 0;
    if name.starts_with("pid_") {
        p.next();
        pid = p.next()?.parse().ok()?;
    }
    if p.next()? != "luid" {
        return None;
    }
    let hex = |s: &str| u32::from_str_radix(s.strip_prefix("0x")?, 16).ok();
    let (high, low) = (hex(p.next()?)?, hex(p.next()?)?);
    let engine = name.split_once("_eng_").map_or("", |e| e.1);
    Some((pid, LUID { LowPart: low, HighPart: high as i32 }, engine))
}

/// What a card is called in the menu, by its place in the list.
fn section(place: usize) -> Section {
    if place == 0 { Section::Gpu } else { Section::Card(place as u8 + 1) }
}

impl Gpu {
    fn find(&mut self) {
        self.cards.clear();
        let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return };
        for i in 0..16 {
            let Ok(desc) = (unsafe { factory.EnumAdapters1(i).and_then(|a| a.GetDesc1()) }) else { break };
            let software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0;
            if !software && !self.cards.iter().any(|c| c.luid == desc.AdapterLuid) {
                let memory = Memory::new(desc.DedicatedVideoMemory, desc.SharedSystemMemory, is_integrated(desc.AdapterLuid));
                self.cards.push(Card { luid: desc.AdapterLuid, name: card_name(&desc.Description), memory, knows_speed: None, busy: Busy::default() });
            }
        }
        self.factory = Some(factory);
        // a virtual PC may have nothing else
        if self.cards.iter().any(|c| !is_made_up(c.luid)) {
            self.cards.retain(|c| !is_made_up(c.luid));
        }
        // a real card first, and the biggest of them
        self.cards.sort_by_key(|c| (c.memory.shares, std::cmp::Reverse(c.memory.own)));
        self.shown = 0;
    }

    /// Another card has a section of its own.
    fn apart(&self, want: &Want) -> bool {
        (1..self.cards.len()).any(|i| want.settings.has(section(i)))
    }

    /// The sections that are on, each with the place of its card.
    fn on(&self, want: &Want) -> Vec<(Section, usize)> {
        let all = (0..self.cards.len()).map(|i| (section(i), if i == 0 { self.shown } else { i }));
        all.filter(|(s, _)| want.main(*s)).collect()
    }

    fn forget(&mut self, now: &mut Readings) {
        self.cards.clear();
        now.gpu = readings::Gpu::default();
        now.cards.clear();
    }

    pub fn read(&mut self, want: &Want, now: &mut Readings) {
        if self.factory.as_ref().is_some_and(|f| !unsafe { f.IsCurrent() }.as_bool()) {
            (self.factory, self.wait) = (None, 0);
            self.forget(now);
        }
        // the menu lists the cards also while none is shown
        if self.cards.is_empty() || self.counters.is_none() && !self.on(want).is_empty() {
            if self.wait > 0 {
                self.wait -= 1;
                return;
            }
            if self.cards.is_empty() {
                self.find();
                let other = |c: &Card| readings::Gpu { name: Some(c.name.clone()), shares_ram: c.memory.shares, ..Default::default() };
                now.cards = self.cards.iter().skip(1).map(other).collect();
            }
            // new ones, since the old ones may not know a new card
            let wanted = !self.on(want).is_empty();
            self.counters = wanted.then(Self::counters).flatten();
            self.wait = if self.cards.is_empty() || wanted && self.counters.is_none() { 30 } else { 0 };
            return;
        }
        if self.apart(want) {
            self.shown = 0;
        }
        if self.on(want).is_empty() {
            return;
        }
        let Some(c) = &mut self.counters else { return };
        if !c.collect() {
            // the driver was updated or the card is gone
            self.forget(now);
            return;
        }
        // The use of a card is that of its busiest part, as in Task Manager.
        let mut engines: HashMap<(usize, String), f32> = HashMap::new();
        let cards = &mut self.cards;
        cards.iter_mut().for_each(|c| c.busy.seconds += 1);
        c.each(0, |name, v| {
            let Some((pid, luid, engine)) = parts(name) else { return };
            let Some(card) = cards.iter().position(|c| c.luid == luid) else { return };
            if v > 0.0 {
                *engines.entry((card, engine.to_string())).or_default() += v as f32;
                *cards[card].busy.used.entry((pid, engine.to_string())).or_default() += v as f32;
            }
        });
        let used = |card: usize| engines.iter().filter(|((c, _), _)| *c == card).map(|(_, v)| *v).fold(0.0, f32::max).min(100.0);
        if !self.apart(want) {
            self.shown = (0..self.cards.len()).fold(self.shown, |a, b| if used(b) > used(a) + 10.0 { b } else { a });
        }
        for (s, place) in self.on(want) {
            if let (Some(out), Some(c)) = (now.graphics_mut(s), &mut self.counters) {
                out.used = Some(used(place));
                self.cards[place].read(s, want, c, out);
            }
        }
    }

    fn counters() -> Option<Counters> {
        Counters::new(&["\\GPU Engine(*)\\Utilization Percentage", "\\GPU Adapter Memory(*)\\Dedicated Usage", "\\GPU Adapter Memory(*)\\Shared Usage"])
    }

    /// The two apps that use each card the most, for every section that is on.
    pub fn top(&mut self, want: &Want, apps: &Apps, mut give: impl FnMut(Section, [Option<(String, f32)>; 2])) {
        let on = self.on(want);
        for (place, card) in self.cards.iter_mut().enumerate() {
            let sections: Vec<_> = on.iter().filter(|o| o.1 == place).map(|o| o.0).collect();
            if sections.is_empty() {
                card.busy.used.clear();
                card.busy.seconds = 0;
                continue;
            }
            let luid = card.luid;
            let longest = || {
                let mut time: HashMap<String, i64> = HashMap::new();
                if let Some(c) = &self.counters {
                    c.each_raw(0, |name, v| {
                        let app = parts(name).filter(|p| p.1 == luid && v > 0).and_then(|p| apps.file(p.0));
                        app.into_iter().for_each(|file| *time.entry(nice_name(file)).or_default() += v);
                    });
                }
                let mut all: Vec<_> = time.into_iter().collect();
                all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
                all.into_iter().map(|a| a.0).collect()
            };
            let two = card.busy.two(|id| apps.file(id).map(nice_name), |app| apps.runs(app), longest);
            sections.into_iter().for_each(|s| give(s, two.clone()));
        }
    }
}

impl Card {
    /// Everything but the use and the apps.
    fn read(&mut self, s: Section, want: &Want, c: &mut Counters, out: &mut readings::Gpu) {
        if want.part(s, part::FIGURE) || want.part(s, part::SECOND) {
            let mut sum = |counter| {
                let mut all = 0.0;
                c.each(counter, |name, v| {
                    if parts(name).is_some_and(|p| p.1 == self.luid) {
                        all += v;
                    }
                });
                all
            };
            let (used, most) = self.memory.count(sum(1), if self.memory.shares { sum(2) } else { 0.0 });
            (out.memory_gb, out.total_gb) = (Some(used), most);
        }
        out.name = Some(self.name.clone());
        if want.part(s, part::TEMPERATURE) || want.part(s, part::FOURTH) {
            let (temperature, speed) = sensors(self.luid);
            out.temperature = temperature.map(|celsius| Temperature::new(celsius, Limits::CHIP, out.temperature));
            let ghz = |h: u64| (h as f64 / 1e9) as f32;
            self.knows_speed = Some(speed.is_some() || self.knows_speed == Some(true));
            out.ghz = speed.map(|s| ghz(s.0));
            out.max_ghz = speed.filter(|s| s.1 >= s.0).map(|s| ghz(s.1));
        }
        (out.shares_ram, out.knows_speed) = (self.memory.shares, self.knows_speed);
    }
}

/// "AMD Radeon RX 5700 XT" is long; the maker is clear without its name.
fn card_name(wide: &[u16]) -> String {
    let n = wide.iter().position(|c| *c == 0).unwrap_or(wide.len());
    let name = ["(R)", "(TM)", "®", "™"].iter().fold(plain(&String::from_utf16_lossy(&wide[..n])), |name, sign| name.replace(sign, " "));
    // "GPU" stands before it already, and the memory in brackets beside it
    let words: Vec<_> = name.split_whitespace().filter(|w| *w != "GPU" && !(w.starts_with('(') && w.ends_with("GB)"))).collect();
    let short = match words[..] {
        ["AMD" | "NVIDIA" | "Intel" | "Qualcomm", _, _, ..] => &words[1..],
        // "Intel Graphics" is all there is
        _ => &words[..],
    };
    // "Iris Xe" and "Radeon 780M" say enough, "UHD" alone does not
    let short = if short.len() > 2 { short.strip_suffix(&["Graphics"]).unwrap_or(short) } else { short };
    short.join(" ")
}

/// Graphics without a chip: drawn by the processor, or a screen that a program made up. That one may
/// carry the name of the real card.
fn is_made_up(luid: LUID) -> bool {
    const SOFTWARE: u32 = 1 << 2;
    const INDIRECT_DISPLAY: u32 = 1 << 6;
    let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: luid, hAdapter: 0 };
    let mut kind = D3DKMT_ADAPTERTYPE::default();
    unsafe {
        if D3DKMTOpenAdapterFromLuid(&mut open).is_err() {
            return false;
        }
        let size = size_of_val(&kind) as u32;
        let mut q = D3DKMT_QUERYADAPTERINFO {
            hAdapter: open.hAdapter,
            Type: KMTQAITYPE_ADAPTERTYPE,
            pPrivateDriverData: &mut kind as *mut _ as _,
            PrivateDriverDataSize: size,
        };
        let ok = D3DKMTQueryAdapterInfo(&mut q).is_ok();
        _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter });
        ok && kind.Anonymous.Value & (SOFTWARE | INDIRECT_DISPLAY) != 0
    }
}

/// Temperature, and speed now and at most, from the driver, the same source as Task Manager.
/// No admin rights needed.
fn sensors(luid: LUID) -> (Option<f32>, Option<(u64, u64)>) {
    unsafe {
        let mut open = D3DKMT_OPENADAPTERFROMLUID { AdapterLuid: luid, hAdapter: 0 };
        if D3DKMTOpenAdapterFromLuid(&mut open).is_err() {
            return (None, None);
        }
        let ask = |kind, data: *mut std::ffi::c_void, size: usize| {
            let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: open.hAdapter, Type: kind, pPrivateDriverData: data, PrivateDriverDataSize: size as u32 };
            D3DKMTQueryAdapterInfo(&mut q).is_ok()
        };
        let mut card = D3DKMT_ADAPTER_PERFDATA::default();
        let ok = ask(KMTQAITYPE_ADAPTERPERFDATA, &mut card as *mut _ as _, size_of_val(&card));
        // in tenths of a degree
        let celsius = (ok && (10..1500).contains(&card.Temperature)).then_some(card.Temperature as f32 / 10.0);
        let mut chip = D3DKMT_NODE_PERFDATA::default();
        let ok = ask(KMTQAITYPE_NODEPERFDATA, &mut chip as *mut _ as _, size_of_val(&chip));
        let hertz = (ok && chip.Frequency > 0).then_some((chip.Frequency, chip.MaxFrequency));
        _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: open.hAdapter });
        (celsius, hertz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_names_are_understood() {
        let (pid, luid, engine) = parts("pid_1234_luid_0x00000001_0x0000D1B2_phys_0_eng_3_engtype_3D").unwrap();
        assert_eq!((pid, luid.HighPart, luid.LowPart, engine), (1234, 1, 0xd1b2, "3_engtype_3D"));
        let (pid, luid, engine) = parts("luid_0x00000000_0x0000D1B2_phys_0").unwrap();
        assert_eq!((pid, luid.LowPart, engine), (0, 0xd1b2, ""));
        assert!(parts("_Total").is_none() && parts("").is_none() && parts("pid_x_luid").is_none());
    }

    #[test]
    fn the_second_app_stays_while_the_graphics_rest() {
        let name = |id: u32| ["Windows desktop", "Edge", "Edge", "Teams"].get(id as usize).map(|n| n.to_string());
        let app = |n: &str, v: f32| Some((n.to_string(), v));
        let mut busy = Busy::default();
        let mut look = |seconds: &[&[(u32, f32)]], open: &[&str], longest: &[&str]| {
            for second in seconds {
                busy.seconds += 1;
                second.iter().for_each(|(id, v)| *busy.used.entry((*id, "3D".into())).or_default() += v);
            }
            busy.two(name, |app| open.contains(&app), || longest.iter().map(|n| n.to_string()).collect())
        };
        let open = ["Windows desktop", "Edge", "Teams"];
        assert_eq!(look(&[&[]], &open, &[]), [None, None], "nothing seen yet");
        // Edge drew in the first second only, with two processes; the others count for the average
        assert_eq!(look(&[&[(0, 2.0), (1, 3.0), (2, 1.0)], &[(0, 4.0)]], &open, &[]), [app("Windows desktop", 3.0), app("Edge", 2.0)]);
        assert_eq!(look(&[&[(0, 1.0)]], &open, &[]), [app("Windows desktop", 1.0), app("Edge", 0.0)], "Edge keeps its place");
        assert_eq!(look(&[&[], &[]], &open, &[]), [app("Windows desktop", 0.0), app("Edge", 0.0)]);
        assert_eq!(look(&[&[(3, 1.0)]], &open, &[]), [app("Teams", 1.0), app("Windows desktop", 0.0)], "another one takes a place");
        assert_eq!(look(&[&[(3, 1.0)]], &["Teams"], &[]), [app("Teams", 1.0), None], "a closed app goes");
        assert_eq!(look(&[&[(9, 5.0), (3, 1.0)]], &open, &[]), [app("Teams", 1.0), None], "a process without a name");
        assert_eq!(look(&[&[]], &[], &["Edge", "Teams"]), [app("Edge", 0.0), app("Teams", 0.0)], "right after the start of a quiet PC");
        assert_eq!(look(&[&[(3, 1.0)]], &[], &["Teams", "Edge"]), [app("Teams", 1.0), app("Edge", 0.0)], "never the same one twice");
    }

    #[test]
    fn an_app_never_has_more_than_the_card() {
        let mut busy = Busy { seconds: 1, ..Busy::default() };
        // two processes of one app draw, and one of them plays a video too
        for (id, engine, v) in [(1, "3D", 20.0), (2, "3D", 10.0), (1, "Video", 25.0), (3, "Copy", 28.0)] {
            busy.used.insert((id, engine.into()), v);
        }
        let two = busy.two(|id| Some(if id == 3 { "Teams" } else { "Edge" }.into()), |_| true, Vec::new);
        assert_eq!(two, [Some(("Edge".into(), 30.0)), Some(("Teams".into(), 28.0))]);
    }

    #[test]
    fn memory_of_every_kind_of_graphics_adds_up() {
        const GB: usize = 1 << 30;
        let count = |own: usize, ram: usize, integrated, used: [f64; 2]| {
            let m = Memory::new(own, ram, integrated);
            let (used, most) = m.count(used[0] * GB as f64, used[1] * GB as f64);
            (m.shares, (used * 10.0).round() / 10.0, most)
        };
        // a card: what it borrows from the RAM does not count, and an odd size is rounded
        assert_eq!(count(8 * GB - (20 << 20), 32 * GB, Some(false), [2.1, 0.5]), (false, 2.1, Some(8.0)));
        assert_eq!(count(8 * GB, 32 * GB, None, [2.1, 0.5]), (false, 2.1, Some(8.0)), "an unsure Windows");
        // Intel, with a small part set aside
        assert_eq!(count(128 << 20, 8 * GB - (200 << 20), Some(true), [0.0, 1.2]), (true, 1.2, Some(8.0)));
        assert_eq!(count(128 << 20, 8 * GB, None, [0.0, 1.2]), (true, 1.2, Some(8.0)));
        // AMD, with a lot set aside: both parts count
        assert_eq!(count(4 * GB, 6 * GB, Some(true), [3.0, 1.5]), (true, 4.5, Some(10.0)));
        assert_eq!(count(512 << 20, 7 * GB + (512 << 20), Some(true), [0.4, 0.3]), (true, 0.7, Some(8.0)));
        // never more than there is, and a made-up card may have nothing at all
        assert_eq!(count(0, GB / 2, Some(true), [0.0, 0.9]), (true, 0.5, Some(0.5)));
        assert_eq!(count(8 * GB, 0, Some(false), [8.4, 0.0]), (false, 8.0, Some(8.0)));
        assert_eq!(count(0, 0, None, [0.0, 0.0]), (true, 0.0, None));
    }

    /// The graphics Windows draws with the processor stand in for a second card.
    /// Run with: cargo test two_cards -- --ignored --nocapture
    #[test]
    #[ignore = "needs graphics, and prints the apps that use them on this PC"]
    fn two_cards() {
        let mut s = crate::model::Settings::default();
        s.set_mode(crate::model::Mode::Nightmare, &[Section::Gpu]);
        let mut gpu = Gpu::default();
        gpu.find();
        let factory: IDXGIFactory4 = unsafe { CreateDXGIFactory1() }.unwrap();
        let warp = unsafe { factory.EnumWarpAdapter::<IDXGIAdapter1>().and_then(|a| a.GetDesc1()) }.unwrap();
        assert!(is_made_up(warp.AdapterLuid) && gpu.cards.iter().all(|c| !is_made_up(c.luid)));
        let memory = Memory::new(0, 8 << 30, Some(true));
        gpu.cards.truncate(1);
        gpu.cards.push(Card { luid: warp.AdapterLuid, name: "Second".into(), memory, knows_speed: None, busy: Busy::default() });
        let mut apps = Apps::default();
        for (second, quiet) in [(false, false), (false, true), (true, false)] {
            if second {
                s.toggle_section(Section::Card(2));
                gpu.shown = 1;
            }
            let want = Want::from(&s, false);
            let mut now = Readings { cards: vec![readings::Gpu::default()], ..Default::default() };
            for _ in 0..4 {
                gpu.read(&want, &mut now);
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            apps.read();
            if quiet {
                // as if nothing was drawn since the start
                gpu.cards[0].busy = Busy::default();
            }
            let mut tops = Vec::new();
            gpu.top(&want, &apps, |s, two| tops.push((s, two)));
            println!("second {second}, quiet {quiet}: {tops:?}\n  {:?}\n  {:?}", now.gpu, now.cards);
            assert!(tops[0].0 == Section::Gpu && tops[0].1.iter().all(|a| a.as_ref().is_some_and(|a| a.1 <= 100.0)));
            assert!(now.gpu.used.is_some() && now.gpu.name.as_ref() == Some(&gpu.cards[0].name), "the main section keeps its card");
            assert_eq!((tops.len(), now.cards[0].used.is_some()), if second { (2, true) } else { (1, false) });
        }
    }

    /// Run with: cargo test graphics_of_this_pc -- --ignored --nocapture
    #[test]
    #[ignore = "prints the graphics of this PC"]
    fn graphics_of_this_pc() {
        let mut gpu = Gpu::default();
        gpu.find();
        for c in &gpu.cards {
            let m = &c.memory;
            println!("{}: own {} MB, of the RAM {} MB, shares {}, Windows says {:?}", c.name, m.own >> 20, m.ram >> 20, m.shares, is_integrated(c.luid));
        }
    }

    #[test]
    fn card_names_are_short() {
        let w = |s: &str| s.encode_utf16().chain([0, 65]).collect::<Vec<_>>();
        assert_eq!(card_name(&w("AMD Radeon RX 5700 XT")), "Radeon RX 5700 XT");
        assert_eq!(card_name(&w("NVIDIA GeForce RTX 4070")), "GeForce RTX 4070");
        for (long, short) in [
            ("Intel(R) Iris(R) Xe Graphics", "Iris Xe"),
            ("Intel(R) UHD Graphics 770", "UHD Graphics 770"),
            ("Intel(R) UHD Graphics", "UHD Graphics"),
            ("Intel(R) Graphics", "Intel Graphics"),
            ("Intel(R) Arc(TM) 140V GPU (16GB)", "Arc 140V"),
            ("Intel(R) Arc(TM) Graphics", "Arc Graphics"),
            ("AMD Radeon(TM) Graphics", "Radeon Graphics"),
            ("AMD Radeon 780M Graphics", "Radeon 780M"),
            ("Qualcomm(R) Adreno(TM) X1-85 GPU", "Adreno X1-85"),
            ("NVIDIA GeForce RTX 4070 Laptop GPU", "GeForce RTX 4070 Laptop"),
            ("Intel® Iris® Xe Graphics", "Iris Xe"),
            ("", ""),
        ] {
            assert_eq!(card_name(&w(long)), short, "{long}");
        }
    }
}
