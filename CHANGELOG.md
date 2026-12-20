# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Tags are v and the version, for example `v1.2.3`.

## [Unreleased]

### Added

- `restart`, on the safety core: the lock its script holds, the interface's start counter, the crash guard's masks, the
  stopped marker, all in the script's own formats.
- The helpers the slices share to run the tablet's tools and give their output byte for byte (`sys::output`,
  `output_within`, `call`, `tool`, `which`), the script's `receive` (with `copy_in`, `sha256_of`, `rm_f` and
  `with_suffix`), `say_bytes`, and the harness's stand-ins for systemctl, pidof, uname and ip, with errors compared
  apart from the shell's own diagnostics.
- One file per slice for the actions, the safety core every write goes through, and one file per harness case.
- The repository, to the maintainer's standard: the program `rmlink` with `version`, the checks, CI, Lint and the
  release workflow.
- `self-test`, which prints the version and the sha256 of the program's own file, and `facts`, the battery, clock,
  free room and interface starts line of the link's script.
- The program ends when the link's script that runs it is gone (TERM on its parent's death), and ends quietly with
  exit code 1 when its output is closed.
- The tablet binaries are reproducible from the commit alone: a pinned Rust version, Rust's own linker and no paths of
  the machine that built them, so a server can pin rmLink by commit and sha256 and build it again to check.
- A release build cannot have the harness feature: it does not compile, and the build script refuses a program that
  holds the test folder's variable.
- `backup-size` and `files-get`, data the link sends out with no lock, made by the tablet's own `du`, `df` and `cat`
  with the script's arguments, so the bytes are the same; the harness compares them whole, cut-off runs included,
  with the script's quirks kept.
- `backup`, under the lock the script hands over: the documents and the settings without their Wi-Fi networks as
  one tar, made by the tablet's own `tar` and `awk` with the script's arguments, so a backup is the same byte for
  byte but for the time of the settings' fresh copy.
- The equivalence harness: CI runs rmfakecloud-rs's `tablet/link.sh`, at the commit and sha256 `tests/link.sh.pin`
  names, and rmlink side by side under BusyBox and compares each line and exit code.
- The writes that do not stop the interface: `files-put`, `files-mkdir`, `files-rename`, `files-delete`, `patch`,
  `client-file`, `installer`, `code` and `client-remove`, each with the link script's lines, exit codes, size caps,
  sha256 and path checks, and harness cases that also compare what each leaves on disk.
- The link's read-only actions: `token`, `installed`, `templates`, `program`, `tripletap-version`, `system`,
  `pieces`, `configs`, `clients`, `guard`, `steady`, `vellum-state`, `vellum-log`, `os-state`, `files-list`,
  `replaced-list`, `conf-read`, `tailscale-setup state`, `tailnet-ssh state` and `keepawake status`, each proven by
  the harness to print what `tablet/link.sh` prints, with its exit code.
- The first tool installs: `proxy`, `rs-proxy`, `tripletap-file`, `tripletap`, `keepawake-file`,
  `keepawake-setup` and `converter-remove`, on the safety core, with the link script's lines, exit codes and files,
  proven by harness cases that include runs cut off mid-write and while a tool's own installer runs.
