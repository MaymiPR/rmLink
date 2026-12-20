# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's
# Sourced by tests/harness.sh: slice 3, `backup` cut off: a dropped link, a full output, a TERM. Nothing is left: not
# the lock, not the settings' copy.

fresh
mkdir -p "$root/home/root/.local/share/remarkable/xochitl/doc" "$root/home/root/.config/remarkable"
head -c 3000000 /dev/urandom > "$root/home/root/.local/share/remarkable/xochitl/doc/page.rm"
printf '[General]\na=1\n' > "$root/home/root/.config/remarkable/xochitl.conf"
held_sh() { # rmlink under a stand-in script that holds the lock, as bytes_held runs it
    # shellcheck disable=SC2016 # the stand-in's own $$ and $@
    RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" sh -c '
        echo "$$ $(cat "$RMLINK_TEST_ROOT/proc/sys/kernel/random/boot_id") $(sed "s/.*) //" /proc/$$/stat | cut -d" " -f20)" \
            > "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        "$@"
        c=$?
        rm -f "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        exit $c' rmlink "$agent" "$@"
}

# a dropped link (the reader gone after 1000 bytes): the same code, and nothing left
set +e
SSH_ORIGINAL_COMMAND=backup sh "$root/link.sh" rmfakecloud-link-test < /dev/null 2> /dev/null | head -c 1000 > /dev/null
shell_code=${PIPESTATUS[0]}
shell_left=$(held_left)
held_sh backup < /dev/null 2> /dev/null | head -c 1000 > /dev/null
agent_code=${PIPESTATUS[0]}
set -e
agent_left=$(held_left)
if [ "$shell_code" = "$agent_code" ] && [ "$agent_code" != 0 ] && [ -z "$shell_left$agent_left" ]; then
    echo "same: a backup whose output closes ends with $agent_code and leaves nothing"
else
    echo "DIFFERENT: a backup whose output closes: link.sh $shell_code left $shell_left; rmlink $agent_code left $agent_left"
    failed=1
fi

# a full output (a disk full where the bytes go): tar's message and code, and nothing left
shell_code=0 agent_code=0
SSH_ORIGINAL_COMMAND=backup sh "$root/link.sh" rmfakecloud-link-test < /dev/null > /dev/full 2> "$root/shell.err" || shell_code=$?
shell_left=$(held_left)
held_sh backup < /dev/null > /dev/full 2> "$root/agent.err" || agent_code=$?
agent_left=$(held_left)
if cmp -s "$root/shell.err" "$root/agent.err" && [ "$shell_code" = "$agent_code" ] && [ "$agent_code" != 0 ] && [ -z "$shell_left$agent_left" ]; then
    echo "same: a backup into a full output: exit $agent_code, said: $(cat "$root/agent.err")"
else
    echo "DIFFERENT: a backup into a full output: link.sh $shell_code $(cat "$root/shell.err") left $shell_left; rmlink $agent_code $(cat "$root/agent.err") left $agent_left"
    failed=1
fi

# a TERM while it sends (the script ending it): tar ends with it and is waited for, exit 1, the copy removed. The tar
# stand-in only waits, for the signal.
printf '#!/bin/sh\nexec sleep 30\n' > "$root/bin/tar"
chmod +x "$root/bin/tar"
held_sh backup < /dev/null > /dev/null 2>&1 &
pid=$!
for _ in $(seq 50); do [ -f "$root/home/root/.homecloud/send/xochitl.conf" ] && break; sleep 0.1; done
sleep 1
pkill -TERM -x rmlink
code=0
wait "$pid" || code=$?
rm "$root/bin/tar"
if [ "$code" = 1 ] && [ -z "$(held_left)" ] && ! pgrep -f "sleep 30" > /dev/null; then
    echo "same: a TERM during a backup ends tar with it, exit 1, nothing left"
else
    echo "DIFFERENT: a TERM during a backup: exit $code, left: $(held_left), still running: $(pgrep -af 'sleep 30')"
    failed=1
fi
