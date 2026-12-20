# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now and $failed are the harness's
# Sourced by tests/harness.sh: slice 4, every way out of rmlink while the interface is stopped and the masks are up
# (a harness-only action stops it, then ends as told). link.sh has no such action, so each case says what must be
# left: everything let go, as the script's finish lets go, except after SIGKILL, which no program can answer.

started="systemctl mask --runtime remarkable-fail.service emergency.target rm-emergency.service
systemctl stop xochitl.service
systemctl reset-failed xochitl.service
systemctl start xochitl.service
systemctl unmask --runtime remarkable-fail.service emergency.target rm-emergency.service
starts: $now"

fresh
HARNESS_CLOSED=1 agent_held harness-stopped-then say > /dev/null
left_is "a closed output: the interface started, the masks lifted, exit $agent_code" "$started"
[ "$agent_code" = 1 ] || { echo "DIFFERENT: a closed output ends with $agent_code, not 1"; failed=1; }

fresh
agent_held harness-stopped-then panic > /dev/null
left_is "a panic (abort): the interface started, the masks lifted, exit $agent_code" "$started"
[ "$agent_code" != 0 ] || { echo "DIFFERENT: a panic ends with 0"; failed=1; }

# SIGKILL: the marker and the masks' owner name the dead program, the masks are up and the interface stopped; the
# script that ran it lets them go (after_agent, from dispatcher 83, which the pinned script does not have yet); the
# pinned script's next action lifts the masks of the dead run (its owner) before anything else
fresh
agent_held harness-stopped-then kill > /dev/null
dead=$(cat "$root/run/homecloud-link.guard")
left_is "SIGKILL: the marker and the owner name the dead program" "systemctl mask --runtime remarkable-fail.service emergency.target rm-emergency.service
systemctl stop xochitl.service
guard: $dead
stopped: $dead"
SSH_ORIGINAL_COMMAND=steady sh "$root/link.sh" rmfakecloud-link-test > /dev/null 2>&1 || true
left_is "SIGKILL, then the script's next action: the masks of the dead run lifted" "systemctl mask --runtime remarkable-fail.service emergency.target rm-emergency.service
systemctl stop xochitl.service
systemctl unmask --runtime remarkable-fail.service emergency.target rm-emergency.service
stopped: $dead"
