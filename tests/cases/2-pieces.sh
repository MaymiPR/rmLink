# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, pieces. Every value is made up.
xovi=/home/root/xovi/exthome/qt-resource-rebuilder

fresh
put "$xovi/homecloud-3.29.qmd" 'a\n'
put "$xovi/pairing-3.29.qmd" 'b\n'
put /home/root/rm-convert/rm-convert 'c\n'
put /home/root/xovi-tripletap/version.txt 'v1.1.1\n'
answer "is-enabled --quiet xovi-tripletap.service" "" 0
program /home/root/rmfakecloud/rmfakecloud-proxy 'echo "other line"; echo "rmfakecloud-proxy status version=0.9.0 x version=1.0.0-rc.1 repair=needed"; echo "rmfakecloud-proxy statusx"'
put /home/root/rmfakecloud/proxy.yml 'made: up\n'
program /home/root/xovi-tripletap/xovi-tripletap 'echo "xovi-tripletap status installed=yes"'
program /home/root/.homecloud/tailscale/bin/tailscaled 'exit 0'
put /home/root/.homecloud/tailscale/version '1.104.5\n'
echo armv7l > "$root/uname"
same "pieces: the patches, both Rust tools, Tailscale to repair, no keep-awake build" pieces
rm -rf "$root/home/root/.homecloud/tailscale"
put /etc/systemd/system/tailscaled.service "[Service]\nExecStart=$root/home/root/.vellum/bin/tailscaled --port 41641\n"
program /home/root/rmkeepawake/rmkeepawake 'echo "rmkeepawake status installed=yes version=0.2.0"'
rm -f "$root/home/root/rmfakecloud/proxy.yml"
same "pieces: Vellum's Tailscale, keep-awake, the proxy without its settings" pieces
rm -f "$root/etc/systemd/system/tailscaled.service"
echo x86_64 > "$root/uname"
same "pieces: no Tailscale on a board without a build" pieces
