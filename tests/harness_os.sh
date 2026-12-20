# shellcheck shell=bash
# shellcheck disable=SC2154,SC2034 # root, now, agent and failed are tests/harness.sh's, which sources this file
# The OS actions (slice 9): os-check, os-install, os-done, os-switch and os-reboot, on fake slot tools and a fake power
# supply. Sourced by tests/harness.sh, which has fresh, supply, $root, $now, $link, $agent and $failed.
#
# Nothing here ever runs a real slot tool. Every tool that reads or changes the slots, the boot partitions, systemd or
# the mounts is a stand-in under $root/bin that notes its call in $root/log: rootdev, swupdate-from-image-file,
# e2fsck, mount, umount, fuser, mmc, systemctl, systemd-run, journalctl and df. The shell copy names each of them by
# its path in the test folder, because a BusyBox built with its tools preferred would otherwise run its own mount,
# umount, fuser and df before any on PATH. A harness build of rmlink runs tools from $root/bin only, never from PATH.
# The tools both sides use only to read test files (dd, sha256sum, hexdump, sed, tr) are BusyBox's own here.
#
# For each case the test folder is copied first; the shell runs, then the folder is put back and rmlink runs. The two
# must print the same lines with the same exit code, call the same tools with the same words in the same order, and
# leave the same files behind. The lock and the crash guard's owner hold a process id, so of those only whether they
# are there is compared.

# the Paper Pro Move as the stand-ins describe it: 3.29.1.0 running from slot 3, slot 2 holding 3.28.0.2, both boot
# partitions with an i.MX 9 container header, the charger out and the battery at 80%
os_fresh() {
    fresh
    mkdir -p "$root/usr/sbin" "$root/etc/systemd/system" "$root/dev" "$root/usr/lib/swupdate/conf.d" \
        "$root/sys/devices/platform/lpgpr" "$root/home/root/.homecloud"
    local log="$root/log" s
    stand() { # name, body
        printf '#!/bin/sh\n%s\n' "$2" > "$root/$1"
        chmod +x "$root/$1"
    }
    stand usr/sbin/rootdev "echo \"rootdev \$*\" >> \"$log\"; case \"\$1\" in --active) cat \"$root/active\" ;; --next-boot) cat \"$root/next\" ;; esac"
    stand usr/sbin/swupdate-from-image-file "echo \"swupdate \$*\" >> \"$log\""
    # a df that puts a long device name on a line of its own, as BusyBox does without -P: the room is read anyway
    stand bin/df "echo \"df \$*\" >> \"$log\"; echo 'Filesystem           1K-blocks      Used Available Use% Mounted on'; echo /dev/mapper/home-of-the-tablet; echo \"                      30000000   1000000 \$(cat \"$root/free\") 4% /home\""
    stand bin/e2fsck "echo \"e2fsck \$*\" >> \"$log\"; [ -f \"$root/slow-e2fsck\" ] && sleep 3; exit \$(cat \"$root/fsck\")"
    stand bin/mount "echo \"mount \$*\" >> \"$log\"; [ -f \"$root/standby\" ] || exit 32; mkdir -p \"\$4/etc\"; echo \"IMG_VERSION=\\\"\$(cat \"$root/standby\")\\\"\" > \"\$4/etc/os-release\""
    stand bin/umount "echo \"umount \$*\" >> \"$log\"; rm -rf \"\$1/etc\""
    stand bin/fuser "echo \"fuser \$*\" >> \"$log\"; [ -f \"$root/held\" ]"
    stand bin/mmc "echo \"mmc \$*\" >> \"$log\"; [ -f \"$root/slow-mmc\" ] && sleep 3; [ -f \"$root/mmcfail\" ] && exit 1; case \"\$3\" in 1) echo /dev/mmcblk0p2 ;; 2) echo /dev/mmcblk0p3 ;; esac > \"$root/next\""
    stand bin/systemd-run "echo \"systemd-run \$*\" >> \"$log\"; [ -f \"$root/slow-systemd-run\" ] && sleep 3; [ -f \"$root/runfail\" ] && exit 1; echo active > \"$root/unitstate\"; echo running > \"$root/unitsub\""
    stand bin/systemctl "case \"\$1 \$3\" in
    'show ActiveState') cat \"$root/unitstate\" 2>/dev/null || echo inactive ;;
    'show SubState') cat \"$root/unitsub\" 2>/dev/null ;;
    'show InvocationID') echo abc ;;
    *) echo \"systemctl \$*\" >> \"$log\"
       [ \"\$1\" = stop ] && rm -f \"$root/unitstate\" \"$root/unitsub\"
       [ \"\$1 \$2\" = 'mask --runtime' ] && [ -f \"$root/maskfail\" ] && exit 1
       [ \"\$1\" = reboot ] && [ -f \"$root/slow-reboot\" ] && sleep 3
       [ \"\$1\" = reboot ] && [ -f \"$root/rebootfail\" ] && exit 1
       true ;;
esac"
    # the journal: the interface's starts for facts, and the install unit's lines for os-done
    stand bin/journalctl "case \" \$* \" in
    *_SYSTEMD_INVOCATION_ID=*) echo \"journalctl \$*\" >> \"$log\"; cat \"$root/unitlog\" 2>/dev/null ;;
    *\" short-unix \"*) while read -r t; do echo \"\$t.000000 tablet systemd[1]: Started xochitl.service\"; done < \"$root/journal\" ;;
    *) while read -r t; do echo 'Started xochitl.service'; done < \"$root/journal\" ;;
esac"
    echo 'IMG_VERSION="3.29.1.0"' > "$root/etc/os-release"
    echo 'chiappa 1.0' > "$root/etc/hwrevision"
    echo /dev/mmcblk0p3 > "$root/active"
    echo /dev/mmcblk0p3 > "$root/next"
    echo 0 > "$root/sys/devices/platform/lpgpr/swu_status"
    echo 0 > "$root/fsck"
    echo 3.28.0.2 > "$root/standby"
    echo 9999999 > "$root/free"
    : > "$root/proc/mounts"
    echo 'not empty' > "$root/etc/swupdate.pem"
    echo "SWUPDATE_ARGS=\"-v -k $root/etc/swupdate.pem\"" > "$root/usr/lib/swupdate/conf.d/09-swupdate-args"
    # the two boot partitions, each with an i.MX 9 container header at its start, as read on a Move; they differ
    for s in 0 1; do
        head -c 65536 /dev/zero > "$root/dev/mmcblk0boot$s"
        printf '\000\040\002\207' | dd of="$root/dev/mmcblk0boot$s" conv=notrunc 2>/dev/null
    done
    printf '\001' | dd of="$root/dev/mmcblk0boot0" bs=1 seek=100 conv=notrunc 2>/dev/null
    supply battery type=Battery capacity=80 status=Discharging
    supply charger type=USB online=0
    # every slot tool by its path in the test folder, so no BusyBox tool of the same name runs in its place
    sed -i -e "s#/usr/sbin/#$root/usr/sbin/#g" -e "s#/usr/lib/swupdate/#$root/usr/lib/swupdate/#g" \
        -e "s# /etc/os-release# $root/etc/os-release#g" -e "s#/etc/hwrevision#$root/etc/hwrevision#g" \
        -e "s#/etc/systemd/system#$root/etc/systemd/system#g" -e "s#/dev/mmcblk0boot#$root/dev/mmcblk0boot#g" \
        -e "s#e2fsck -fn#$root/bin/e2fsck -fn#g" -e "s#mount -o ro,noload#$root/bin/mount -o ro,noload#g" \
        -e "s#umount \"#$root/bin/umount \"#g" -e "s#command -v fuser#command -v $root/bin/fuser#g" \
        -e "s#! fuser #! $root/bin/fuser #g" -e "s#df -kP#$root/bin/df -kP#g" -e "s#mmc bootpart#$root/bin/mmc bootpart#g" \
        -e "s#systemd-run #$root/bin/systemd-run #g" -e "s#systemctl #$root/bin/systemctl #g" \
        -e "s#journalctl #$root/bin/journalctl #g" "$root/link.sh"
}

# the sha256 of a boot partition's first MiB, as the script's bootsum reads it
bootsum_of() { dd if="$root/dev/mmcblk0boot$1" bs=65536 count=16 2>/dev/null | sha256sum | cut -d' ' -f1; }

# what a run left: every file and folder under the test folder with its mode and, for a file, its sha256; the lock
# and the guard's owner by name only, as they hold a process id
left_behind() {
    (cd "$root" && find . -path ./log -prune -o -path ./said -prune -o -print | LC_ALL=C sort | while IFS= read -r f; do
        case $f in
            ./run/homecloud-link.lock | ./run/homecloud-link.guard) echo "$f" ;;
            *) if [ -f "$f" ]; then echo "$f $(stat -c %a "$f") $(sha256sum < "$f" | cut -c1-16)"; else echo "$f $(stat -c %a "$f")"; fi ;;
        esac
    done)
}

# one case: its name, the file its input comes from (- for none), then the action's words
same_os() {
    local name=$1 input=$2 base="$root.base" s_out s_code=0 s_log s_left a_out a_code=0 a_log a_left
    shift 2
    [ "$input" != - ] || input=/dev/null
    rm -rf "$base"
    cp -a "$root" "$base"
    : > "$root/log"
    s_out=$(SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test < "$input" 2>&1) || s_code=$?
    s_log=$(sed "s#$root##g" "$root/log")
    s_left=$(left_behind)
    rm -rf "$root"
    mv "$base" "$root"
    : > "$root/log"
    a_out=$(RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" "$agent" "$@" < "$input" 2>&1) || a_code=$?
    a_log=$(sed "s#$root##g" "$root/log")
    a_left=$(left_behind)
    if [ "$s_out" = "$a_out" ] && [ "$s_code" = "$a_code" ] && [ "$s_log" = "$a_log" ] && [ "$s_left" = "$a_left" ]; then
        echo "same: $name: ($a_code) $a_out"
    else
        echo "DIFFERENT: $name"
        [ "$s_out" = "$a_out" ] && [ "$s_code" = "$a_code" ] || printf '  link.sh (%s): %s\n  rmlink  (%s): %s\n' "$s_code" "$s_out" "$a_code" "$a_out"
        [ "$s_log" = "$a_log" ] || { echo "  link.sh ran:"; printf '%s\n' "$s_log" | sed 's/^/    /'; echo "  rmlink ran:"; printf '%s\n' "$a_log" | sed 's/^/    /'; }
        [ "$s_left" = "$a_left" ] || diff <(echo "$s_left") <(echo "$a_left") | sed 's/^/  left: /'
        failed=1
    fi
}

# the image an install receives: some bytes, their size and sha256
image=$(mktemp)
head -c 200000 /dev/urandom > "$image"
size=$(stat -c %s "$image")
sum=$(sha256sum "$image" | cut -d' ' -f1)
short=$(mktemp)
head -c 100000 "$image" > "$short"
longer=$(mktemp)
cat "$image" "$image" > "$longer"

# runs a case and keeps its line for refuses
case_os() { last_line=$(same_os "$@"); echo "$last_line"; case $last_line in DIFFERENT*) failed=1 ;; esac; }
refuse() { # code, name, input, words...
    local code=$1 name=$2
    shift
    case_os "$@"
    case $last_line in
        "same: $name: ($code)"*) ;;
        same*) echo "DIFFERENT: $name: both exit with another code than $code"; failed=1 ;;
    esac
    if grep -Eq '^(mmc |systemd-run |systemctl (reboot|mask))' "$root/log"; then
        echo "DIFFERENT: $name: a refusal changed the slots or restarted"
        failed=1
    fi
}

# the words, checked before anything is looked at
os_fresh
refuse 2 "os-check without a slot" - os-check
refuse 2 "os-check of slot 4" - os-check 4
refuse 2 "os-check with two words" - os-check 2 3
refuse 2 "os-done with a word" - os-done now
refuse 2 "os-install without words" - os-install
refuse 2 "os-install with a size only" - os-install 12
refuse 2 "os-install with a short sum" - os-install 12 abc
refuse 2 "os-install with a sum in capitals" - os-install 12 "$(echo "$sum" | tr a-f A-F)"
refuse 2 "os-install with a size that is not a number" - os-install x "$sum"
refuse 2 "os-install with a size of 13 digits" - os-install 9999999999999 "$sum"
refuse 2 "os-switch without a slot" - os-switch
refuse 2 "os-switch of slot 1" - os-switch 1
refuse 2 "os-switch with a seen state of another form" - os-switch 2 x/y
refuse 2 "os-reboot without what was seen" - os-reboot 2
refuse 2 "os-reboot with a word" - os-reboot now 3.28.0.2/"$(bootsum_of 0)"
refuse 2 "os-reboot with a short sum" - os-reboot 2 3.28.0.2/abc
refuse 2 "os-reboot with capitals in its sum" - os-reboot 2 3.28.0.2/"$(bootsum_of 0 | tr a-f A-F)"

# a tablet the link does not know the slots of
os_fresh
rm "$root/usr/sbin/rootdev"
refuse 6 "no rootdev" - os-check 2
os_fresh
rm "$root/usr/sbin/swupdate-from-image-file"
refuse 6 "no stock updater" - os-done
os_fresh
echo /dev/mmcblk0p1 > "$root/active"
refuse 6 "running from a slot the link does not know" - os-check 2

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

# os-switch
boot0=$(bootsum_of 0)
boot1=$(bootsum_of 1)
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

# a link dropped while the image arrives: the run is ended (TERM, as the link's script ends rmlink), and the part that
# arrived is removed; nothing reached the updater
cut_off() { # name, words...
    local name=$1 base="$root.base" s_code=0 s_left a_code=0 a_left pid
    shift
    rm -rf "$base"
    cp -a "$root" "$base"
    : > "$root/log"
    { head -c 100000 "$image"; sleep 5; } | SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test >/dev/null 2>&1 &
    pid=$!
    sleep 2
    pkill -TERM -f "sh $root/link.sh" || true
    wait "$pid" || s_code=$?
    s_left=$(left_behind)
    rm -rf "$root"
    mv "$base" "$root"
    : > "$root/log"
    { head -c 100000 "$image"; sleep 5; } | RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" "$agent" "$@" >/dev/null 2>&1 &
    pid=$!
    sleep 2
    pkill -TERM -x rmlink || true
    wait "$pid" || a_code=$?
    a_left=$(left_behind)
    if [ "$s_left" = "$a_left" ] && ! grep -q '^systemd-run' "$root/log" && [ ! -e "$root/home/root/.homecloud/os/image.swu" ]; then
        echo "same: $name: nothing left of the image"
    else
        echo "DIFFERENT: $name (exit $s_code and $a_code)"
        diff <(echo "$s_left") <(echo "$a_left") | sed 's/^/  left: /'
        failed=1
    fi
}
os_fresh
cut_off "os-install cut off while the image arrives" os-install "$size" "$sum"

# a run ended (TERM) while a slot tool runs: the script's trap waits for the tool, then ends with 1, lifts the crash
# guard and removes the image; the same output, exit code, tools and files on both sides
cut_mid() { # name, the tool made slow, input, words...
    local name=$1 slow=$2 input=$3 base="$root.base" s_out s_code=0 s_log s_left a_out a_code=0 a_log a_left pid
    shift 3
    [ "$input" != - ] || input=/dev/null
    : > "$root/slow-$slow"
    rm -rf "$base"
    cp -a "$root" "$base"
    : > "$root/log"
    SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test < "$input" > "$root.out" 2>&1 &
    pid=$!
    sleep 1
    pkill -TERM -f "sh $root/link.sh" || true
    wait "$pid" || s_code=$?
    sleep 3
    s_out=$(cat "$root.out")
    s_log=$(sed "s#$root##g" "$root/log")
    s_left=$(left_behind)
    rm -rf "$root"
    mv "$base" "$root"
    : > "$root/log"
    RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" "$agent" "$@" < "$input" > "$root.out" 2>&1 &
    pid=$!
    sleep 1
    pkill -TERM -x rmlink || true
    wait "$pid" || a_code=$?
    sleep 3
    a_out=$(cat "$root.out")
    a_log=$(sed "s#$root##g" "$root/log")
    a_left=$(left_behind)
    rm -f "$root.out"
    if [ "$s_out" = "$a_out" ] && [ "$s_code" = "$a_code" ] && [ "$s_log" = "$a_log" ] && [ "$s_left" = "$a_left" ]; then
        echo "same: $name: ($a_code) $a_out"
    else
        echo "DIFFERENT: $name"
        printf '  link.sh (%s): %s\n  rmlink  (%s): %s\n' "$s_code" "$s_out" "$a_code" "$a_out"
        [ "$s_log" = "$a_log" ] || { echo "  link.sh ran:"; printf '%s\n' "$s_log" | sed 's/^/    /'; echo "  rmlink ran:"; printf '%s\n' "$a_log" | sed 's/^/    /'; }
        [ "$s_left" = "$a_left" ] || diff <(echo "$s_left") <(echo "$a_left") | sed 's/^/  left: /'
        failed=1
    fi
}
os_fresh
cut_mid "os-check cut off while e2fsck runs" e2fsck - os-check 2
os_fresh
cut_mid "os-install cut off while the updater's unit starts (the image removed; a quirk)" systemd-run "$image" os-install "$size" "$sum"
os_fresh
cut_mid "os-switch cut off while mmc runs (the switch made, no line said)" mmc - os-switch 2 "3.28.0.2/$boot0"
os_fresh
echo /dev/mmcblk0p2 > "$root/next"
cut_mid "os-reboot cut off while the restart is asked for (the crash guard lifted)" reboot - os-reboot 2 "3.28.0.2/$boot0"

rm -f "$image" "$short" "$longer"
