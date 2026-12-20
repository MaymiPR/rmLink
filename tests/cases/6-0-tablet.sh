# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and $failed are the harness's
# Sourced by tests/harness.sh: slice 6, the set-up its cases share; the cases are in the files 6-<action>.sh after it.
# Uses the harness's fresh, $root, $now and $agent.
#
# fresh6 is fresh with the interface and its guard in the test folder too: stand-ins for systemctl and pidof, a sleep
# that waits for nothing and a clock frozen at $now in every form, and the script's calls of them rewritten to name
# the stand-ins (BusyBox's shell runs its own date, sleep and pidof before any on PATH); /etc/systemd/system, where
# the crash guard looks for the units' own files, moves into the folder too.
#
# The interface's stand-in keeps its state in the folder's ui/: active (it runs), failed (its unit failed), nrestarts
# (systemd's restarts since its start), breaks (how many of the next starts fail), flaky (its restarts grow while it
# runs), crash-on-stop (it crashes on its way out), mask-fails (systemctl cannot mask), pause (its next is-active,
# or the next tool of xovi's, marks ready and waits 4 seconds: the point a cut-off case ends the run at). Every call
# of systemctl, and of xovi's stand-ins, is noted in calls, in order, and a start adds the time to the journal, as
# systemd's "Started" message does.
fresh6() {
    fresh
    # shellcheck disable=SC2016 # the stand-in's own $1 and $@
    printf '#!/bin/sh\nif [ "$1" = +%%s ]; then echo %s; else exec busybox date -d @%s "$@"; fi\n' "$now" "$now" > "$root/bin/date"
    mkdir -p "$root/ui" "$root/etc/systemd/system"
    : > "$root/calls"
    cat > "$root/bin/systemctl" <<STAND
#!/bin/sh
u="$root/ui"
echo "systemctl \$*" >> "$root/calls"
case "\$*" in
    "stop xochitl.service") rm -f "\$u/active"; [ ! -f "\$u/crash-on-stop" ] || : > "\$u/failed" ;;
    "start xochitl.service")
        echo "$now" >> "$root/journal"
        b=\$(cat "\$u/breaks" 2>/dev/null)
        if [ "\${b:-0}" -gt 0 ]; then
            echo \$((b - 1)) > "\$u/breaks"
            : > "\$u/failed"
            echo "Job for xochitl.service failed because the control process exited with error code." >&2
            exit 1
        fi
        : > "\$u/active"
        echo 0 > "\$u/nrestarts"
        mkdir -p "$root/proc/4242"
        if [ -n "\${XOVI_START:-}" ]; then echo "7f00 r-xp /home/root/xovi/xovi.so" > "$root/proc/4242/maps"; else echo "7f00 r-xp /usr/lib/libc.so" > "$root/proc/4242/maps"; fi
        ;;
    "reset-failed xochitl.service") rm -f "\$u/failed" ;;
    "is-failed --quiet xochitl.service") [ -f "\$u/failed" ] ;;
    "is-active --quiet xochitl.service")
        [ -f "\$u/active" ] || exit 3
        if [ -f "\$u/flaky" ]; then echo \$((\$(cat "\$u/nrestarts") + 1)) > "\$u/nrestarts"; fi
        if [ -f "\$u/pause" ]; then rm -f "\$u/pause"; : > "\$u/ready"; busybox sleep 4; fi
        ;;
    "show -p NRestarts --value xochitl.service") cat "\$u/nrestarts" 2>/dev/null || echo 0 ;;
    "mask --runtime "*) [ ! -f "\$u/mask-fails" ] || { echo "Failed to mask unit: Access denied" >&2; exit 1; } ;;
esac
STAND
    cat > "$root/bin/pidof" <<STAND
#!/bin/sh
[ "\$1" = xochitl ] && [ -f "$root/ui/active" ] && echo 4242
STAND
    printf '#!/bin/sh\n' > "$root/bin/sleep"
    chmod +x "$root/bin/systemctl" "$root/bin/pidof" "$root/bin/sleep"
    sed -i -e "s#date -u +#$root/bin/date -u +#g" -e "s#^\( *\)sleep 1\$#\1$root/bin/sleep 1#" \
        -e "s#\$(pidof xochitl)#\$($root/bin/pidof xochitl)#g" -e "s#/etc/systemd/system#$root/etc/systemd/system#g" \
        "$root/link.sh"
}

# What a run left in the test folder, one line a path: its kind and mode, and for a file the sum of its content with
# the folder's own path taken out (so the two folders compare), and "kept" when its time is the one the case set
# (a copy made with cp -p keeps it). The stand-ins and the script itself are left out.
effect() {
    (
        cd "$root" || exit 1
        find . \( -path ./bin -o -path ./link.sh -o -path ./said \) -prune -o -print | LC_ALL=C sort | while read -r p; do
            if [ -d "$p" ]; then
                echo "$p dir $(stat -c %a "$p")"
            else
                k=
                [ "$(stat -c %Y "$p")" != 1700000000 ] || k=" kept"
                echo "$p $(stat -c %a "$p") $(sed "s#$root##g" "$p" | sha256sum | cut -c1-16)$k"
            fi
        done
    )
}
# The same as `same`, for an action that writes: the case's set-up runs in two fresh folders, the script in one and
# rmlink in the other, each with the case's input (a file, else none), and what they print, their exit codes, what
# they leave on disk and the order of their calls to systemctl and xovi must all be the same. The folder's own path is
# taken out of what they print.
input=
same_effect() { # name, set-up function, action words...
    local name=$1 setup=$2 shell_out agent_out shell_code=0 agent_code=0 shell_root shell_disk shell_calls
    shift 2
    fresh6
    "$setup"
    shell_out=$(SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test 2>&1 < "${input:-/dev/null}") || shell_code=$?
    shell_out=$(printf '%s' "$shell_out" | sed "s#$root##g")
    shell_disk=$(effect)
    shell_calls=$(sed "s#$root##g" "$root/calls")
    shell_root=$root
    root=
    fresh6
    "$setup"
    agent_out=$(RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" "$agent" "$@" 2>&1 < "${input:-/dev/null}") ||
        agent_code=$?
    agent_out=$(printf '%s' "$agent_out" | sed "s#$root##g")
    if [ "$shell_out" = "$agent_out" ] && [ "$shell_code" = "$agent_code" ] && [ "$shell_disk" = "$(effect)" ] &&
        [ "$shell_calls" = "$(sed "s#$root##g" "$root/calls")" ]; then
        echo "same: $name: ($agent_code) $(printf '%s' "$agent_out" | tail -n 1)"
    else
        echo "DIFFERENT: $name"
        echo "  link.sh ($shell_code): $shell_out"
        echo "  rmlink  ($agent_code): $agent_out"
        diff <(echo "$shell_disk") <(effect) | sed 's/^/  disk /' || true
        diff <(echo "$shell_calls") <(sed "s#$root##g" "$root/calls") | sed 's/^/  calls /' || true
        failed=1
    fi
    chmod -R u+w "$shell_root" "$root"
    rm -rf "$shell_root"
    input=
}

# the tablet the cases start from, and their helpers
conf_text() {
    printf '%s\n' '[General]' 'devicetoken=CHANGE_ME' 'usertoken=CHANGE_ME' 'SleepTimeout=600' 'Language=en_US' '' \
        '[wifinetworks]' 'CHANGE_ME\ssid=CHANGE_ME'
}
tablet() {
    mkdir -p home/root/.config/remarkable home/root/xovi proc/4242
    conf_text > home/root/.config/remarkable/xochitl.conf
    cat > home/root/xovi/start <<STAND
#!/bin/sh
echo "xovi start" >> "$root/calls"
XOVI_START=1 systemctl start xochitl.service
STAND
    chmod +x home/root/xovi/start
    : > ui/active
    echo 0 > ui/nrestarts
    echo "7f00 r-xp /home/root/xovi/xovi.so" > proc/4242/maps
}
# a tool of xovi's: name, lines it prints, exit code; it says what it read from its input, and one line on its errors
tool() {
    cat > "home/root/xovi/$1" <<STAND
#!/bin/sh
echo "$1" >> "$root/calls"
if read -r line; then echo "read: \$line"; fi
echo "$1 starts" >&2
if [ -f "$root/ui/pause" ]; then rm -f "$root/ui/pause"; : > "$root/ui/ready"; busybox sleep 4; fi
i=1
while [ \$i -le $2 ]; do echo "$1 line \$i"; i=\$((i + 1)); done
exit $3
STAND
    chmod +x "home/root/xovi/$1"
}
# copies of xochitl.conf made before, in the link's backup folder: their names, oldest first
copies() {
    mkdir -p home/root/.homecloud/backup
    for c in "$@"; do conf_text | sed 's/^SleepTimeout=.*/SleepTimeout=300/' > "home/root/.homecloud/backup/xochitl.conf.$c"; done
}
stamp() { find . -path ./bin -prune -o ! -type l -exec touch -d @1700000000 {} +; }
case6() { # name, set-up, action words...
    local name=$1 setup=$2
    shift 2
    eval "set6() { cd \"\$root\" && $setup && stamp; }"
    same_effect "$name" set6_in "$@"
}
set6_in() { (set6); }
value() { printf '%s\n' "$1" > "$inputs/value"; input=$inputs/value; }
conf=home/root/.config/remarkable/xochitl.conf
