# shellcheck shell=bash disable=SC2154,SC2034,SC2016 # the harness's and 5-0-common.sh's; the stand-ins' own $0 and $n
# Sourced by tests/harness.sh: slice 7, keepawake-file and keepawake-setup.

# --- keepawake-file: rmKeepAwake's program, at most 16 MiB, kept with the sum the server pinned, aarch64 only
input_w keepawake '#!/bin/sh\necho "rmkeepawake installed restart=no"\n'
fresh_w
same_t "keepawake-file: written, mode 700" keepawake keepawake-file "$(sum keepawake)"
same_t "keepawake-file: written again over the last" keepawake keepawake-file "$(sum keepawake)"
same_t "keepawake-file: other bytes" hello keepawake-file "$(sum keepawake)"
same_t "keepawake-file: empty" empty keepawake-file "$(sum empty)"
same_t "keepawake-file: not a sum" keepawake keepawake-file "$(sum keepawake | tr a-f A-F)"
rm -rf "$H/.homecloud"
same_t "keepawake-file: its folder made" keepawake keepawake-file "$(sum keepawake)"
echo armv7l >"$root/uname"
same_t "keepawake-file: not the Paper Pro family" keepawake keepawake-file "$(sum keepawake)"

# --- keepawake-setup: the program's own install, repair or uninstall; its output, then the link's line
fresh_w
same_t "keepawake-setup: not a word it takes" - keepawake-setup status
same_t "keepawake-setup: install, nothing sent" - keepawake-setup install
same_t "keepawake-setup: repair, not installed" - keepawake-setup repair
program /home/root/.homecloud/rmkeepawake.new 'echo "setting up"; echo "rmkeepawake installed restart=no"'
same_t "keepawake-setup: install, the sent program removed" - keepawake-setup install
program /home/root/rmkeepawake/rmkeepawake 'echo "rmkeepawake repaired restart=no now"; echo "a note after" >&2'
same_t "keepawake-setup: repair, its line not the last" - keepawake-setup repair
program /home/root/rmkeepawake/rmkeepawake 'echo "rmkeepawake uninstalled restart=no"; exit 2'
same_t "keepawake-setup: its line, but an exit code" - keepawake-setup uninstall
program /home/root/rmkeepawake/rmkeepawake 'exit 0'
same_t "keepawake-setup: nothing said" - keepawake-setup uninstall
program /home/root/rmkeepawake/rmkeepawake 'printf "first\n\nrmkeepawake did not finish\n\n\n" >&2; exit 1'
same_t "keepawake-setup: fails, its trailing empty lines dropped" - keepawake-setup repair
program /home/root/.homecloud/rmkeepawake.new 'echo "rmkeepawake installed restart=yes"'
same_t "keepawake-setup: install, another restart than the link's" - keepawake-setup install
