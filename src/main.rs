// SPDX-License-Identifier: GPL-3.0-or-later
//! CLI for the SigmaOS `uname` port — faithful to GNU coreutils uname:
//! permuting getopt_long over "asnrvmpio" plus the long-option table
//! (including obsolescent --sysname/--release aliases), unique-prefix
//! abbreviation with ambiguity diagnostics, --help/--version, and the
//! extra-operand error using locale quoting.
#![forbid(unsafe_code)]

use sigmaos_uname::{elements, flags, quote_locale, uname_info};
use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;

fn prog() -> Vec<u8> {
    env::args_os()
        .next()
        .map(|s| s.as_bytes().to_vec())
        .unwrap_or_else(|| b"uname".to_vec())
}

fn with_translation_note_bytes(mut out: Vec<u8>) -> Vec<u8> {
    if !sigmaos_uname::lc_messages_is_en() {
        let marker = b"\nFull documentation";
        if let Some(i) = out.windows(marker.len()).position(|w| w == marker) {
            let tail = out.split_off(i + 1);
            out.extend_from_slice(
                b"Report any translation bugs to <https://translationproject.org/team/>\n",
            );
            out.extend_from_slice(&tail);
        }
    }
    out
}

fn usage_full(p: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend_from_slice(b"Usage: ");
    v.extend_from_slice(p);
    v.extend_from_slice(
        concat!(
            " [OPTION]...\n",
            "Print certain system information.  With no OPTION, same as -s.\n",
            "\n",
            "  -a, --all                print all information, in the following order,\n",
            "                             except omit -p and -i if unknown:\n",
            "  -s, --kernel-name        print the kernel name\n",
            "  -n, --nodename           print the network node hostname\n",
            "  -r, --kernel-release     print the kernel release\n",
            "  -v, --kernel-version     print the kernel version\n",
            "  -m, --machine            print the machine hardware name\n",
            "  -p, --processor          print the processor type (non-portable)\n",
            "  -i, --hardware-platform  print the hardware platform (non-portable)\n",
            "  -o, --operating-system   print the operating system\n",
            "      --help        display this help and exit\n",
            "      --version     output version information and exit\n",
            "\n",
            "GNU coreutils online help: <https://www.gnu.org/software/coreutils/>\n",
            "Full documentation <https://www.gnu.org/software/coreutils/uname>\n",
            "or available locally via: info '(coreutils) uname invocation'\n",
        )
        .as_bytes(),
    );
    with_translation_note_bytes(v)
}

const VERSION: &[u8] = b"uname (GNU coreutils) 9.4\n\
Copyright (C) 2023 Free Software Foundation, Inc.\n\
License GPLv3+: GNU GPL version 3 or later <https://gnu.org/licenses/gpl.html>.\n\
This is free software: you are free to change and redistribute it.\n\
There is NO WARRANTY, to the extent permitted by law.\n\
\n\
Written by David MacKenzie.\n";

fn try_help(p: &[u8]) -> ! {
    // emit_try_help(): "Try 'PROG --help' ..." with no prog prefix
    let mut v = Vec::new();
    v.extend_from_slice(b"Try '");
    v.extend_from_slice(p);
    v.extend_from_slice(b" --help' for more information.\n");
    let _ = io::stderr().write_all(&v);
    std::process::exit(1);
}

struct LongOpt {
    name: &'static str,
    flag: u32,
}

/// uname_long_options[] order — help/version sit at the end like
/// GETOPT_HELP_OPTION_DECL / GETOPT_VERSION_OPTION_DECL.
const LONGOPTS: &[LongOpt] = &[
    LongOpt {
        name: "all",
        flag: flags::ALL,
    },
    LongOpt {
        name: "kernel-name",
        flag: flags::KERNEL_NAME,
    },
    LongOpt {
        name: "sysname",
        flag: flags::KERNEL_NAME,
    },
    LongOpt {
        name: "nodename",
        flag: flags::NODENAME,
    },
    LongOpt {
        name: "kernel-release",
        flag: flags::KERNEL_RELEASE,
    },
    LongOpt {
        name: "release",
        flag: flags::KERNEL_RELEASE,
    },
    LongOpt {
        name: "kernel-version",
        flag: flags::KERNEL_VERSION,
    },
    LongOpt {
        name: "machine",
        flag: flags::MACHINE,
    },
    LongOpt {
        name: "processor",
        flag: flags::PROCESSOR,
    },
    LongOpt {
        name: "hardware-platform",
        flag: flags::HARDWARE_PLATFORM,
    },
    LongOpt {
        name: "operating-system",
        flag: flags::OPERATING_SYSTEM,
    },
];
const LONG_HELP: &str = "help";
const LONG_VERSION: &str = "version";

fn flag_for_short(c: u8) -> Option<u32> {
    Some(match c {
        b'a' => flags::ALL,
        b's' => flags::KERNEL_NAME,
        b'n' => flags::NODENAME,
        b'r' => flags::KERNEL_RELEASE,
        b'v' => flags::KERNEL_VERSION,
        b'm' => flags::MACHINE,
        b'p' => flags::PROCESSOR,
        b'i' => flags::HARDWARE_PLATFORM,
        b'o' => flags::OPERATING_SYSTEM,
        _ => return None,
    })
}

enum Action {
    Run,
    Help,
    Version,
}

fn opt_error(p: &[u8], msg: &[u8]) -> ! {
    let mut v = Vec::new();
    v.extend_from_slice(p);
    v.extend_from_slice(b": ");
    v.extend_from_slice(msg);
    v.push(b'\n');
    let _ = io::stderr().write_all(&v);
    try_help(p);
}

/// Permuting getopt_long: options may follow operands; "--" ends them.
fn parse_args(args: &[OsString]) -> (u32, Vec<OsString>, Action) {
    let p = prog();
    let mut toprint: u32 = 0;
    let mut operands: Vec<OsString> = Vec::new();
    let mut action = Action::Run;
    let mut end_opts = false;

    for (idx, arg) in args.iter().enumerate() {
        let bytes = arg.as_bytes();
        if end_opts || bytes.is_empty() || bytes[0] != b'-' || bytes == b"-" {
            operands.push(arg.clone());
            continue;
        }
        if bytes == b"--" {
            end_opts = true;
            continue;
        }
        if let Some(body) = bytes.strip_prefix(b"--") {
            let (name, has_eq) = match body.iter().position(|&c| c == b'=') {
                Some(j) => (&body[..j], true),
                None => (body, false),
            };
            // exact match wins (help/version included in the table tail)
            enum Hit {
                Flag(u32),
                Help,
                Version,
            }
            let exact = if name == b"help" {
                Some(Hit::Help)
            } else if name == b"version" {
                Some(Hit::Version)
            } else {
                LONGOPTS
                    .iter()
                    .find(|lo| lo.name.as_bytes() == name)
                    .map(|lo| Hit::Flag(lo.flag))
            };
            if let Some(hit) = exact {
                // doesn't-allow-argument reports the resolved name
                let resolved: &[u8] = match &hit {
                    Hit::Flag(_) => LONGOPTS
                        .iter()
                        .find(|lo| lo.name.as_bytes() == name)
                        .unwrap()
                        .name
                        .as_bytes(),
                    Hit::Help => b"help",
                    Hit::Version => b"version",
                };
                check_no_arg(&p, resolved, has_eq);
                match hit {
                    Hit::Flag(f) => toprint |= f,
                    Hit::Help => action = Action::Help,
                    Hit::Version => action = Action::Version,
                }
                continue;
            }
            // prefix match over the full table (longopts then help/version)
            let name_s = String::from_utf8_lossy(name);
            let mut cand: Vec<(&'static str, Option<u32>)> = Vec::new();
            for lo in LONGOPTS {
                if lo.name.starts_with(name_s.as_ref()) {
                    cand.push((lo.name, Some(lo.flag)));
                }
            }
            if LONG_HELP.starts_with(name_s.as_ref()) {
                cand.push((LONG_HELP, None));
            }
            if LONG_VERSION.starts_with(name_s.as_ref()) {
                cand.push((LONG_VERSION, None));
            }
            if cand.is_empty() {
                // glibc reports the whole "--name=value" text here
                let mut msg = Vec::new();
                msg.extend_from_slice(b"unrecognized option '--");
                msg.extend_from_slice(body);
                msg.push(b'\'');
                opt_error(&p, &msg);
            }
            if cand.len() > 1 {
                let mut msg = Vec::new();
                msg.extend_from_slice(b"option '--");
                msg.extend_from_slice(body);
                msg.extend_from_slice(b"' is ambiguous; possibilities:");
                for (cname, _) in &cand {
                    msg.extend_from_slice(b" '--");
                    msg.extend_from_slice(cname.as_bytes());
                    msg.push(b'\'');
                }
                opt_error(&p, &msg);
            }
            let (cname, flag) = cand[0];
            check_no_arg(&p, cname.as_bytes(), has_eq);
            if let Some(f) = flag {
                toprint |= f;
            } else if cname == LONG_HELP {
                action = Action::Help;
            } else {
                action = Action::Version;
            }
            continue;
        }
        // short option cluster — all flags are no-argument
        for &c in &bytes[1..] {
            match flag_for_short(c) {
                Some(f) => toprint |= f,
                None => {
                    let mut msg = Vec::new();
                    msg.extend_from_slice(b"invalid option -- '");
                    msg.push(c);
                    msg.push(b'\'');
                    opt_error(&p, &msg);
                }
            }
        }
        let _ = idx;
    }
    (toprint, operands, action)
}

fn check_no_arg(p: &[u8], name: &[u8], has_eq: bool) {
    if has_eq {
        let mut msg = Vec::new();
        msg.extend_from_slice(b"option '--");
        msg.extend_from_slice(name);
        msg.extend_from_slice(b"' doesn't allow an argument");
        opt_error(p, &msg);
    }
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let (mut toprint, operands, action) = parse_args(&args);
    let p = prog();

    match action {
        Action::Help => {
            let _ = io::stdout().write_all(&usage_full(&p));
            return ExitCode::SUCCESS;
        }
        Action::Version => {
            let _ = io::stdout().write_all(VERSION);
            return ExitCode::SUCCESS;
        }
        Action::Run => {}
    }

    if let Some(first) = operands.first() {
        let mut v = Vec::new();
        v.extend_from_slice(p.as_slice());
        v.extend_from_slice(b": extra operand ");
        v.extend_from_slice(&quote_locale(first.as_bytes()));
        v.push(b'\n');
        let _ = io::stderr().write_all(&v);
        try_help(&p);
    }

    if toprint == 0 {
        toprint = flags::KERNEL_NAME;
    }

    let info = match uname_info() {
        Ok(i) => i,
        Err(e) => {
            let mut v = Vec::new();
            v.extend_from_slice(p.as_slice());
            v.extend_from_slice(b": cannot get system name: ");
            v.extend_from_slice(e.as_bytes());
            v.push(b'\n');
            let _ = io::stderr().write_all(&v);
            return ExitCode::from(1);
        }
    };

    let elems = elements(&info, toprint);
    let line = elems.join(" ");
    let mut out = io::stdout().lock();
    let _ = out.write_all(line.as_bytes());
    let _ = out.write_all(b"\n");
    let _ = out.flush();
    ExitCode::SUCCESS
}
