// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The description the PC keeps of its own parts (SMBIOS).

use windows::Win32::System::SystemInformation::*;

/// The whole table, or nothing.
pub fn table() -> Vec<u8> {
    unsafe {
        let size = GetSystemFirmwareTable(RSMB, 0, None);
        let mut data = vec![0u8; size.min(1 << 20) as usize];
        let got = GetSystemFirmwareTable(RSMB, 0, Some(&mut data)) as usize;
        data.truncate(got);
        data.get(8..).unwrap_or_default().to_vec()
    }
}

/// One part: what it is, and its numbers.
pub struct Entry<'a> {
    pub what: u8,
    pub data: &'a [u8],
}

impl Entry<'_> {
    pub fn byte(&self, at: usize) -> u8 {
        self.data.get(at).copied().unwrap_or(0)
    }
    pub fn short(&self, at: usize) -> u16 {
        u16::from_le_bytes([self.byte(at), self.byte(at + 1)])
    }
}

pub fn entries(mut data: &[u8]) -> Vec<Entry<'_>> {
    let mut all = Vec::new();
    while let [what, len, ..] = *data {
        let len = len as usize;
        if len < 4 || len > data.len() || what == 127 {
            break;
        }
        all.push(Entry { what, data: &data[..len] });
        // texts follow, closed by two zeros
        let Some(end) = data[len..].windows(2).position(|w| w == [0, 0]) else { break };
        data = &data[len + end + 2..];
    }
    all
}
