# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 5, client-remove.

# --- client-remove: a closed list
fresh_w
mkdir -p "$H/.config/rmobsidian"
echo svg >"$H/.config/rmobsidian/archive-cloud.svg"
same_w "client-remove: an old icon" - client-remove rmobsidian/archive-cloud.svg
same_w "client-remove: an icon already gone" - client-remove rmobsidian/archive-server.svg
same_w "client-remove: not on the list" - client-remove rmobsidian/config.qml
same_w "client-remove: rmPaprika's AppLoad copy, none there" - client-remove rmpaprika/appload
appload_dir
mkdir -p "$H/xovi/exthome/appload/rmpaprika" "$H/.homecloud/backup/appload-rmpaprika/old"
echo app >"$H/xovi/exthome/appload/rmpaprika/manifest.json"
same_w "client-remove: rmPaprika's AppLoad copy, moved aside over the older one" - client-remove rmpaprika/appload
