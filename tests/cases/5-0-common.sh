# shellcheck shell=bash disable=SC2154,SC2034 # root, now, agent and failed are tests/harness.sh's
# Sourced by tests/harness.sh before the other cases of slice 5 (its name sorts first): what they share.
# Each case runs the shell and rmlink on the same test folder, one after the other from the same start, with the
# same input, and compares what each prints, its exit code and what it leaves on disk: every path with its mode,
# owner, size and sha256 (a link with where it leads). Kept in step with link.sh's quirks, which docs/INTERFACE.md
# lists.

inputs=$(mktemp -d)
input_w() { # name, then its bytes (printf's format and arguments)
    local f="$inputs/$1"
    shift
    # shellcheck disable=SC2059 # the format is the caller's
    printf "$@" >"$f"
}
sum() { sha256sum "$inputs/$1" | cut -d' ' -f1; }
# an input as this test folder needs it: @H@ is its /home/root, @R@ its root (the folder is new in each fresh_w)
at_run() {
    sed -e "s#@H@#$H#g" -e "s#@R@#$root#g" "$inputs/$1" >"$inputs/.run.$1"
    echo "$inputs/.run.$1"
}

# what the test folder holds, but the stand-ins, the script and the clock's journal
tree() {
    (
        cd "$root" || exit 1
        find . \( -path ./bin -o -path ./link.sh -o -path ./journal \) -prune -o -print | LC_ALL=C sort | while IFS= read -r p; do
            if [ -L "$p" ]; then
                echo "$p -> $(readlink "$p")"
            elif [ -d "$p" ]; then
                echo "$p/ $(stat -c '%a %u:%g' "$p")"
            elif [ "$p" = ./run/homecloud-link.lock ]; then
                # a killed run's lock: its pid and start time are that run's own, so only its shape and boot are compared
                echo "$p $(stat -c '%a %u:%g' "$p") $(awk '{ print ($1 ~ /^[0-9]+$/ ? "<pid>" : $1), $2, ($3 ~ /^[0-9]+$/ ? "<start>" : $3), NF }' "$p")"
            elif [ "${p##*/.homecloud/trial/}" = list ]; then
                # the trial's list names paths: link.sh's (rewritten into the test folder) with the folder in front,
                # rmlink's as the tablet names them
                echo "$p $(stat -c '%a %u:%g' "$p") $(sed "s#$root##g" "$p" | sha256sum | cut -d' ' -f1)"
            elif [ -f "$p" ]; then
                echo "$p $(stat -c '%a %u:%g %s' "$p") $(sha256sum <"$p" | cut -d' ' -f1)"
            else
                # a fifo or the like: never opened, which could wait for ever
                echo "$p $(stat -c '%F %a %u:%g' "$p")"
            fi
        done
    ) | sed 's/\.homecloud-upload\.[0-9]*/.homecloud-upload.<pid>/'
}

# name, the input's name in $inputs (or -, none), then the action's words
same_w() {
    local name=$1 in=$2 shell_out agent_out shell_code=0 agent_code=0 shell_tree agent_tree
    shift 2
    [ "$in" = - ] && in=/dev/null || in=$(at_run "$in")
    rm -rf "$root.before"
    cp -a "$root" "$root.before"
    shell_out=$(SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test <"$in" 2>&1) || shell_code=$?
    shell_tree=$(tree)
    rm -rf "$root"
    mv "$root.before" "$root"
    agent_out=$(as_shim "$agent" "$@" <"$in" 2>&1) || agent_code=$?
    agent_tree=$(tree)
    if [ "$shell_out" = "$agent_out" ] && [ "$shell_code" = "$agent_code" ] && [ "$shell_tree" = "$agent_tree" ]; then
        echo "same: $name: $agent_out"
    else
        echo "DIFFERENT: $name"
        echo "  link.sh ($shell_code): $shell_out"
        echo "  rmlink  ($agent_code): $agent_out"
        [ "$shell_tree" = "$agent_tree" ] || diff <(echo "$shell_tree") <(echo "$agent_tree") | sed 's/^/  /' || true
        failed=1
    fi
}

# a test folder with the tablet's folders the writes use
fresh_w() {
    fresh
    H=$root/home/root
    mkdir -p "$H/.ssh" "$H/.homecloud" "$H/.config/remarkable" "$H/.local/share/remarkable/xochitl" "$H/notes"
    echo "a key" >"$H/.ssh/authorized_keys"
    echo "[General]" >"$H/.config/remarkable/xochitl.conf"
}
xovi_dir() { mkdir -p "$H/xovi/exthome/qt-resource-rebuilder"; }
appload_dir() { mkdir -p "$H/xovi/exthome/appload"; }
# rmlink as link.sh runs it: a stand-in for the script that has taken the lock (the lock names it, as link.sh's own
# does), runs it on the input as its child, records its pid in $inputs/agent.pid, and lets the lock go after it
as_shim() {
    # shellcheck disable=SC2016 # the stand-in's own $$, $! and $@
    RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" PIDS="$inputs" sh -c '
        echo "$$ $(cat "$RMLINK_TEST_ROOT/proc/sys/kernel/random/boot_id") $(sed "s/.*) //" /proc/$$/stat | cut -d" " -f20)" \
            > "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        echo "$$" > "$PIDS/shim.pid"
        exec 3<&0
        "$@" <&3 &
        echo "$!" > "$PIDS/agent.pid"
        wait "$!"
        c=$?
        rm -f "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        exit $c' rmlink "$@"
}
# a trial open in this boot, with nothing kept yet
trial_open() {
    mkdir -p "$H/.homecloud/trial"
    chmod 700 "$H/.homecloud/trial"
    : >"$H/.homecloud/trial/list"
    cat "$root/proc/sys/kernel/random/boot_id" >"$H/.homecloud/trial/open"
}

input_w hello 'hello\n'
input_w empty ''
input_w big '%070000d' 0
input_w mib '%01048577d' 0
input_w one-mib '%01048576d' 0
input_w put-big '%s\n%070000d' "@H@/notes/big" 0
input_w put-empty '%s\n' "@H@/notes/empty"
