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

# two tar streams the same byte for byte, but for the time of the settings' copy (.homecloud/send/xochitl.conf) and
# the header checksum that covers it: the copy is made afresh on each run, the plan's one expected difference
tar_same() { # file, file
    python3 - "$1" "$2" <<'PY'
import sys

def norm(path):
    b = bytearray(open(path, "rb").read())
    i = 0
    while i + 512 <= len(b):
        h = b[i:i + 512]
        if not any(h):
            break
        name = h[0:100].split(b"\0")[0]
        prefix = h[345:500].split(b"\0")[0]
        full = prefix + b"/" + name if prefix else name
        size = int(h[124:136].split(b"\0")[0].strip() or b"0", 8)
        if full == b".homecloud/send/xochitl.conf":
            b[i + 136:i + 156] = bytes(20)  # mtime, then chksum
        i += 512 + (size + 511) // 512 * 512
    return bytes(b)

sys.exit(0 if norm(sys.argv[1]) == norm(sys.argv[2]) else 1)
PY
}
# what a backup run left: the guards' files and calls, and anything in the folder the copy goes in
held_left() {
    left
    { find "$root/home/root/.homecloud/send" -mindepth 1 2>/dev/null || true; } | sed "s#^$root##"
}
# an action under the lock, its output compared byte for byte (tar_same), its errors, exit code and what it left:
# both sides start from the same test folder, and rmlink runs under a stand-in script that holds the lock, as
# same_held runs it. GROW, when set, is a file that grows while the action runs; BEFORE, a command run on each side
# after the folder is copied (a file made unreadable cannot be copied), and AFTER, one run at the end. The folder is copied by the system's own cp,
# which keeps every time (BusyBox's, first on PATH, does not keep a link's).
bytes_held() { # name, action words...
    local name=$1 shell_code=0 agent_code=0 shell_left agent_left w
    shift
    rm -rf "$root.copy" "$root.o"
    mkdir -p "$root.o"
    command -p cp -a "$root" "$root.copy"
    eval "${BEFORE:-}"
    [ -z "${GROW:-}" ] || { ( for _ in $(seq 40); do head -c 65536 /dev/urandom >> "$GROW"; done ) & w=$!; }
    SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test < /dev/null > "$root.o/shell.out" 2> "$root.o/shell.err" || shell_code=$?
    [ -z "${GROW:-}" ] || wait "$w"
    shell_left=$(held_left)
    rm -rf "$root"
    mv "$root.copy" "$root"
    eval "${BEFORE:-}"
    [ -z "${GROW:-}" ] || { ( for _ in $(seq 40); do head -c 65536 /dev/urandom >> "$GROW"; done ) & w=$!; }
    # shellcheck disable=SC2016 # the stand-in's own $$ and $@
    RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" sh -c '
        echo "$$ $(cat "$RMLINK_TEST_ROOT/proc/sys/kernel/random/boot_id") $(sed "s/.*) //" /proc/$$/stat | cut -d" " -f20)" \
            > "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        "$@"
        c=$?
        rm -f "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        exit $c' rmlink "$agent" "$@" < /dev/null > "$root.o/agent.out" 2> "$root.o/agent.err" || agent_code=$?
    [ -z "${GROW:-}" ] || wait "$w"
    agent_left=$(held_left)
    local same=
    if [ -n "${GROW:-}" ]; then
        # a file that grew while it was read: the same members, each side's tar whole, the same code
        if [ "$(tar -tf "$root.o/shell.out" 2>&1)" = "$(tar -tf "$root.o/agent.out" 2>&1)" ]; then same=1; fi
    elif tar_same "$root.o/shell.out" "$root.o/agent.out"; then
        same=1
    fi
    if [ -n "$same" ] && cmp -s "$root.o/shell.err" "$root.o/agent.err" && [ "$shell_code" = "$agent_code" ] && [ "$shell_left" = "$agent_left" ]; then
        echo "same: $name: exit $agent_code, $(wc -c < "$root.o/agent.out") bytes$(head -c 160 "$root.o/agent.err" | tr '\n' ' ' | sed 's/^./, said: &/')"
    else
        echo "DIFFERENT: $name"
        echo "  link.sh ($shell_code): $(wc -c < "$root.o/shell.out") bytes, said: $(cat "$root.o/shell.err"), left: $shell_left"
        echo "  rmlink  ($agent_code): $(wc -c < "$root.o/agent.out") bytes, said: $(cat "$root.o/agent.err"), left: $agent_left"
        failed=1
    fi
    eval "${AFTER:-}"
    rm -rf "$root.o"
}
