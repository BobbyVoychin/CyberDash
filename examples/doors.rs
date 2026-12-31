// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Lists every way in and out: what the built programs ask of Windows, the names of files, places
//! and services in the code, libraries, rights, and where unsafe code is. `checks/after-change.ps1`
//! compares it with the approved list in `checks/doors.txt`.
//!
//! cargo run --example doors -- target/release/cyberdash.exe target/release/cyberdash-helper.exe

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn main() {
    let mut all = BTreeSet::new();
    for file in std::env::args().skip(1) {
        let name = Path::new(&file).file_name().unwrap().to_string_lossy().into_owned();
        let data = std::fs::read(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
        let calls = calls(&data);
        assert!(calls.len() > 20, "{file}: the list of what it asks of Windows could not be read");
        all.extend(parts(&data).into_iter().map(|p| format!("calls {name}: {p}")));
        all.extend(calls.into_iter().map(|c| format!("calls {name}: {c}")));
        all.extend(wide(&data).iter().filter_map(|s| whole(s)).map(|s| format!("holds {name}: {s}")));
    }
    for file in files("src", "rs") {
        let name = file.to_string_lossy().replace('\\', "/");
        if name == "src/hostile.rs" {
            continue; // only tests
        }
        let code = std::fs::read_to_string(&file).unwrap();
        // tests stand at the end of a file
        let code = code.split("\n#[cfg(test)]\nmod ").next().unwrap().replace("\r\n", "\n");
        let (code, texts) = split(&code);
        all.extend(texts.into_iter().filter(|t| is_door(t)).map(|t| format!("text {name}: {t}")));
        let unsafes = code.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| *w == "unsafe").count();
        if unsafes > 0 {
            all.insert(format!("unsafe {name}: {unsafes}"));
        }
    }
    let lock = std::fs::read_to_string("Cargo.lock").unwrap();
    let value = |l: &str, key: &str| l.strip_prefix(key).map(|v| v.trim_matches('"').to_string());
    for part in lock.split("[[package]]").skip(1) {
        let of = |key: &str| part.lines().find_map(|l| value(l, key)).unwrap_or_default();
        if of("name = ") != env!("CARGO_PKG_NAME") {
            all.insert(format!("library {} {} {}", of("name = "), of("version = "), of("checksum = ")));
        }
    }
    let marks =
        ["Privileges", "Root:", "Filename:", "DestDir:", "Exec(", "sc.exe", "Permissions", "Capability", "EntryPoint", "Extension", "AppExecutionAlias"];
    let marks =
        marks.into_iter().chain(["uses:", "permissions:", "contents:", "id-token:", "attestations:", "secrets.", "requestedExecutionLevel", "https://"]);
    let marks: Vec<_> = marks.collect();
    for file in
        ["iss", "ps1", "xml"].into_iter().flat_map(|k| files("installer", k)).chain(files(".github", "yml")).chain(["build.rs".into(), "Cargo.toml".into()])
    {
        let name = file.to_string_lossy().replace('\\', "/");
        for line in std::fs::read_to_string(&file).unwrap().lines().filter(|l| marks.iter().any(|m| l.contains(m))) {
            all.insert(format!("rights {name}: {}", line.trim()));
        }
    }
    all.iter().for_each(|l| println!("{l}"));
}

fn files(folder: &str, kind: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for e in std::fs::read_dir(folder).unwrap().flatten() {
        let path = e.path();
        if path.is_dir() {
            found.extend(files(&path.to_string_lossy(), kind));
        } else if path.extension().is_some_and(|x| x == kind) {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// Text that names something outside the program: an address, a host, a file, a pipe, a registry
/// key, a program or one of its options, or who may do what.
fn is_door(s: &str) -> bool {
    let low = s.to_lowercase();
    let word = !s.contains([' ', '\n', '{', '%']);
    let has = |all: &[&str]| all.iter().any(|p| low.contains(p));
    let host = word && s.contains('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || "-.:".contains(c)) && s.contains(|c: char| c.is_ascii_alphabetic());
    // also inside a sentence, or with a part that is filled in later
    let inside = s.split([' ', '\n', '{', '}', '%', '/', '"', '\'', ':', ',', '?']).any(|p| {
        let mut parts = p.trim_matches('.').rsplit('.');
        parts.next().is_some_and(|e| ["com", "org", "net", "io", "dev", "app", "co", "uk", "eu", "pro", "cloud"].contains(&e))
            && (parts.next().is_some() || p.starts_with('.'))
    });
    let end = s.rsplit('.').next().is_some_and(|e| e.len() > 1);
    has(&["://", "mailto:", "software\\", "system\\", ".exe", ".dll", ".sys", ".lnk", "\\\\.\\", "\\pipe"])
        || s.contains("(A;")
        || low.starts_with("ms-")
        || word && (s.contains('\\') || s.starts_with("--") && s.len() > 3 || s.starts_with('/') && s.len() > 3)
        || host && end
        || inside
        || s.parse::<std::net::IpAddr>().is_ok()
}

/// A text in a program that is a door, without what happens to stand before it.
fn whole(s: &str) -> Option<&str> {
    let s = s.to_uppercase().find("SOFTWARE\\").map_or(s, |at| &s[at..]);
    let letters = s.chars().filter(|c| c.is_ascii_alphabetic()).count();
    ((letters * 2 > s.len() || s.contains("(A;")) && !s.contains(['`', '^', '}']) && is_door(s)).then_some(s)
}

/// The code without comments, and the texts in it.
fn split(code: &str) -> (String, Vec<String>) {
    let c: Vec<char> = code.chars().collect();
    let (mut rest, mut texts, mut i) = (String::new(), Vec::new(), 0);
    let at = |i: usize| c.get(i).copied().unwrap_or(' ');
    while i < c.len() {
        match c[i] {
            '/' if at(i + 1) == '/' => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            // a letter such as '"', but not a lifetime
            '\'' if at(i + 1) == '\\' || at(i + 2) == '\'' => {
                i += if at(i + 1) == '\\' { 3 } else { 2 };
                while i < c.len() && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            }
            'r' if (at(i + 1) == '"' || at(i + 1) == '#' && matches!(at(i + 2), '"' | '#')) && !at(i.wrapping_sub(1)).is_alphanumeric() => {
                let marks = c[i + 1..].iter().take_while(|c| **c == '#').count();
                let end: String = format!("\"{}", "#".repeat(marks));
                let text: String = c[i + 2 + marks..].iter().collect();
                let text = text.split(&end).next().unwrap();
                i += 2 + marks + text.chars().count() + end.len();
                texts.push(text.to_string());
            }
            '"' => {
                let mut text = String::new();
                i += 1;
                while i < c.len() && c[i] != '"' {
                    if c[i] == '\\' {
                        i += 1;
                        match at(i) {
                            '\\' => text.push('\\'),
                            'r' | 'n' | 't' => text.push(' '),
                            _ => {}
                        }
                    } else {
                        text.push(c[i]);
                    }
                    i += 1;
                }
                i += 1;
                texts.push(text);
            }
            other => {
                rest.push(other);
                i += 1;
            }
        }
    }
    (rest, texts)
}

/// The newer parts of Windows are asked for by name, and the names stand right behind each other.
fn parts(data: &[u8]) -> BTreeSet<String> {
    let text: String = data.iter().map(|b| if b.is_ascii_alphanumeric() || *b == b'.' { *b as char } else { ' ' }).collect();
    let names = text.split(' ').flat_map(|t| t.split("Windows.").skip(1));
    names.filter(|n| n.contains('.') && n.starts_with(|c: char| c.is_ascii_uppercase())).map(|n| format!("Windows.{n}")).collect()
}

/// Texts in the form Windows takes.
fn wide(data: &[u8]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for start in [0, 1] {
        let mut now = String::new();
        for two in data[start..].as_chunks::<2>().0 {
            match two {
                [c @ 0x20..=0x7e, 0] => now.push(*c as char),
                _ => {
                    let text = std::mem::take(&mut now);
                    if *two == [0, 0] && text.len() > 4 {
                        found.insert(text);
                    }
                }
            }
        }
    }
    found
}

/// The functions of Windows a program names, also those it only looks for when it needs them.
fn calls(d: &[u8]) -> BTreeSet<String> {
    let two = |at: usize| u16::from_le_bytes(d[at..at + 2].try_into().unwrap()) as usize;
    let four = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
    let eight = |at: usize| u64::from_le_bytes(d[at..at + 8].try_into().unwrap());
    let text = |at: usize| d[at..].iter().take_while(|b| **b != 0).map(|b| *b as char).collect::<String>();
    let head = four(0x3c);
    assert!(two(head + 24) == 0x20b, "not a 64-bit program");
    let (parts, table) = (two(head + 6), head + 24 + two(head + 20));
    let place = |v: usize| {
        let part = (0..parts).map(|i| table + i * 40).find(|p| (four(p + 12)..four(p + 12) + four(p + 16)).contains(&v));
        part.map_or(0, |p| v - four(p + 12) + four(p + 20))
    };
    let mut found = BTreeSet::new();
    // the list of imports, and that of the ones that wait
    for (which, size, name, names) in [(1, 20, 12, 0), (13, 32, 4, 16)] {
        let list = four(head + 24 + 112 + which * 8);
        let mut at = if list == 0 { continue } else { place(list) };
        while four(at + name) != 0 {
            let library = text(place(four(at + name))).to_lowercase();
            let mut one = place(four(at + names));
            while eight(one) != 0 {
                let v = eight(one);
                let function = if v >> 63 == 1 { format!("#{}", v & 0xffff) } else { text(place(v as usize) + 2) };
                found.insert(format!("{library} {function}"));
                one += 8;
            }
            at += size;
        }
    }
    found
}
