use sigmaos_uname::{elements, flags, quote_locale, uname_info, HOST_OPERATING_SYSTEM};
use std::process::Command;

fn uname_bin(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_uname"))
        .args(args)
        .output()
        .expect("spawn uname");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn uname_info_fields_nonempty() {
    // Arrange / Act
    let info = uname_info().expect("uname(2)");
    // Assert — all utsname fields populated on Linux
    assert!(!info.sysname.is_empty());
    assert!(!info.nodename.is_empty());
    assert!(!info.release.is_empty());
    assert!(!info.machine.is_empty());
}

#[test]
fn elements_default_is_kernel_name() {
    // Arrange
    let info = uname_info().unwrap();
    // Act — toprint == 0 handled by caller; KERNEL_NAME alone yields one elem
    let elems = elements(&info, flags::KERNEL_NAME);
    // Assert
    assert_eq!(elems, vec![info.sysname.clone()]);
}

#[test]
fn elements_all_order() {
    // Arrange
    let info = uname_info().unwrap();
    // Act
    let elems = elements(&info, flags::ALL);
    // Assert — C print order: s n r v m p i o
    assert_eq!(elems.len(), 8);
    assert_eq!(elems[0], info.sysname);
    assert_eq!(elems[1], info.nodename);
    assert_eq!(elems[2], info.release);
    assert_eq!(elems[3], info.version);
    assert_eq!(elems[4], info.machine);
    assert_eq!(elems[7], HOST_OPERATING_SYSTEM);
}

#[test]
fn elements_subset_preserves_order() {
    // Arrange
    let info = uname_info().unwrap();
    // Act — -o -s prints OS first? No: C order is fixed regardless of flag order
    let elems = elements(&info, flags::OPERATING_SYSTEM | flags::KERNEL_NAME);
    // Assert — kernel name prints before OS (print order, not flag order)
    assert_eq!(
        elems,
        vec![info.sysname.clone(), HOST_OPERATING_SYSTEM.to_string()]
    );
}

#[test]
fn quote_locale_ascii() {
    // Arrange / Act / Assert — C locale quoting of a plain operand
    let q = quote_locale(b"foo");
    let s = String::from_utf8_lossy(&q).into_owned();
    assert!(s.starts_with('\'') || s.starts_with('\u{2018}'));
    assert!(s.contains("foo"));
}

#[test]
fn quote_locale_escapes_control() {
    // Arrange / Act
    let q = quote_locale(b"a\nb");
    // Assert — newline escaped, never raw
    assert!(q.windows(2).any(|w| w == b"\\n"));
    assert!(!q.contains(&b'\n'));
}

#[test]
fn cli_default_prints_sysname() {
    // Arrange / Act
    let (out, _err, code) = uname_bin(&[]);
    // Assert
    assert_eq!(code, 0);
    assert_eq!(out.trim(), uname_info().unwrap().sysname);
}

#[test]
fn cli_all_has_eight_fields() {
    // Arrange / Act
    let (out, _err, code) = uname_bin(&["-a"]);
    // Assert
    assert_eq!(code, 0);
    // kernel version contains spaces — compare against elements() join
    let info = uname_info().unwrap();
    let expected = elements(&info, flags::ALL).join(" ");
    assert_eq!(out.trim_end(), expected);
    assert!(out.contains("GNU/Linux"));
}

#[test]
fn cli_extra_operand_fails() {
    // Arrange / Act
    let (_out, err, code) = uname_bin(&["bogus"]);
    // Assert
    assert_eq!(code, 1);
    assert!(err.contains("extra operand"));
    assert!(err.contains("Try '"));
}

#[test]
fn cli_invalid_option_fails() {
    // Arrange / Act
    let (_out, err, code) = uname_bin(&["-z"]);
    // Assert
    assert_eq!(code, 1);
    assert!(err.contains("invalid option"));
}

#[test]
fn cli_ambiguous_long_option_fails() {
    // Arrange / Act
    let (_out, err, code) = uname_bin(&["--kernel"]);
    // Assert
    assert_eq!(code, 1);
    assert!(err.contains("ambiguous"));
    assert!(err.contains("--kernel-name"));
}

#[test]
fn cli_help_and_version() {
    // Arrange / Act
    let (hout, _he, hcode) = uname_bin(&["--help"]);
    let (vout, _ve, vcode) = uname_bin(&["--version"]);
    // Assert
    assert_eq!(hcode, 0);
    assert_eq!(vcode, 0);
    assert!(hout.contains("Usage:"));
    assert!(hout.contains("--kernel-name"));
    assert!(vout.contains("uname (GNU coreutils)"));
}
