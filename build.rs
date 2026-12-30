// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

fn main() {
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
