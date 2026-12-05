//! `hdm.exe` carries Windows version details (core/build.rs), read here as Explorer and the release run read them.
#![cfg(windows)]

use std::process::Command;

#[test]
fn hdm_exe_says_its_product_and_version() {
    // The path goes in through the environment, and the answer comes out as UTF-8: the name has a typographic apostrophe.
    let script = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; $i = (Get-Item -LiteralPath $env:HDM_EXE).VersionInfo; \
                  \"$($i.ProductName)|$($i.ProductVersion)|$($i.FileVersion)|$($i.FileMajorPart).$($i.FileMinorPart).$($i.FileBuildPart)|$($i.ProductMajorPart).$($i.ProductMinorPart).$($i.ProductBuildPart)\"";
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("HDM_EXE", env!("CARGO_BIN_EXE_hdm"))
        // A PowerShell 7 shell's module path, inherited, breaks Windows PowerShell's own modules.
        .env_remove("PSModulePath")
        .output()
        .expect("PowerShell runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let said = String::from_utf8(out.stdout).unwrap();
    let version = hd_core::version();
    let number = version.split('+').next().unwrap();
    assert_eq!(said.trim().trim_start_matches('\u{feff}'), format!("Herb\u{2019}s Download Manager|{version}|{version}|{number}|{number}"));
}
