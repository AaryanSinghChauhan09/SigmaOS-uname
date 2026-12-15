// SPDX-License-Identifier: GPL-3.0-or-later
//! Faithful port of GNU coreutils `uname` (src/uname.c): utsname(2)
//! fields, -p/-i processor/platform resolution (unknown unless the
//! platform provides sysinfo/sysctl — on Linux the reference build
//! reports the machine hardware name), -a expansion, and locale-aware
//! `quote()` for the extra-operand diagnostic.

use std::env;
use std::sync::OnceLock;

/// HOST_OPERATING_SYSTEM for Linux builds (config.h).
pub const HOST_OPERATING_SYSTEM: &str = "GNU/Linux";

/// Which uname fields to print (bitmask like PRINT_* in uname.c).
pub mod flags {
    pub const KERNEL_NAME: u32 = 1;
    pub const NODENAME: u32 = 2;
    pub const KERNEL_RELEASE: u32 = 4;
    pub const KERNEL_VERSION: u32 = 8;
    pub const MACHINE: u32 = 16;
    pub const PROCESSOR: u32 = 32;
    pub const HARDWARE_PLATFORM: u32 = 64;
    pub const OPERATING_SYSTEM: u32 = 128;
    /// -a sets all bits (UINT_MAX in C).
    pub const ALL: u32 = u32::MAX;
}

/// Resolved system information, mirroring struct utsname + the
/// processor/platform fallbacks.
#[derive(Debug, Clone)]
pub struct UnameInfo {
    pub sysname: String,
    pub nodename: String,
    pub release: String,
    pub version: String,
    pub machine: String,
    /// -p element: "unknown" when the platform cannot determine it.
    pub processor: String,
    /// -i element: "unknown" when the platform cannot determine it.
    pub hardware_platform: String,
}

fn cstr_field(buf: &[libc::c_char]) -> String {
    let bytes: Vec<u8> = buf
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Query utsname(2) and resolve processor/platform like the reference.
/// On Linux glibc there is no SI_ARCHITECTURE/sysctl equivalent, but
/// reference builds report the machine hardware name for -p/-i.
pub fn uname_info() -> Result<UnameInfo, String> {
    unsafe {
        let mut u: libc::utsname = std::mem::zeroed();
        if libc::uname(&mut u) != 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let machine = cstr_field(&u.machine);
        // Linux reference behaviour: -p/-i fall back to the machine name.
        let (processor, hardware_platform) = if cfg!(target_os = "linux") {
            (machine.clone(), machine.clone())
        } else {
            ("unknown".to_string(), "unknown".to_string())
        };
        Ok(UnameInfo {
            sysname: cstr_field(&u.sysname),
            nodename: cstr_field(&u.nodename),
            release: cstr_field(&u.release),
            version: cstr_field(&u.version),
            machine,
            processor,
            hardware_platform,
        })
    }
}

/// Ordered (flag, value) pairs for the requested mask, matching C's
/// print order: utsname fields, processor, platform, OS.
pub fn elements(info: &UnameInfo, toprint: u32) -> Vec<String> {
    let mut out = Vec::new();
    let all_mode = toprint == flags::ALL;
    let mut push = |flag: u32, val: &str| {
        if toprint & flag != 0 {
            // -a omits -p/-i when unknown
            if all_mode
                && (flag == flags::PROCESSOR || flag == flags::HARDWARE_PLATFORM)
                && val == "unknown"
            {
                return;
            }
            out.push(val.to_string());
        }
    };
    push(flags::KERNEL_NAME, &info.sysname);
    push(flags::NODENAME, &info.nodename);
    push(flags::KERNEL_RELEASE, &info.release);
    push(flags::KERNEL_VERSION, &info.version);
    push(flags::MACHINE, &info.machine);
    push(flags::PROCESSOR, &info.processor);
    push(flags::HARDWARE_PLATFORM, &info.hardware_platform);
    push(flags::OPERATING_SYSTEM, HOST_OPERATING_SYSTEM);
    out
}

// ---------------------------------------------------------------------------
// Locale quoting for the extra-operand diagnostic (quote() →
// locale_quoting_style): ‘’ under UTF-8 locales, '' otherwise, with
// backslash escapes for control/non-printable bytes.
// ---------------------------------------------------------------------------

fn is_utf8_locale() -> bool {
    static UTF8: OnceLock<bool> = OnceLock::new();
    *UTF8.get_or_init(|| {
        if let Ok(out) = std::process::Command::new("locale")
            .arg("charmap")
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
        {
            if out.status.success() {
                let cs = String::from_utf8_lossy(&out.stdout).to_ascii_uppercase();
                let cs = cs.trim();
                if cs.contains("UTF-8") || cs.contains("UTF8") {
                    return true;
                }
                if !cs.is_empty() {
                    return false;
                }
            }
        }
        for var in ["LC_ALL", "LC_CTYPE", "LANG"] {
            if let Ok(v) = env::var(var) {
                if v.is_empty() {
                    continue;
                }
                return v.to_ascii_uppercase().contains("UTF-8")
                    || v.to_ascii_uppercase().contains("UTF8");
            }
        }
        false
    })
}

/// locale_quoting_style equivalent for arbitrary bytes.
pub fn quote_locale(arg: &[u8]) -> Vec<u8> {
    let (lq, rq): (&[u8], &[u8]) = if is_utf8_locale() {
        ("\u{2018}".as_bytes(), "\u{2019}".as_bytes())
    } else {
        (b"'", b"'")
    };
    let mut out = Vec::new();
    out.extend_from_slice(lq);
    let mut i = 0;
    while i < arg.len() {
        let b = arg[i];
        // multi-byte UTF-8 printable sequences pass through
        if b >= 0x80 {
            // find sequence length
            let len = utf8_len(b);
            if i + len <= arg.len() {
                if let Ok(s) = std::str::from_utf8(&arg[i..i + len]) {
                    if s.chars().next().map(|c| !c.is_control()).unwrap_or(false) {
                        out.extend_from_slice(&arg[i..i + len]);
                        i += len;
                        continue;
                    }
                }
            }
            out.extend_from_slice(format!("\\x{b:02x}").as_bytes());
            i += 1;
            continue;
        }
        match b {
            0 => out.extend_from_slice(b"\\0"),
            7 => out.extend_from_slice(b"\\a"),
            8 => out.extend_from_slice(b"\\b"),
            b'\t' => out.extend_from_slice(b"\\t"),
            b'\n' => out.extend_from_slice(b"\\n"),
            11 => out.extend_from_slice(b"\\v"),
            12 => out.extend_from_slice(b"\\f"),
            b'\r' => out.extend_from_slice(b"\\r"),
            b'\\' => out.extend_from_slice(b"\\\\"),
            0x20..=0x7e => out.push(b),
            _ => out.extend_from_slice(format!("\\x{b:02x}").as_bytes()),
        }
        i += 1;
    }
    out.extend_from_slice(rq);
    out
}

fn utf8_len(b: u8) -> usize {
    if b < 0x80 {
        1
    } else if b < 0xe0 {
        2
    } else if b < 0xf0 {
        3
    } else {
        4
    }
}

/// Whether LC_MESSAGES resolves to an English locale. GNU suppresses
/// the --help "Report any translation bugs" line for en_* locales only.
/// Uses `locale` so invalid locale names fall back to "C" exactly like
/// setlocale(LC_ALL, "").
pub fn lc_messages_is_en() -> bool {
    use std::sync::OnceLock;
    static EN: OnceLock<bool> = OnceLock::new();
    *EN.get_or_init(|| {
        let Ok(out) = std::process::Command::new("locale")
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
        else {
            return false;
        };
        if !out.status.success() {
            return false;
        }
        let s = String::from_utf8_lossy(&out.stdout);
        s.lines().any(|l| {
            l.strip_prefix("LC_MESSAGES=")
                .map(|v| v.trim().trim_matches('"').starts_with("en_"))
                .unwrap_or(false)
        })
    })
}
