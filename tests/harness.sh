#!/usr/bin/env bash
# The equivalence harness: runs rmfakecloud-rs's tablet/link.sh and rmlink on the same test folder and compares what
# each prints and its exit code, action by action. An action moves to rmlink only when this passes for it. The cases
# are in tests/cases/, one file each.
#
#   tests/harness.sh <link.sh> <rmlink built with --features harness>
#
# The script is the one tests/link.sh.pin names (commit and sha256), checked here before anything runs. It runs as
# rmfakecloud-rs's own tests run it: with the tablet's paths rewritten into the test folder and the stand-ins there
# first on PATH. CI runs this with BusyBox first on PATH too, as the tablet's shell and tools are BusyBox.
# shellcheck disable=SC2329,SC2034 # the helpers, $input and $before are the files' in tests/cases/
set -euo pipefail
cd "$(dirname "$0")/.."
link=$1
agent=$2
want=$(cut -d' ' -f2 tests/link.sh.pin)
have=$(sha256sum "$link" | cut -d' ' -f1)
[ "$have" = "$want" ] || { echo "harness: $link is not the pinned script ($have, pinned $want)"; exit 1; }
test_line=$("$agent" self-test)
grep -q ' harness$' <<< "$test_line" || { echo "harness: $agent is not a harness build"; exit 1; }

now=1800000000
failed=0
root=
# what each side printed, kept out of the test folder
work=$(mktemp -d)
# a case may set these after `fresh`: the action's input, and a function run before each side for an action whose
# run changes what it reads
input=
before=

# a fresh test folder: the stand-ins and the script with its paths rewritten into it.
# - date (the clock) and journalctl (the starts it lists, from the file journal: one time in seconds a line);
# - systemctl: every call written to $root/calls; it answers what a case set with `answer`, else as the guards meet
#   it: the interface failed while $root/sd/failed is there (made by a stop while $root/sd/crash-on-stop is),
#   inactive while $root/sd/inactive is, restarted $root/sd/nrestarts times, the masks refused while $root/sd/nomask
#   is there, and anything else done;
# - pidof (the interface's process, while $root/sd/pid names one), uname (aarch64 unless the file uname says
#   otherwise), ip (the file ip) and df (a fixed room: the runner's own changes between the two runs).
# BusyBox's shell runs its own applets before any on PATH, so the script's calls of date, pidof, uname, ip and df are
# rewritten to name the stand-ins. The tablet's files in /etc and /usr that the cases give are rewritten by name,
# so the script's list of what it keeps back (/etc/shadow, /etc/dropbear/ and others) stays as written, and so are
# the boot partitions. The last rule undoes /sys/'s
# rewrite inside "/proc/sys/: the script reads its boot id from the test folder.
fresh() {
    [ -z "$root" ] || rm -rf "$root"
    root=$(mktemp -d)
    mkdir -p "$root/bin" "$root/run" "$root/home/root" "$root/sys/class/power_supply" "$root/proc/sys/kernel/random" \
        "$root/sd" "$root/systemd" "$root/etc/systemd/system" "$root/usr/sbin" "$root/usr/bin" "$root/dev"
    echo 0f1e2d3c-aaaa-bbbb-cccc-0123456789ab > "$root/proc/sys/kernel/random/boot_id"
    : > "$root/journal"
    input=
    before=
    # shellcheck disable=SC2016 # the stand-in's own $1 and $@
    printf '#!/bin/sh\nif [ "$1" = +%%s ]; then echo %s; else exec busybox date "$@"; fi\n' "$now" > "$root/bin/date"
    cat > "$root/bin/journalctl" <<STAND
#!/bin/sh
case " \$* " in
    *" short-unix "*) while read -r t; do echo "\$t.000000 tablet systemd[1]: Started xochitl.service"; done < "$root/journal" ;;
    *) while read -r t; do echo "Started xochitl.service"; done < "$root/journal" ;;
esac
STAND
    cat > "$root/bin/systemctl" <<STAND
#!/bin/sh
echo "systemctl \$*" >> "$root/calls"
k=\$(printf '%s' "\$*" | tr ' /' '__')
if [ -f "$root/systemd/\$k.code" ]; then
    cat "$root/systemd/\$k"
    exit "\$(cat "$root/systemd/\$k.code")"
fi
case "\$1" in
    is-failed) [ -f "$root/sd/failed" ] ;;
    is-active) [ ! -f "$root/sd/inactive" ] ;;
    show) cat "$root/sd/nrestarts" 2>/dev/null || echo 0 ;;
    mask) [ ! -f "$root/sd/nomask" ] ;;
    stop) [ ! -f "$root/sd/crash-on-stop" ] || : > "$root/sd/failed" ;;
    reset-failed) rm -f "$root/sd/failed" ;;
esac
STAND
    printf '#!/bin/sh\n[ -f "%s/sd/pid" ] && cat "%s/sd/pid"\n' "$root" "$root" > "$root/bin/pidof"
    printf '#!/bin/sh\ncat "%s/uname" 2>/dev/null || echo aarch64\n' "$root" > "$root/bin/uname"
    printf '#!/bin/sh\ncat "%s/ip" 2>/dev/null\nexit 0\n' "$root" > "$root/bin/ip"
    # the room on the file system, fixed: the runner's own changes between the two runs
    cat > "$root/bin/df" <<'STAND'
#!/bin/sh
echo "Filesystem 1024-blocks Used Available Capacity Mounted on"
echo "/dev/test 100000000 40000000 60000000 40% /"
STAND
    chmod +x "$root/bin/"*
    sed -e "1a PATH=\"$root/bin:\$PATH\"" -e "s#date +%s#$root/bin/date +%s#g" -e "s#pidof xochitl#$root/bin/pidof xochitl#g" \
        -e "s#uname -m#$root/bin/uname -m#g" -e "s#ip -4 -o addr#$root/bin/ip -4 -o addr#g" -e "s#df -kP#$root/bin/df -kP#g" \
        -e "s#/etc/os-release#$root/etc/os-release#g" -e "s#/etc/hwrevision#$root/etc/hwrevision#g" \
        -e "s#/etc/systemd/system#$root/etc/systemd/system#g" -e "s#/etc/vellum/#$root/etc/vellum/#g" \
        -e "s#/usr/sbin/rootdev#$root/usr/sbin/rootdev#g" -e "s#/usr/sbin/swupdate-from-image-file#$root/usr/sbin/swupdate-from-image-file#g" \
        -e "s#/usr/share/remarkable/templates#$root/usr/share/remarkable/templates#g" -e "s#/usr/bin/xochitl#$root/usr/bin/xochitl#g" \
        -e "s#/dev/mmcblk0boot#$root/dev/mmcblk0boot#g" -e "s#/home/root/#$root/home/root/#g" -e "s#/sys/#$root/sys/#g" \
        -e "s#/run/homecloud#$root/run/homecloud#g" -e "s#\"/proc/#\"$root/proc/#g" \
        -e "s#\"$root/proc$root/sys/#\"$root/proc/sys/#g" "$link" > "$root/link.sh"
}
# xovi, whose start writes to $root/calls and runs the interface with it loaded (pid 4242)
with_xovi() {
    mkdir -p "$root/home/root/xovi" "$root/proc/4242"
    printf '#!/bin/sh\necho xovi start >> "%s/calls"\n' "$root" > "$root/home/root/xovi/start"
    chmod +x "$root/home/root/xovi/start"
    echo 4242 > "$root/sd/pid"
    echo "7f00 r-xp /home/root/xovi/xovi.so" > "$root/proc/4242/maps"
}
# what a run left: the calls that change systemd, and the link's files in /run
left() {
    grep -E '^(systemctl (mask|unmask|stop|start|reset-failed)|xovi start)' "$root/calls" 2>/dev/null || true
    for f in starts guard stopped lock; do [ ! -e "$root/run/homecloud-link.$f" ] || echo "$f: $(cat "$root/run/homecloud-link.$f")"; done
}
# runs a command; with $CUT set (a signal's name), sends that signal, once the masks are up and a second later, to
# the run that put them up (the first word of the masks' owner: link.sh's own process, or rmlink's), as a dropped
# link or the script's end_agent does; then waits for the command
cut_off() {
    if [ -z "${CUT:-}" ]; then
        "$@"
        return
    fi
    local pid i=0 c=0
    "$@" &
    pid=$!
    while [ ! -s "$root/run/homecloud-link.guard" ] && [ "$i" -lt 100 ]; do sleep 0.1; i=$((i + 1)); done
    sleep 1
    kill "-$CUT" "$(cut -d' ' -f1 "$root/run/homecloud-link.guard")" 2>/dev/null || true
    wait "$pid" || c=$?
    return "$c"
}
# rmlink alone, run by a stand-in for the script that holds the lock (as in same_held), its output closed with
# HARNESS_CLOSED=1; sets $agent_code and prints what it said
agent_held() {
    local c=0 out
    # the stand-in: writes a lock naming itself, runs rmlink as its child, lets the lock go
    # shellcheck disable=SC2016 # the stand-in's own $$ and $@
    local held='echo "$$ $(cat "$RMLINK_TEST_ROOT/proc/sys/kernel/random/boot_id") $(sed "s/.*) //" /proc/$$/stat | cut -d" " -f20)" \
            > "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        "$@"
        c=$?
        rm -f "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        exit "$c"'
    export RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now"
    if [ "${HARNESS_CLOSED:-}" = 1 ]; then
        # the reader of its output is gone before it starts
        {
            sleep 1
            PATH="$root/bin:$PATH" sh -c "$held" rmlink "$agent" "$@" 2>"$root/said" || c=$?
            echo "$c" > "$root/code"
        } | true
        out=$(cat "$root/said")
        c=$(cat "$root/code")
    else
        out=$(PATH="$root/bin:$PATH" sh -c "$held" rmlink "$agent" "$@" 2>&1) || c=$?
    fi
    unset RMLINK_TEST_ROOT RMLINK_TEST_NOW
    agent_code=$c
    echo "$out"
}
# a check of what a run left, by name: passes when the two texts are the same
left_is() { # name, the text left() must give
    local have
    have=$(left)
    if [ "$have" = "$2" ]; then
        echo "same: $1"
    else
        echo "DIFFERENT: $1"
        while read -r l; do echo "    want: $l"; done <<< "$2"
        while read -r l; do echo "    have: $l"; done <<< "$have"
        failed=1
    fi
}
# an action that takes the lock: link.sh takes it itself; rmlink is run by a stand-in for the script that has taken
# it (the lock names that shell, as link.sh's own does). Each runs on its own copy of the same test folder, and what
# each left must be the same too.
same_held() { # name, action words...
    local name=$1 shell_out agent_out shell_code=0 agent_code=0 shell_left agent_left
    shift
    rm -rf "$root.copy"
    cp -a "$root" "$root.copy"
    shell_out=$(SSH_ORIGINAL_COMMAND="$*" cut_off sh "$root/link.sh" rmfakecloud-link-test 2>&1) || shell_code=$?
    shell_left=$(left)
    rm -rf "$root"
    mv "$root.copy" "$root"
    # shellcheck disable=SC2016 # the stand-in's own $$ and $@
    agent_out=$(RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" cut_off sh -c '
        echo "$$ $(cat "$RMLINK_TEST_ROOT/proc/sys/kernel/random/boot_id") $(sed "s/.*) //" /proc/$$/stat | cut -d" " -f20)" \
            > "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        "$@"
        c=$?
        rm -f "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        exit $c' rmlink "$agent" "$@" 2>&1) || agent_code=$?
    agent_left=$(left)
    if [ "$shell_out" = "$agent_out" ] && [ "$shell_code" = "$agent_code" ] && [ "$shell_left" = "$agent_left" ]; then
        echo "same: $name: $agent_out"
    else
        echo "DIFFERENT: $name"
        echo "  link.sh ($shell_code): $shell_out"
        while read -r l; do echo "    $l"; done <<< "$shell_left"
        echo "  rmlink  ($agent_code): $agent_out"
        while read -r l; do echo "    $l"; done <<< "$agent_left"
        failed=1
    fi
}
supply() { # name, then file=value pairs
    local d="$root/sys/class/power_supply/$1"
    shift
    mkdir -p "$d"
    for kv in "$@"; do echo "${kv#*=}" > "$d/${kv%%=*}"; done
}
answer() { # systemctl's words, what it prints (nothing when empty), its exit code
    local k
    k=$(printf '%s' "$1" | tr ' /' '__')
    if [ -n "$2" ]; then printf '%s\n' "$2" > "$root/systemd/$k"; else : > "$root/systemd/$k"; fi
    echo "$3" > "$root/systemd/$k.code"
}
put() { # a file on the tablet, its folders made, with the text given (printf's format)
    mkdir -p "$(dirname "$root$1")"
    # shellcheck disable=SC2059 # the text is the format, as the cases write it
    printf -- "$2" > "$root$1"
}
program() { # a program on the tablet: its path and the body of its script
    mkdir -p "$(dirname "$root$1")"
    printf '#!/bin/sh\n%s\n' "$2" > "$root$1"
    chmod +x "$root$1"
}
# Each side's output and exit code must be the same byte for byte, and so must its errors, except the shell's own
# diagnostics ("<script>: line N: ..."): BusyBox's shell says "can't open" for a `<FILE 2>/dev/null` whose file is
# missing, as it opens the input before it sends errors away, which is the shell's and not the link's.
same() { # name, action words...
    local name=$1 shell_code=0 agent_code=0 first more side
    shift
    printf '%s' "$input" > "$work/input"
    [ -z "$before" ] || "$before"
    SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test < "$work/input" > "$work/shell" 2> "$work/shell.err" ||
        shell_code=$?
    [ -z "$before" ] || "$before"
    RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" "$agent" "$@" < "$work/input" > "$work/agent" \
        2> "$work/agent.err" || agent_code=$?
    grep -v "^$root/link.sh: line [0-9]*: " "$work/shell.err" > "$work/shell.said" || true
    cp "$work/agent.err" "$work/agent.said"
    for side in shell agent; do cat "$work/$side.said" >> "$work/$side"; done
    if cmp -s "$work/shell" "$work/agent" && [ "$shell_code" = "$agent_code" ]; then
        first=$(head -n 1 "$work/agent" | cut -b1-200 | tr -c ' -~' '.')
        more=$(($(wc -l < "$work/agent") - 1))
        [ "$more" -le 0 ] || first="$first (and $more lines more)"
        echo "same: $name ($agent_code): $first"
    else
        echo "DIFFERENT: $name"
        echo "  link.sh exit $shell_code, rmlink exit $agent_code; link.sh's output (<) against rmlink's (>):"
        diff "$work/shell" "$work/agent" | head -n 30 | tr -c ' -~\n' '.' || true
        echo "  the test folder's /run:"
        find "$root/run" -mindepth 1 | sed "s|^$root|    |"
        for f in "$root"/run/homecloud-link.*; do [ ! -f "$f" ] || echo "    ${f##*/}: $(head -c 200 "$f")"; done
        failed=1
    fi
}

# the cases, one file each in tests/cases/, named <slice>-<what>.sh, run in name order: a slice adds its own files
# and edits no other. Each starts from `fresh` and may use supply, answer, put, program, same, $input, $before,
# $root and $now.
for case in tests/cases/*.sh; do
    # shellcheck source=/dev/null
    . "$case"
done

# a closed output (the server gone): the program ends with exit code 1 and says nothing, never a panic. The reader
# of the pipe is gone before the program starts.
{
    sleep 1
    c=0
    RMLINK_TEST_ROOT="$root" "$agent" facts 2>"$root/said" || c=$?
    echo "$c" >"$root/code"
} | true
code=$(cat "$root/code")
said=$(cat "$root/said")
if [ "$code" = 1 ] && [ -z "$said" ]; then
    echo "same: a closed output ends it quietly with 1"
else
    echo "DIFFERENT: a closed output: exit $code, said: $said"
    failed=1
fi

rm -rf "$root" "$work"
exit "$failed"
