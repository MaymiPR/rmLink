# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 5, a full disk.

# --- a full disk: df says how much room there is, as on the tablet (the script's df is rewritten to name the
# stand-in, as its date is)
full() { # KiB the stand-in says are free
    printf '#!/bin/sh\necho "Filesystem 1024-blocks Used Available Capacity Mounted on"\necho "/dev/x 100000 99000 %s 99%% /"\n' "$1" >"$root/bin/df"
    chmod +x "$root/bin/df"
    # once per test folder: a second rewrite would name $root/bin/$root/bin/df
    grep -q "$root/bin/df -kP" "$root/link.sh" || sed -i "s#df -kP#$root/bin/df -kP#g" "$root/link.sh"
}
fresh_w
full 16383
same_w "files-put: a full disk (less than 16 MiB free) refuses even an empty file" put-empty files-put 0
fresh_w
full 16390
same_w "files-put: room for 6 KiB and 16 MiB to spare" put-big files-put 70000
full 16452
same_w "files-put: just room for it and 16 MiB" put-big files-put 70000
printf '#!/bin/sh\nexit 1\n' >"$root/bin/df"
same_w "files-put: df cannot say" put-big files-put 70000
