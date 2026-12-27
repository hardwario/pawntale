// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gives the Windows program its icon. Other systems find the icon in the package.
fn main() {
    let icon = "../../packaging/icons/icon.ico";
    println!("cargo::rerun-if-changed={icon}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon(icon).set("ProductName", "Pawntale").set("FileDescription", "Pawntale");
        resource.set("CompanyName", "HARDWARIO a.s.").set("LegalCopyright", "Copyright (C) 2026 HARDWARIO a.s.");
        // Checking the code for Windows works on every system, also without the tool that this needs.
        if let Err(e) = resource.compile() {
            println!("cargo::warning=the program has no icon: {e}");
        }
    }
}
