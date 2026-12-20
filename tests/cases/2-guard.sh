# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, guard, which reads the masks' owner and removes the marker of a cleared run.

fresh
same "guard with nothing left" guard

fresh
touch "$root/run/homecloud-link.guard.cleared"
# shellcheck disable=SC2329 # run through $before
mark_cleared() { touch "$root/run/homecloud-link.guard.cleared"; }
before=mark_cleared
same "guard: masks a dead run left, cleared" guard
before=
# the harness itself is a run still going: its process id, this boot and its start time
started=$(sed 's/.*) //' "/proc/$$/stat" | cut -d' ' -f20)
# shellcheck disable=SC2329 # run through $before
mark_held() { echo "$$ 0f1e2d3c-aaaa-bbbb-cccc-0123456789ab $started" > "$root/run/homecloud-link.guard"; }
before=mark_held
same "guard: held by a run still going" guard
before=
