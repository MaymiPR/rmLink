# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; MASK is read by bytes
# Sourced by tests/harness.sh: slice 3's helpers for the cases after it. bytes compares the output bytes whole, the
# errors and the exit code, with the input given; MASK, a sed expression, hides what moves between the two runs on a
# shared runner (the free room df says, which facts already compares); input writes the lines a case gives.

MASK=
bytes() { # name, input file or "", action words...
    local name=$1 input=$2 shell_code=0 agent_code=0
    shift 2
    [ -n "$input" ] || input=/dev/null
    SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test < "$input" > "$root/shell.out" 2> "$root/shell.err" || shell_code=$?
    RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" "$agent" "$@" < "$input" > "$root/agent.out" 2> "$root/agent.err" || agent_code=$?
    if [ -n "$MASK" ]; then sed -i "$MASK" "$root/shell.out" "$root/agent.out"; fi
    if cmp -s "$root/shell.out" "$root/agent.out" && cmp -s "$root/shell.err" "$root/agent.err" && [ "$shell_code" = "$agent_code" ]; then
        echo "same: $name: exit $agent_code, $(wc -c < "$root/agent.out") bytes $(sha256sum < "$root/agent.out" | cut -c1-16)$(head -c 160 "$root/agent.err" | tr '\n' ' ' | sed 's/^./, said: &/')"
    else
        echo "DIFFERENT: $name"
        echo "  link.sh ($shell_code): $(wc -c < "$root/shell.out") bytes $(sha256sum < "$root/shell.out" | cut -c1-16), said: $(cat "$root/shell.err") $(head -c 200 "$root/shell.out")"
        echo "  rmlink  ($agent_code): $(wc -c < "$root/agent.out") bytes $(sha256sum < "$root/agent.out" | cut -c1-16), said: $(cat "$root/agent.err") $(head -c 200 "$root/agent.out")"
        failed=1
    fi
}
input() { # the lines given on the input, as printf's format
    # shellcheck disable=SC2059 # the format is the case's lines
    printf "$1" > "$root/input"
    echo "$root/input"
}
