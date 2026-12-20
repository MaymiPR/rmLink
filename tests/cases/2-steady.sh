# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, steady. Every value is made up.

fresh
answer "is-failed --quiet xochitl.service" "" 0
same "steady: the interface failed" steady

fresh
answer "show -p NRestarts --value xochitl.service" "2" 0
same "steady: restarted by itself" steady
answer "show -p NRestarts --value xochitl.service" "0" 0
same "steady: no restarts" steady
