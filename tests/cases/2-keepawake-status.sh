# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, keepawake status. Every value is made up.

fresh
program /home/root/rmkeepawake/rmkeepawake 'echo "rmkeepawake status installed=yes switch=on holding=no reasons=none until=0 poked=0"; exit 0'
same "keepawake status: the program's own line" keepawake status
