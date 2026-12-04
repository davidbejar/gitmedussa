//! Embeds the application icon and version information into `gitmedussa.exe` on Windows.
//!
//! The target is read from `CARGO_CFG_TARGET_OS`, not from the host, so cross builds are right.
//! On other targets this does nothing.
//!
//! The icon has resource id 1: GPUI's Windows platform loads its window class icon with
//! `LoadImageW(module, MAKEINTRESOURCE(1), IMAGE_ICON, ..)`, which is also what Explorer, the Start
//! menu and the taskbar pick as the first icon of the file.

use std::path::PathBuf;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir.join("../../packaging/icons/gitmedussa.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    let icon = icon.canonicalize().expect("icon file exists");
    // Resource compilers read `\` as an escape in strings: use forward slashes.
    let icon = icon
        .display()
        .to_string()
        .replace("\\\\?\\", "")
        .replace('\\', "/");

    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let mut parts = version
        .split(|c: char| !c.is_ascii_digit())
        .map(|p| p.parse::<u16>().unwrap_or(0));
    let (a, b, c) = (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    );
    let rc = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEOS 0x40004
FILETYPE 1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "ProductName", "gitMedussa\0"
      VALUE "FileDescription", "gitMedussa\0"
      VALUE "InternalName", "gitmedussa\0"
      VALUE "OriginalFilename", "gitmedussa.exe\0"
      VALUE "FileVersion", "{version}\0"
      VALUE "ProductVersion", "{version}\0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
    );
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("gitmedussa.rc");
    fs::write(&out, rc).expect("write resource script");
    embed_resource::compile(&out, embed_resource::NONE)
        .manifest_required()
        .expect("compile the Windows resource");
}
