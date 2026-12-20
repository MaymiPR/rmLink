# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, os-state. Every value is made up.

fresh
# shellcheck disable=SC2016 # the stand-in's own $1
program /usr/sbin/rootdev 'case $1 in --active) echo /dev/mmcblk0p2 ;; --next-boot) echo /dev/mmcblk0p2 ;; esac'
same "os-state: rootdev without the updater" os-state
program /usr/sbin/swupdate-from-image-file 'exit 0'
put /etc/os-release 'IMG_VERSION="3.29.0.1"\n'
put /etc/hwrevision 'chiappa 1.0\nsecond line\n'
mkdir -p "$root/sys/devices/platform/lpgpr"
echo 0 > "$root/sys/devices/platform/lpgpr/swu_status"
head -c 70000 /dev/zero | tr '\0' 'b' > "$root/dev/mmcblk0boot0"
answer "show -p ActiveState --value homecloud-swupdate" "active" 0
answer "show -p SubState --value homecloud-swupdate" "exited" 0
supply battery type=Battery capacity=64 status=Charging
same "os-state: slot 2 runs, an install done" os-state
answer "show -p ActiveState --value homecloud-swupdate" "failed" 0
rm -f "$root/dev/mmcblk0boot0"
same "os-state: an install failed, no boot partition" os-state
program /usr/sbin/rootdev 'echo /dev/sda1'
same "os-state: a slot the link does not know" os-state
