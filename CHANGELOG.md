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
- The OS actions of a Paper Pro on 3.22 or later, `os-check`, `os-install`, `os-done`, `os-switch` and `os-reboot`,
  with the battery guard (50% on battery, or 20% while charging) and the crash guard through a restart. The harness
  proves each against the script on stand-in slot tools and a stand-in power supply: every refusal, the tools called
  and their order, a step that fails halfway and a run cut off while the image arrives.
