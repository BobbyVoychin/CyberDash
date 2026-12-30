//! How much memory is used, and what is fitted.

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

/// Kind and slots, from the description the PC keeps of itself: ("DDR4, 3200 MT/s", "4 of 4 slots").
pub fn fitted() -> (Option<String>, Option<String>) {
    unsafe {
        let size = GetSystemFirmwareTable(RSMB, 0, None);
        let mut data = vec![0u8; size.min(1 << 20) as usize];
        let got = GetSystemFirmwareTable(RSMB, 0, Some(&mut data)) as usize;
        data.truncate(got);
        describe(data.get(8..).unwrap_or_default())
    }
}

fn describe(mut data: &[u8]) -> (Option<String>, Option<String>) {
    let (mut slots, mut used, mut kind, mut speed) = (0, 0, "", 0);
    while let [what, len, ..] = *data {
        let len = len as usize;
        if len < 4 || len > data.len() || what == 127 {
            break;
        }
        let one = &data[..len];
        let short = |at: usize| one.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
        // 17 is one place for memory; a size of 0 means it is empty
        if what == 17 && len > 0x12 {
            slots += 1;
            if short(0x0c) != 0 {
                used += 1;
                kind = match one[0x12] {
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
                let runs = [short(0x20), short(0x15)].into_iter().find(|v| *v != 0 && *v != 0xffff).unwrap_or(0);
                speed = if speed == 0 { runs } else { speed.min(runs) };
            }
        }
        // texts follow, closed by two zeros
        let Some(end) = data[len..].windows(2).position(|w| w == [0, 0]) else { break };
        data = &data[len + end + 2..];
    }
    let text = match (kind, speed) {
        ("", 0) => None,
        ("", s) => Some(format!("{s} MT/s")),
        (k, 0) => Some(k.to_string()),
        (k, s) => Some(format!("{k}, {s} MT/s")),
    };
    (text, (slots > 0 && used > 0).then(|| format!("{used} of {slots} slots")))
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
    fn slots_are_counted() {
        let data = [place(16384, 0x1a, 3200), place(0, 2, 0), place(16384, 0x1a, 3200), vec![127, 4, 0, 0, 0, 0]].concat();
        assert_eq!(describe(&data), (Some("DDR4, 3200 MT/s".into()), Some("2 of 3 slots".into())));
    }

    #[test]
    fn broken_data_is_refused() {
        assert_eq!(describe(&[]), (None, None));
        assert_eq!(describe(&[17, 200, 0]), (None, None));
        assert_eq!(describe(&[17, 0, 0, 0]), (None, None));
        assert_eq!(describe(&place(1, 0x1a, 3200)[..0x22]).1, Some("1 of 1 slots".into()));
    }
}
