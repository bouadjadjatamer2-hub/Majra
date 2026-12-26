//! Embeds the Majra icon and VERSIONINFO into the Windows binary.
//!
//! `dx` can do this itself with the Windows SDK's `rc.exe`, but the Windows SDK is not
//! always installed beside the MSVC linker. Writing the `.res` directly and converting it
//! with `cvtres.exe` (which always ships with MSVC) keeps `cargo build` and `dx bundle`
//! producing the same executable on every Windows toolchain.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const ICON: &str = "assets/icons/icon.ico";
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;
const LANG_EN_US: u16 = 0x0409;
const CODEPAGE_UNICODE: u16 = 0x04b0;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || dx_embeds_icon() {
        return;
    }
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap_or_default());
    let ico = match fs::read(manifest.join(ICON)) {
        Ok(bytes) => bytes,
        Err(error) => {
            println!("cargo:warning=could not read {ICON}: {error}");
            return;
        }
    };
    let Some(entries) = parse_ico(&ico) else {
        println!("cargo:warning={ICON} is not a valid icon file");
        return;
    };
    let res_path = out.join("majra-resource.res");
    if let Err(error) = fs::write(&res_path, build_res(&entries, env!("CARGO_PKG_VERSION"))) {
        println!("cargo:warning=could not write Windows resource: {error}");
        return;
    }
    let Some(cvtres) = find_cvtres() else {
        println!(
            "cargo:warning=cvtres.exe not found; executable icon and version metadata skipped"
        );
        return;
    };
    let machine = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86") => "x86",
        Ok("aarch64") => "arm64",
        _ => "x64",
    };
    let obj_path = out.join("majra-resource.obj");
    let status = Command::new(&cvtres)
        .arg("/nologo")
        .arg(format!("/machine:{machine}"))
        .arg(format!("/out:{}", obj_path.display()))
        .arg(&res_path)
        .status();
    match status {
        Ok(code) if code.success() && obj_path.is_file() => {
            println!("cargo:rustc-link-arg={}", obj_path.display());
        }
        Ok(code) => println!("cargo:warning=cvtres exited with {code}; icon metadata skipped"),
        Err(error) => println!("cargo:warning=could not run cvtres: {error}"),
    }
}

/// True when `dx` is driving this build and will embed the icon itself. `dx` only succeeds
/// with an installed Windows SDK (`rc.exe`), so the icon is embedded here whenever it is
/// absent.
fn dx_embeds_icon() -> bool {
    if env::var_os("DX_RUSTC").is_none() {
        return false;
    }
    let Ok(output) = Command::new("reg")
        .args([
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots",
            "/reg:32",
        ])
        .output()
    else {
        return false;
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split("REG_SZ").nth(1))
        .map(str::trim)
        .any(|root| {
            let bin = Path::new(root).join("bin");
            if bin.join("x64").join("rc.exe").is_file() {
                return true;
            }
            fs::read_dir(&bin).is_ok_and(|entries| {
                entries
                    .flatten()
                    .any(|entry| entry.path().join("x64").join("rc.exe").is_file())
            })
        })
}

fn find_cvtres() -> Option<PathBuf> {
    if let Some(path) = env::var_os("PATH") {
        for dir in env::split_paths(&path) {
            let candidate = dir.join("cvtres.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    // Build Tools are not always on PATH; vswhere knows where MSVC keeps cvtres.exe.
    let vswhere = PathBuf::from(env::var_os("ProgramFiles(x86)")?)
        .join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    if !vswhere.is_file() {
        return None;
    }
    let output = Command::new(vswhere)
        .args([
            "-latest",
            "-products",
            "*",
            "-requires",
            "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
            "-find",
            r"VC\Tools\MSVC\**\Hostx64\x64\cvtres.exe",
        ])
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .map(PathBuf::from)
        .find(|path| path.is_file())
}

struct IcoEntry<'a> {
    width: u8,
    height: u8,
    colors: u8,
    reserved: u8,
    planes: u16,
    bit_count: u16,
    data: &'a [u8],
}

fn parse_ico(ico: &[u8]) -> Option<Vec<IcoEntry<'_>>> {
    if ico.len() < 6
        || u16::from_le_bytes([ico[0], ico[1]]) != 0
        || u16::from_le_bytes([ico[2], ico[3]]) != 1
    {
        return None;
    }
    let count = usize::from(u16::from_le_bytes([ico[4], ico[5]]));
    let directory_end = 6usize.checked_add(count.checked_mul(16)?)?;
    if count == 0 || ico.len() < directory_end {
        return None;
    }
    let mut entries = Vec::with_capacity(count);
    for index in 0..count {
        let entry = &ico[6 + index * 16..6 + index * 16 + 16];
        let size = usize::try_from(u32::from_le_bytes([
            entry[8], entry[9], entry[10], entry[11],
        ]))
        .ok()?;
        let offset = usize::try_from(u32::from_le_bytes([
            entry[12], entry[13], entry[14], entry[15],
        ]))
        .ok()?;
        entries.push(IcoEntry {
            width: entry[0],
            height: entry[1],
            colors: entry[2],
            reserved: entry[3],
            planes: u16::from_le_bytes([entry[4], entry[5]]),
            bit_count: u16::from_le_bytes([entry[6], entry[7]]),
            data: ico.get(offset..offset.checked_add(size)?)?,
        });
    }
    Some(entries)
}

fn build_res(entries: &[IcoEntry<'_>], version: &str) -> Vec<u8> {
    let mut res = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        res.extend_from_slice(&res_entry(RT_ICON, index as u16 + 1, entry.data));
    }
    let mut group = Vec::with_capacity(6 + entries.len() * 14);
    group.extend_from_slice(&0u16.to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    for (index, entry) in entries.iter().enumerate() {
        group.extend_from_slice(&[entry.width, entry.height, entry.colors, entry.reserved]);
        group.extend_from_slice(&entry.planes.to_le_bytes());
        group.extend_from_slice(&entry.bit_count.to_le_bytes());
        group.extend_from_slice(&(entry.data.len() as u32).to_le_bytes());
        group.extend_from_slice(&(index as u16 + 1).to_le_bytes());
    }
    res.extend_from_slice(&res_entry(RT_GROUP_ICON, 1, &group));
    res.extend_from_slice(&res_entry(RT_VERSION, 1, &version_info(version)));
    res
}

fn res_entry(type_id: u16, name_id: u16, data: &[u8]) -> Vec<u8> {
    const HEADER_SIZE: u32 = 32;
    let mut entry = Vec::with_capacity(HEADER_SIZE as usize + data.len());
    entry.extend_from_slice(&(data.len() as u32).to_le_bytes());
    entry.extend_from_slice(&HEADER_SIZE.to_le_bytes());
    entry.extend_from_slice(&0xffffu16.to_le_bytes());
    entry.extend_from_slice(&type_id.to_le_bytes());
    entry.extend_from_slice(&0xffffu16.to_le_bytes());
    entry.extend_from_slice(&name_id.to_le_bytes());
    entry.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    entry.extend_from_slice(&0x1030u16.to_le_bytes()); // MemoryFlags: moveable, discardable
    entry.extend_from_slice(&LANG_EN_US.to_le_bytes());
    entry.extend_from_slice(&0u32.to_le_bytes()); // Version
    entry.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    entry.extend_from_slice(data);
    pad4(&mut entry);
    entry
}

fn version_info(version: &str) -> Vec<u8> {
    let mut parts = [0u16; 4];
    for (slot, part) in parts.iter_mut().zip(version.split('.')) {
        *slot = part.parse().unwrap_or(0);
    }
    let version_ms = (u32::from(parts[0]) << 16) | u32::from(parts[1]);
    let version_ls = (u32::from(parts[2]) << 16) | u32::from(parts[3]);
    let mut fixed = Vec::with_capacity(52);
    for word in [
        0xFEEF_04BD,
        0x0001_0000,
        version_ms,
        version_ls,
        version_ms,
        version_ls,
        0x3f,
        0,
        0x0004_0004,
        1,
        0,
        0,
        0,
    ] {
        fixed.extend_from_slice(&word.to_le_bytes());
    }

    let mut strings: Vec<(&str, String)> = vec![
        ("CompanyName", "Majra".to_string()),
        (
            "FileDescription",
            "Multi-connection download manager for Windows".to_string(),
        ),
        ("FileVersion", version.to_string()),
        ("InternalName", "Majra".to_string()),
        (
            "LegalCopyright",
            "Copyright (c) 2026 Majra contributors".to_string(),
        ),
        ("OriginalFilename", "majra.exe".to_string()),
        ("ProductName", "Majra".to_string()),
        ("ProductVersion", version.to_string()),
    ];
    strings.sort_by_key(|(name, _)| *name);
    let string_nodes: Vec<Vec<u8>> = strings
        .iter()
        .map(|(name, value)| {
            let wide: Vec<u16> = value.encode_utf16().collect();
            let mut bytes = Vec::new();
            for unit in &wide {
                bytes.extend_from_slice(&unit.to_le_bytes());
            }
            bytes.extend_from_slice(&0u16.to_le_bytes());
            node(name, &bytes, 1, (wide.len() + 1) as u16, &[])
        })
        .collect();
    let table_key = format!("{LANG_EN_US:04x}{CODEPAGE_UNICODE:04x}");
    let table = node(&table_key, &[], 1, 0, &string_nodes);
    let string_file_info = node("StringFileInfo", &[], 1, 0, &[table]);
    let translation = [LANG_EN_US.to_le_bytes(), CODEPAGE_UNICODE.to_le_bytes()].concat();
    let var = node("Translation", &translation, 0, 4, &[]);
    let var_file_info = node("VarFileInfo", &[], 1, 0, &[var]);
    node(
        "VS_VERSION_INFO",
        &fixed,
        0,
        fixed.len() as u16,
        &[string_file_info, var_file_info],
    )
}

fn node(
    key: &str,
    value: &[u8],
    value_type: u16,
    value_length: u16,
    children: &[Vec<u8>],
) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&[0, 0, 0, 0, 0, 0]); // placeholder for wLength, wValueLength, wType
    for unit in key.encode_utf16() {
        body.extend_from_slice(&unit.to_le_bytes());
    }
    body.extend_from_slice(&0u16.to_le_bytes());
    pad4(&mut body);
    body.extend_from_slice(value);
    pad4(&mut body);
    for child in children {
        body.extend_from_slice(child);
    }
    pad4(&mut body);
    let length = body.len() as u16;
    body[0..2].copy_from_slice(&length.to_le_bytes());
    body[2..4].copy_from_slice(&value_length.to_le_bytes());
    body[4..6].copy_from_slice(&value_type.to_le_bytes());
    body
}

fn pad4(bytes: &mut Vec<u8>) {
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
}
