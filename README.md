<p align="center">
  <a href="https://github.com/MaymiPR/rmLink/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/MaymiPR/rmLink/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="License: AGPL v3" src="https://img.shields.io/badge/license-AGPL--3.0-0E7C66"></a>
  <a href="https://claude.com/claude-code"><img alt="Built with Claude Code" src="https://img.shields.io/badge/built%20with-Claude%20Code-D97757?logo=claude&logoColor=white"></a>
</p>

# rmLink

The tablet side of [rmfakecloud-rs](https://github.com/MaymiPR/rmfakecloud-rs)'s link to a reMarkable: one small
static Rust program that does the actions the link's shell script hands it, for the Paper Pro family and reMarkable
1 and 2. The script checks it by its sha256 before every run and keeps the actions that repair the link, so a broken
program never locks the tablet out.

> **Work in progress.** rmLink is taking over the actions of rmfakecloud-rs's `tablet/link.sh` one slice at a time;
> each slice is tried on a Paper Pro Move (software 3.29) before the next. Nothing here is released yet.

rmLink is an independent project. It is not affiliated with, endorsed by or sponsored by reMarkable AS. reMarkable is
their name and only says which tablets the tool works with. Changing a reMarkable's system is at your own risk.

## How it is used

You do not install rmLink by hand. The rmfakecloud-rs server pins each rmLink release by version and sha256, sends
the program over the tablet link, and the link's script (`/home/root/.homecloud/link.sh`, the forced command of the
server's key) runs it:

- the script checks the words of the action, takes the tablet's lock, and finishes whatever a cut-off run left;
- it checks `rmlink`'s sha256 against the sum it wrote at install, and only then runs it as a child;
- it waits for it, and afterwards puts back anything a crash or a kill left behind.

Every action, its words, its last line and its exit code are in [docs/INTERFACE.md](docs/INTERFACE.md).

## Building

`scripts/build.sh` builds the static binaries for `aarch64-unknown-linux-musl` (Paper Pro family) and
`armv7-unknown-linux-musleabihf` (reMarkable 1 and 2) into `dist/` with `SHA256SUMS`. `scripts/check.sh` runs what
CI and Lint run.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Found a bug? Open an [issue](https://github.com/MaymiPR/rmLink/issues);
report a security problem privately as [SECURITY.md](SECURITY.md) says.

## Licence

rmLink is free software under the [GNU Affero General Public License v3](LICENSE). It takes over the work of
rmfakecloud-rs's `tablet/link.sh`, by the same maintainer.
