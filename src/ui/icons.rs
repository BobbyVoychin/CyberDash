// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! CyberDash's own two-tone icons, drawn on a 24 by 24 grid.

use super::canvas::Rgb;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ink {
    /// Outline of this width.
    Line(f32),
    /// Filled with the full colour.
    Solid,
    /// Filled with a faint tint of the colour.
    Tint,
}

pub struct Shape {
    pub ink: Ink,
    /// A fixed colour, or none to use the colour of the section.
    pub colour: Option<Rgb>,
    pub d: &'static str,
}

const fn s(ink: Ink, d: &'static str) -> Shape {
    Shape { ink, colour: None, d }
}
const fn c(ink: Ink, colour: u32, d: &'static str) -> Shape {
    Shape { ink, colour: Some(Rgb(colour)), d }
}

static CPU: &[Shape] = &[
    s(Ink::Tint, "M8.5 5H15.5A3.5 3.5 0 0 1 19 8.5V15.5A3.5 3.5 0 0 1 15.5 19H8.5A3.5 3.5 0 0 1 5 15.5V8.5A3.5 3.5 0 0 1 8.5 5Z"),
    s(Ink::Line(1.5), "M8.5 5H15.5A3.5 3.5 0 0 1 19 8.5V15.5A3.5 3.5 0 0 1 15.5 19H8.5A3.5 3.5 0 0 1 5 15.5V8.5A3.5 3.5 0 0 1 8.5 5Z"),
    s(Ink::Solid, "M10.7 9.2H13.3A1.5 1.5 0 0 1 14.8 10.7V13.3A1.5 1.5 0 0 1 13.3 14.8H10.7A1.5 1.5 0 0 1 9.2 13.3V10.7A1.5 1.5 0 0 1 10.7 9.2Z"),
    s(Ink::Line(1.5), "M9 2v3M15 2v3M9 19v3M15 19v3M2 9h3M2 15h3M19 9h3M19 15h3"),
];
static RAM: &[Shape] = &[
    s(Ink::Tint, "M4 6h16a2 2 0 012 2v8H2V8a2 2 0 012-2z"),
    s(Ink::Line(1.5), "M4 6h16a2 2 0 012 2v8H2V8a2 2 0 012-2zM6 16v3M10 16v3M14 16v3M18 16v3"),
    s(Ink::Solid, "M5.500 9h3v4h-3zM10.500 9h3v4h-3zM15.500 9h3v4h-3z"),
];
static GPU: &[Shape] = &[
    s(Ink::Tint, "M6.5 6H19.5A2.5 2.5 0 0 1 22 8.5V14.5A2.5 2.5 0 0 1 19.5 17H6.5A2.5 2.5 0 0 1 4 14.5V8.5A2.5 2.5 0 0 1 6.5 6Z"),
    s(Ink::Line(1.5), "M2 4v16"),
    s(Ink::Line(1.5), "M6.5 6H19.5A2.5 2.5 0 0 1 22 8.5V14.5A2.5 2.5 0 0 1 19.5 17H6.5A2.5 2.5 0 0 1 4 14.5V8.5A2.5 2.5 0 0 1 6.5 6Z"),
    s(Ink::Line(1.5), "M6.7 11.5A2.8 2.8 0 1 0 12.3 11.5A2.8 2.8 0 1 0 6.7 11.5Z"),
    s(Ink::Line(1.5), "M13.9 11.5A2.8 2.8 0 1 0 19.5 11.5A2.8 2.8 0 1 0 13.9 11.5Z"),
    s(Ink::Solid, "M8.6 11.5A0.9 0.9 0 1 0 10.4 11.5A0.9 0.9 0 1 0 8.6 11.5Z"),
    s(Ink::Solid, "M15.8 11.5A0.9 0.9 0 1 0 17.6 11.5A0.9 0.9 0 1 0 15.8 11.5Z"),
    s(Ink::Line(1.5), "M7 17v2.500h7V17"),
];
static D: &[Shape] = &[
    s(Ink::Tint, "M5.500 5h13L22 13v4a2 2 0 01-2 2H4a2 2 0 01-2-2v-4z"),
    s(Ink::Line(1.5), "M2 13l3.500-8h13L22 13M4 13h16a2 2 0 012 2v2a2 2 0 01-2 2H4a2 2 0 01-2-2v-2a2 2 0 012-2z"),
    s(Ink::Solid, "M16.8 16A1.2 1.2 0 1 0 19.2 16A1.2 1.2 0 1 0 16.8 16Z"),
    s(Ink::Line(1.5), "M6 16h6"),
];
static NET: &[Shape] = &[
    s(Ink::Tint, "M2.5 12A9.5 9.5 0 1 0 21.5 12A9.5 9.5 0 1 0 2.5 12Z"),
    s(Ink::Line(1.5), "M2.5 12A9.5 9.5 0 1 0 21.5 12A9.5 9.5 0 1 0 2.5 12Z"),
    s(Ink::Line(1.5), "M2.500 12h19M12 2.500c5.500 6 5.500 13 0 19M12 2.500c-5.500 6-5.500 13 0 19"),
];
static WIFI: &[Shape] = &[
    s(Ink::Line(1.5), "M3 9.500a13 13 0 0118 0M6.200 13a8.500 8.500 0 0111.600 0M9.300 16.300a4 4 0 015.400 0"),
    s(Ink::Solid, "M10.6 19.5A1.4 1.4 0 1 0 13.4 19.5A1.4 1.4 0 1 0 10.6 19.5Z"),
];
static CLOCK: &[Shape] =
    &[s(Ink::Tint, "M3 12A9 9 0 1 0 21 12A9 9 0 1 0 3 12Z"), s(Ink::Line(1.5), "M3 12A9 9 0 1 0 21 12A9 9 0 1 0 3 12Z"), s(Ink::Line(1.5), "M12 7v5l3.500 2")];
static FLAME: &[Shape] = &[
    s(
        Ink::Tint,
        "M12.500 2.500c.5 4 5.500 6 5.500 12a6 6 0 0 1-12 0c0-2.600 1.300-4.300 2.700-5.500 .1 1.700.8 2.700 1.800 3.200C10.200 8.500 10.500 5 12.500 2.500z",
    ),
    s(
        Ink::Line(1.5),
        "M12.500 2.500c.5 4 5.500 6 5.500 12a6 6 0 0 1-12 0c0-2.600 1.300-4.300 2.700-5.500 .1 1.700.8 2.700 1.800 3.200C10.200 8.500 10.500 5 12.500 2.500z",
    ),
    s(Ink::Line(1.5), "M9.800 17.200a2.300 2.300 0 0 0 4.400 0c.2-1.500-1.200-2-1.700-3.700-1 1.400-2.700 2-2.700 3.700z"),
];
static HAT: &[Shape] = &[
    s(Ink::Tint, "M12 3.500L18.500 17h-13z"),
    s(Ink::Line(1.5), "M12 3.500L18.500 17h-13z"),
    s(Ink::Line(1.5), "M2.500 20h19"),
    s(Ink::Line(1.0), "M12 4l-1.500 6 3 2.500-1.500 4"),
];
static SPEED: &[Shape] = &[
    s(Ink::Line(1.5), "M5.6 18a9 9 0 1 1 12.8 0"),
    s(Ink::Line(1.5), "M12 13l4-4.500"),
    s(Ink::Solid, "M10.6 13A1.4 1.4 0 1 0 13.4 13A1.4 1.4 0 1 0 10.6 13Z"),
];
static HOME: &[Shape] = &[s(Ink::Line(1.5), "M4 11l8-7 8 7v8.500H4z")];
static CHEV: &[Shape] = &[s(Ink::Line(2.5), "M9 5l7 7-7 7")];
static NOOB: &[Shape] = &[
    s(Ink::Tint, "M3.5 13A8.5 8.5 0 1 0 20.5 13A8.5 8.5 0 1 0 3.5 13Z"),
    s(Ink::Line(1.5), "M3.5 13A8.5 8.5 0 1 0 20.5 13A8.5 8.5 0 1 0 3.5 13Z"),
    s(Ink::Line(1.5), "M12 4.500c-.3-2 2.600-2.600 2.600-.9"),
    s(Ink::Solid, "M7.4 11.5A1.2 1.2 0 1 0 9.8 11.5A1.2 1.2 0 1 0 7.4 11.5Z"),
    s(Ink::Solid, "M14.2 11.5A1.2 1.2 0 1 0 16.6 11.5A1.2 1.2 0 1 0 14.2 11.5Z"),
    s(Ink::Solid, "M9 16.2A3 1.7 0 1 0 15 16.2A3 1.7 0 1 0 9 16.2Z"),
    s(Ink::Line(1.5), "M10.3 18.7A1.7 1.7 0 1 0 13.7 18.7A1.7 1.7 0 1 0 10.3 18.7Z"),
];
static PLAYER: &[Shape] = &[
    s(Ink::Tint, "M4 12.5A8 8 0 1 0 20 12.5A8 8 0 1 0 4 12.5Z"),
    s(Ink::Line(1.5), "M4 12.5A8 8 0 1 0 20 12.5A8 8 0 1 0 4 12.5Z"),
    s(Ink::Line(2.0), "M3.500 12.500a8.500 9.500 0 0117 0"),
    s(Ink::Solid, "M3.5 10.8H3.9A1.7 1.7 0 0 1 5.6 12.5V15.1A1.7 1.7 0 0 1 3.9 16.8H3.5A1.7 1.7 0 0 1 1.8 15.1V12.5A1.7 1.7 0 0 1 3.5 10.8Z"),
    s(Ink::Solid, "M20.1 10.8H20.5A1.7 1.7 0 0 1 22.2 12.5V15.1A1.7 1.7 0 0 1 20.5 16.8H20.1A1.7 1.7 0 0 1 18.4 15.1V12.5A1.7 1.7 0 0 1 20.1 10.8Z"),
    s(Ink::Solid, "M8.1 11.7A1.2 1.2 0 1 0 10.5 11.7A1.2 1.2 0 1 0 8.1 11.7Z"),
    s(Ink::Solid, "M13.5 11.7A1.2 1.2 0 1 0 15.9 11.7A1.2 1.2 0 1 0 13.5 11.7Z"),
    s(Ink::Line(1.5), "M9 15.300c1.600 1.800 4.400 1.800 6 0M4.500 17c.8 3 3 4.300 6 4.500"),
];
static TRYHARD: &[Shape] = &[
    s(Ink::Tint, "M2.5 13A8.5 8.5 0 1 0 19.5 13A8.5 8.5 0 1 0 2.5 13Z"),
    s(Ink::Line(1.5), "M2.5 13A8.5 8.5 0 1 0 19.5 13A8.5 8.5 0 1 0 2.5 13Z"),
    s(Ink::Solid, "M3 9.200c5-1.700 11-1.700 16 0l-.6-2.400c-4.700-1.600-10-1.600-14.800 0z"),
    s(Ink::Line(1.5), "M19 8l3.300-2.500M19 8.500l3.300 1.200M7 11.300l2.800 1.400M15 11.300l-2.800 1.400"),
    s(Ink::Line(1.5), "M8.3 15.3H13.7A1 1 0 0 1 14.7 16.3V17.5A1 1 0 0 1 13.7 18.5H8.3A1 1 0 0 1 7.3 17.5V16.3A1 1 0 0 1 8.3 15.3Z"),
    s(Ink::Line(1.1), "M9.800 15.300v3.200M12.200 15.300v3.200"),
    s(Ink::Solid, "M21.300 13c1.100 1.600 1.600 2.300 1.600 3.200a1.600 1.600 0 01-3.200 0c0-.9.500-1.600 1.600-3.200z"),
];
static NIGHTMARE: &[Shape] = &[
    s(Ink::Tint, "M12 5c-4.700 0-7.800 3-7.800 7 0 2.600 1.300 4.400 3.300 5.500V21h9v-3.500c2-1.100 3.300-2.900 3.300-5.500 0-4-3.100-7-7.800-7z"),
    s(
        Ink::Line(1.5),
        "M12 5c-4.700 0-7.800 3-7.800 7 0 2.600 1.300 4.400 3.300 5.500V21h9v-3.500c2-1.100 3.300-2.900 3.300-5.500 0-4-3.100-7-7.800-7zM10.500 18.500V21M13.500 18.500V21M6 7C3.500 6.500 2.500 4.500 2.800 2c1.300 2 3 2.700 5.500 3.200M18 7c2.500-.5 3.500-2.500 3.200-5-1.300 2-3 2.700-5.500 3.200",
    ),
    s(Ink::Solid, "M7 10.500l4 1.800c.1 1.700-.7 2.700-2 2.700s-2.200-1.400-2-4.500zM17 10.500l-4 1.800c-.1 1.700.7 2.700 2 2.700s2.200-1.400 2-4.500z"),
];
static PAST: &[Shape] = &[s(Ink::Line(1.5), "M3.500 12a8.500 8.500 0 102.700-6.200L3.500 8.300M3.500 3.500v4.800h4.800M12 7.500V12l3 2")];
static SIZE: &[Shape] = &[s(Ink::Line(1.5), "M14 4h6v6M20 4l-7 7M10 20H4v-6M4 20l7-7")];
static DROP: &[Shape] = &[
    s(Ink::Line(1.5), "M12 3.500c4 4.700 6 7.700 6 10.500a6 6 0 01-12 0c0-2.800 2-5.800 6-10.500z"),
    s(Ink::Tint, "M12 3.500c4 4.700 6 7.700 6 10.500a6 6 0 01-6 6z"),
];
static PIN: &[Shape] = &[s(Ink::Line(1.5), "M9 3.500h6l-1 6 3.500 3.500v2h-11v-2L10 9.500zM12 15v6")];
static STAR: &[Shape] = &[s(Ink::Line(1.5), "M12 3.600l2.600 5.300 5.800.850-4.200 4.100 1 5.800-5.200-2.750-5.200 2.750 1-5.800-4.200-4.100 5.800-.850z")];
static POWER: &[Shape] = &[s(Ink::Line(1.5), "M12 3v8.500M6.700 6.500a8 8 0 1010.600 0")];
static INFO: &[Shape] = &[s(Ink::Line(1.5), "M3 12A9 9 0 1 0 21 12A9 9 0 1 0 3 12Z"), s(Ink::Line(2.0), "M12 11v5.500M12 7.500v.1")];
static QUIT: &[Shape] = &[s(Ink::Line(1.5), "M6 6l12 12M18 6L6 18")];
static SUN: &[Shape] = &[
    c(Ink::Solid, 0xffc24d, "M7.5 12A4.5 4.5 0 1 0 16.5 12A4.5 4.5 0 1 0 7.5 12Z"),
    c(
        Ink::Line(1.5),
        0xffc24d,
        "M12 2.500v2M12 19.500v2M2.500 12h2M19.500 12h2M5.300 5.300l1.400 1.400M17.300 17.300l1.400 1.400M5.300 18.700l1.400-1.400M17.300 6.700l1.400-1.400",
    ),
];
static CLOUD: &[Shape] = &[c(Ink::Solid, 0xdfe6f5, "M7 18.500a4.500 4.500 0 01-.3-9 6 6 0 0111.300 1.200 4 4 0 01-.5 7.800z")];
static RAIN: &[Shape] = &[
    c(Ink::Solid, 0xc3cde2, "M7 14.500a4.200 4.200 0 01-.3-8.400A6 6 0 0118 7.200a3.700 3.700 0 01-.5 7.300z"),
    c(Ink::Line(2.0), 0x58b8ff, "M8.500 17.500l-1 3M12.500 17.500l-1 3M16.500 17.500l-1 3"),
];
static MOON: &[Shape] = &[c(Ink::Solid, 0xdfe6f5, "M19.500 14.800a8 8 0 01-10.300-10.300 8 8 0 1010.300 10.300z")];
static PARTLY: &[Shape] = &[
    c(Ink::Solid, 0xffc24d, "M5 8.5A4 4 0 1 0 13 8.5A4 4 0 1 0 5 8.5Z"),
    c(Ink::Line(1.5), 0xffc24d, "M9 1.800v1.400M2.300 8.500h1.400M4.300 3.800l1 1M13.700 3.800l-1 1"),
    c(Ink::Solid, 0xdfe6f5, "M9 20a4 4 0 01-.3-8 5.400 5.400 0 0110.200 1.100 3.500 3.500 0 01-.4 6.900z"),
];
static SNOW: &[Shape] = &[
    c(Ink::Solid, 0xc3cde2, "M7 14.500a4.200 4.200 0 01-.3-8.400A6 6 0 0118 7.200a3.700 3.700 0 01-.5 7.300z"),
    c(Ink::Line(2.2), 0xffffff, "M8 18v.1M12 20.500v.1M16 18v.1M12 17.300v.1"),
];
static STORM: &[Shape] = &[
    c(Ink::Solid, 0xaab4cc, "M7 14.500a4.200 4.200 0 01-.3-8.400A6 6 0 0118 7.200a3.700 3.700 0 01-.5 7.300z"),
    c(Ink::Line(2.0), 0xffc24d, "M13 13l-3 4.500h3.500l-2.500 4"),
];
static FOG: &[Shape] = &[
    c(Ink::Solid, 0xc3cde2, "M7 13.500a4.200 4.200 0 01-.3-8.400A6 6 0 0118 6.200a3.700 3.700 0 01-.5 7.300z"),
    c(Ink::Line(1.8), 0x9aa6c0, "M5 17h14M7.500 20.500h9"),
];
static SSD: &[Shape] = &[
    s(Ink::Tint, "M7 3h10a2 2 0 012 2v14a2 2 0 01-2 2H7a2 2 0 01-2-2V5a2 2 0 012-2z"),
    s(Ink::Line(1.5), "M7 3h10a2 2 0 012 2v14a2 2 0 01-2 2H7a2 2 0 01-2-2V5a2 2 0 012-2z"),
    s(Ink::Solid, "M8.500 6.500h7v4.500h-7z"),
    s(Ink::Line(1.5), "M9 17.500h6"),
];
static NVME: &[Shape] = &[
    s(Ink::Tint, "M3.500 8h17a1.500 1.500 0 011.500 1.500v5a1.500 1.500 0 01-1.500 1.500h-17A1.500 1.500 0 012 14.500v-5A1.500 1.500 0 013.500 8z"),
    s(Ink::Line(1.5), "M3.500 8h17a1.500 1.500 0 011.500 1.500v5a1.500 1.500 0 01-1.500 1.500h-17A1.500 1.500 0 012 14.500v-5A1.500 1.500 0 013.500 8z"),
    s(Ink::Solid, "M9 10.300h3.800v3.400H9zM14.700 10.300h3.800v3.400h-3.800z"),
    s(Ink::Line(1.2), "M5 10.500v3M7 10.500v3"),
];
static HARD_DISK: &[Shape] = &[
    s(Ink::Tint, "M7 3h10a2 2 0 012 2v14a2 2 0 01-2 2H7a2 2 0 01-2-2V5a2 2 0 012-2z"),
    s(Ink::Line(1.5), "M7 3h10a2 2 0 012 2v14a2 2 0 01-2 2H7a2 2 0 01-2-2V5a2 2 0 012-2z"),
    s(Ink::Line(1.5), "M7.8 9.8A4.2 4.2 0 1 0 16.2 9.8A4.2 4.2 0 1 0 7.8 9.8Z"),
    s(Ink::Solid, "M10.8 9.8A1.2 1.2 0 1 0 13.2 9.8A1.2 1.2 0 1 0 10.8 9.8Z"),
    s(Ink::Line(1.5), "M8.500 18l4.500-3.500"),
];
static EXTERNAL: &[Shape] = &[
    s(Ink::Tint, "M4.500 3h8a2 2 0 012 2v11a2 2 0 01-2 2h-8a2 2 0 01-2-2V5a2 2 0 012-2z"),
    s(Ink::Line(1.5), "M4.500 3h8a2 2 0 012 2v11a2 2 0 01-2 2h-8a2 2 0 01-2-2V5a2 2 0 012-2zM8.500 18v1.200a2 2 0 002 2h7.300a2 2 0 002-2V12"),
    s(Ink::Solid, "M7.3 14A1.2 1.2 0 1 0 9.7 14A1.2 1.2 0 1 0 7.3 14ZM17.500 7.500H22V12h-4.500z"),
    s(Ink::Line(1.5), "M6 6.500h5M18.700 7.500V5M20.800 7.500V5"),
];
static FLASH: &[Shape] = &[
    s(Ink::Tint, "M7.500 9h9v10a2.500 2.500 0 01-2.500 2.500h-4A2.500 2.500 0 017.500 19z"),
    s(Ink::Line(1.5), "M7.500 9h9v10a2.500 2.500 0 01-2.500 2.500h-4A2.500 2.500 0 017.500 19zM9 9V2.800h6V9"),
    s(Ink::Solid, "M10.500 5h1.100v1.600h-1.100zM12.400 5h1.100v1.600h-1.100z"),
    s(Ink::Line(1.5), "M12 13v4.500"),
];
static CARD: &[Shape] = &[
    s(Ink::Tint, "M9 3h8a2 2 0 012 2v14a2 2 0 01-2 2H7a2 2 0 01-2-2V7z"),
    s(Ink::Line(1.5), "M9 3h8a2 2 0 012 2v14a2 2 0 01-2 2H7a2 2 0 01-2-2V7z"),
    s(Ink::Line(1.5), "M10 6v3.500M13 6v3.500M16 6v3.500"),
    s(Ink::Solid, "M8.500 14h7v3.500h-7z"),
];
static DISC: &[Shape] = &[
    s(Ink::Tint, "M2.5 12A9.5 9.5 0 1 0 21.5 12A9.5 9.5 0 1 0 2.5 12Z"),
    s(Ink::Line(1.5), "M2.5 12A9.5 9.5 0 1 0 21.5 12A9.5 9.5 0 1 0 2.5 12ZM9 12A3 3 0 1 0 15 12A3 3 0 1 0 9 12Z"),
    s(Ink::Line(1.5), "M12 5.800a6.200 6.200 0 016.200 6.200M12 18.200A6.200 6.200 0 015.800 12"),
];
static NET_DRIVE: &[Shape] = &[
    s(Ink::Tint, "M5 3.500h14a2 2 0 012 2v5a2 2 0 01-2 2H5a2 2 0 01-2-2v-5a2 2 0 012-2z"),
    s(Ink::Line(1.5), "M5 3.500h14a2 2 0 012 2v5a2 2 0 01-2 2H5a2 2 0 01-2-2v-5a2 2 0 012-2zM12 12.500v4.500M3 19.200h6.800M14.200 19.200H21M6.500 8h5"),
    s(Ink::Solid, "M15.8 8A1.2 1.2 0 1 0 18.2 8A1.2 1.2 0 1 0 15.8 8ZM9.8 19.2A2.2 2.2 0 1 0 14.2 19.2A2.2 2.2 0 1 0 9.8 19.2Z"),
];
static CLOUD_DRIVE: &[Shape] = &[
    s(Ink::Tint, "M7 19a4.700 4.700 0 01-.3-9.400 6.200 6.200 0 0111.700 1.300A4.100 4.100 0 0118 19z"),
    s(Ink::Line(1.5), "M7 19a4.700 4.700 0 01-.3-9.400 6.200 6.200 0 0111.700 1.300A4.100 4.100 0 0118 19z"),
    s(Ink::Line(1.5), "M7.500 15h5"),
    s(Ink::Solid, "M15.3 15A1.2 1.2 0 1 0 17.7 15A1.2 1.2 0 1 0 15.3 15Z"),
];
static VIRTUAL: &[Shape] = &[
    s(Ink::Tint, "M9 8h10a2 2 0 012 2v9a2 2 0 01-2 2H9a2 2 0 01-2-2v-9a2 2 0 012-2z"),
    s(Ink::Line(1.5), "M9 8h10a2 2 0 012 2v9a2 2 0 01-2 2H9a2 2 0 01-2-2v-9a2 2 0 012-2zM3 15.500V5.500a2.500 2.500 0 012.500-2.500H16"),
    s(Ink::Line(1.5), "M10.500 17h3.500"),
    s(Ink::Solid, "M16 17A1.2 1.2 0 1 0 18.4 17A1.2 1.2 0 1 0 16 17Z"),
];
static NETWORKS: &[Shape] = &[
    s(Ink::Tint, "M9 3h6v5.500H9zM2.500 15.500h6V21h-6zM15.500 15.500h6V21h-6z"),
    s(Ink::Line(1.5), "M9 3h6v5.500H9zM2.500 15.500h6V21h-6zM15.500 15.500h6V21h-6zM12 8.500V12M5.500 15.500V12h13v3.500"),
];
static ETHERNET: &[Shape] = &[
    s(Ink::Tint, "M5 3.500h14a2 2 0 012 2v13a2 2 0 01-2 2H5a2 2 0 01-2-2v-13a2 2 0 012-2z"),
    s(Ink::Line(1.5), "M5 3.500h14a2 2 0 012 2v13a2 2 0 01-2 2H5a2 2 0 01-2-2v-13a2 2 0 012-2z"),
    s(Ink::Line(1.5), "M7 16.800v-6h2.300V7.700h5.400v3.100H17v6z"),
    s(Ink::Line(1.3), "M9.800 16.500V14M12 16.500V14M14.200 16.500V14"),
];
static VPN: &[Shape] = &[
    s(Ink::Tint, "M12 2.800l7.500 2.800v5.900c0 4.500-3 8-7.500 9.700-4.500-1.700-7.500-5.200-7.500-9.700V5.600z"),
    s(Ink::Line(1.5), "M12 2.800l7.500 2.800v5.900c0 4.500-3 8-7.500 9.700-4.500-1.700-7.500-5.200-7.500-9.700V5.600z"),
    s(Ink::Line(1.7), "M8.700 12l2.400 2.400 4.300-4.800"),
];
static MOBILE: &[Shape] = &[
    s(Ink::Tint, "M3 16h3.500v4.500H3zM8 12h3.500v8.500H8zM13 7.700h3.500v12.800H13zM18 3.500h3.500v17H18z"),
    s(Ink::Solid, "M3 16h3.500v4.500H3zM8 12h3.500v8.500H8zM13 7.700h3.500v12.800H13z"),
];
static HELP: &[Shape] = &[
    s(Ink::Line(1.5), "M3 12A9 9 0 1 0 21 12A9 9 0 1 0 3 12Z"),
    s(Ink::Line(1.6), "M9.300 9.600a2.700 2.700 0 114.500 2c-.9.800-1.800 1.200-1.800 2.500"),
    s(Ink::Line(2.0), "M12 17v.1"),
];

static PLACE: &[Shape] = &[
    s(Ink::Line(2.0), "M12 21.5C8.2 17 5.2 13.600 5.2 9.800A6.8 6.8 0 1 1 18.8 9.800C18.8 13.600 15.8 17 12 21.500Z"),
    s(Ink::Solid, "M9.8 9.800A2.2 2.2 0 1 0 14.2 9.800A2.2 2.2 0 1 0 9.8 9.800Z"),
];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Cpu,
    Ram,
    Gpu,
    Drive,
    Net,
    Wifi,
    Clock,
    Home,
    Chev,
    Noob,
    Player,
    Tryhard,
    Nightmare,
    Past,
    Size,
    Drop,
    Pin,
    Power,
    Info,
    Quit,
    Sun,
    Cloud,
    Rain,
    Moon,
    Partly,
    Snow,
    Storm,
    Fog,
    Ssd,
    Nvme,
    HardDisk,
    External,
    Flash,
    Card,
    Disc,
    NetDrive,
    CloudDrive,
    Virtual,
    Networks,
    Ethernet,
    Vpn,
    Mobile,
    Help,
    Speed,
    Hat,
    Flame,
    Place,
    Star,
}

impl Icon {
    pub const COUNT: usize = 48;

    #[cfg(test)]
    pub const ALL: [Icon; Self::COUNT] = [
        Icon::Cpu,
        Icon::Ram,
        Icon::Gpu,
        Icon::Drive,
        Icon::Net,
        Icon::Wifi,
        Icon::Clock,
        Icon::Home,
        Icon::Chev,
        Icon::Noob,
        Icon::Player,
        Icon::Tryhard,
        Icon::Nightmare,
        Icon::Past,
        Icon::Size,
        Icon::Drop,
        Icon::Pin,
        Icon::Power,
        Icon::Info,
        Icon::Quit,
        Icon::Sun,
        Icon::Cloud,
        Icon::Rain,
        Icon::Moon,
        Icon::Partly,
        Icon::Snow,
        Icon::Storm,
        Icon::Fog,
        Icon::Ssd,
        Icon::Nvme,
        Icon::HardDisk,
        Icon::External,
        Icon::Flash,
        Icon::Card,
        Icon::Disc,
        Icon::NetDrive,
        Icon::CloudDrive,
        Icon::Virtual,
        Icon::Networks,
        Icon::Ethernet,
        Icon::Vpn,
        Icon::Mobile,
        Icon::Help,
        Icon::Speed,
        Icon::Hat,
        Icon::Flame,
        Icon::Place,
        Icon::Star,
    ];

    pub fn shapes(self) -> &'static [Shape] {
        match self {
            Icon::Cpu => CPU,
            Icon::Ram => RAM,
            Icon::Gpu => GPU,
            Icon::Drive => D,
            Icon::Net => NET,
            Icon::Wifi => WIFI,
            Icon::Clock => CLOCK,
            Icon::Home => HOME,
            Icon::Chev => CHEV,
            Icon::Noob => NOOB,
            Icon::Player => PLAYER,
            Icon::Tryhard => TRYHARD,
            Icon::Nightmare => NIGHTMARE,
            Icon::Past => PAST,
            Icon::Size => SIZE,
            Icon::Drop => DROP,
            Icon::Pin => PIN,
            Icon::Star => STAR,
            Icon::Power => POWER,
            Icon::Info => INFO,
            Icon::Quit => QUIT,
            Icon::Sun => SUN,
            Icon::Cloud => CLOUD,
            Icon::Rain => RAIN,
            Icon::Moon => MOON,
            Icon::Partly => PARTLY,
            Icon::Snow => SNOW,
            Icon::Storm => STORM,
            Icon::Fog => FOG,
            Icon::Ssd => SSD,
            Icon::Nvme => NVME,
            Icon::HardDisk => HARD_DISK,
            Icon::External => EXTERNAL,
            Icon::Flash => FLASH,
            Icon::Card => CARD,
            Icon::Disc => DISC,
            Icon::NetDrive => NET_DRIVE,
            Icon::CloudDrive => CLOUD_DRIVE,
            Icon::Virtual => VIRTUAL,
            Icon::Networks => NETWORKS,
            Icon::Ethernet => ETHERNET,
            Icon::Vpn => VPN,
            Icon::Mobile => MOBILE,
            Icon::Help => HELP,
            Icon::Speed => SPEED,
            Icon::Hat => HAT,
            Icon::Flame => FLAME,
            Icon::Place => PLACE,
        }
    }
}
