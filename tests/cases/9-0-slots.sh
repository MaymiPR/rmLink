# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; the helpers are 9-0-slots.sh's
# Sourced by tests/harness.sh: slice 9's helpers for its cases, which come after it.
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
# rmlink runs as the cases of the safety core run it: under a stand-in for the script that has taken the lock (a lock
# naming that shell, which runs rmlink as its child), as every OS action takes the lock.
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
    # (fresh rewrites os-release, hwrevision, rootdev, the stock updater, the boot partitions and df already; its
    # os-release rule also reaches the mounted slot's "$at/etc/os-release", which is put back here)
    sed -i -e "s#\\\$at$root/etc/os-release#\\\$at/etc/os-release#g" -e "s#/usr/lib/swupdate/#$root/usr/lib/swupdate/#g" \
        -e "s#e2fsck -fn#$root/bin/e2fsck -fn#g" -e "s#mount -o ro,noload#$root/bin/mount -o ro,noload#g" \
        -e "s#umount \"#$root/bin/umount \"#g" -e "s#command -v fuser#command -v $root/bin/fuser#g" \
        -e "s#! fuser #! $root/bin/fuser #g" -e "s#mmc bootpart#$root/bin/mmc bootpart#g" \
        -e "s#systemd-run #$root/bin/systemd-run #g" -e "s#systemctl #$root/bin/systemctl #g" \
        -e "s#journalctl #$root/bin/journalctl #g" "$root/link.sh"
}

# the sha256 of a boot partition's first MiB, as the script's bootsum reads it
bootsum_of() { dd if="$root/dev/mmcblk0boot$1" bs=65536 count=16 2>/dev/null | sha256sum | cut -d' ' -f1; }

# what a run left: every file and folder under the test folder with its mode and, for a file, its sha256; the lock
# and the guard's owner by name only, as they hold a process id
left_behind() {
    (cd "$root" && find . -path ./log -prune -o -path ./said -prune -o -path ./calls -prune -o -print | LC_ALL=C sort | while IFS= read -r f; do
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
    a_out=$(RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" sh -c "$os_held" rmlink "$agent" "$@" < "$input" 2>&1) || a_code=$?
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


# the stand-in for the script that has taken the lock, as the harness's same_held: a lock naming itself, rmlink as its
# child, the lock let go after it
# shellcheck disable=SC2016 # the stand-in's own $$ and $@
os_held='echo "$$ $(cat "$RMLINK_TEST_ROOT/proc/sys/kernel/random/boot_id") $(sed "s/.*) //" /proc/$$/stat | cut -d" " -f20)" > "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
"$@"
c=$?
rm -f "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
exit "$c"'

# a link dropped while the image arrives: the run is ended (TERM, as the link's script ends rmlink), and the part that
# arrived is removed; nothing reached the updater
os_cut_off() { # name, words...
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
    { head -c 100000 "$image"; sleep 5; } | RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" sh -c "$os_held" rmlink "$agent" "$@" >/dev/null 2>&1 &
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
    RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" sh -c "$os_held" rmlink "$agent" "$@" < "$input" > "$root.out" 2>&1 &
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

# the boot partitions' sums as the stand-ins make them, for what the server saw of a slot
os_fresh
boot0=$(bootsum_of 0)
boot1=$(bootsum_of 1)
