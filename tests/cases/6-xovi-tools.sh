# shellcheck shell=bash disable=SC2154,SC2034 # $root and $now are the harness's; $conf and case6 are 6-0-tablet.sh's
# Sourced by tests/harness.sh: slice 6, `hashtab-rebuild` and `xovi-debug`. Uses 6-0-tablet.sh's case6 and its helpers.
inputs=$(mktemp -d)
value "a line the tool must not read"
case6 "hashtab-rebuild: its last 50 lines" "tablet && tool rebuild_hashtable 60 0" hashtab-rebuild
value "a line the tool must not read"
case6 "hashtab-rebuild: it fails" "tablet && tool rebuild_hashtable 3 7" hashtab-rebuild
value "a line the tool must not read"
case6 "hashtab-rebuild: no tool" tablet hashtab-rebuild
value "a line the tool must not read"
case6 "hashtab-rebuild: it crashed on its way out" "tablet && tool rebuild_hashtable 1 0 && : > ui/crash-on-stop" hashtab-rebuild
value "a line the tool must not read"
case6 "hashtab-rebuild: the interface fails by itself" "tablet && tool rebuild_hashtable 1 0 && : > ui/failed" hashtab-rebuild
value "a line the tool must not read"
case6 "xovi-debug: its last 200 lines" "tablet && tool debug 250 0" xovi-debug
value "a line the tool must not read"
case6 "xovi-debug: the mods do not load after it" \
    "tablet && tool debug 2 0 && sed -i 's/^XOVI_START=1 //' home/root/xovi/start" xovi-debug
value "a line the tool must not read"
case6 "xovi-debug: a word too many" "tablet && tool debug 2 0" xovi-debug now
value "a line the tool must not read"
case6 "xovi-debug: it runs past its 30 seconds" \
    "tablet && tool debug 1 0 && sed -i 's/^exit 0\$/exec busybox sleep 40/' home/root/xovi/debug" xovi-debug
rm -rf "$inputs"
