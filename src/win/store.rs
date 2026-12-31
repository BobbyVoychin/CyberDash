// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! What is different when CyberDash comes from the Microsoft Store. It is the same program, in a
//! package that Windows installs, updates and removes by itself.

use crate::update::Update;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, mpsc};
use std::time::Duration;
use windows::ApplicationModel::{StartupTask, StartupTaskState};
use windows::Services::Store::{StoreContext, StorePackageUpdate, StorePackageUpdateState};
use windows::Win32::Foundation::{ERROR_SUCCESS, HWND};
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFamilyName;
use windows::Win32::UI::Shell::IInitializeWithWindow;
use windows::core::{Interface, PWSTR, h};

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

/// What the Store has for this copy, from the check until the user presses "Update now".
static NEWS: Mutex<Option<(StoreContext, Vec<StorePackageUpdate>)>> = Mutex::new(None);

/// A Store that is broken or switched off may never answer.
const PATIENCE: Duration = Duration::from_secs(60);

/// Runs it on a thread of its own and stops waiting for it after a while.
pub fn within<T: Send + 'static>(time: Duration, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tell, answer) = mpsc::channel();
    std::thread::Builder::new().name("store".into()).spawn(move || tell.send(f())).ok()?;
    answer.recv_timeout(time).ok()
}

/// Windows wants to know which window its questions belong to.
fn belongs_to(store: &StoreContext, window: isize) -> windows::core::Result<()> {
    unsafe { store.cast::<IInitializeWithWindow>()?.Initialize(HWND(window as _)) }
}

/// Asks the Microsoft Store whether it has a newer version. Waits, so never call it from the window.
/// Asked too often, the Store only repeats its last answer.
pub fn find_update(window: isize) -> Update {
    let look = move || -> windows::core::Result<bool> {
        let store = StoreContext::GetDefault()?;
        belongs_to(&store, window)?;
        let found: Vec<_> = store.GetAppAndOptionalStorePackageUpdatesAsync()?.join()?.into_iter().collect();
        let any = !found.is_empty();
        *NEWS.lock().unwrap_or_else(|e| e.into_inner()) = any.then_some((store, found));
        Ok(any)
    };
    match within(PATIENCE, look) {
        Some(Ok(true)) => Update::Ready,
        Some(Ok(false)) => Update::Newest,
        _ => Update::NoAnswer,
    }
}

/// Windows asks the user, downloads the new version from the Store and installs it. For that it closes
/// CyberDash, and starts it again (see `RegisterApplicationRestart`). Microsoft wants this call to come
/// from the thread of the window. It does not wait: `done` gets the answer later, from any thread.
pub fn install_update(window: isize, done: impl FnOnce(Update) + Send + 'static) {
    let news = NEWS.lock().unwrap_or_else(|e| e.into_inner()).take();
    let ask = news.as_ref().map(|(store, found)| {
        belongs_to(store, window)?;
        store.RequestDownloadAndInstallStorePackageUpdatesAsync(&windows::Foundation::Collections::IIterable::from(
            found.iter().cloned().map(Some).collect::<Vec<_>>(),
        ))
    });
    let Some(Ok(ask)) = ask else { return done(Update::Failed) };
    // a failure here leaves "Windows is updating CyberDash", which is then true
    _ = ask.when(move |answer| {
        done(match answer.and_then(|a| a.OverallState()) {
            Ok(StorePackageUpdateState::Completed) => Update::Newest,
            Ok(StorePackageUpdateState::Canceled) => {
                *NEWS.lock().unwrap_or_else(|e| e.into_inner()) = news;
                Update::Ready
            }
            _ => Update::Failed,
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_store_that_never_answers_is_given_up() {
        let wait = Duration::from_millis(50);
        assert_eq!(within(wait, || std::thread::sleep(Duration::from_secs(5))), None);
        assert_eq!(within(Duration::from_secs(5), || 7), Some(7));
    }

    #[test]
    fn nothing_is_installed_that_was_not_found_first() {
        let (tell, answer) = mpsc::channel();
        install_update(0, move |u| _ = tell.send(u));
        assert_eq!(answer.recv().unwrap(), Update::Failed);
    }

    /// Run with: cargo test the_store_says_no -- --ignored
    #[test]
    #[ignore = "asks the Microsoft Store"]
    fn the_store_says_no_to_an_ordinary_copy() {
        let start = std::time::Instant::now();
        assert_eq!(find_update(0), Update::NoAnswer);
        println!("after {:?}", start.elapsed());
    }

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
