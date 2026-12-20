# shellcheck shell=bash disable=SC2154 # $root and $now are the harness's
# Sourced by tests/harness.sh: slice 4, `restart` on the safety core. Each case compares the line, the exit code,
# the calls that change systemd and the files left in /run.

fresh
same_held "restart, no xovi" restart

fresh
with_xovi
same_held "restart through xovi's start, mods loaded" restart

fresh
with_xovi
: > "$root/sd/crash-on-stop"
same_held "restart: the interface crashed on its way out" restart

fresh
printf '%s\n' $((now - 100)) $((now - 50)) > "$root/run/homecloud-link.starts"
same_held "restart: two recent starts are reset to this one" restart

fresh
echo 2 > "$root/sd/nrestarts"
same_held "restart refused: the interface restarted by itself" restart

fresh
: > "$root/sd/failed"
same_held "restart refused: the interface's unit failed" restart

fresh
: > "$root/sd/nomask"
same_held "restart refused: the masks cannot be put up" restart

fresh
printf '[Unit]\nDescription=x\n' > "$root/etc/systemd/system/emergency.target"
same_held "restart refused: a unit's own file the masks cannot reach" restart

fresh
printf '[Unit]\nRequires=rm-emergency.service\n' > "$root/etc/systemd/system/emergency.target"
same_held "restart: a unit's own file whose requirement is masked" restart

fresh
sleep 60 &
holder=$!
echo "$holder $(cat "$root/proc/sys/kernel/random/boot_id") $(sed 's/.*) //' "/proc/$holder/stat" | cut -d' ' -f20)" > "$root/run/homecloud-link.lock"
same "restart refused: another action holds the lock" restart
kill "$holder"

fresh
same "restart refused: a word too many" restart now

# cut off: a signal of the trap while the interface, started again, is waited for (xovi there, the mods not
# loaded): the wait goes on, the line is said and the run ends with 1, as the script's trap waits for $(loaded); the
# masks are lifted and the lock let go on its way out
for sig in TERM HUP; do
    fresh
    with_xovi
    : > "$root/proc/4242/maps"
    CUT=$sig same_held "restart cut off by $sig while the mods are waited for" restart
done
