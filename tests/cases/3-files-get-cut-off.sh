# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; MASK is read by bytes
# Sourced by tests/harness.sh: slice 3, `files-get` cut off: a dropped link, a full output, a file that grows while
# it is read, a TERM. The bytes come from the tablet's own cat in both.

fresh
h="$root/home/root"
head -c 3000000 /dev/urandom > "$h/big.bin"
# cut off while a file is sent: the bytes come from the tablet's own cat in both
src="$h/big.bin"
# a dropped link (the reader gone after 1000 bytes): both end without a hang, with 1 (the script's trap on PIPE)
set +e
printf '%s\n' "$src" | SSH_ORIGINAL_COMMAND=files-get sh "$root/link.sh" rmfakecloud-link-test 2>/dev/null | head -c 1000 > /dev/null
shell_code=${PIPESTATUS[1]}
printf '%s\n' "$src" | RMLINK_TEST_ROOT="$root" PATH="$root/bin:$PATH" "$agent" files-get 2>/dev/null | head -c 1000 > /dev/null
agent_code=${PIPESTATUS[1]}
set -e
if [ "$shell_code" = "$agent_code" ] && [ "$agent_code" != 0 ]; then
    echo "same: files-get whose output closes ends with $agent_code"
else
    echo "DIFFERENT: files-get whose output closes: link.sh $shell_code, rmlink $agent_code"
    failed=1
fi
# a full output (a disk full where the bytes go): cat's message and code in both
printf "%s\n" "$src" > "$root/input"
shell_code=0 agent_code=0
SSH_ORIGINAL_COMMAND=files-get sh "$root/link.sh" rmfakecloud-link-test < "$root/input" > /dev/full 2> "$root/shell.err" || shell_code=$?
RMLINK_TEST_ROOT="$root" PATH="$root/bin:$PATH" "$agent" files-get < "$root/input" > /dev/full 2> "$root/agent.err" || agent_code=$?
if cmp -s "$root/shell.err" "$root/agent.err" && [ "$shell_code" = "$agent_code" ] && [ "$agent_code" != 0 ]; then
    echo "same: files-get into a full output: exit $agent_code, said: $(cat "$root/agent.err")"
else
    echo "DIFFERENT: files-get into a full output: link.sh $shell_code $(cat "$root/shell.err"); rmlink $agent_code $(cat "$root/agent.err")"
    failed=1
fi
# a file that grows while it is read: each side sends what cat read, all of it from the file's bytes in order
grow="$h/growing.bin"
head -c 2000000 /dev/urandom > "$grow"
for who in shell agent; do
    ( for _ in $(seq 40); do head -c 65536 /dev/urandom >> "$grow"; done ) &
    writer=$!
    if [ $who = shell ]; then
        printf '%s\n' "$grow" | SSH_ORIGINAL_COMMAND=files-get sh "$root/link.sh" rmfakecloud-link-test > "$root/$who.out" 2>&1
    else
        printf '%s\n' "$grow" | RMLINK_TEST_ROOT="$root" PATH="$root/bin:$PATH" "$agent" files-get > "$root/$who.out" 2>&1
    fi
    wait "$writer"
done
n_shell=$(wc -c < "$root/shell.out")
n_agent=$(wc -c < "$root/agent.out")
if [ "$n_shell" -ge 2000000 ] && [ "$n_agent" -ge 2000000 ] && cmp -s -n "$n_shell" "$root/shell.out" "$grow" && cmp -s -n "$n_agent" "$root/agent.out" "$grow"; then
    echo "same: files-get of a file that grows while it is read sends its bytes in order ($n_shell and $n_agent bytes)"
else
    echo "DIFFERENT: files-get of a growing file: link.sh $n_shell bytes, rmlink $n_agent bytes, not the file's"
    failed=1
fi
# a TERM while it sends (the script ending it): cat ends with it, exit 1. The cat stand-in only waits, for the signal.
printf '#!/bin/sh\nexec sleep 30\n' > "$root/bin/cat"
chmod +x "$root/bin/cat"
printf '%s\n' "$src" | RMLINK_TEST_ROOT="$root" PATH="$root/bin:$PATH" "$agent" files-get > /dev/null 2>&1 &
pid=$!
sleep 1
kill -TERM "$pid"
code=0
wait "$pid" || code=$?
rm "$root/bin/cat"
if [ "$code" = 1 ] && ! pgrep -f "sleep 30" > /dev/null; then
    echo "same: a TERM while a file is sent ends cat with it, exit 1"
else
    echo "DIFFERENT: a TERM while a file is sent: exit $code, still running: $(pgrep -af 'sleep 30')"
    failed=1
fi
