# shellcheck shell=bash disable=SC2154,SC2034 # $root, $agent and $failed are the harness's; $conf, case6 and the rest are 6-0-tablet.sh's
# Sourced by tests/harness.sh: slice 6, runs cut off. Uses 6-0-tablet.sh's set-up and helpers.
#
# A run is ended with a signal a second after its masks are up (the harness's cut_off), while xovi's tool waits (pause)
# or the change settles: TERM as a dropped link ends it (the shell's trap, and rmlink's own handling, must leave the
# tablet as link.sh does), and KILL as a kill no trap sees (nothing cleans up: both leave the interface stopped and
# the masks on for the next run to clear, and xochitl.conf whole, never half written). Writes that fail, as on a full
# /home, are cases of 6-<action>.sh.

CUT=TERM case6 "xovi-debug: the link drops while the tool runs; the interface starts again, the masks go" \
    "tablet && tool debug 3 0 && : > ui/pause" xovi-debug
CUT=TERM case6 "hashtab-rebuild: the link drops while the tool runs" "tablet && tool rebuild_hashtable 3 0 && : > ui/pause" \
    hashtab-rebuild
CUT=TERM case6 "conf-set: the link drops while the change settles" tablet \
    conf-set General SleepTimeout
CUT=KILL case6 "xovi-debug: killed while the tool runs; the interface stays stopped and the masks on" \
    "tablet && tool debug 3 0 && : > ui/pause" xovi-debug
CUT=KILL case6 "conf-set: killed while the change settles; xochitl.conf is whole" tablet \
    conf-set General SleepTimeout
