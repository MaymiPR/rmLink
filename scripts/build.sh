#!/usr/bin/env bash
# Builds the static binaries for the tablets into dist/: aarch64 (Paper Pro family) and armv7 (reMarkable 1 and 2),
# both musl, each checked to be statically linked, with SHA256SUMS. CI and the release workflow run it, and
# rmfakecloud-rs's image build runs it on the commit that server pins, then checks the sums.
#
# The bytes depend only on the commit: the toolchain is TOOLCHAIN (any other is refused), Rust's own linker
# (rust-lld) and the musl start files rustup ships do the linking, so no C compiler or system linker takes part, and
# the paths of the machine that builds are mapped away. Needs the toolchain and its two musl targets; installs nothing.
set -euo pipefail
cd "$(dirname "$0")/.."
TOOLCHAIN=1.100.1
have=$(rustc --version | cut -d' ' -f2)
[ "$have" = "$TOOLCHAIN" ] || { echo "FAIL: rustc $have here; the builds are made with $TOOLCHAIN"; exit 1; }
name=$(sed -n 's/^name = "\(.*\)"$/\1/p' Cargo.toml | head -n1)
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n1)
home=${CARGO_HOME:-$HOME/.cargo}
flags="${RUSTFLAGS:-} --remap-path-prefix=$home=/cargo --remap-path-prefix=$PWD=/rmlink"
rm -rf dist
mkdir -p dist
build() { # rust target, file suffix
    local target="$1" suffix="$2" var
    var=$(echo "$target" | tr 'a-z-' 'A-Z_')
    env "CARGO_TARGET_${var}_LINKER=rust-lld" RUSTFLAGS="$flags" cargo build --locked --release --target "$target"
    local out="dist/$name-$version-$suffix"
    cp "target/$target/release/$name" "$out"
    local kind
    kind=$(file -b "$out")
    echo "$out: $kind"
    case "$kind" in
        *"statically linked"* | *"static-pie linked"*) ;;
        *) echo "FAIL: $out is not statically linked"; exit 1 ;;
    esac
    # a build with the harness feature reads its paths from RMLINK_TEST_ROOT: never one for a tablet
    if grep -q RMLINK_TEST_ROOT "$out"; then echo "FAIL: $out is a harness build"; exit 1; fi
    # nothing of the machine that built it: its home and this folder are mapped away
    if grep -q -e "$home" -e "$PWD" "$out"; then echo "FAIL: $out holds a path of this machine"; exit 1; fi
}
build aarch64-unknown-linux-musl aarch64
build armv7-unknown-linux-musleabihf armv7
(cd dist && sha256sum -- * > SHA256SUMS && cat SHA256SUMS)
