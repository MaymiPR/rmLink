# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, system. Every value is made up.
conf=/home/root/.config/remarkable/xochitl.conf
xovi=/home/root/xovi/exthome/qt-resource-rebuilder

fresh
put /etc/os-release 'NAME=x\nIMG_VERSION="3.29.0.1"\n'
# shellcheck disable=SC2016 # the stand-in's own $1
program /usr/sbin/rootdev 'case $1 in --active) echo /dev/mmcblk0p2 ;; --next-boot) echo /dev/mmcblk0p3 ;; esac'
mkdir -p "$root/sys/devices/platform/lpgpr"
echo 1 > "$root/sys/devices/platform/lpgpr/swu_status"
put "$conf" '[General]\nautoupdate=False\nWebInterfaceEnabled=true\nWebInterfaceEnabled=false\nSleepScreenPath=/home/root/x.png\n'
answer "is-active update-engine.service" "inactive" 3
answer "is-enabled update-engine.service" "masked" 1
answer "is-active rm-convert" "active" 0
printf 'HTAB made up head %.0s' $(seq 1 20) > "$root/hashtab.tmp"
mkdir -p "$root$xovi"
mv "$root/hashtab.tmp" "$root$xovi/hashtab"
echo 4242 > "$root/sd/pid"
put /proc/4242/maps '0000 r-xp /home/root/xovi/xovi.so\n'
put /home/root/xovi/xovi.so 'x'
put /home/root/xovi/extensions.d/qt-resource-rebuilder.so 'x'
program /home/root/.vellum/bin/vellum 'exit 0'
put /home/root/.vellum/lib/apk/db/installed 'P:xovi\nV:1.2.0-r0\nP:qt-resource-rebuilder\nV:0.4"x\nP:vellum\nV:0.9.1\n'
put /home/root/.vellum/state/osver '3.29.0.1\n'
program /home/root/.homecloud/tailscale/bin/tailscale 'echo "{\"BackendState\" :  \"Running\"}"'
same "system: a running tablet with mods, Vellum and Tailscale up" system
program /home/root/.homecloud/tailscale/bin/tailscale 'echo "{\"BackendState\": \"NeedsLogin\"}"'
rm -f "$root/sd/pid"
same "system: Tailscale down, the interface not running" system
