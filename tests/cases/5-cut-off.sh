# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 5, cut off.

# --- cut off: each side is started on the same folder, given the first half of a file, and then ended
# cut name, how (KILL: killed with no chance to clean up; TERM: the link dropped, which ends it with TERM), the
# input's first part, then the action's words. What is left on disk must be the same: the old file in place, and a
# part only where neither side could remove it (a KILL), which the next files-put removes. A KILL leaves the lock of a
# dead run on both sides, which the next run's script takes over.
# waits for a side that was cut off; one still going after 20 s is stuck: its processes are shown, and it is killed
# with them, so the case fails instead of the job
settle() { # pid, side
    local i=0
    while kill -0 "$1" 2>/dev/null && [ "$i" -lt 200 ]; do sleep 0.1; i=$((i + 1)); done
    if kill -0 "$1" 2>/dev/null; then
        echo "STUCK: cut off: $2 still runs after 20 s" >&2
        ps -eo pid,ppid,stat,args >&2 || true
        pkill -KILL -P "$1" 2>/dev/null || true
        kill -KILL "$1" 2>/dev/null || true
        failed=1
    fi
    wait "$1" 2>/dev/null || true
}
cut() {
    local name=$1 how=$2 part shell_tree agent_tree pid
    part=$(at_run "$3")
    shift 3
    rm -rf "$root.before"
    cp -a "$root" "$root.before"
    SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test < <(cat "$part"; sleep 4) >/dev/null 2>&1 &
    pid=$!
    sleep 2
    kill -"$how" "$pid" 2>/dev/null || true
    settle "$pid" link.sh
    sleep 3
    shell_tree=$(tree)
    rm -rf "$root"
    mv "$root.before" "$root"
    rm -f "$inputs/agent.pid" "$inputs/shim.pid"
    as_shim "$agent" "$@" < <(cat "$part"; sleep 4) >/dev/null 2>&1 &
    pid=$!
    sleep 2
    # TERM: what the script's trap sends rmlink when the link drops; KILL: the script and rmlink killed together, the
    # script first as on a torn-down session (rmlink then hears of it by its parent-death TERM, or is killed too)
    if [ "$how" = KILL ]; then
        kill -KILL "$(cat "$inputs/agent.pid")" "$(cat "$inputs/shim.pid")" 2>/dev/null || true
    else
        kill -TERM "$(cat "$inputs/agent.pid")" 2>/dev/null || true
    fi
    settle "$pid" rmlink
    sleep 3
    agent_tree=$(tree)
    if [ "$shell_tree" = "$agent_tree" ]; then
        echo "same: cut off: $name"
    else
        echo "DIFFERENT: cut off: $name"
        diff <(echo "$shell_tree") <(echo "$agent_tree") | sed 's/^/  /' || true
        failed=1
    fi
}
# traced, with the time, to show where a cut-off case waits (temporary, while CI hangs here)
PS4='+ $(date +%T) '
set -x
fresh_w
echo old >"$H/notes/hello.txt"
input put-half '%s\n%01000d' "@H@/notes/hello.txt" 0
cut "files-put killed mid-write: the old file stays, the part is left" KILL put-half files-put 2000 replace
cut "files-put, the link dropped mid-write (TERM): the old file stays, no part" TERM put-half files-put 2000 replace
input put-next '%s\nhello\n' "@H@/notes/hello.txt"
: >"$H/notes/.homecloud-upload.99999"
same_w "files-put after a killed one removes its part" put-next files-put 6 replace
fresh_w
xovi_dir
echo old >"$H/xovi/exthome/qt-resource-rebuilder/homecloud-3.29.qmd"
input half '%01000d' 0
cut "patch killed mid-write: the old one stays" KILL half patch homecloud-3.29.qmd "$(sum hello)"
cut "patch, the link dropped mid-write (TERM): the old one stays" TERM half patch homecloud-3.29.qmd "$(sum hello)"
set +x
