# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; the helpers are 9-0-slots.sh's
# Sourced by tests/harness.sh: slice 9, os-reboot, with the battery guard and the crash guard.

# os-reboot: only into what os-switch would boot, with the battery guard and the crash guard
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
case_os "os-reboot into the switched slot" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo 1 > "$root/sys/devices/platform/lpgpr/swu_status"
case_os "os-reboot after an install, the same slot next" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
refuse 4 "os-reboot when nothing waits" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
echo active > "$root/unitstate"
echo running > "$root/unitsub"
refuse 4 "os-reboot while an install writes" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
echo failed > "$root/unitstate"
refuse 4 "os-reboot after a failed install" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
refuse 4 "os-reboot into the running slot" - os-reboot 3 "3.29.1.0/$boot1"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
echo 'IMG_VERSION="3.21.0.1"' > "$root/etc/os-release"
refuse 4 "os-reboot on 3.21" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
: > "$root/held"
refuse 4 "os-reboot into a slot held open" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
echo 4 > "$root/fsck"
refuse 4 "os-reboot into a slot with filesystem errors" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
echo 3.20.0.1 > "$root/standby"
refuse 4 "os-reboot into a slot older than 3.22" - os-reboot 2 "3.20.0.1/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
refuse 4 "os-reboot into a slot that changed" - os-reboot 2 "3.28.0.1/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
printf 'xxxx' | dd of="$root/dev/mmcblk0boot0" conv=notrunc 2>/dev/null
refuse 4 "os-reboot into a boot partition with no bootloader header" - os-reboot 2 "3.28.0.2/$(bootsum_of 0)"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
supply battery type=Battery capacity=49 status=Discharging
refuse 4 "os-reboot at 49% on battery" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
supply battery type=Battery capacity=19 status=Charging
refuse 4 "os-reboot at 19% while charging" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
rm -r "$root/sys/class/power_supply/battery"
refuse 4 "os-reboot with no battery level" - os-reboot 2 "3.28.0.2/$boot0"
# the crash guard: a reboot is refused when its masks cannot hold, and they are lifted when the reboot fails
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
: > "$root/maskfail"
case_os "os-reboot when the crash guard cannot hold" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
printf '[Unit]\nDescription=x\n' > "$root/etc/systemd/system/remarkable-fail.service"
case_os "os-reboot when a unit of the guard's list requires nothing" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
: > "$root/rebootfail"
case_os "os-reboot: the reboot does not come (the masks are lifted)" - os-reboot 2 "3.28.0.2/$boot0"
