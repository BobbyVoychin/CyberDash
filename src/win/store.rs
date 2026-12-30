// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! What is different when CyberDash comes from the Microsoft Store. It is the same program, in a
//! package that Windows installs, updates and removes by itself.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use windows::ApplicationModel::{StartupTask, StartupTaskState};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
use windows::core::{PWSTR, h};

/// Windows' own name for the package, or nothing for a copy that was installed the ordinary way.
pub fn package() -> Option<&'static str> {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    NAME.get_or_init(|| {
        let mut name = [0u16; 128];
        let mut n = name.len() as u32;
        let found = unsafe { GetCurrentPackageFamilyName(&mut n, Some(PWSTR(name.as_mut_ptr()))) } == ERROR_SUCCESS;
        // the length counts the zero at the end
        found.then(|| String::from_utf16_lossy(&name[..(n as usize).saturating_sub(1)]))
    })
    .as_deref()
}

/// Where the settings are. Those of a copy that was installed before are simply used on. A new file
/// goes in the package's own folder: Windows would hide one anywhere else from other programs, such
/// as Notepad. It goes when the package goes.
pub fn settings_file(usual: PathBuf, package: &str, local: &Path) -> PathBuf {
    if usual.is_file() { usual } else { local.join("Packages").join(package).join("LocalState").join("settings.txt") }
}

/// A package may not write the usual start-up entry. It has a task instead, named in its manifest.
/// Asked on a thread of its own, for the window must never wait inside a call of this kind.
fn with_task(what: fn(&StartupTask) -> windows::core::Result<StartupTaskState>) -> bool {
    let ask = move || -> windows::core::Result<bool> {
        let state = what(&StartupTask::GetAsync(h!("CyberDash"))?.join()?)?;
        Ok(matches!(state, StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy))
    };
    std::thread::spawn(ask).join().is_ok_and(|on| on.unwrap_or(false))
}

pub fn starts_with_computer() -> bool {
    with_task(|t| t.State())
}

/// Returns whether it worked. Windows refuses to switch it on when the user switched it off in
/// Task Manager or in Windows Settings: only there it can be undone.
pub fn start_with_computer(on: bool) -> bool {
    let now = if on {
        with_task(|t| t.RequestEnableAsync()?.join())
    } else {
        with_task(|t| {
            t.Disable()?;
            t.State()
        })
    };
    now == on
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ordinary_copy_is_no_package() {
        assert_eq!(package(), None);
        assert!(!starts_with_computer());
    }

    #[test]
    fn settings_of_an_installed_copy_are_used_on() {
        let folder = std::env::temp_dir().join(format!("cyberdash-store-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let usual = folder.join("settings.txt");
        let own = folder.join(r"Packages\CyberDash_x\LocalState\settings.txt");
        assert_eq!(settings_file(usual.clone(), "CyberDash_x", &folder), own);
        std::fs::write(&usual, "mode = Noob").unwrap();
        assert_eq!(settings_file(usual.clone(), "CyberDash_x", &folder), usual);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
