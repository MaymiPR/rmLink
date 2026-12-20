# shellcheck shell=bash disable=SC2154,SC2034 # $root, $agent and $failed are the harness's; $conf, case6 and the rest are 6-0-tablet.sh's
# Sourced by tests/harness.sh: slice 6, runs cut off. Uses 6-0-tablet.sh's set-up and helpers.
#
# A run is ended with a signal at the point the stand-ins mark ui/ready (pause): TERM as a dropped link ends it (the
# shell's trap, and rmlink's own handling, must leave the tablet as link.sh does), and KILL as a kill no trap sees
# (nothing cleans up: both leave the interface stopped and the masks on for the next run to clear, and xochitl.conf
# whole, never half written). Writes that fail, as on a full /home, are cases of 6-<action>.sh.

# one side's run, cut off: side (shell or agent), signal, action words; its exit code in $cut_code
cut_run() {
    local side=$1 sig=$2 pid i=0
    shift 2
    if [ "$side" = shell ]; then
        SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test > "$root/said" 2>&1 < /dev/null &
    else
        RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" "$agent" "$@" > "$root/said" 2>&1 < /dev/null &
    fi
    pid=$!
    while [ ! -f "$root/ui/ready" ] && [ $i -lt 30 ]; do
        sleep 1
        i=$((i + 1))
    done
    kill -s "$sig" "$pid" 2> /dev/null || true
    cut_code=0
    wait "$pid" || cut_code=$?
    # what the run started goes on: the stand-in's wait ends before the folder is read
    sleep 5
}
# the folder as `effect` lists it; after a KILL the files that name the run that held them (the lock, the masks'
# owner, the stopped marker) differ by their process id and are listed by name only, and the stopped marker, which
# link.sh at the pinned commit does not write, not at all
cut_effect() {
    if [ "$1" = KILL ]; then
        effect | sed -e 's#^\(\./run/homecloud-link\.[a-z.]*\) .*#\1#' | grep -v '^\./run/homecloud-link\.stopped$'
    else
        effect
    fi
}
same_cut() { # name, set-up, signal, action words...
    local name=$1 setup=$2 sig=$3 shell_out shell_code shell_disk shell_calls shell_root
    shift 3
    eval "set6() { cd \"\$root\" && $setup && stamp; }"
    fresh6
    set6_in
    cut_run shell "$sig" "$@"
    shell_code=$cut_code
    shell_out=$(sed "s#$root##g" "$root/said")
    shell_disk=$(cut_effect "$sig")
    shell_calls=$(sed "s#$root##g" "$root/calls")
    shell_root=$root
    root=
    fresh6
    set6_in
    cut_run agent "$sig" "$@"
    if [ "$shell_out" = "$(sed "s#$root##g" "$root/said")" ] && [ "$shell_code" = "$cut_code" ] &&
        [ "$shell_disk" = "$(cut_effect "$sig")" ] && [ "$shell_calls" = "$(sed "s#$root##g" "$root/calls")" ]; then
        echo "same: $name: ($cut_code)"
    else
        echo "DIFFERENT: $name"
        echo "  link.sh ($shell_code): $shell_out"
        echo "  rmlink  ($cut_code): $(sed "s#$root##g" "$root/said")"
        diff <(echo "$shell_disk") <(cut_effect "$sig") | sed 's/^/  disk /' || true
        diff <(echo "$shell_calls") <(sed "s#$root##g" "$root/calls") | sed 's/^/  calls /' || true
        failed=1
    fi
    chmod -R u+w "$shell_root" "$root"
    rm -rf "$shell_root"
}

same_cut "xovi-debug: the link drops while the tool runs; the interface starts again, the masks go" \
    "tablet && tool debug 3 0 && : > ui/pause" TERM xovi-debug
same_cut "hashtab-rebuild: the link drops while the tool runs" "tablet && tool rebuild_hashtable 3 0 && : > ui/pause" \
    TERM hashtab-rebuild
same_cut "conf-set: the link drops while the change settles" "tablet && : > ui/pause" TERM \
    conf-set General SleepTimeout
same_cut "xovi-debug: killed while the tool runs; the interface stays stopped and the masks on" \
    "tablet && tool debug 3 0 && : > ui/pause" KILL xovi-debug
same_cut "conf-set: killed while the change settles; xochitl.conf is whole" "tablet && : > ui/pause" KILL \
    conf-set General SleepTimeout
