// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

mod updated;

/// What git says, or nothing without git or outside a copy of the repository.
fn git(args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git").args(args).output().ok().filter(|o| o.status.success())?;
    String::from_utf8(out.stdout).ok().map(|t| t.trim().to_string())
}

fn main() {
    // set only for a copy to try out on the own PC, never for a release
    println!("cargo:rerun-if-env-changed=CYBERDASH_LOCAL");
    // a folder without its own .git may lie in the repository of something else
    let own = std::path::Path::new(".git").exists();
    if let Some(log) = git(&["rev-parse", "--git-path", "logs/HEAD"]).filter(|_| own) {
        println!("cargo:rerun-if-changed={log}");
    }
    let commit = git(&["log", "-1", "--format=%cd", "--date=short"]).filter(|_| own);
    println!("cargo:rustc-env=CYBERDASH_UPDATED={}", updated::line(std::env::var("CYBERDASH_LOCAL").ok().as_deref(), commit.as_deref()));
    println!("cargo:rerun-if-changed=assets/logo.ico");
    println!("cargo:rerun-if-changed=assets/windows.manifest");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/logo.ico")
            .set_manifest_file("assets/windows.manifest")
            .set("ProductName", "CyberDash")
            .set("FileDescription", "CyberDash")
            .set("CompanyName", "Bobby Voychin")
            .set("LegalCopyright", "Copyright (C) 2026 Bobby Voychin. GPL version 3, no warranty.");
        r.compile().expect("the Windows resource compiler is part of the build tools");
    }
}
