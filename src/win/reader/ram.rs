// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! How much memory is used, and what is fitted.

use super::firmware;
use crate::readings::Ram;
use windows::Win32::System::SystemInformation::*;

pub fn read(out: &mut Ram) {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() || m.ullTotalPhys == 0 {
        return;
    }
    let gb = |bytes: u64| bytes as f32 / (1u64 << 30) as f32;
    // Windows keeps a little for itself; people know the size of what they bought
    let mut fitted = 0;
    let total = match unsafe { GetPhysicallyInstalledSystemMemory(&mut fitted) } {
        Ok(()) if fitted > 0 => fitted * 1024,
        _ => m.ullTotalPhys,
    };
    out.used = Some((1.0 - m.ullAvailPhys as f32 / m.ullTotalPhys as f32) * 100.0);
    out.used_gb = gb(m.ullTotalPhys - m.ullAvailPhys);
    out.free_gb = gb(m.ullAvailPhys);
    out.total_gb = gb(total);
}

/// Kind and speed: "DDR4, 3200 MT/s".
pub fn fitted() -> Option<String> {
    describe(&firmware::table())
}

fn describe(data: &[u8]) -> Option<String> {
    let (mut kind, mut speed) = ("", 0);
    // 17 is one place for memory; a size of 0 means it is empty
    for one in firmware::entries(data).iter().filter(|e| e.what == 17 && e.data.len() > 0x12) {
        if one.short(0x0c) == 0 {
            continue;
        }
        kind = match one.byte(0x12) {
            0x18 => "DDR3",
            0x1a => "DDR4",
            0x1b => "LPDDR",
            0x1c => "LPDDR2",
            0x1d => "LPDDR3",
            0x1e => "LPDDR4",
            0x22 => "DDR5",
            0x23 => "LPDDR5",
            _ => kind,
        };
        // the speed it runs at, or else the speed it could run at
        let runs = [one.short(0x20), one.short(0x15)].into_iter().find(|v| *v != 0 && *v != 0xffff).unwrap_or(0);
        speed = if speed == 0 { runs } else { speed.min(runs) };
    }
    match (kind, speed) {
        ("", 0) => None,
        ("", s) => Some(format!("{s} MT/s")),
        (k, 0) => Some(k.to_string()),
        (k, s) => Some(format!("{k}, {s} MT/s")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(size: u16, kind: u8, speed: u16) -> Vec<u8> {
        let mut v = vec![0u8; 0x22];
        (v[0], v[1]) = (17, 0x22);
        v[0x0c..0x0e].copy_from_slice(&size.to_le_bytes());
        v[0x12] = kind;
        v[0x20..0x22].copy_from_slice(&speed.to_le_bytes());
        v.extend(b"DIMM 1\0\0");
        v
    }

    #[test]
    fn memory_is_described() {
        let data = [place(16384, 0x1a, 3200), place(0, 2, 0), place(16384, 0x1a, 3200), vec![127, 4, 0, 0, 0, 0]].concat();
        assert_eq!(describe(&data), Some("DDR4, 3200 MT/s".into()));
        assert_eq!(describe(&place(8192, 0x23, 6400)), Some("LPDDR5, 6400 MT/s".into()));
    }

    #[test]
    fn broken_data_is_refused() {
        assert_eq!(describe(&[]), None);
        assert_eq!(describe(&[17, 200, 0]), None);
        assert_eq!(describe(&[17, 0, 0, 0]), None);
        assert_eq!(describe(&place(1, 0x1a, 3200)[..0x22]), Some("DDR4, 3200 MT/s".into()));
    }
}
