# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Tags are v and the version, for example `v1.2.3`.

## [Unreleased]

### Added

- The repository, to the maintainer's standard: the program `rmlink` with `version`, the checks, CI, Lint and the
  release workflow.
- `self-test`, which prints the version and the sha256 of the program's own file, and `facts`, the battery, clock,
  free room and interface starts line of the link's script.
- The program ends when the link's script that runs it is gone (TERM on its parent's death), and ends quietly with
  exit code 1 when its output is closed.
- A release build cannot have the harness feature: it does not compile, and the build script refuses a program that
  holds the test folder's variable.
- The equivalence harness: CI runs rmfakecloud-rs's `tablet/link.sh`, at the commit and sha256 `tests/link.sh.pin`
  names, and rmlink side by side under BusyBox and compares each line and exit code.
- The link's read-only actions: `token`, `installed`, `templates`, `program`, `tripletap-version`, `system`,
  `pieces`, `configs`, `clients`, `guard`, `steady`, `vellum-state`, `vellum-log`, `os-state`, `files-list`,
  `replaced-list`, `conf-read`, `tailscale-setup state`, `tailnet-ssh state` and `keepawake status`, each proven by
  the harness to print what `tablet/link.sh` prints, with its exit code.
