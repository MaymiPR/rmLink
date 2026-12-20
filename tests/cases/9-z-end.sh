# shellcheck shell=bash disable=SC2154 # $image, $short and $longer are 9-0-slots.sh's
# Sourced by tests/harness.sh: slice 9's last file, which removes the images its cases sent.

rm -f "$image" "$short" "$longer"
