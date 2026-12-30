//! Draws the sample dashboards of the mock-up into PNG files, to compare the two.
//! cargo run --example picture -- <folder>

use cyberdash::model::*;
use cyberdash::readings::*;
use cyberdash::ui::canvas::Art;
use cyberdash::ui::menu::Menu;
use cyberdash::ui::{about, dash};

/// The same steady sample numbers as in the mock-up.
fn history(seed: f64, v: f64, amp: f64) -> Vec<f32> {
    let (mut s, mut x) = (seed * 9301.0 + 49297.0, v);
    let mut a = vec![v as f32];
    for _ in 1..60 {
        s = (s * 9301.0 + 49297.0) % 233280.0;
        x += (s / 233280.0 - 0.5) * amp + (v - x) * 0.18;
        a.push(x.clamp(1.0, 99.0) as f32);
    }
    a.reverse();
    a
}

fn sample(busy: bool) -> Readings {
    let chip = |celsius| Some(Temperature { celsius, limits: Limits::CHIP });
    let ssd = |celsius| Some(Temperature { celsius, limits: Limits::SSD });
    let top = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
    let tb = |v: f64| (v * (1u64 << 40) as f64) as u64;
    let mut r = Readings {
        clock: Clock { hour: 0, minute: 24, date: "Wednesday 30 December".into(), second: Some((2, 24)) },
        weather: Some(Weather {
            now: 6,
            sky: Sky::Cloud,
            days: vec![
                Day { weekday: 4, sky: Sky::Rain, high: 8, low: 4 },
                Day { weekday: 5, sky: Sky::Cloud, high: 7, low: 2 },
                Day { weekday: 6, sky: Sky::Sun, high: 5, low: 0 },
            ],
        }),
        cpu: Cpu {
            used: Some(if busy { 94.0 } else { 23.0 }),
            ghz: Some(4.1),
            temperature: chip(if busy { 84.0 } else { 62.0 }),
            top: if busy { top("VMware", "47%") } else { top("Chrome", "9%") },
            cores: Some(8),
            busiest: Some(if busy { 99.0 } else { 64.0 }),
        },
        ram: Ram {
            used: Some(if busy { 72.0 } else { 59.0 }),
            used_gb: if busy { 46.0 } else { 38.0 },
            total_gb: 64.0,
            free_gb: if busy { 18.0 } else { 26.0 },
            top: top("Chrome", "6.2 GB"),
            kind: Some("DDR4, 3200 MT/s".into()),
            slots: Some("4 of 4 slots".into()),
        },
        gpu: Gpu {
            used: Some(12.0),
            memory_gb: Some(1.3),
            total_gb: Some(8.0),
            temperature: chip(53.0),
            top: top("Chrome", "8%"),
            name: Some("Radeon RX 5700 XT".into()),
            ghz: Some(0.8),
        },
        drives: vec![
            Drive { letter: 'C', active: Some(29.0), read: Some(120.0), write: Some(45.0), temperature: ssd(41.0), free: tb(1.2), size: tb(1.82) },
            Drive { letter: 'D', active: Some(2.0), read: Some(3.0), write: Some(1.0), temperature: ssd(38.0), free: tb(2.22), size: tb(3.7) },
        ],
        net: Net {
            link: if busy { Link::Wifi } else { Link::Ethernet },
            down: Some(8.5),
            up: Some(1.2),
            speed: Some(if busy { 866_000_000 } else { 1_000_000_000 }),
            name: Some(if busy { "Home Wi-Fi 5G" } else { "Home" }.into()),
            private_ip: Some("192.168.1.24".into()),
            public_ip: Some("203.0.113.24".into()),
        },
        ..Default::default()
    };
    let i = 4.0;
    let mut add = |s, second, values: Vec<f32>, k: f32| values.iter().for_each(|v| r.history.add(s, second, v * k));
    add(Section::Cpu, false, history(3.0 + i, if busy { 94.0 } else { 23.0 }, if busy { 14.0 } else { 30.0 }), 1.0);
    add(Section::Ram, false, history(7.0 + i, 59.0, 5.0), 1.0);
    add(Section::Gpu, false, history(11.0 + i, 12.0, 26.0), 1.0);
    for (l, a, k) in [('C', 29.0, 6.0), ('D', 2.0, 0.6)] {
        add(Section::Drive(l), false, history(5.0 + i + a, a, 34.0), k);
        add(Section::Drive(l), true, history(9.0 + i + a, a * 0.4, 14.0), k);
    }
    add(Section::Net, false, history(21.0 + i, 36.0, 48.0), 0.35);
    add(Section::Net, true, history(27.0 + i, 9.0, 14.0), 0.35);
    r
}

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("give a folder"));
    let mut art = Art::new();
    let calm = sample(false);
    let sections = calm.sections();
    let base =
        Settings { town: Town::new("London", 51.5, -0.1), zone: Some(Zone { id: "FLE Standard Time".into(), city: "Sofia".into() }), ..Default::default() };
    let mut save = |name: &str, s: &Settings, r: &Readings, scale: f32| {
        dash::draw(&mut art, s, r, scale).pixmap.save_png(folder.join(format!("{name}.png"))).unwrap();
    };
    for mode in Mode::ALL {
        let mut s = base.clone();
        s.set_mode(mode, &sections);
        if mode == Mode::Nightmare {
            s.toggle_detail(Section::Net, part::FOURTH);
            save("nightmare-large", &s, &calm, 1.2);
            save("nightmare-double", &s, &calm, 2.0);
        }
        save(&mode.title().to_lowercase(), &s, &calm, 1.0);
        if mode == Mode::Tryhard {
            save("busy", &s, &sample(true), 1.0);
        }
    }
    for theme in Theme::ALL {
        save(&format!("theme-{}", theme.title().to_lowercase()), &Settings { theme, ..base.clone() }, &calm, 1.0);
    }
    save("clear", &Settings { clear: 90, ..base.clone() }, &calm, 1.0);
    save("first-start", &Settings::default(), &Readings { weather: None, ..sample(false) }, 1.0);
    let mut empty = base.clone();
    sections.iter().for_each(|s| empty.toggle_section(*s));
    save("empty", &empty, &calm, 1.0);

    let mut picture = |name: &str, m: &mut Menu, s: &Settings, most: f32| {
        m.draw(&mut art, s, &sections, 1.0, most).save_png(folder.join(format!("{name}.png"))).unwrap();
    };
    let mut m = Menu::new(false);
    m.open = Some(Section::Cpu);
    picture("menu", &mut m, &base, 2000.0);
    m.scroll = 200.0;
    picture("menu-short", &mut m, &base, 600.0);
    let mut m = Menu::new(true);
    let mut custom = base.clone();
    custom.set_theme(Theme::Custom, &sections);
    m.colour_for = Some(Section::Gpu);
    m.picker = true;
    m.open = Some(Section::Weather);
    m.towns = vec![Town::new("London, England, United Kingdom", 51.5, -0.1).unwrap()];
    picture("menu-custom", &mut m, &custom, 2000.0);
    about::draw(&mut art, "Windows 11 Pro 26H2, 64-bit", None, None, 1.0).0.save_png(folder.join("about.png")).unwrap();

    // how long one picture takes, with --release
    for mode in [Mode::Player, Mode::Nightmare] {
        let mut s = base.clone();
        s.set_mode(mode, &sections);
        let start = std::time::Instant::now();
        for _ in 0..100 {
            dash::draw(&mut art, &s, &calm, 1.0);
        }
        println!("{}: {:.2} ms", mode.title(), start.elapsed().as_secs_f64() * 10.0);
    }
}
