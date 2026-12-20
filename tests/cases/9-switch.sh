# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; the helpers are 9-0-slots.sh's
# Sourced by tests/harness.sh: slice 9, os-switch.

os_fresh
case_os "os-switch to the other slot as it was seen" - os-switch 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
case_os "os-switch back to the running slot (no check of it, no seen state)" - os-switch 3
os_fresh
echo 'rm2 1.0' > "$root/etc/hwrevision"
refuse 4 "os-switch on another model" - os-switch 2 "3.28.0.2/$boot0"
os_fresh
echo 'IMG_VERSION="3.21.0.1"' > "$root/etc/os-release"
refuse 4 "os-switch on 3.21" - os-switch 2 "3.28.0.2/$boot0"
os_fresh
refuse 4 "os-switch to the slot that starts next" - os-switch 3
os_fresh
echo active > "$root/unitstate"
echo running > "$root/unitsub"
refuse 4 "os-switch while an install writes" - os-switch 2 "3.28.0.2/$boot0"
os_fresh
echo 1 > "$root/sys/devices/platform/lpgpr/swu_status"
refuse 4 "os-switch while an update waits" - os-switch 2 "3.28.0.2/$boot0"
os_fresh
: > "$root/held"
refuse 4 "os-switch to a slot held open" - os-switch 2 "3.28.0.2/$boot0"
os_fresh
echo 1 > "$root/fsck"
refuse 4 "os-switch to a slot with filesystem errors" - os-switch 2 "3.28.0.2/$boot0"
os_fresh
rm "$root/standby"
refuse 4 "os-switch to a slot that does not mount" - os-switch 2 "3.28.0.2/$boot0"
os_fresh
echo 3.21.0.1 > "$root/standby"
refuse 4 "os-switch to a slot older than 3.22" - os-switch 2 "3.21.0.1/$boot0"
os_fresh
refuse 4 "os-switch to a slot that holds another version than was seen" - os-switch 2 "3.28.0.1/$boot0"
os_fresh
refuse 4 "os-switch to a slot whose boot partition changed" - os-switch 2 "3.28.0.2/$boot1"
os_fresh
refuse 4 "os-switch with no seen state" - os-switch 2
os_fresh
printf 'xxxx' | dd of="$root/dev/mmcblk0boot0" conv=notrunc 2>/dev/null
refuse 4 "os-switch to a boot partition with no bootloader header" - os-switch 2 "3.28.0.2/$(bootsum_of 0)"
# a switch that fails halfway: the error count was already set to 0, and the next boot is read back
os_fresh
: > "$root/mmcfail"
case_os "os-switch: mmc fails (the error count stays written; a quirk)" - os-switch 2 "3.28.0.2/$boot0"
