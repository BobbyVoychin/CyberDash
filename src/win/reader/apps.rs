//! Which app uses the most. All parts of one app count together.

use std::collections::HashMap;
use std::time::Instant;
use windows::Wdk::System::SystemInformation::*;
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;

#[derive(Default)]
struct App {
    name: String,
    cpu: i64,
    ram: i64,
}

#[derive(Default)]
pub struct Apps {
    buffer: Vec<u64>,
    /// Processor time of each process at the last reading, with the time it started.
    last: HashMap<u32, (i64, i64)>,
    when: Option<Instant>,
    /// File name of each process, for the GPU list.
    names: HashMap<u32, String>,
    apps: Vec<App>,
    seconds: f32,
}

impl Apps {
    /// Looks at every process once. Takes a few milliseconds, so not every second.
    pub fn read(&mut self) {
        let mut size = 0;
        loop {
            let room = (self.buffer.len() * 8) as u32;
            let s = unsafe { NtQuerySystemInformation(SystemProcessInformation, self.buffer.as_mut_ptr() as _, room, &mut size) };
            if s.is_ok() {
                break;
            }
            if size <= room || size > 64 << 20 {
                return;
            }
            // a little extra: new programs may start in between
            self.buffer.resize((size as usize + 65536) / 8, 0);
        }
        self.seconds = self.when.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32());
        self.names.clear();
        self.apps.clear();
        let mut now = HashMap::with_capacity(self.last.len() + 16);
        let mut spots: HashMap<String, usize> = HashMap::new();
        let mut at = 0usize;
        while at + size_of::<SYSTEM_PROCESS_INFORMATION>() <= size as usize {
            let p = unsafe { &*((self.buffer.as_ptr() as *const u8).add(at) as *const SYSTEM_PROCESS_INFORMATION) };
            // The first of these reserved numbers is the private working set, then come the
            // start time and the user and kernel times. Task Manager uses the same ones.
            let long = |i: usize| i64::from_le_bytes(p.Reserved1[i * 8..i * 8 + 8].try_into().unwrap_or_default());
            let (ram, start, cpu) = (long(0), long(3), long(4) + long(5));
            let id = p.UniqueProcessId.0 as usize as u32;
            if id != 0 {
                let name = p.ImageName;
                let file = if name.Buffer.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(name.Buffer.0, name.Length as usize / 2) } };
                let file = String::from_utf16_lossy(file);
                let new = match self.last.get(&id) {
                    Some((s, before)) if *s == start => cpu - before,
                    _ => 0,
                };
                now.insert(id, (start, cpu));
                let i = *spots.entry(file.to_lowercase()).or_insert_with(|| {
                    self.apps.push(App { name: file.clone(), ..App::default() });
                    self.apps.len() - 1
                });
                self.apps[i].cpu += new;
                self.apps[i].ram += ram;
                self.names.insert(id, file);
            }
            if p.NextEntryOffset == 0 {
                break;
            }
            at += p.NextEntryOffset as usize;
        }
        self.last = now;
    }

    /// Name and share of the whole processor, 0 to 100.
    pub fn most_cpu(&self, threads: usize) -> Option<(String, f32)> {
        let top = self.apps.iter().max_by_key(|a| a.cpu).filter(|a| a.cpu > 0)?;
        let all = self.seconds * 1e7 * threads.max(1) as f32;
        (all > 0.0).then(|| (nice_name(&top.name), (top.cpu as f32 / all * 100.0).min(100.0)))
    }

    /// Name and memory in GB.
    pub fn most_ram(&self) -> Option<(String, f32)> {
        let hidden = |n: &str| matches!(n.to_lowercase().as_str(), "memory compression" | "memcompression" | "registry" | "secure system");
        let top = self.apps.iter().filter(|a| !hidden(&a.name)).max_by_key(|a| a.ram)?;
        Some((nice_name(&top.name), top.ram as f32 / (1u64 << 30) as f32))
    }

    pub fn file(&self, id: u32) -> Option<&str> {
        self.names.get(&id).map(String::as_str)
    }
}

/// "chrome.exe" is "Chrome".
pub fn nice_name(file: &str) -> String {
    let low = file.to_lowercase();
    let name = low.strip_suffix(".exe").unwrap_or(&low);
    let known = match name {
        "msedge" => "Edge",
        "msedgewebview2" => "Edge WebView",
        "code" => "VS Code",
        "vmware-vmx" => "VMware",
        "vmmem" | "vmmemwsl" | "vmmemws" => "WSL",
        "vmwp" => "Hyper-V",
        "virtualboxvm" => "VirtualBox",
        "obs64" | "obs32" => "OBS",
        "explorer" => "File Explorer",
        "dwm" => "Windows desktop",
        "system" | "svchost" | "csrss" | "services" | "lsass" | "wininit" => "Windows",
        "msmpeng" => "Windows Security",
        "tiworker" | "trustedinstaller" | "wuauclt" | "mousocoreworker" => "Windows Update",
        "searchindexer" | "searchhost" => "Windows Search",
        "ms-teams" | "teams" => "Teams",
        "winword" => "Word",
        "powerpnt" => "PowerPoint",
        "steamwebhelper" => "Steam",
        "epicgameslauncher" => "Epic Games",
        "rustc" => "Rust",
        "devenv" => "Visual Studio",
        "googledrivefs" => "Google Drive",
        "powershell" | "pwsh" => "PowerShell",
        "cyberdash" => "CyberDash",
        _ => "",
    };
    if !known.is_empty() {
        return known.into();
    }
    // keep the maker's own capitals; give a name without any one
    let own = file.get(..name.len()).unwrap_or(file);
    let own = own.strip_suffix("64").filter(|n| n.len() > 2).unwrap_or(own);
    if own.chars().any(char::is_uppercase) {
        return own.into();
    }
    let mut c = own.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_read_well() {
        for (file, want) in [
            ("chrome.exe", "Chrome"),
            ("msedge.exe", "Edge"),
            ("Discord.exe", "Discord"),
            ("cs2.exe", "Cs2"),
            ("HWiNFO64.EXE", "HWiNFO"),
            ("vmware-vmx.exe", "VMware"),
            ("System", "Windows"),
            ("x64.exe", "X64"),
            ("", ""),
        ] {
            assert_eq!(nice_name(file), want);
        }
    }

    #[test]
    fn this_test_is_in_the_list() {
        let mut a = Apps::default();
        a.read();
        assert!(a.file(std::process::id()).is_some_and(|f| f.starts_with("cyberdash")));
        assert!(a.most_ram().unwrap().1 > 0.01);
        // work for a moment, so something has used the processor
        let until = Instant::now();
        while until.elapsed().as_millis() < 300 {}
        a.read();
        let (name, share) = a.most_cpu(1).unwrap();
        assert!(!name.is_empty() && share > 0.0);
    }
}
