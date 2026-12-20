# shellcheck shell=bash disable=SC2154,SC2034 # $root and $now are the harness's; $conf and case6 are 6-0-tablet.sh's
# Sourced by tests/harness.sh: slice 6, `stock`. Uses 6-0-tablet.sh's case6 and its helpers.
inputs=$(mktemp -d)
case6 "stock: xovi's own stock start" "tablet && tool stock 0 0" stock
case6 "stock: no stock start of xovi's" tablet stock
case6 "stock: without xovi, and the interface does not come up" "tablet && rm home/root/xovi/start && echo 1 > ui/breaks" stock
case6 "stock: the interface fails by itself" "tablet && echo 3 > ui/nrestarts && tool stock 0 0" stock
case6 "stock: the crash reboot cannot be masked" "tablet && : > ui/mask-fails && tool stock 0 0" stock
rm -rf "$inputs"
