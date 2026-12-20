#!/usr/bin/env bash
# The equivalence harness: runs rmfakecloud-rs's tablet/link.sh and rmlink on the same test folder and compares what
# each prints and its exit code, action by action. An action moves to rmlink only when this passes for it.
#
#   tests/harness.sh <link.sh> <rmlink built with --features harness>
#
# The script is the one tests/link.sh.pin names (commit and sha256), checked here before anything runs. It runs as
# rmfakecloud-rs's own tests run it: with the tablet's paths rewritten into the test folder and the stand-ins there
# first on PATH. CI runs this with BusyBox first on PATH too, as the tablet's shell and tools are BusyBox.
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

# a fresh test folder: the stand-ins for date (the clock), df and journalctl (the starts it lists, from the file
# journal: one time in seconds a line), and the script with its paths rewritten into it. BusyBox's shell runs its own
# date before any on PATH, so the script's `date +%s` is rewritten to name the stand-in.
fresh() {
    [ -z "$root" ] || rm -rf "$root"
    root=$(mktemp -d)
    mkdir -p "$root/bin" "$root/run" "$root/home/root" "$root/sys/class/power_supply" "$root/proc/sys/kernel/random"
    echo 0f1e2d3c-aaaa-bbbb-cccc-0123456789ab > "$root/proc/sys/kernel/random/boot_id"
    : > "$root/journal"
    # shellcheck disable=SC2016 # the stand-in's own $1 and $@
    printf '#!/bin/sh\nif [ "$1" = +%%s ]; then echo %s; else exec busybox date "$@"; fi\n' "$now" > "$root/bin/date"
    # rmlink runs its tools from the test folder's bin only: df is BusyBox's own there, as the shell's is
    # shellcheck disable=SC2016 # the stand-in's own $@
    printf '#!/bin/sh\nexec busybox df "$@"\n' > "$root/bin/df"
    cat > "$root/bin/journalctl" <<STAND
#!/bin/sh
case " \$* " in
    *" short-unix "*) while read -r t; do echo "\$t.000000 tablet systemd[1]: Started xochitl.service"; done < "$root/journal" ;;
    *) while read -r t; do echo "Started xochitl.service"; done < "$root/journal" ;;
esac
STAND
    chmod +x "$root/bin/date" "$root/bin/df" "$root/bin/journalctl"
    sed -e "1a PATH=\"$root/bin:\$PATH\"" -e "s#date +%s#$root/bin/date +%s#g" -e "s#/home/root/#$root/home/root/#g" -e "s#/sys/#$root/sys/#g" \
        -e "s#/run/homecloud#$root/run/homecloud#g" -e "s#\"/proc/#\"$root/proc/#g" "$link" > "$root/link.sh"
}
supply() { # name, then file=value pairs
    local d="$root/sys/class/power_supply/$1"
    shift
    mkdir -p "$d"
    for kv in "$@"; do echo "${kv#*=}" > "$d/${kv%%=*}"; done
}
same() { # name, action words...
    local name=$1 shell_out agent_out shell_code=0 agent_code=0
    shift
    shell_out=$(SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test 2>&1) || shell_code=$?
    agent_out=$(RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" "$agent" "$@" 2>&1) || agent_code=$?
    if [ "$shell_out" = "$agent_out" ] && [ "$shell_code" = "$agent_code" ]; then
        echo "same: $name: $agent_out"
    else
        echo "DIFFERENT: $name"
        echo "  link.sh ($shell_code): $shell_out"
        echo "  rmlink  ($agent_code): $agent_out"
        failed=1
    fi
}

fresh
same "facts with nothing" facts

fresh
supply a-marker type=Battery scope=Device capacity=12
supply battery type=Battery capacity=80 status=Discharging
supply charger type=USB_PD online=0
printf '%s\n' $((now - 900)) $((now - 300)) $((now - 100)) > "$root/run/homecloud-link.starts"
same "facts: battery, two recent starts of the link's own" facts

fresh
supply battery type=Battery capacity=15 status=Discharging
supply usb type=USB online=1
echo $((now - 50)) > "$root/run/homecloud-link.starts"
printf '%s\n' $((now - 590)) $((now - 200)) $((now - 50)) > "$root/journal"
same "facts: charging, three starts in the journal" facts

fresh
supply battery type=Battery capacity=55 status=Full
printf '%s\n' $((now - 650)) $((now - 640)) > "$root/journal"
same "facts: two starts that already left the window" facts

fresh
supply mains type=Mains online=1
printf '%s\n' abc '' "$((now - 20)).5" $((now - 30)) > "$root/run/homecloud-link.starts"
same "facts: notes with a word, an empty line and a fraction; no battery" facts

fresh
# shellcheck disable=SC2016 # a dollar sign the link refuses
same "a word that is not the link's" 'fa$cts'
same "an action that is not the link's" nothing-here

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

# the OS actions, on fake slot tools and a fake power supply
# shellcheck source=tests/harness_os.sh
. tests/harness_os.sh

rm -rf "$root"
exit "$failed"
