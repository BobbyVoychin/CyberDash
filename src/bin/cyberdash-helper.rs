// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

#![windows_subsystem = "windows"]

fn main() {
    #[cfg(windows)]
    cyberdash::win::helper::run();
}
