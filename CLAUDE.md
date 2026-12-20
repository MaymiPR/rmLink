# CLAUDE.md: instructions for working in rmLink

The tablet side of rmfakecloud-rs's link to a reMarkable: one small static Rust program that does the actions the
link's shell script hands it, for the Paper Pro family and reMarkable 1 and 2. The script checks it by its sha256
before every run and keeps the actions that repair the link, so a broken program never locks the tablet out.

Read this page first, then [CONTRIBUTING.md](CONTRIBUTING.md). The plan this repository follows, slice by slice, is
the maintainer's `rust-tablet-agent-plan.md` (outside the repository).

## The check

```text
scripts/check.sh   lint, clippy (zero warnings), unit tests; the tablet build where the tools exist, else CI
scripts/build.sh   the static aarch64 and armv7 binaries into dist/, with SHA256SUMS (CI runs it)
```

## Where things are

- `src/main.rs`: the words of the link and `main`'s own actions (`self-test`, `facts`, `version`, `help`).
- `src/actions/`: every other action, one file per slice of the plan, each with its own `ACTIONS` table, which
  `src/actions/mod.rs` lists (its header names each file's slice and owner). A slice edits only its own file.
- `src/safety.rs`: the safety core (slice 4): the only code that writes the lock, the masks' owner, the start
  notes and the stopped marker, or stops and starts the interface. Every write checks `safety::held()` first.
  `src/state.rs` (the parsing of those files) belongs to it.
- `src/facts.rs`: `facts`; `src/sys.rs`: the tablet's paths, tools and clock (moved into a test folder by the
  `harness` feature only). A helper two slices need goes into `sys.rs` in a small pull request of its own.
- `tests/harness.sh`: runs the pinned `link.sh` and rmlink on the same test folder and compares them; the cases
  are in `tests/cases/`, one file each, `<slice>-<what>.sh`. `tests/link.sh.pin`: the rmfakecloud-rs commit and
  the sha256 of its `tablet/link.sh`.
- `docs/INTERFACE.md`: every action, its words, its last line and exit code; the contract with the server.

## Rules

- Work on a branch and merge through a pull request with squash auto-merge once Lint and CI pass.
- Tests run on a computer without a tablet; anything that touches the tablet is behind `cfg(target_os = "linux")`.
- Nothing is installed on the maintainer's computer to build for the tablet: CI builds the binaries.
- Every action prints exactly the line and exit code `tablet/link.sh` in rmfakecloud-rs prints for it; an action
  moves here only with a harness test that proves it against the shell, and the shell arm is deleted in the server
  pull request that pins the release. The pin moves to rmfakecloud-rs's `main` of the day in each slice's pull
  request; it is never a copy of the script.
- The shell script keeps, for good: the key and word checks, `status`, `proof`, `unlink`, the key actions,
  `dispatcher-put`, the agent's install and roll back, Restore with its journal, the trial, and the clean-up of a
  cut-off run. They are never ported here.
- Files on disk that the shell also reads or writes (the lock, the start notes, the masks' owner, the trial folder,
  the Restore journal) keep exactly the shell's format.
- Before the maintainer tags a release, a pull request renames `## [Unreleased]` in CHANGELOG.md to
  `## [x.y.z] - YYYY-MM-DD`: the release workflow takes the release notes from that section.

## Never

- Never write a host name, address, device id, account name or token of a real installation into a tracked file, a
  commit message, an issue or a log excerpt. Examples use `example.com` and `CHANGE_ME`.
- Never push a tag: releases are the maintainer's.
- Never touch the tablet's bootloader, partitions, A/B slots or firmware, except through the tablet's own tools in
  the OS actions, on the owner's own press, as `tablet/link.sh` does today.
- Never listen on a network port, edit `authorized_keys`, Dropbear or its host key, or run from a systemd unit
  without the link's script around it.
