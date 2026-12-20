# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; MASK is read by bytes
# Sourced by tests/harness.sh: slice 3, `backup-size`, as du and df say it.

fresh
MASK='s/ free=[0-9]*$/ free=N/'
bytes "backup-size with no documents folder" "" backup-size
d="$root/home/root/.local/share/remarkable/xochitl"
mkdir -p "$d/0a1b-uuid" "$d/empty" "$d/sp ace"
head -c 300000 /dev/urandom > "$d/0a1b-uuid/page.rm"
printf 'q' > "$d/sp ace/x"
ln "$d/0a1b-uuid/page.rm" "$d/hard"
bytes "backup-size of documents, a hard link among them" "" backup-size
bytes "backup-size with a word too many" "" backup-size x
MASK=
