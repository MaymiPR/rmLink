# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 5, patch.

# --- patch: one of the link's patches into xovi's qt-resource-rebuilder, at most 1 MiB, with its sha256
fresh_w
same_w "patch: no xovi" hello patch homecloud-3.29.qmd "$(sum hello)"
xovi_dir
same_w "patch: written" hello patch homecloud-3.29.qmd "$(sum hello)"
fresh_w
xovi_dir
echo old >"$H/xovi/exthome/qt-resource-rebuilder/pairing-3.29.qmd"
same_w "patch: the wrong sum leaves the old one" hello patch pairing-3.29.qmd "$(sum big)"
same_w "patch: no sum" hello patch pairing-3.29.qmd
same_w "patch: empty" empty patch pairing-3.29.qmd "$(sum empty)"
same_w "patch: a sum that is not hex" hello patch pairing-3.29.qmd "$(sum hello | tr 0-9 g-p)"
same_w "patch: a sum that is too short" hello patch pairing-3.29.qmd abc
same_w "patch: not one of the link's patches" hello patch other.qmd "$(sum hello)"
same_w "patch: no words" hello patch
same_w "patch: past 1 MiB" mib patch homecloud-3.29.qmd "$(sum mib)"
same_w "patch: 1 MiB exactly" one-mib patch homecloud-3.29.qmd "$(sum one-mib)"
fresh_w
xovi_dir
echo old >"$H/xovi/exthome/qt-resource-rebuilder/pairing-3.29.qmd"
trial_open
same_w "patch: a trial keeps the old one" hello patch pairing-3.29.qmd "$(sum hello)"
fresh_w
xovi_dir
trial_open
same_w "patch: a trial notes a file that was new" hello patch homecloud-3.29.qmd "$(sum hello)"
