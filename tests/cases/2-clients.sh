# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, clients. Every value is made up.
xovi=/home/root/xovi/exthome/qt-resource-rebuilder

fresh
put "$xovi/rmobsidian-3.29.qmd" 'menu\n'
put /home/root/xovi/exthome/appload/rmpaprika/manifest.json '{"name":"made up"}\n'
same "clients: two of three" clients
