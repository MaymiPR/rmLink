# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, tripletap-version. Every value is made up.

fresh
put /home/root/xovi-tripletap/version.txt 'v1.1.1 (made up)\n'
same "tripletap-version: there, its service not enabled" tripletap-version
answer "is-enabled --quiet xovi-tripletap.service" "" 0
same "tripletap-version: enabled" tripletap-version
