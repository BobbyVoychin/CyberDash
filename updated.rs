// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The line in the About window that says when this copy was made. Used while building only.

/// `local` is the time a copy was built to try out. Without it this is a published version, which
/// has the day of its commit, such as "2026-12-31", or nothing when that is not known.
pub fn line(local: Option<&str>, commit: Option<&str>) -> String {
    if let Some(time) = local.map(str::trim).filter(|t| !t.is_empty()) {
        return format!("Local version, updated {time}");
    }
    commit.and_then(day).map_or(String::new(), |d| format!("Updated {d}"))
}

/// "31 Dec 2026"
fn day(text: &str) -> Option<String> {
    let mut parts = text.trim().splitn(3, '-').map(|p| p.parse::<usize>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    Some(format!("{day} {} {year}", months.get(month.checked_sub(1)?)?))
}
