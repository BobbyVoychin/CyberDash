// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Windows' own performance counters, read by their English names on every language of Windows.

use windows::Win32::System::Performance::*;
use windows::core::{HSTRING, PWSTR};

/// Not cut off at 100%: a processor above its normal speed has more. Not in Microsoft's bindings.
const NO_CAP: PDH_FMT = PDH_FMT(0x8000);
const FORMAT: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | NO_CAP.0);

/// A set of counters that are read together.
pub struct Counters {
    query: PDH_HQUERY,
    all: Vec<PDH_HCOUNTER>,
    buffer: Vec<PDH_FMT_COUNTERVALUE_ITEM_W>,
}

impl Counters {
    pub fn new(names: &[&str]) -> Option<Self> {
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let mut c = Counters { query, all: Vec::new(), buffer: Vec::new() };
            for name in names {
                let mut one = PDH_HCOUNTER::default();
                if PdhAddEnglishCounterW(query, &HSTRING::from(*name), 0, &mut one) != 0 {
                    return None;
                }
                c.all.push(one);
            }
            c.collect().then_some(c)
        }
    }

    /// Rates need two of these with some time between them.
    pub fn collect(&mut self) -> bool {
        unsafe { PdhCollectQueryData(self.query) == 0 }
    }

    pub fn value(&self, i: usize) -> Option<f64> {
        let mut v = PDH_FMT_COUNTERVALUE::default();
        unsafe {
            let ok = PdhGetFormattedCounterValue(self.all[i], FORMAT, None, &mut v) == 0 && v.CStatus <= 1;
            ok.then_some(v.Anonymous.doubleValue)
        }
    }

    /// Every line of a counter with a `*` in its name.
    pub fn each(&mut self, i: usize, mut f: impl FnMut(&str, f64)) {
        unsafe {
            let (mut size, mut count) = (0, 0);
            PdhGetFormattedCounterArrayW(self.all[i], FORMAT, &mut size, &mut count, None);
            // names are written behind the values, so the size is more than the count needs
            self.buffer.resize((size as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()) + 8, Default::default());
            size = (self.buffer.len() * size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()) as u32;
            let status = PdhGetFormattedCounterArrayW(self.all[i], FORMAT, &mut size, &mut count, Some(self.buffer.as_mut_ptr()));
            if status != 0 {
                return;
            }
            for item in &self.buffer[..count as usize] {
                if item.FmtValue.CStatus <= 1 && !item.szName.is_null() {
                    with_name(item.szName, |name| f(name, item.FmtValue.Anonymous.doubleValue));
                }
            }
        }
    }

    /// The same lines as Windows counts them itself, before it makes a rate of them.
    pub fn each_raw(&self, i: usize, mut f: impl FnMut(&str, i64)) {
        unsafe {
            let (mut size, mut count) = (0, 0);
            PdhGetRawCounterArrayW(self.all[i], &mut size, &mut count, None);
            let mut buffer = vec![PDH_RAW_COUNTER_ITEM_W::default(); (size as usize).div_ceil(size_of::<PDH_RAW_COUNTER_ITEM_W>()) + 8];
            size = (buffer.len() * size_of::<PDH_RAW_COUNTER_ITEM_W>()) as u32;
            if PdhGetRawCounterArrayW(self.all[i], &mut size, &mut count, Some(buffer.as_mut_ptr())) != 0 {
                return;
            }
            for item in &buffer[..count as usize] {
                if item.RawValue.CStatus <= 1 && !item.szName.is_null() {
                    with_name(item.szName, |name| f(name, item.RawValue.FirstValue));
                }
            }
        }
    }
}

/// The names only hold plain letters and digits.
unsafe fn with_name(wide: PWSTR, f: impl FnOnce(&str)) {
    let mut name = [0u8; 160];
    let mut n = 0;
    for (to, from) in name.iter_mut().zip(unsafe { wide.as_wide() }) {
        *to = if *from < 128 { *from as u8 } else { b'?' };
        n += 1;
    }
    f(std::str::from_utf8(&name[..n]).unwrap_or_default());
}

impl Drop for Counters {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}
