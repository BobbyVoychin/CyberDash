// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The optional helper: a tiny Windows service that reads the temperature of the processor.
//!
//! It is the only part of CyberDash with higher rights, so it can do very little. It takes no
//! commands, opens no file but the reading part beside it, and never uses the network. A program
//! can only wake it. It then writes one number in a piece of memory that others can read and not change.
//! While nobody wakes it, it sleeps and lets go of the driver.

use crate::heat::{self, Answer, Trouble};
use std::arch::x86_64::__cpuid;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};
use windows::Win32::System::Memory::*;
use windows::Win32::System::Services::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

const SERVICE: PCWSTR = w!("CyberDashHelper");
/// Anyone at this PC may wake the helper, and only the system may do more.
pub const WAKE: PCWSTR = w!("Global\\CyberDash.Wake");
const WHO_WAKES: PCWSTR = w!("D:P(A;;GA;;;SY)(A;;0x2;;;IU)");
/// Anyone at this PC may read the number, and only the system may write it.
pub const NUMBER: PCWSTR = w!("Global\\CyberDash.CpuTemperature");
const WHO_READS: PCWSTR = w!("D:P(A;;GA;;;SY)(A;;0x4;;;IU)");
/// Programs that read sensors agreed on this name, so that two never ask the processor at once.
const TURNS: PCWSTR = w!("Global\\Access_PCI");
const WHO_TAKES_TURNS: PCWSTR = w!("D:(A;;GA;;;WD)");

/// However often it is woken.
const AT_MOST_EVERY: u32 = 500;
const LET_GO_AFTER: u32 = 60_000;
const TRY_AGAIN: Duration = Duration::from_secs(30);

static STOP: AtomicIsize = AtomicIsize::new(0);
static STATUS: AtomicIsize = AtomicIsize::new(0);

/// Seconds since Windows started.
pub fn second() -> u32 {
    (unsafe { GetTickCount64() } / 1000) as u32
}

pub fn run() {
    unsafe {
        _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
        let mut name: Vec<u16> = SERVICE.as_wide().iter().copied().chain([0]).collect();
        let table = [SERVICE_TABLE_ENTRYW { lpServiceName: PWSTR(name.as_mut_ptr()), lpServiceProc: Some(service) }, SERVICE_TABLE_ENTRYW::default()];
        // fails at once when somebody starts the file by hand
        _ = StartServiceCtrlDispatcherW(table.as_ptr());
    }
}

fn tell(state: SERVICE_STATUS_CURRENT_STATE, error: u32) {
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: if state == SERVICE_RUNNING { SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN } else { 0 },
        dwWin32ExitCode: error,
        ..Default::default()
    };
    unsafe { _ = SetServiceStatus(SERVICE_STATUS_HANDLE(STATUS.load(Relaxed) as _), &status) };
}

extern "system" fn control(what: u32, _: u32, _: *mut c_void, _: *mut c_void) -> u32 {
    match what {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => unsafe { _ = SetEvent(HANDLE(STOP.load(Relaxed) as _)) },
        SERVICE_CONTROL_INTERROGATE => {}
        _ => return ERROR_CALL_NOT_IMPLEMENTED.0,
    }
    0
}

extern "system" fn service(_: u32, _: *mut PWSTR) {
    unsafe {
        let Ok(stop) = CreateEventW(None, true, false, None) else { return };
        STOP.store(stop.0 as _, Relaxed);
        let Ok(status) = RegisterServiceCtrlHandlerExW(SERVICE, Some(control), None) else { return };
        STATUS.store(status.0 as _, Relaxed);
        tell(SERVICE_RUNNING, 0);
        let error = serve(stop).err().map_or(0, |e| (e.code().0 & 0xFFFF) as u32);
        tell(SERVICE_STOPPED, error);
    }
}

/// Who may do what, in Windows' own short notation. The memory stays for as long as the helper runs.
fn rights(who: PCWSTR) -> windows::core::Result<SECURITY_ATTRIBUTES> {
    let mut d = PSECURITY_DESCRIPTOR::default();
    unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(who, SDDL_REVISION_1, &mut d, None)? };
    Ok(SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d.0, bInheritHandle: false.into() })
}

fn serve(stop: HANDLE) -> windows::core::Result<()> {
    unsafe {
        // Windows lets programs of a signed-in user make shared memory with a global name only as
        // an administrator, so none of them can put a false one in its place
        let memory = CreateFileMappingW(INVALID_HANDLE_VALUE, Some(&rights(WHO_READS)?), PAGE_READWRITE, 0, size_of::<u64>() as u32, NUMBER)?;
        let view = MapViewOfFile(memory, FILE_MAP_WRITE, 0, 0, size_of::<u64>());
        if view.Value.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        let number = &*(view.Value as *const AtomicU64);
        let wake = CreateEventW(Some(&rights(WHO_WAKES)?), false, false, WAKE)?;
        let turns = CreateMutexW(Some(&rights(WHO_TAKES_TURNS)?), false, TURNS)?;
        let mut driver: Option<Driver> = None;
        // why the driver could not be opened, and when
        let mut closed: Option<(Trouble, Instant)> = None;
        let mut missed = 0;
        loop {
            match WaitForMultipleObjects(&[stop, wake], false, LET_GO_AFTER) {
                WAIT_TIMEOUT => {
                    driver = None;
                    continue;
                }
                // stopping, or something is badly wrong
                w if w.0 != WAIT_OBJECT_0.0 + 1 => break,
                _ => {}
            }
            if driver.is_none() && closed.is_none_or(|c| c.1.elapsed() >= TRY_AGAIN) {
                match Driver::open(turns) {
                    Ok(d) => (driver, closed) = (Some(d), None),
                    Err(trouble) => closed = Some((trouble, Instant::now())),
                }
            }
            let answer = match &driver {
                Some(d) => d.read(),
                None => Err(closed.map_or(Trouble::NoAnswer, |c| c.0)),
            };
            // one miss is nothing, for another program may just be reading
            missed = if answer.is_ok() { 0 } else { missed + 1 };
            if missed > 5 {
                (driver, missed) = (None, 0);
            }
            number.store(heat::pack(answer, second()), Relaxed);
            if WaitForSingleObject(stop, AT_MOST_EVERY) != WAIT_TIMEOUT {
                break;
            }
        }
        number.store(0, Relaxed);
    }
    Ok(())
}

enum Maker {
    Amd,
    Intel,
}

struct Driver {
    file: HANDLE,
    turns: HANDLE,
    maker: Maker,
    /// The name of the processor.
    name: String,
}

impl Drop for Driver {
    fn drop(&mut self) {
        unsafe { _ = CloseHandle(self.file) };
    }
}

/// The driver's own numbers for loading a reading part and for asking it something.
const LOAD: u32 = 0xA1B2_2084;
const ASK: u32 = 0xA1B2_2104;

fn processor() -> (Option<Maker>, String) {
    let words = |leaf| {
        let r = __cpuid(leaf);
        [r.eax, r.ebx, r.ecx, r.edx]
    };
    let [_, b, c, d] = words(0);
    let bytes = |v: &[u32]| v.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    let maker = match bytes(&[b, d, c]).as_slice() {
        b"AuthenticAMD" => Some(Maker::Amd),
        b"GenuineIntel" => Some(Maker::Intel),
        _ => None,
    };
    let name = if words(0x8000_0000)[0] >= 0x8000_0004 { bytes(&[words(0x8000_0002), words(0x8000_0003), words(0x8000_0004)].concat()) } else { Vec::new() };
    (maker, String::from_utf8_lossy(&name).trim_matches(['\0', ' ']).to_string())
}

impl Driver {
    fn open(turns: HANDLE) -> Result<Self, Trouble> {
        let (maker, name) = processor();
        let maker = maker.ok_or(Trouble::Unknown)?;
        // signed by the maker of the driver, which refuses any other
        let part = match maker {
            Maker::Amd => "AMDFamily17.bin",
            Maker::Intel => "IntelMSR.bin",
        };
        let part = std::env::current_exe().ok().and_then(|p| std::fs::read(p.with_file_name(part)).ok()).ok_or(Trouble::Refused)?;
        unsafe {
            let path = HSTRING::from(r"\\?\GLOBALROOT\Device\PawnIO");
            let access = (GENERIC_READ | GENERIC_WRITE).0;
            let file = CreateFileW(&path, access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None)
                .map_err(|_| Trouble::NoDriver)?;
            let driver = Driver { file, turns, maker, name };
            DeviceIoControl(file, LOAD, Some(part.as_ptr() as _), part.len() as u32, None, 0, None, None).map_err(|_| Trouble::Refused)?;
            Ok(driver)
        }
    }

    fn read(&self) -> Answer {
        match self.maker {
            Maker::Amd => {
                // reading takes two steps, so it is done in turns with other programs
                if !matches!(unsafe { WaitForSingleObject(self.turns, 200) }, WAIT_OBJECT_0 | WAIT_ABANDONED) {
                    return Err(Trouble::NoAnswer);
                }
                let raw = self.ask(b"ioctl_read_smn", heat::AMD_REGISTER);
                unsafe { _ = ReleaseMutex(self.turns) };
                heat::amd(raw? as u32, &self.name)
            }
            Maker::Intel => heat::intel(self.ask(b"ioctl_read_msr", heat::INTEL_LIMIT)?, self.ask(b"ioctl_read_msr", heat::INTEL_BELOW)?),
        }
        .ok_or(Trouble::NoAnswer)
    }

    /// Only ever called with the two questions above, and both only read.
    fn ask(&self, what: &[u8], register: u32) -> Result<u64, Trouble> {
        let mut question = [0u8; 40];
        question[..what.len()].copy_from_slice(what);
        question[32..].copy_from_slice(&(register as u64).to_le_bytes());
        let mut answer = 0u64;
        let mut size = 0;
        let done = unsafe { DeviceIoControl(self.file, ASK, Some(question.as_ptr() as _), 40, Some(&mut answer as *mut u64 as _), 8, Some(&mut size), None) };
        if done.is_ok() && size == 8 { Ok(answer) } else { Err(Trouble::NoAnswer) }
    }
}
