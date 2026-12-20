# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; the helpers are 9-0-slots.sh's
# Sourced by tests/harness.sh: slice 9, os-done, after the updater ended well, failed or refused the signature.

# os-done: read once, after the install ended
os_fresh
refuse 4 "os-done with no install" - os-done
os_fresh
echo active > "$root/unitstate"
echo running > "$root/unitsub"
refuse 4 "os-done while it runs" - os-done
os_fresh
echo active > "$root/unitstate"
echo exited > "$root/unitsub"
mkdir -p "$root/home/root/.homecloud/os"
cp "$image" "$root/home/root/.homecloud/os/image.swu"
printf 'line %s\n' $(seq 1 25) > "$root/unitlog"
printf 'with a tab\there and \001 a control\n' >> "$root/unitlog"
echo 1 > "$root/sys/devices/platform/lpgpr/swu_status"
case_os "os-done after an install that ended well" - os-done
os_fresh
echo failed > "$root/unitstate"
echo 'Image invalid or corrupted' > "$root/unitlog"
case_os "os-done after an install that failed" - os-done
os_fresh
echo failed > "$root/unitstate"
printf 'Signature verification failed\nImage invalid or corrupted. Not installing ...\n' > "$root/unitlog"
case_os "os-done after the updater refused the image's signature" - os-done
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
echo failed > "$root/unitstate"
printf 'Signature verification failed\n' > "$root/unitlog"
refuse 4 "os-reboot after the updater refused the image's signature" - os-reboot 2 "3.28.0.2/$boot0"
os_fresh
echo failed > "$root/unitstate"
rm "$root/standby"
case_os "os-done: a slot that does not mount" - os-done
