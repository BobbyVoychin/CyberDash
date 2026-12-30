// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The temperature of the processor: what the raw numbers mean, and the one number the helper hands over.

/// Why there is no temperature.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Trouble {
    /// The driver is not installed, or Windows does not start it.
    NoDriver = 1,
    /// The driver refused the part that knows this processor.
    Refused = 2,
    /// A processor from another maker, or too old.
    Unknown = 3,
    NoAnswer = 4,
}

pub type Answer = Result<f32, Trouble>;

const MARK: u64 = 0xCD;
/// Seconds. An older answer is no longer true.
const FRESH: u32 = 5;

/// One number of 64 bits, so it can never be read half-written:
/// a mark, the trouble, tenths of a degree, and the second since Windows started.
pub fn pack(answer: Answer, second: u32) -> u64 {
    let (trouble, tenths) = match answer {
        Ok(celsius) => (0, (celsius * 10.0).round() as u16),
        Err(t) => (t as u64, 0),
    };
    MARK | trouble << 8 | (tenths as u64) << 16 | (second as u64) << 32
}

/// Nothing if it is not from the helper, too old or impossible.
pub fn unpack(word: u64, second: u32) -> Option<Answer> {
    if word & 0xFF != MARK || second.wrapping_sub((word >> 32) as u32) > FRESH {
        return None;
    }
    match word >> 8 & 0xFF {
        0 => possible((word >> 16 & 0xFFFF) as f32 / 10.0).map(Ok),
        1 => Some(Err(Trouble::NoDriver)),
        2 => Some(Err(Trouble::Refused)),
        3 => Some(Err(Trouble::Unknown)),
        4 => Some(Err(Trouble::NoAnswer)),
        _ => None,
    }
}

/// A sensor that is off or broken says 0 or something absurd.
fn possible(celsius: f32) -> Option<f32> {
    (1.0..=125.0).contains(&celsius).then_some(celsius)
}

/// Where a Ryzen keeps its temperature, family 17h to 1Ah.
pub const AMD_REGISTER: u32 = 0x0005_9800;

/// Eighths of a degree in the top 11 bits. Two marks say that the scale starts at -49 degrees.
pub fn amd(raw: u32, name: &str) -> Option<f32> {
    let starts_lower = raw & 1 << 19 != 0 || raw & 3 << 16 == 3 << 16;
    let celsius = (raw >> 21) as f32 / 8.0 - if starts_lower { 49.0 } else { 0.0 };
    possible(celsius - added(name))
}

/// Some early models report more than the truth, to make the fan start sooner.
fn added(name: &str) -> f32 {
    let models = [("Ryzen 5 1600X", 20.0), ("Ryzen 7 1700X", 20.0), ("Ryzen 7 1800X", 20.0), ("Ryzen 7 2700X", 10.0)];
    let threadrippers = [("Ryzen Threadripper 19", 27.0), ("Ryzen Threadripper 29", 27.0)];
    models.iter().chain(&threadrippers).find(|m| name.contains(m.0)).map_or(0.0, |m| m.1)
}

/// Intel: the highest temperature the chip allows, and how far the whole chip is below it.
pub const INTEL_LIMIT: u32 = 0x1A2;
pub const INTEL_BELOW: u32 = 0x1B1;

pub fn intel(limit: u64, below: u64) -> Option<f32> {
    let limit = (limit >> 16 & 0xFF) as f32;
    // a limit outside this range is not one
    (60.0..=120.0).contains(&limit).then_some(limit - (below >> 16 & 0x7F) as f32).and_then(possible)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ryzen_tells_its_temperature_in_eighths() {
        let raw = |eighths: u32| eighths << 21;
        assert_eq!(amd(raw(500), "AMD Ryzen 7 3700X 8-Core Processor"), Some(62.5));
        assert_eq!(amd(raw(500 + 49 * 8) | 1 << 19, "AMD Ryzen 7 3700X 8-Core Processor"), Some(62.5));
        assert_eq!(amd(raw(500 + 49 * 8) | 3 << 16, "AMD Ryzen 9 9950X"), Some(62.5));
        assert_eq!(amd(raw(500), "AMD Ryzen 7 2700X Eight-Core Processor"), Some(52.5));
        assert_eq!(amd(raw(800), "AMD Ryzen Threadripper 1950X 16-Core Processor"), Some(73.0));
        assert_eq!(amd(0, "AMD Ryzen 7 3700X"), None);
        assert_eq!(amd(u32::MAX, ""), None);
    }

    #[test]
    fn an_intel_tells_how_far_it_is_below_its_limit() {
        assert_eq!(intel(100 << 16, 38 << 16), Some(62.0));
        assert_eq!(intel(0, 38 << 16), None);
        assert_eq!(intel(100 << 16, 100 << 16), None);
    }

    #[test]
    fn the_number_that_is_handed_over() {
        assert_eq!(unpack(pack(Ok(62.5), 100), 101), Some(Ok(62.5)));
        assert_eq!(unpack(pack(Ok(62.5), 100), 105), Some(Ok(62.5)));
        assert_eq!(unpack(pack(Ok(62.5), 100), 106), None, "too old");
        assert_eq!(unpack(pack(Ok(62.5), 100), 99), None, "from the future");
        assert_eq!(unpack(pack(Ok(62.5), u32::MAX), 1), Some(Ok(62.5)), "after 136 years");
        for t in [Trouble::NoDriver, Trouble::Refused, Trouble::Unknown, Trouble::NoAnswer] {
            assert_eq!(unpack(pack(Err(t), 7), 7), Some(Err(t)));
        }
        assert_eq!(unpack(0, 0), None, "nothing written yet");
        assert_eq!(unpack(u64::MAX, u32::MAX), None);
        assert_eq!(unpack(pack(Ok(900.0), 7), 7), None);
    }
}
