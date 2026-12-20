# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; the helpers are 9-0-slots.sh's
# Sourced by tests/harness.sh: slice 9, os-install: every refusal, the battery guard, the updater's key and the image.

# os-install: each refusal, in the script's order, and that nothing is written when one refuses
os_fresh
echo 'IMG_VERSION="3.20.0.1"' > "$root/etc/os-release"
refuse 4 "os-install on 3.20" "$image" os-install "$size" "$sum"
os_fresh
echo 'IMG_VERSION="none"' > "$root/etc/os-release"
case_os "os-install on a version that is not a number (awk compares it as text)" "$image" os-install "$size" "$sum"
os_fresh
echo 'IMG_VERSION="2.x"' > "$root/etc/os-release"
case_os "os-install on 2.x" "$image" os-install "$size" "$sum"
os_fresh
echo failed > "$root/unitstate"
refuse 4 "os-install after an install that was not read" "$image" os-install "$size" "$sum"
os_fresh
echo 1 > "$root/sys/devices/platform/lpgpr/swu_status"
refuse 4 "os-install while an update waits" "$image" os-install "$size" "$sum"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
refuse 4 "os-install while the other slot starts next" "$image" os-install "$size" "$sum"
os_fresh
: > "$root/held"
refuse 4 "os-install while the other slot is held open" "$image" os-install "$size" "$sum"
os_fresh
echo '/dev/mmcblk0p2 /mnt ext4 ro 0 0' > "$root/proc/mounts"
refuse 4 "os-install while the other slot is mounted" "$image" os-install "$size" "$sum"
os_fresh
rm "$root/bin/fuser"
refuse 4 "os-install without fuser to tell" "$image" os-install "$size" "$sum"
# the battery guard: 50% on battery, 20% while charging, refused when the level is not read
os_fresh
supply battery type=Battery capacity=49 status=Discharging
refuse 4 "os-install at 49% on battery" "$image" os-install "$size" "$sum"
os_fresh
supply battery type=Battery capacity=19 status=Charging
refuse 4 "os-install at 19% while charging" "$image" os-install "$size" "$sum"
os_fresh
supply battery type=Battery capacity=19 status=Discharging
supply charger type=USB online=1
refuse 4 "os-install at 19% on a charger that is online" "$image" os-install "$size" "$sum"
os_fresh
rm -r "$root/sys/class/power_supply/battery"
refuse 4 "os-install with no battery level" "$image" os-install "$size" "$sum"
os_fresh
supply battery type=Battery capacity=abc status=Discharging
refuse 4 "os-install with a level that is not a number" "$image" os-install "$size" "$sum"
os_fresh
supply pen type=Battery scope=Device capacity=100
supply battery type=Battery capacity=30 status=Discharging
refuse 4 "os-install: the pen's battery does not count" "$image" os-install "$size" "$sum"
# the updater's key: named by its path after -k, outside a comment, and there with something in it
os_fresh
echo "# SWUPDATE_ARGS=\"-k $root/etc/swupdate.pem\"" > "$root/usr/lib/swupdate/conf.d/09-swupdate-args"
refuse 4 "os-install: the key only in a comment" "$image" os-install "$size" "$sum"
os_fresh
echo "SWUPDATE_ARGS=\"-v\" # -k $root/etc/swupdate.pem" > "$root/usr/lib/swupdate/conf.d/09-swupdate-args"
refuse 4 "os-install: the key only after a comment's mark" "$image" os-install "$size" "$sum"
os_fresh
# shellcheck disable=SC2016 # the variable the updater's file names, as the file has it
echo 'SWUPDATE_ARGS="-k $KEY"' > "$root/usr/lib/swupdate/conf.d/09-swupdate-args"
refuse 4 "os-install: the key named by a variable" "$image" os-install "$size" "$sum"
os_fresh
: > "$root/etc/swupdate.pem"
refuse 4 "os-install: an empty key file" "$image" os-install "$size" "$sum"
os_fresh
rm "$root/etc/swupdate.pem"
refuse 4 "os-install: no key file" "$image" os-install "$size" "$sum"
os_fresh
echo 100000 > "$root/free"
refuse 4 "os-install with too little room" "$image" os-install "$size" "$sum"
os_fresh
: > "$root/free"
refuse 4 "os-install when df cannot say the room" "$image" os-install "$size" "$sum"
# the image, checked whole before the updater sees it; a bad one is removed
os_fresh
refuse 4 "os-install: an image cut short" "$short" os-install "$size" "$sum"
os_fresh
refuse 4 "os-install: a longer image" "$longer" os-install "$size" "$sum"
os_fresh
refuse 4 "os-install: an image of another sum" "$image" os-install "$size" "$(echo "$sum" | tr 0-9a-f 1-9a-f0)"
os_fresh
: > "$root/runfail"
refuse 4 "os-install: the updater does not start" "$image" os-install "$size" "$sum"
# a size with a leading 0: octal in the arithmetic, so the wrong count of blocks is read, and never the size stat says
os_fresh
refuse 4 "os-install with a size of a leading 0" "$image" os-install "0$size" "$sum"
os_fresh
refuse 4 "os-install with the size of another image" "$image" os-install "$((size - 1))" "$sum"
# a size of 0 with the sum of nothing is a whole image to the script: the updater gets an empty file (a quirk)
os_fresh
case_os "os-install of an empty image (a quirk: the updater refuses it itself)" - os-install 0 "$(printf '' | sha256sum | cut -d' ' -f1)"
# an install that starts: the image kept for the updater, its unit started, then one at a time
os_fresh
case_os "os-install of a whole image" "$image" os-install "$size" "$sum"
os_fresh
supply battery type=Battery capacity=20 status=Charging
case_os "os-install at 20% while charging" "$image" os-install "$size" "$sum"
os_fresh
supply battery type=Battery capacity=50 status=Discharging
case_os "os-install at 50% on battery" "$image" os-install "$size" "$sum"
os_fresh
supply battery type=Battery capacity=19 status=Full
case_os "os-install at 19% and full (a quirk: Full counts as charging)" "$image" os-install "$size" "$sum"
os_fresh
echo active > "$root/unitstate"
echo running > "$root/unitsub"
refuse 4 "os-install while one runs" "$image" os-install "$size" "$sum"
