# SigmaOS-uname

uname(1)-compatible system information printer.

Part of the SigmaOS multi-repository component ecosystem.

## Behaviour

Faithful port of GNU coreutils `uname`:

- Prints kernel name, nodename, release, version, machine, processor,
  hardware platform, and operating system (`GNU/Linux`) via `uname(2)`.
- Full option surface: `-a/--all`, `-s/--kernel-name/--sysname`,
  `-n/--nodename`, `-r/--kernel-release/--release`,
  `-v/--kernel-version`, `-m/--machine`, `-p/--processor`,
  `-i/--hardware-platform`, `-o/--operating-system`, `--help`,
  `--version`.
- Permuting getopt_long semantics: clustered short options, long-option
  abbreviations, ambiguity diagnostics, `--` terminator, extra-operand
  error with locale quoting.
- `-a` omits `-p`/`-i` when unknown (they resolve to the machine name
  on Linux reference builds).

## Verification

- `cargo build && cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check`
- 12 AAA integration tests; 52/52 differential cases byte-identical
  (stdout+stderr+exit status) vs GNU coreutils `uname` 9.4.

## License

GPL-3.0-or-later — see [LICENSE](LICENSE).
