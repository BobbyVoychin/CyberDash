// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! "Start with the computer". The usual start-up entries wait for each other: Windows begins with them
//! after some seconds and gives each up to half a minute, so the last one can take minutes. A task of
//! the Task Scheduler starts as soon as the user signs in. It is for this user only, with ordinary
//! rights, and needs no admin. Where Windows refuses to make it, there is still the usual entry.
//! The version of the Microsoft Store has its own way, see `store.rs`.

use super::{store, system};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
use windows::Win32::System::Registry::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Interface, PCWSTR, PWSTR, Result, w};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Where Task Manager notes that the user switched a start-up app off.
const APPROVED: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const NAME: PCWSTR = w!("CyberDash");
/// All users of a PC share one list of tasks, so the number of the user comes after this.
const TASK: &str = "CyberDash start ";
/// The Task Scheduler answers in some milliseconds, but it may still be busy or be switched off.
const PATIENCE: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_secs(1);
static LAST: AtomicBool = AtomicBool::new(false);

/// The settings file this copy was started with, when it is not the usual one.
pub static OWN_SETTINGS: OnceLock<PathBuf> = OnceLock::new();

/// The program Windows has to start, and what comes after it.
struct Command {
    exe: String,
    rest: String,
}

impl Command {
    fn own() -> Option<Self> {
        Some(Self::new(&std::env::current_exe().ok()?, OWN_SETTINGS.get().map(PathBuf::as_path)))
    }

    fn new(exe: &Path, settings: Option<&Path>) -> Self {
        Command { exe: exe.display().to_string(), rest: settings.map_or(String::new(), |s| format!("--settings \"{}\"", s.display())) }
    }

    /// As the start-up entry has it.
    fn line(&self) -> String {
        format!("\"{}\" {}", self.exe, self.rest).trim_end().to_string()
    }

    fn is(&self, exe: &str, rest: &str) -> bool {
        self.exe.eq_ignore_ascii_case(exe.trim_matches('"')) && self.rest.eq_ignore_ascii_case(rest.trim())
    }
}

pub fn is_on() -> bool {
    if store::package().is_some() {
        return store::starts_with_computer();
    }
    let Some(own) = Command::own() else { return false };
    // the menu waits for this, so on a very busy PC it shows what was true a moment ago
    in_com(LOOK, move || look(&own)).unwrap_or_else(|| LAST.load(Relaxed))
}

/// Returns whether it worked.
pub fn set(on: bool) -> bool {
    if store::package().is_some() {
        let done = store::start_with_computer(on);
        if on && !done {
            // switched off in Task Manager or Windows Settings: only the user can undo that
            system::open("ms-settings:startupapps");
        }
        return done;
    }
    let Some(own) = Command::own() else { return false };
    in_com(PATIENCE, move || {
        let _turn = turn();
        if on {
            switch_on(&own)
        } else {
            switch_off(&own)
        }
        look(&own) == on
    })
    .unwrap_or(false)
}

/// Until 1.6.9 there was only the usual entry. One that is on becomes a task; one that was switched
/// off, or that starts another copy, stays as it is.
pub fn move_over() {
    if store::package().is_some() || OWN_SETTINGS.get().is_some() {
        return;
    }
    super::reader::in_background(|| {
        _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let Some(own) = Command::own() else { return };
        let _turn = turn();
        if entry_is_on(&own) {
            match make_task(&own) {
                true => remove_entry(&own),
                false => remove_task(),
            }
        }
        look(&own);
    });
}

/// One change after the other, or an "off" could be undone by an "on" that Windows is still busy with.
fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether anything starts this copy now.
fn look(own: &Command) -> bool {
    let on = task_is_on(own).unwrap_or(false) || entry_is_on(own);
    LAST.store(on, Relaxed);
    on
}

/// For the uninstaller: takes away every task of this user that starts this program, and no other.
pub fn forget() {
    let Some(own) = Command::own() else { return };
    in_com(PATIENCE, move || -> Result<()> {
        let (folder, name) = (folder()?, name()?);
        let all = unsafe { folder.GetTasks(TASK_ENUM_HIDDEN.0) }?;
        for i in (1..=unsafe { all.Count() }?).rev() {
            let task = unsafe { all.get_Item(&VARIANT::from(i)) }?;
            let its = unsafe { task.Name() }?;
            let other = String::from_utf16_lossy(&its);
            // after the number of the user nothing, or that of its settings
            let mine = other.strip_prefix(&name).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '));
            if mine && action(&task).is_ok_and(|a| own.exe.eq_ignore_ascii_case(a.0.trim_matches('"'))) {
                unsafe { folder.DeleteTask(&its, 0) }?;
            }
        }
        Ok(())
    });
}

/// On a thread of its own, for the window must never wait inside a call of this kind. Nothing when
/// the answer takes too long.
fn in_com<T: Send + 'static>(time: Duration, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    store::within(time, move || {
        _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        f()
    })
}

/// Never both, or it would be started twice.
fn switch_on(own: &Command) {
    if make_task(own) {
        return remove_entry(own);
    }
    // one that was only half made
    remove_task();
    if OWN_SETTINGS.get().is_none() {
        make_entry(own);
    }
}

fn switch_off(own: &Command) {
    remove_task();
    remove_entry(own);
}

fn folder() -> Result<ITaskFolder> {
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let none = VARIANT::default();
        service.Connect(&none, &none, &none, &none)?;
        service.GetFolder(&BSTR::from("\\"))
    }
}

/// The number Windows gave this user.
fn user() -> Result<String> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        // eight bytes in each, as the answer starts with an address
        let mut all = [0u64; 32];
        let read = GetTokenInformation(token, TokenUser, Some(all.as_mut_ptr() as _), size_of_val(&all) as u32, &mut 0);
        _ = CloseHandle(token);
        read?;
        let mut text = PWSTR::null();
        ConvertSidToStringSidW((*(all.as_ptr() as *const TOKEN_USER)).User.Sid, &mut text)?;
        let user = text.to_string();
        _ = LocalFree(Some(HLOCAL(text.0 as _)));
        Ok(user?)
    }
}

/// Of the task of this copy. One with settings of its own has a task of its own too.
fn name() -> Result<String> {
    let own = OWN_SETTINGS.get().map_or(String::new(), |s| format!(" {:x}", system::file_id(s)));
    Ok(format!("{TASK}{}{own}", user()?))
}

/// What a task starts: the program and what comes after it.
fn action(task: &IRegisteredTask) -> Result<(String, String)> {
    unsafe {
        let all = task.Definition()?.Actions()?;
        let mut n = 0;
        all.Count(&mut n)?;
        if n != 1 {
            return Err(E_UNEXPECTED.into());
        }
        let one: IExecAction = all.get_Item(1)?.cast()?;
        let (mut exe, mut rest) = (BSTR::new(), BSTR::new());
        one.Path(&mut exe)?;
        one.Arguments(&mut rest)?;
        Ok((String::from_utf16_lossy(&exe), String::from_utf16_lossy(&rest)))
    }
}

/// False when it was switched off or changed somewhere else, or starts a copy that was moved.
fn task_is_on(own: &Command) -> Result<bool> {
    let task = unsafe { folder()?.GetTask(&BSTR::from(name()?)) }?;
    let (exe, rest) = action(&task)?;
    Ok(unsafe { task.Enabled() }?.as_bool() && own.is(&exe, &rest))
}

/// Makes the task anew and looks whether it is really there. One of the same name that this user may not
/// delete was made by somebody else: it is never taken over.
fn make_task(own: &Command) -> bool {
    let make = || -> Result<bool> {
        let (none, user) = (VARIANT::default(), user()?);
        let text = BSTR::from(task(own, &user));
        // otherwise one made while CyberDash ran as admin could later only be removed by an admin
        let rights = VARIANT::from(BSTR::from(format!("D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;{user})")));
        remove_task();
        unsafe { folder()?.RegisterTask(&BSTR::from(name()?), &text, TASK_CREATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &rights) }?;
        task_is_on(own)
    };
    make().unwrap_or(false)
}

fn remove_task() {
    _ = || -> Result<()> { unsafe { folder()?.DeleteTask(&BSTR::from(name()?), 0) } }();
}

/// Most of what a task does by itself is wrong for a program that stays open: it would not start on a
/// battery, would stop after three days, and would be slower than others (7 is below normal).
fn task(own: &Command, user: &str) -> String {
    let safe = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let (exe, rest) = (safe(&own.exe), safe(&own.rest));
    format!(
        r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Starts CyberDash when you sign in. Switch it on and off in the menu of CyberDash, under Settings.</Description></RegistrationInfo>
<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings>
<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
<IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
<Enabled>true</Enabled>
<RunOnlyIfIdle>false</RunOnlyIfIdle>
<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
<Priority>5</Priority>
</Settings>
<Actions Context="Author"><Exec><Command>"{exe}"</Command><Arguments>{rest}</Arguments></Exec></Actions>
</Task>"#
    )
}

/// The usual entry is there, starts this copy and was not switched off.
fn entry_is_on(own: &Command) -> bool {
    let mut state = [0u8; 12];
    let mut size = 12;
    let noted = unsafe { RegGetValueW(HKEY_CURRENT_USER, APPROVED, NAME, RRF_RT_REG_BINARY, None, Some(state.as_mut_ptr() as _), Some(&mut size)) };
    entry_is_ours(own) && !(noted == ERROR_SUCCESS && state[0] & 1 == 1)
}

/// An entry for a copy that was moved or replaced would start nothing.
fn entry_is_ours(own: &Command) -> bool {
    let mut command = [0u16; 1024];
    let mut size = size_of_val(&command) as u32;
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, Some(command.as_mut_ptr() as _), Some(&mut size)) };
    read == ERROR_SUCCESS && own.line().eq_ignore_ascii_case(&system::text(&command))
}

fn make_entry(own: &Command) {
    let line = own.line();
    // Windows starts nothing longer than this
    if line.encode_utf16().count() > 260 {
        return;
    }
    let line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    unsafe {
        _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, NAME);
        _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(line.as_ptr() as _), line.len() as u32 * 2);
    }
}

/// There is one entry for all copies. A copy with settings of its own only takes away its own.
fn remove_entry(own: &Command) {
    if OWN_SETTINGS.get().is_none() || entry_is_ours(own) {
        unsafe {
            _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, NAME);
            _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_starts_this_copy_with_its_own_settings() {
        let exe = Path::new(r"C:\Some Folder\CyberDash.exe");
        let usual = Command::new(exe, None);
        assert_eq!(usual.line(), r#""C:\Some Folder\CyberDash.exe""#);
        let own = Command::new(exe, Some(Path::new(r"D:\My files\try.txt")));
        assert_eq!(own.line(), r#""C:\Some Folder\CyberDash.exe" --settings "D:\My files\try.txt""#);
        assert!(usual.is(r"c:\some folder\cyberdash.exe", "") && own.is(r"C:\Some Folder\CyberDash.exe", r#"--settings "D:\My files\try.txt""#));
        assert!(!usual.is(r"C:\Other\CyberDash.exe", "") && !usual.is(&own.exe, &own.rest) && !own.is(&own.exe, ""));
    }

    #[test]
    fn the_task_asks_for_nothing_special() {
        let text = task(&Command::new(Path::new(r"C:\Tom & <Co>\CyberDash.exe"), Some(Path::new("D:\\a.txt"))), "S-1-5-21-1");
        for part in [
            r#"<Command>"C:\Tom &amp; &lt;Co&gt;\CyberDash.exe"</Command><Arguments>--settings &quot;D:\a.txt&quot;</Arguments>"#,
            "<LogonTrigger><Enabled>true</Enabled><UserId>S-1-5-21-1</UserId></LogonTrigger>",
            "<RunLevel>LeastPrivilege</RunLevel>",
            "<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>",
            "<Priority>5</Priority>",
        ] {
            assert!(text.contains(part), "{part}");
        }
        assert!(!text.contains("Highest") && !text.contains("Password") && !text.contains("<Delay>"));
        assert_eq!(text.matches("<Exec>").count(), 1);
    }

    #[test]
    fn this_user_has_a_number() {
        assert!(user().is_ok_and(|u| u.starts_with("S-1-5-") || u.starts_with("S-1-12-")));
    }

    fn entry_text() -> Option<String> {
        let mut command = [0u16; 1024];
        let mut size = size_of_val(&command) as u32;
        let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, Some(command.as_mut_ptr() as _), Some(&mut size)) };
        (read == ERROR_SUCCESS).then(|| system::text(&command))
    }

    /// Run with: cargo test a_task_comes -- --ignored --nocapture
    /// With settings of its own, so the task of the real CyberDash is left alone.
    #[test]
    #[ignore = "makes a start-up task on this PC and takes it away again"]
    fn a_task_comes_and_goes() {
        OWN_SETTINGS.set(std::env::temp_dir().join("CyberDash trial.txt")).unwrap();
        assert!(!is_on(), "nothing there yet");
        let from = std::time::Instant::now();
        assert!(set(true), "an ordinary user may make it");
        println!("made in {:?}", from.elapsed());
        let from = std::time::Instant::now();
        assert!(is_on());
        println!("asked in {:?}", from.elapsed());
        in_com(PATIENCE, || unsafe {
            let task = folder().unwrap().GetTask(&BSTR::from(name().unwrap())).unwrap();
            println!("{}", String::from_utf16_lossy(&task.Xml().unwrap()));
            // switched off somewhere else
            task.SetEnabled(VARIANT_FALSE).unwrap();
        })
        .unwrap();
        assert!(!is_on());
        assert!(set(true) && is_on(), "and on again");
        assert!(set(false) && !is_on());
        assert!(set(false), "also when there is none");
        // as version 1.6.9 made it
        let own = Command::own().unwrap();
        let usual = entry_text();
        assert!(!entry_is_ours(&own));
        make_entry(&own);
        assert!(is_on() && set(true) && !entry_is_ours(&own) && is_on(), "never both");
        make_entry(&own);
        assert!(set(false) && !entry_is_ours(&own) && !is_on(), "off is off");
        if let Some(line) = usual {
            let line: Vec<u16> = line.encode_utf16().chain([0]).collect();
            _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(line.as_ptr() as _), line.len() as u32 * 2) };
        }
        assert!(set(true));
        forget();
        assert!(!is_on(), "the uninstaller takes it away");
    }
}
