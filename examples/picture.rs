// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Draws the sample dashboards of the mock-up into PNG files, to compare the two.
//! cargo run --example picture -- <folder>
//! With `readme` as a second word it draws only the pictures of the README, with `clocks` only the two clocks,
//! with `shared` graphics that share the RAM and an update from the Store.

use cyberdash::model::*;
use cyberdash::readings::*;
use cyberdash::speedtest::{Progress, Trouble};
use cyberdash::ui::canvas::{Art, Canvas};
use cyberdash::ui::menu::Menu;
use cyberdash::ui::speed::Ask;
use cyberdash::ui::widgets::Action;
use cyberdash::ui::{about, dash};
use cyberdash::update::Update;
use tiny_skia::*;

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

fn short(weekday: &str, day: &str, weekday_last: bool) -> ShortDate {
    ShortDate { weekday: weekday.into(), day: day.into(), weekday_last }
}

fn sample(busy: bool) -> Readings {
    let chip = |celsius| Some(Temperature::new(celsius, Limits::CHIP, None));
    let ssd = |celsius| Some(Temperature::new(celsius, Limits::SSD, None));
    let top = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
    let tb = |v: f64| (v * (1u64 << 40) as f64) as u64;
    let mut r = Readings {
        clock: Clock {
            time: Time::new("00:24", ""),
            date: "30 December 2026".into(),
            weekday: "Wednesday".into(),
            short: short("Wed", "30 Dec", false),
            second: Some(Time::new("02:24", "")),
            from_utc: [0, 120],
            days: ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].map(String::from),
            fahrenheit: false,
        },
        weather: Some(Weather {
            now: 6.0,
            sky: Sky::Cloud,
            days: vec![
                Day { weekday: 4, sky: Sky::Rain, high: 8.0, low: 4.0 },
                Day { weekday: 5, sky: Sky::Cloud, high: 7.0, low: 2.0 },
                Day { weekday: 6, sky: Sky::Sun, high: 5.0, low: 0.0 },
            ],
        }),
        there: Some(Weather { now: -1.3, sky: Sky::Fog, days: vec![] }),
        cpu: Cpu {
            used: Some(if busy { 94.0 } else { 23.0 }),
            ghz: Some(4.1),
            helper: true,
            temperature: chip(if busy { 84.0 } else { 62.0 }),
            top: if busy { top("VMware", "47%") } else { top("Chrome", "9%") },
            max_ghz: Some(4.4),
            second: top("Discord", "4%"),
            cores: Some((8, 16)),
            busiest: Some(if busy { 99.0 } else { 64.0 }),
        },
        ram: Ram {
            used: Some(if busy { 72.0 } else { 59.0 }),
            used_gb: if busy { 46.0 } else { 38.0 },
            total_gb: 64.0,
            free_gb: if busy { 18.0 } else { 26.0 },
            top: top("Chrome", "6.2 GB"),
            kind: Some("DDR4, 3200 MT/s".into()),
            second: top("VMware", "4.1 GB"),
        },
        gpu: Gpu {
            used: Some(12.0),
            memory_gb: Some(1.3),
            total_gb: Some(8.0),
            shares_ram: false,
            knows_speed: Some(true),
            temperature: chip(53.0),
            top: top("Chrome", "8%"),
            name: Some("Radeon RX 5700 XT".into()),
            ghz: Some(0.8),
            max_ghz: Some(1.9),
            second: top("Discord", "2%"),
        },
        drives: vec![
            Drive {
                letter: 'C',
                kind: Kind::Nvme,
                name: String::new(),
                active: Some(29.0),
                read: Some(120.0),
                write: Some(45.0),
                response: Some(0.4),
                temperature: ssd(41.0),
                free: tb(1.2),
                size: tb(1.82),
                paused: false,
            },
            Drive {
                letter: 'D',
                kind: Kind::Ssd,
                name: String::new(),
                active: Some(2.0),
                read: Some(3.0),
                write: Some(1.0),
                response: Some(8.2),
                temperature: ssd(38.0),
                free: tb(2.22),
                size: tb(3.7),
                paused: false,
            },
        ],
        net: Net {
            metered: false,
            id: 1,
            title: if busy { "Wi-Fi" } else { "Ethernet" }.into(),
            state: State::Online,
            link: if busy { Link::Wifi } else { Link::Ethernet },
            down: Some(8.5),
            up: Some(1.2),
            network: Some(1),
            speed: Some(if busy { 866_000_000 } else { 1_000_000_000 }),
            name: Some(if busy { "Home Wi-Fi 5G" } else { "Home" }.into()),
            private_ip: Some("192.168.1.24".into()),
            public_ip: Some("203.0.113.24".into()),
            in_use: true,
            ip_of_vpn: false,
            alone: false,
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

/// Several pictures beside each other on a dark background, as on a desktop.
fn strip(pictures: &[Pixmap], scale: f32) -> Pixmap {
    let gap = (22.0 * scale) as u32;
    let width = pictures.iter().map(|p| p.width() + gap).sum::<u32>() + gap;
    let height = pictures.iter().map(Pixmap::height).max().unwrap() + 2 * gap;
    let mut all = Pixmap::new(width, height).unwrap();
    let stop = |at, r, g, b| GradientStop::new(at, Color::from_rgba8(r, g, b, 255));
    let stops = vec![stop(0.0, 0x2b, 0x2f, 0x55), stop(1.0, 0x5a, 0x35, 0x5f)];
    let to = Point::from_xy(width as f32, height as f32);
    let shader = LinearGradient::new(Point::zero(), to, stops, SpreadMode::Pad, Transform::identity()).unwrap();
    let paint = Paint { shader, ..Paint::default() };
    all.fill_rect(Rect::from_xywh(0.0, 0.0, to.x, to.y).unwrap(), &paint, Transform::identity(), None);
    let mut x = gap;
    for p in pictures {
        all.draw_pixmap(x as i32, gap as i32, p.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        x += p.width() + gap;
    }
    all
}

fn readme(art: &mut Art, folder: &std::path::Path, base: &Settings, calm: &Readings) {
    const SCALE: f32 = 1.5;
    // only what the app can really show
    let calm = &Readings { cpu: Cpu { temperature: None, ..calm.cpu.clone() }, ..calm.clone() };
    let mut base = base.clone();
    base.set_internet(1, Internet::new([500, 50]));
    let base = &base;
    let sections = calm.sections();
    let modes = Mode::ALL.map(|mode| {
        let mut s = base.clone();
        s.set_mode(mode, &sections);
        dash::draw(art, &s, calm, SCALE, 1.0).pixmap
    });
    strip(&modes, SCALE).save_png(folder.join("modes.png")).unwrap();
    let mut mine = base.clone();
    let colours = [0x2de2e6, 0xf264cc, 0xffe14d, 0x5a9bff, 0xff8a3d, 0x5ff0b4];
    mine.custom = sections.iter().filter(|s| s.is_hardware()).copied().zip(colours.map(cyberdash::ui::canvas::Rgb)).collect();
    let themes = Theme::ALL.map(|theme| dash::draw(art, &Settings { theme, ..mine.clone() }, calm, SCALE, 1.0).pixmap);
    strip(&themes, SCALE).save_png(folder.join("themes.png")).unwrap();
    let mut hot = calm.clone();
    hot.gpu.used = Some(64.0);
    hot.gpu.temperature = Some(Temperature::new(94.0, Limits::CHIP, None));
    hot.fried = vec![Section::Gpu];
    dash::draw(art, base, &hot, 2.0, 1.0).pixmap.save_png(folder.join("fried.png")).unwrap();
    let mut m = Menu::new(false);
    m.open = Some(Section::Cpu);
    let wifi = Net { id: 2, title: "Wi-Fi".into(), link: Link::Wifi, ..Default::default() };
    let two = &Readings { adapters: vec![wifi], ..calm.clone() };
    m.draw(art, base, two, 2.0, 2000.0).save_png(folder.join("menu.png")).unwrap();
}

fn town(name: &str) -> Town {
    Town { name: name.into(), zone: "Some Standard Time".into(), spot: Spot::At(42.7, 23.3) }
}

fn found<const N: usize>(all: [(&str, &str); N]) -> Vec<Choice> {
    all.map(|(name, hours)| (town(name), hours.to_string())).into()
}

/// The menu while a town is typed for one of the clocks.
fn typing(art: &mut Art, clock: Section, typed: &str, towns: Vec<Choice>, s: &Settings, now: &Readings) -> Pixmap {
    let mut m = Menu::new(true);
    m.focus = Some(Action::TownBox(clock));
    m.draw(art, s, now, 2.0, 2000.0);
    (m.typed, m.towns) = (typed.into(), towns);
    m.draw(art, s, now, 2.0, 2000.0)
}

/// The second clock with short and long names, the lines of both clocks and the search for a town.
fn clocks(art: &mut Art, folder: &std::path::Path, base: &Settings, calm: &Readings) {
    for (n, (name, there, half, celsius)) in [
        ("Sofia, Bulgaria", "02:24", "2:24 AM", -1.3),
        ("New York, United States", "19:24", "7:24 PM", 4.0),
        ("Kathmandu, Bagmati Province, Nepal", "06:09", "6:09 AM", 8.0),
        ("San Francisco, United States", "16:24", "4:24 PM", 12.0),
        ("Petropavlovsk-Kamchatsky, Russia", "12:24", "12:24 PM", -14.0),
    ]
    .into_iter()
    .enumerate()
    {
        let mut s = base.clone();
        s.second = Some(town(name));
        let mut now = calm.clone();
        now.there.as_mut().unwrap().now = celsius;
        now.clock.second = Some(Time::new(there, ""));
        dash::draw(art, &s, &now, 3.0, 1.0).pixmap.save_png(folder.join(format!("a{n}.png"))).unwrap();
        now.clock.time = Time::new("12:24 AM", "AM");
        now.clock.second = Some(Time::new(half, &half[half.len() - 2..]));
        dash::draw(art, &s, &now, 3.0, 1.0).pixmap.save_png(folder.join(format!("b{n}.png"))).unwrap();
        dash::draw(art, &s, &now, 1.0, 1.0).pixmap.save_png(folder.join(format!("small{n}.png"))).unwrap();
    }
    for (name, hidden) in [
        ("second-alone", &[part::TIME, part::DATE, part::SKY, part::DAYS][..]),
        ("time-hidden", &[part::TIME]),
        ("date-hidden", &[part::DATE]),
        ("next-days-only", &[part::SKY]),
    ] {
        let mut s = base.clone();
        hidden.iter().for_each(|d| s.toggle_detail(Section::Clock, *d));
        dash::draw(art, &s, calm, 2.0, 1.0).pixmap.save_png(folder.join(format!("{name}.png"))).unwrap();
    }
    for (name, date, days, theme) in [
        ("d-gb", short("Wed", "30 Dec", false), ["Thu", "Fri", "Sat"], Theme::Spectrum),
        ("d-us", short("Wed,", "Dec 30", false), ["Thu", "Fri", "Sat"], Theme::Gold),
        ("d-de", short("Mi,", "30. Dez", false), ["Do", "Fr", "Sa"], Theme::Matrix),
        ("d-bg", short("ср", "30 дек", false), ["чт", "пт", "сб"], Theme::Custom),
        ("d-jp", short("(水)", "12月30日", true), ["木", "金", "土"], Theme::Spectrum),
        ("d-hu", short("Sze", "dec. 30.,", true), ["Cs", "P", "Szo"], Theme::Gold),
    ] {
        let (mut s, mut now) = (base.clone(), calm.clone());
        s.theme = theme;
        now.clock.short = date;
        now.clock.days[4..].clone_from_slice(&days.map(String::from));
        dash::draw(art, &s, &now, 3.0, 1.0).pixmap.save_png(folder.join(format!("{name}.png"))).unwrap();
    }
    // without a second clock the weather stands beside the first one
    for (i, (name, half, celsius, change)) in [
        ("u-usual", "", 8.0, ""),
        ("u-frost", "AM", -18.4, ""),
        ("u-hot", "first", 44.0, "long"),
        ("u-long", "", 8.0, "long"),
        ("u-none", "", 8.0, "none"),
        ("u-hat", "AM", 8.0, "hat"),
        ("u-days", "", 8.0, "days"),
        ("u-no-date", "", 8.0, "no-date"),
        ("u-no-time", "", 8.0, "no-time"),
        ("u-words", "words", 8.0, ""),
    ]
    .into_iter()
    .enumerate()
    {
        let (mut s, mut now) = (base.clone(), calm.clone());
        s.theme = Theme::ALL[i % 4];
        s.toggle_section(Section::Second);
        now.clock.time = match half {
            "AM" => Time::new("12:24 AM", "AM"),
            "first" => Time::new("오후 12:24", "오후"),
            "words" => Time::new("12:24 before noon", "before noon"),
            _ => now.clock.time,
        };
        now.clock.fahrenheit = celsius > 40.0;
        let w = now.weather.as_mut().unwrap();
        w.now = celsius;
        w.days.iter_mut().filter(|_| celsius != 8.0).for_each(|d| (d.high, d.low) = (celsius + 6.0, celsius));
        match change {
            "long" => s.town = Some(town("Petropavlovsk-Kamchatsky, Russia")),
            "none" => now.weather = None,
            "hat" => s.hat = true,
            "days" => s.toggle_detail(Section::Clock, part::SKY),
            "no-date" => s.toggle_detail(Section::Clock, part::DATE),
            "no-time" => s.toggle_detail(Section::Clock, part::TIME),
            _ => {}
        }
        dash::draw(art, &s, &now, 3.0, 1.0).pixmap.save_png(folder.join(format!("{name}.png"))).unwrap();
    }
    // the weather row at its widest: cold, hot in Fahrenheit, and a long name
    for (name, long, days, second, half, fahrenheit, celsius) in [
        ("w-usual", false, true, true, false, false, 6.0),
        ("w-cold", false, true, true, true, false, -18.4),
        ("w-cold-long", true, true, true, false, false, -18.4),
        ("w-hot-long", true, true, false, true, true, 44.0),
        ("w-long", true, true, false, false, false, 6.0),
        ("w-now-long", true, false, true, false, false, -18.4),
        ("w-beside", false, false, false, false, false, 6.0),
        ("w-beside-long", true, false, false, true, true, 44.0),
    ] {
        let (mut s, mut now) = (base.clone(), calm.clone());
        if long {
            s.town = Some(town("Petropavlovsk-Kamchatsky, Russia"));
        }
        if !days {
            s.toggle_detail(Section::Clock, part::DAYS);
        }
        if !second {
            s.toggle_section(Section::Second);
        }
        if half {
            now.clock.time = Time::new("12:24 AM", "AM");
            now.clock.second = Some(Time::new("12:24 PM", "PM"));
        }
        now.clock.fahrenheit = fahrenheit;
        let w = now.weather.as_mut().unwrap();
        if celsius != 6.0 {
            w.now = celsius;
            w.days.iter_mut().for_each(|d| (d.high, d.low) = (celsius + 6.0, celsius));
        }
        dash::draw(art, &s, &now, 3.0, 1.0).pixmap.save_png(folder.join(format!("{name}.png"))).unwrap();
    }
    let mut s = base.clone();
    s.toggle_detail(Section::Second, part::THERE);
    dash::draw(art, &s, calm, 2.0, 1.0).pixmap.save_png(folder.join("no-weather-there.png")).unwrap();
    let hat = Settings { hat: true, ..base.clone() };
    for (name, open, s) in [
        ("closed", None, base),
        ("first", Some(Section::Clock), base),
        ("second", Some(Section::Second), base),
        ("first-new", Some(Section::Clock), &Settings::default()),
        ("second-new", Some(Section::Second), &Settings::default()),
        ("first-hat", Some(Section::Clock), &hat),
        ("second-hat", Some(Section::Second), &hat),
    ] {
        let mut m = Menu::new(true);
        m.open = open;
        m.draw(art, s, calm, 1.5, 2000.0).save_png(folder.join(format!("clock-{name}.png"))).unwrap();
    }
    let mut save = |name: &str, clock, typed: &str, all: Vec<Choice>| {
        typing(art, clock, typed, all, base, calm).save_png(folder.join(format!("type-{name}.png"))).unwrap();
    };
    save("none", Section::Clock, "", vec![]);
    // while typing, out of the list of Windows, then after Find
    let big = |all: Vec<Choice>| all.into_iter().map(|(t, hours)| (Town { spot: Spot::Unknown, ..t }, hours)).collect();
    save("london", Section::Second, "London", big(found([("London, United Kingdom", "UTC+0")])));
    save(
        "london-found",
        Section::Second,
        "London",
        found([
            ("London, England, United Kingdom", "UTC+0"),
            ("London, Ontario, Canada", "UTC-5"),
            ("London, Ohio, United States", "UTC-5"),
            ("London, Kentucky, United States", "UTC-5"),
            ("London, Arkansas, United States", "UTC-6"),
        ]),
    );
    let cities = [("Salvador, Brazil", "UTC-3"), ("Samara, Russia", "UTC+4"), ("Samoa", "UTC+13"), ("San Francisco, United States", "UTC-8")];
    save("big", Section::Clock, "sa", big(found(cities)));
    save("own-letters", Section::Clock, "Лещен", found([("Лещен, Благоевград, България", "UTC+2")]));
    save(
        "same-name",
        Section::Second,
        "Richmond",
        found([
            ("Richmond, Virginia, United States", "UTC-5"),
            ("Richmond, Greater London, England, United Kingdom", "UTC+0"),
            ("Richmond, North Yorkshire, England, United Kingdom", "UTC+0"),
            ("Richmond, Tasman, New Zealand", "UTC+13"),
        ]),
    );
}

/// The panel that asks for the internet speed, in all its states.
fn questions(art: &mut Art, folder: &std::path::Path) {
    let speed = Internet::new([500, 50]);
    let faster = Some(Internet { typed: [500, 50], seen: [540, 0] });
    for (name, known, first) in [("ask-first", None, true), ("ask-known", speed, false), ("ask-faster", faster, false)] {
        Ask::new(1, known, first, false, false).draw(art, 1.5).save_png(folder.join(format!("{name}.png"))).unwrap();
    }
    for (name, hat, now) in [
        ("ask-lost", false, Some(Progress::Failed(Trouble::NotReached))),
        ("ask-hat", true, None),
        ("ask-down", false, Some(Progress::Down(Some(487)))),
        ("ask-done", false, Some(Progress::Done([512, 48]))),
        ("ask-failed", false, Some(Progress::Failed(Trouble::NoAnswer))),
    ] {
        let mut a = Ask::new(1, None, true, hat, false);
        a.tested(now);
        a.draw(art, 1.5).save_png(folder.join(format!("{name}.png"))).unwrap();
    }
    let networks = || vec![(1, "Wi-Fi".into()), (2, "Ethernet".into())];
    for (name, main, way) in [("ask-networks", None, Way::Usual), ("ask-other-network", Some(1), Way::None)] {
        let mut a = Ask::new(1, None, true, false, false);
        (a.networks, a.main, a.way) = (networks(), main, way);
        a.draw(art, 1.5).save_png(folder.join(format!("{name}.png"))).unwrap();
    }
    let mut busy = Ask::new(1, speed, false, false, false);
    busy.wait = Some(32);
    busy.draw(art, 1.5).save_png(folder.join("ask-busy.png")).unwrap();
    let mut own = Ask::new(1, None, false, false, false);
    (own.way, own.name) = (Way::Over(1), Some("Wi-Fi".into()));
    own.draw(art, 1.5).save_png(folder.join("ask-one-network.png")).unwrap();
    let mut wrong = Ask::new(1, None, false, false, true);
    wrong.write(Some("67.5"));
    wrong.focus = Some(Action::UpBox);
    wrong.write(Some("20"));
    assert!(wrong.save().is_none());
    wrong.keyboard = true;
    wrong.draw(art, 1.5).save_png(folder.join("ask-wrong.png")).unwrap();
}

/// The icons of the package for the Microsoft Store. Windows picks one by its name.
fn store(art: &mut Art, folder: &std::path::Path) {
    let mut save = |name: String, size: f32, logo: f32| {
        let mut c = Canvas::new(art, size, size, 1.0);
        about::logo(&mut c, (size - logo) / 2.0, (size - logo) / 2.0, logo);
        c.finish().save_png(folder.join(name)).unwrap();
    };
    for scale in [100, 200, 400] {
        let k = scale as f32 / 100.0;
        save(format!("Store.scale-{scale}.png"), 50.0 * k, 50.0 * k);
        save(format!("Icon.scale-{scale}.png"), 44.0 * k, 44.0 * k);
        save(format!("Tile.scale-{scale}.png"), 150.0 * k, 80.0 * k);
    }
    for size in [16, 24, 32, 48, 256] {
        for plate in ["", "_altform-unplated", "_altform-lightunplated"] {
            save(format!("Icon.targetsize-{size}{plate}.png"), size as f32, size as f32);
        }
    }
}

/// A laptop whose graphics share the RAM, with and without a speed from the driver, and the answers
/// of the Store in the About window.
fn shared(art: &mut Art, folder: &std::path::Path, base: &Settings, calm: &Readings) {
    let mut r = calm.clone();
    r.gpu = Gpu { memory_gb: Some(1.2), shares_ram: true, temperature: None, name: Some("Iris Xe".into()), ..r.gpu };
    for (name, mode, speed) in [("player", Mode::Player, false), ("nightmare", Mode::Nightmare, false), ("nightmare-speed", Mode::Nightmare, true)] {
        let mut s = base.clone();
        s.set_mode(mode, &calm.sections());
        (r.gpu.ghz, r.gpu.max_ghz, r.gpu.knows_speed) = if speed { (Some(0.4), Some(1.5), Some(true)) } else { (None, None, Some(false)) };
        dash::draw(art, &s, &r, 2.0, 1.0).pixmap.save_png(folder.join(format!("shared-{name}.png"))).unwrap();
    }
    // a card beside them, and each has its own section
    let mut two = calm.clone();
    two.cards = vec![Gpu { used: Some(7.0), ghz: None, max_ghz: None, knows_speed: Some(false), ..r.gpu.clone() }];
    for (name, mode) in [("player", Mode::Player), ("nightmare", Mode::Nightmare)] {
        let mut s = base.clone();
        s.toggle_section(Section::Card(2));
        s.set_mode(mode, &two.sections());
        dash::draw(art, &s, &two, 2.0, 1.0).pixmap.save_png(folder.join(format!("two-cards-{name}.png"))).unwrap();
    }
    for on in [false, true] {
        let (mut s, mut m) = (Settings { theme: Theme::Custom, ..base.clone() }, Menu::new(false));
        if on {
            s.toggle_section(Section::Card(2));
        }
        m.more_graphics = true;
        m.draw(art, &s, &two, 2.0, 5000.0).save_png(folder.join(format!("two-cards-menu-{on}.png"))).unwrap();
    }
    for (name, update) in [("ready", Update::Ready), ("installing", Update::Installing), ("failed", Update::Failed)] {
        about::draw(art, "Windows 11 Pro 26H2, 64-bit", false, update, None, None, 2.0).0.save_png(folder.join(format!("about-{name}.png"))).unwrap();
    }
}

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("give a folder"));
    let mut art = Art::new();
    #[cfg(windows)]
    {
        art.fonts.system = Some(cyberdash::win::letters::SYSTEM);
    }
    let calm = sample(false);
    let sections = calm.sections();
    let mut base = Settings { town: Some(town("London, United Kingdom")), ..Default::default() };
    base.set_town(Section::Second, Some(town("Sofia, Bulgaria")));
    [(Section::Clock, part::SKY), (Section::Clock, part::DAYS), (Section::Second, part::THERE)].into_iter().for_each(|(s, d)| base.toggle_detail(s, d));
    if std::env::args().nth(2).is_some_and(|a| a == "readme") {
        return readme(&mut art, &folder, &base, &calm);
    }
    if std::env::args().nth(2).is_some_and(|a| a == "clocks") {
        return clocks(&mut art, &folder, &base, &calm);
    }
    if std::env::args().nth(2).is_some_and(|a| a == "shared") {
        return shared(&mut art, &folder, &base, &calm);
    }
    if std::env::args().nth(2).is_some_and(|a| a == "store") {
        return store(&mut art, &folder);
    }
    questions(&mut art, &folder);
    let mut save = |name: &str, s: &Settings, r: &Readings, scale: f32| {
        dash::draw(&mut art, s, r, scale, 1.0).pixmap.save_png(folder.join(format!("{name}.png"))).unwrap();
    };
    for mode in Mode::ALL {
        let mut s = base.clone();
        s.set_mode(mode, &sections);
        if mode == Mode::Nightmare {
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
    let mut fresh = Readings { weather: None, ..sample(false) };
    fresh.cpu.temperature = None;
    save("first-start", &Settings::first_start(), &fresh, 2.0);
    let mut again = base.clone();
    again.set_mode(Mode::Nightmare, &sections);
    let mut start = Readings { clock: calm.clock.clone(), ..Default::default() };
    start.expect(&dash::seen(&again, &calm));
    save("just-started", &again, &start, 1.0);
    let mut empty = base.clone();
    sections.iter().for_each(|s| empty.toggle_section(*s));
    save("empty", &empty, &calm, 1.0);

    // no temperature, other drives and adapters, and no internet
    let mut many = calm.clone();
    many.cpu.temperature = None;
    let gb = |v: f64| (v * (1u64 << 30) as f64) as u64;
    many.drives.push(Drive {
        letter: 'E',
        kind: Kind::Flash,
        name: "PHOTOS".into(),
        active: Some(12.0),
        read: Some(31.0),
        write: Some(0.0),
        response: Some(1.1),
        temperature: None,
        free: gb(20.0),
        size: gb(58.0),
        paused: false,
    });
    many.drives.push(Drive { letter: 'G', kind: Kind::Cloud, name: "Google Drive".into(), free: gb(40.0), size: gb(100.0), ..Drive::default() });
    many.drives[0].temperature = None;
    many.net.state = State::Offline;
    let other = |id, title: &str, link, state| Net { id, title: title.into(), link, state, private_ip: Some("192.168.200.1".into()), ..Net::default() };
    many.adapters = vec![
        other(2, "Wi-Fi", Link::Wifi, State::Disconnected),
        Net { down: Some(8.5), up: Some(1234.0), ..other(3, "Tailscale for the office", Link::Vpn, State::Online) },
        other(5, "WireGuard for the whole office", Link::Vpn, State::Disconnected),
        Net { down: Some(0.0), up: Some(0.0), ..other(4, "VMware Network Adapter VMnet8", Link::Machine, State::Online) },
        other(6, "Bluetooth Network Connection", Link::Bluetooth, State::Disconnected),
        other(7, "Network Bridge", Link::Bridge, State::Disconnected),
    ];
    let mut wide = base.clone();
    wide.set_mode(Mode::Nightmare, &sections);
    for s in [Section::Extra('E'), Section::Extra('G'), Section::Adapter(2), Section::Adapter(3), Section::Adapter(4), Section::Adapter(5)] {
        wide.toggle_section(s);
    }
    save("extras", &wide, &many, 1.0);
    save("smallest", &wide, &many, 0.8);

    // a cable and Wi-Fi, each with its own public IP
    let mut both = calm.clone();
    let second = Net {
        down: Some(0.1),
        up: Some(0.0),
        name: Some("Maple 5G".into()),
        network: Some(9),
        speed: Some(866_000_000),
        ..other(2, "Wi-Fi", Link::Wifi, State::Online)
    };
    both.adapters = vec![Net { public_ip: Some("198.51.100.7".into()), ..second }];
    let mut each = base.clone();
    each.set_mode(Mode::Nightmare, &sections);
    each.toggle_section(Section::Adapter(2));
    each.toggle_detail(Section::Adapter(2), part::FOURTH);
    each.set_internet(9, Internet::new([90, 20]));
    save("two-networks", &each, &both, 1.0);

    // a VPN that carries the internet traffic shows the address, and the network below it none
    let mut tunnel = calm.clone();
    (tunnel.net.public_ip, tunnel.net.ip_of_vpn, tunnel.vpn_in_use) = (None, true, Some(3));
    let vpn = Net { down: Some(8.4), up: Some(1.1), private_ip: Some("10.64.0.2".into()), ..other(3, "Windscribe", Link::Vpn, State::Online) };
    tunnel.adapters = vec![Net { public_ip: Some("198.51.100.7".into()), ..vpn }];
    let mut through = base.clone();
    through.set_mode(Mode::Nightmare, &sections);
    through.keep_vpns([(3, "Windscribe")].into_iter());
    through.toggle_section(Section::Adapter(3));
    save("vpn", &through, &tunnel, 1.0);

    // the internet speed: short, at its longest, and beside a long address
    for (name, speed, ip) in [
        ("speed-usual", [500, 50], "203.0.113.24"),
        ("speed-long", [9999, 9999], "198.51.100.224"),
        ("speed-mixed", [100_000, 999], "198.51.100.224"),
        ("speed-ipv6", [1200, 115], "2001:db8:85a3:8d3:1319:8a2e:370:7348"),
    ] {
        let mut s = base.clone();
        s.set_mode(Mode::Nightmare, &sections);
        s.set_internet(1, Internet::new(speed));
        let mut r = calm.clone();
        r.net.public_ip = Some(ip.into());
        save(name, &s, &r, 0.8);
        save(&format!("{name}-large"), &s, &r, 2.0);
    }

    // the tinfoil hat, with a network drive that is not asked, a full drive and a busy one
    let mut hat = many.clone();
    hat.net.state = State::Online;
    hat.drives.iter_mut().filter(|d| d.letter == 'G').for_each(|d| (d.paused, d.size, d.free) = (true, 0, 0));
    hat.drives[0].free = hat.drives[0].size / 20;
    hat.drives[1].active = Some(100.0);
    let mut under = wide.clone();
    under.set_internet(1, Internet::new([500, 50]));
    under.hat = true;
    save("hat", &under, &hat, 1.5);
    save("hat-player", &Settings { hat: true, ..base.clone() }, &calm, 1.5);

    // the longest texts, an American clock, and the hottest numbers
    let mut long = calm.clone();
    long.clock.time = Time::new("12:59 PM", "PM");
    long.clock.second = Some(Time::new("10:59 PM", "PM"));
    long.clock.date = "Wednesday, September 30, 2026".into();
    long.clock.short = short("Wed,", "Sep 30", false);
    long.clock.fahrenheit = true;
    long.cpu = Cpu {
        used: Some(100.0),
        temperature: Some(Temperature::new(100.0, Limits::CHIP, None)),
        top: Some(("Windows Security".into(), "38%".into())),
        second: Some(("Windows desktop".into(), "12%".into())),
        cores: Some((24, 32)),
        busiest: Some(100.0),
        ..calm.cpu.clone()
    };
    long.ram.top = Some(("Counter-Strike 2".into(), "12.4 GB".into()));
    long.gpu.temperature = Some(Temperature::new(84.0, Limits::CHIP, None));
    long.drives[0].response = Some(1240.0);
    long.net.name = Some("水曜日のネットワーク 5G".into());
    let mut far = wide.clone();
    far.second = Some(town("Petropavlovsk-Kamchatsky, Russia"));
    save("long", &far, &long, 1.0);
    save("long-small", &far, &long, 0.8);
    long.net.name = Some("Guest network of the third floor".into());
    long.net.private_ip = Some("192.168.100.200".into());
    long.net.public_ip = Some("198.51.100.224".into());
    let mut korean = calm.clone();
    korean.clock.time = Time::new("오후 2:24", "오후");
    korean.clock.second = Some(Time::new("오후 4:24", "오후"));
    korean.clock.date = "2026년 12월 30일 수요일".into();
    korean.clock.weekday = "수요일".into();
    korean.clock.short = short("(수)", "12월 30일", true);
    korean.clock.days = ["일", "월", "화", "수", "목", "금", "토"].map(String::from);
    let mut small = base.clone();
    small.set_mode(Mode::Player, &sections);
    save("korean", &small, &korean, 1.0);
    save("player-small", &small, &long, 0.8);
    let mut icons = many.clone();
    let kinds =
        [Kind::Unknown, Kind::Ssd, Kind::Nvme, Kind::HardDisk, Kind::External, Kind::Flash, Kind::Card, Kind::Disc, Kind::Network, Kind::Cloud, Kind::Virtual];
    icons.drives = kinds.into_iter().zip('A'..).map(|(kind, letter)| Drive { letter, kind, name: "X".into(), free: 1, size: 2, ..Drive::default() }).collect();
    icons.adapters =
        [Link::Ethernet, Link::Wifi, Link::Mobile, Link::Phone, Link::Vpn, Link::Bluetooth, Link::Machine, Link::Bridge, Link::Virtual, Link::None]
            .into_iter()
            .zip(9..)
            .map(|(l, id)| other(id, l.title(), l, State::Online))
            .collect();
    let mut noob = Settings::default();
    noob.set_mode(Mode::Noob, &sections);
    icons.sections().into_iter().filter(|s| s.is_extra()).for_each(|s| noob.toggle_section(s));
    save("icons", &noob, &icons, 1.5);

    // every temperature level, beside icons of all colours
    let mut warm = calm.clone();
    warm.cpu.temperature = Some(Temperature::new(84.0, Limits::CHIP, None));
    warm.gpu.temperature = Some(Temperature::new(100.0, Limits::CHIP, None));
    warm.drives[0].temperature = Some(Temperature::new(64.0, Limits::SSD, None));
    warm.drives[1].temperature = Some(Temperature::new(56.0, Limits::HARD_DISK, None));
    warm.fried = vec![Section::Gpu, Section::Drive('D')];
    let mut mine = small.clone();
    mine.custom = sections
        .iter()
        .filter(|s| s.is_hardware())
        .copied()
        .zip([0xff8a3d, 0xffffff, 0xffe14d, 0xff8a3d, 0xffffff, 0xffe14d].map(cyberdash::ui::canvas::Rgb))
        .collect();
    for theme in Theme::ALL {
        for (size, scale) in [("", 1.5), ("-small", 0.8)] {
            save(&format!("warm-{}{size}", theme.title().to_lowercase()), &Settings { theme, ..mine.clone() }, &warm, scale);
        }
    }
    save("warm-clear", &Settings { clear: 90, ..mine.clone() }, &warm, 1.5);
    // heat beside high use: each alone and both together
    for (name, used, celsius) in [("both", 100.0, 95.0), ("use", 100.0, 60.0), ("heat", 20.0, 95.0), ("spicy", 97.0, 84.0)] {
        let mut hot = calm.clone();
        hot.cpu.used = Some(used);
        hot.cpu.temperature = Some(Temperature::new(celsius, Limits::CHIP, None));
        hot.fried = if celsius > 90.0 { vec![Section::Cpu] } else { Vec::new() };
        save(&format!("hot-{name}"), &base, &hot, 1.5);
    }

    let mut picture = |name: &str, m: &mut Menu, s: &Settings, now: &Readings, most: f32| {
        m.draw(&mut art, s, now, 1.0, most).save_png(folder.join(format!("{name}.png"))).unwrap();
    };
    let mut m = Menu::new(false);
    m.open = Some(Section::Cpu);
    picture("menu", &mut m, &base, &calm, 2000.0);
    m.scroll = 200.0;
    picture("menu-short", &mut m, &base, &calm, 600.0);
    let mut m = Menu::new(false);
    m.open = Some(Section::Clock);
    picture("menu-clock", &mut m, &base, &calm, 2000.0);
    picture("menu-clock-hat", &mut m, &Settings { hat: true, ..base.clone() }, &calm, 2000.0);
    let mut m = Menu::new(false);
    (m.open, m.help) = (Some(Section::Net), true);
    let mut hat = base.clone();
    hat.set_internet(1, Internet::new([500, 50]));
    picture("menu-net", &mut m, &hat, &calm, 2000.0);
    hat.hat = true;
    picture("menu-hat", &mut m, &hat, &calm, 2000.0);
    m.open = Some(Section::Drive('C'));
    picture("menu-drive", &mut m, &hat, &calm, 2000.0);
    let mut m = Menu::new(true);
    let mut custom = base.clone();
    custom.set_theme(Theme::Custom, &sections);
    m.colour_for = Some(Section::Gpu);
    m.picker = true;
    m.open = Some(Section::Clock);
    picture("menu-custom", &mut m, &custom, &calm, 2000.0);
    let mut m = Menu::new(true);
    picture("menu-plain", &mut m, &base, &calm, 2000.0);
    m.hover = Some(Action::TownBox(Section::Clock));
    picture("menu-none", &mut m, &Settings::default(), &calm, 2000.0);
    picture("menu-hint", &mut m, &base, &calm, 2000.0);
    let mut m = Menu::new(true);
    (m.more_drives, m.more_networks, m.adapters, m.help) = (true, true, true, true);
    m.open = Some(Section::Net);
    picture("menu-extras", &mut m, &wide, &many, 2000.0);
    let mut m = Menu::new(true);
    m.more_networks = true;
    m.open = Some(Section::Adapter(2));
    let mut two = many.clone();
    (two.net.state, two.automatic, two.adapters[0].state) = (State::Online, 1, State::Online);
    let mut some = base.clone();
    some.set_mode(Mode::Nightmare, &sections);
    some.toggle_section(Section::Adapter(2));
    some.toggle_detail(Section::Adapter(2), part::FOURTH);
    two.adapters.iter_mut().filter(|n| n.id == 2).for_each(|n| n.network = Some(9));
    picture("menu-networks", &mut m, &some, &two, 2000.0);
    m.quiet_networks = true;
    picture("menu-all-networks", &mut m, &some, &two, 2000.0);
    m.quiet_networks = false;
    m.adapters = true;
    m.open = None;
    some.use_adapter(Some(2), &two);
    picture("menu-main-network", &mut m, &some, &two, 2000.0);
    for (name, hat, update) in [("about", false, Update::NotAsked), ("about-hat", true, Update::NotAsked), ("about-no-answer", false, Update::NoAnswer)] {
        about::draw(&mut art, "Windows 11 Pro 26H2, 64-bit", hat, update, None, None, 1.0).0.save_png(folder.join(format!("{name}.png"))).unwrap();
    }

    // how long one picture takes, with --release
    for mode in [Mode::Player, Mode::Nightmare] {
        let mut s = base.clone();
        s.set_mode(mode, &sections);
        let start = std::time::Instant::now();
        for _ in 0..100 {
            dash::draw(&mut art, &s, &calm, 1.0, 1.0);
        }
        println!("{}: {:.2} ms", mode.title(), start.elapsed().as_secs_f64() * 10.0);
    }
}
