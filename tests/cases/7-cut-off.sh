# shellcheck shell=bash disable=SC2154,SC2034 # the harness's, 5-0-common.sh's and 5-cut-off.sh's
# Sourced by tests/harness.sh: slice 7, cut off mid-write and a short file. Neither side checks the room for these
# files: on a full disk the part comes out short, its sum fails, and the old file stays, as with a short input here.

fresh_w
mkdir -p "$H/xovi-tripletap"
echo old >"$H/xovi-tripletap/main.sh"
input_w half '%01000d' 0
cut_w "tripletap-file killed mid-write: the old one stays" KILL half tripletap-file main.sh 7d48bef7eaa29c47fdd2052b5c8feb6512b967d7026b532e0d2a111fc7331d0a
cut_w "tripletap-file, the link dropped mid-write (TERM): the old one stays" TERM half tripletap-file main.sh 7d48bef7eaa29c47fdd2052b5c8feb6512b967d7026b532e0d2a111fc7331d0a
same_t "tripletap-file: a short file (a full disk): the old one stays" half tripletap-file main.sh 7d48bef7eaa29c47fdd2052b5c8feb6512b967d7026b532e0d2a111fc7331d0a

fresh_w
input_w keepawake-whole '%02000d' 0
echo old >"$H/.homecloud/rmkeepawake.new"
cut_w "keepawake-file killed mid-write: the old one stays" KILL half keepawake-file "$(sum keepawake-whole)"
cut_w "keepawake-file, the link dropped mid-write (TERM): the old one stays" TERM half keepawake-file "$(sum keepawake-whole)"
same_t "keepawake-file: a short file (a full disk): the old one stays" half keepawake-file "$(sum keepawake-whole)"
same_t "keepawake-file: after a killed one, the whole file" keepawake-whole keepawake-file "$(sum keepawake-whole)"
