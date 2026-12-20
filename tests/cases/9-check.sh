# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; the helpers are 9-0-slots.sh's
# Sourced by tests/harness.sh: slice 9, os-check.

# os-check: the slot that is not running only, never while an install writes it
os_fresh
case_os "os-check of the other slot" - os-check 2
refuse 2 "os-check of the running slot" - os-check 3
echo 2 > "$root/fsck"
case_os "os-check: a filesystem with errors" - os-check 2
echo 0 > "$root/fsck"
rm "$root/bin/e2fsck"
case_os "os-check: no e2fsck" - os-check 2
os_fresh
rm "$root/standby"
case_os "os-check: a slot that does not mount" - os-check 2
os_fresh
echo active > "$root/unitstate"
echo running > "$root/unitsub"
refuse 4 "os-check while an install writes" - os-check 2
