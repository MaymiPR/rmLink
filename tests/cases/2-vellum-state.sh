# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, vellum-state. Every value is made up.

fresh
program /home/root/.vellum/bin/vellum 'exit 0'
put /etc/os-release 'NAME=x\nIMG_VERSION="3.29.0.1"\n'
put /home/root/.vellum/state/osver '3.26.0.68\n'
mkdir -p "$root/sys/devices/soc0"
printf 'reMarkable Paper Pro Move\0' > "$root/sys/devices/soc0/machine"
put /home/root/.vellum/hooks/post-os-upgrade/10-reenable 'x\n'
put /home/root/.vellum/etc/apk/repositories '# a comment\n  https://example.com/vellum/main  extra\n\n\thttps://example.com/vellum/testing\n'
put /home/root/.vellum/etc/apk/keys/made-up.rsa.pub '-----BEGIN PUBLIC KEY-----\nAAAAmadeup\r\nBBBB madeup\n-----END PUBLIC KEY-----\n'
ln -s made-up.rsa.pub "$root/home/root/.vellum/etc/apk/keys/a-link.pub"
put /home/root/.homecloud/vellum/homecloud-before.state 'ended\n'
printf '%s\n' $((now - 100)) $((now - 50)) > "$root/run/homecloud-link.starts"
put /home/root/owned/present 'made up\n'
ln -s present "$root/home/root/owned/a-link"
r=${root#/}
put /home/root/.vellum/lib/apk/db/installed "P:xovi\nV:1.2.0-r0\nF:$r/home/root/owned\nR:present\nZ:Q1aaaa=\nR:a-link\nZ:Q1bbbb=\nR:gone\nZ:Q1cccc=\n\nP:appload\nV:0.5-r1\n"
put /home/root/.vellum/etc/apk/world 'xovi\n\nappload\n'
same "vellum-state: packages, files, keys, a stale setup, re-enable needed" vellum-state
mkdir -p "$root/etc/vellum"
touch "$root/etc/vellum/reenabled"
put /etc/os-release 'IMG_VERSION=3.26.0.68\n'
rm -f "$root/home/root/.homecloud/vellum/homecloud-before.state"
same "vellum-state: re-enabled, the same software, no snapshot" vellum-state
