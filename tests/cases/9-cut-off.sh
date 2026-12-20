# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; the helpers are 9-0-slots.sh's
# Sourced by tests/harness.sh: slice 9, runs ended by a signal: while the image arrives and while each slot tool runs.

os_fresh
os_cut_off "os-install cut off while the image arrives" os-install "$size" "$sum"
os_fresh
cut_mid "os-check cut off while e2fsck runs" e2fsck - os-check 2
os_fresh
cut_mid "os-install cut off while the updater's unit starts (the image removed; a quirk)" systemd-run "$image" os-install "$size" "$sum"
os_fresh
cut_mid "os-switch cut off while mmc runs (the switch made, no line said)" mmc - os-switch 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
cut_mid "os-reboot cut off while the restart is asked for (the crash guard lifted)" reboot - os-reboot 2 "3.28.0.2/$boot0"
