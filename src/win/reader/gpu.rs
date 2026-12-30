// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The graphics card: use, memory, temperature and speed. The one with the most work is shown.

use super::Want;
use super::apps::{Apps, nice_name, two_most};
use super::counters::Counters;
use crate::model::{Section, part, plain};
use crate::readings::{self, Limits, Temperature};
use std::collections::HashMap;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Dxgi::*;

struct Card {
    luid: LUID,
    name: String,
    memory: usize,
}

#[derive(Default)]
pub struct Gpu {
    counters: Option<Counters>,
    /// Tells when a card came or went, or its driver was updated.
    factory: Option<IDXGIFactory1>,
    cards: Vec<Card>,
    /// Which card is shown, kept until another one is clearly busier.
    shown: usize,
    /// Wait this many seconds before looking for a card again.
    wait: u32,
    /// Used by each process on the shown card.
    by_process: HashMap<u32, f32>,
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

impl Gpu {
    fn find(&mut self) {
        self.counters =
            Counters::new(&["\\GPU Engine(*)\\Utilization Percentage", "\\GPU Adapter Memory(*)\\Dedicated Usage", "\\GPU Adapter Memory(*)\\Shared Usage"]);
        self.cards.clear();
        let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return };
        for i in 0..16 {
            let Ok(desc) = (unsafe { factory.EnumAdapters1(i).and_then(|a| a.GetDesc1()) }) else { break };
            let software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0;
            if !software && !self.cards.iter().any(|c| c.luid == desc.AdapterLuid) {
                self.cards.push(Card { luid: desc.AdapterLuid, name: card_name(&desc.Description), memory: desc.DedicatedVideoMemory });
            }
        }
        self.factory = Some(factory);
        // the biggest card first
        self.cards.sort_by_key(|c| std::cmp::Reverse(c.memory));
        self.shown = 0;
    }

    pub fn read(&mut self, want: &Want, out: &mut readings::Gpu) {
        if self.factory.as_ref().is_some_and(|f| !unsafe { f.IsCurrent() }.as_bool()) {
            (self.factory, self.wait) = (None, 0);
            self.cards.clear();
            *out = readings::Gpu::default();
        }
        if self.cards.is_empty() || self.counters.is_none() {
            if self.wait > 0 {
                self.wait -= 1;
                return;
            }
            self.wait = 30;
            self.find();
            return;
        }
        let Some(c) = &mut self.counters else { return };
        if !c.collect() {
            // the driver was updated or the card is gone
            self.cards.clear();
            *out = readings::Gpu::default();
            return;
        }
        // The use of a card is that of its busiest part, as in Task Manager.
        let mut engines: HashMap<(usize, String), f32> = HashMap::new();
        let mut by_process: HashMap<(usize, u32), f32> = HashMap::new();
        let cards = &self.cards;
        c.each(0, |name, v| {
            let Some((pid, luid, engine)) = parts(name) else { return };
            let Some(card) = cards.iter().position(|c| c.luid == luid) else { return };
            if v > 0.0 {
                *engines.entry((card, engine.to_string())).or_default() += v as f32;
                *by_process.entry((card, pid)).or_default() += v as f32;
            }
        });
        let used = |card: usize| engines.iter().filter(|((c, _), _)| *c == card).map(|(_, v)| *v).fold(0.0, f32::max).min(100.0);
        let best = (0..self.cards.len()).fold(self.shown, |a, b| if used(b) > used(a) + 10.0 { b } else { a });
        self.shown = best;
        self.by_process = by_process.into_iter().filter(|((c, _), _)| *c == best).map(|((_, p), v)| (p, v)).collect();
        out.used = Some(used(best));

        let card = &self.cards[best];
        // below half a GB it is only a small part of the RAM set aside for the card
        let own = card.memory >= 512 << 20;
        let mut memory = 0.0;
        if want.part(Section::Gpu, part::FIGURE) || want.part(Section::Gpu, part::SECOND) {
            c.each(if own { 1 } else { 2 }, |name, v| {
                if parts(name).is_some_and(|p| p.1 == card.luid) {
                    memory += v;
                }
            });
        }
        let gb = |v: f64| (v / (1u64 << 30) as f64) as f32;
        out.memory_gb = Some(gb(memory));
        out.total_gb = own.then(|| gb(card.memory as f64).round());
        out.name = Some(card.name.clone());
        if want.part(Section::Gpu, part::TEMPERATURE) || want.part(Section::Gpu, part::FOURTH) {
            let (temperature, speed) = sensors(card.luid);
            out.temperature = temperature.map(|celsius| Temperature::new(celsius, Limits::CHIP, out.temperature));
            let ghz = |h: u64| (h as f64 / 1e9) as f32;
            out.ghz = speed.map(|s| ghz(s.0));
            out.max_ghz = speed.filter(|s| s.1 >= s.0).map(|s| ghz(s.1));
        }
    }

    pub fn top(&self, apps: &Apps) -> [Option<(String, f32)>; 2] {
        let used = self.by_process.iter().filter_map(|(id, v)| Some((nice_name(apps.file(*id)?), *v as f64)));
        two_most(used).map(|a| a.map(|(n, v)| (n, (v as f32).min(100.0))))
    }
}

/// "AMD Radeon RX 5700 XT" is long; the maker is clear without its name.
fn card_name(wide: &[u16]) -> String {
    let n = wide.iter().position(|c| *c == 0).unwrap_or(wide.len());
    let name = plain(&String::from_utf16_lossy(&wide[..n])).replace("(R)", "").replace("(TM)", "");
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let short = name.trim_start_matches("AMD ").trim_start_matches("NVIDIA ").trim_start_matches("Intel ");
    short.trim_end_matches(" Graphics").to_string()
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
    fn card_names_are_short() {
        let w = |s: &str| s.encode_utf16().chain([0, 65]).collect::<Vec<_>>();
        assert_eq!(card_name(&w("AMD Radeon RX 5700 XT")), "Radeon RX 5700 XT");
        assert_eq!(card_name(&w("NVIDIA GeForce RTX 4070")), "GeForce RTX 4070");
        assert_eq!(card_name(&w("Intel(R) UHD Graphics 770")), "UHD Graphics 770");
    }
}
