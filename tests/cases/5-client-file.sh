# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 5, client-file.

# --- client-file: one file of the integrations' tablet clients, into its one place
fresh_w
same_w "client-file: rmObsidian's entry, no xovi" hello client-file rmobsidian/rmobsidian-3.29.qmd "$(sum hello)"
xovi_dir
same_w "client-file: rmObsidian's entry" hello client-file rmobsidian/rmobsidian-3.29.qmd "$(sum hello)"
same_w "client-file: a config.qml (mode 600)" hello client-file rmobsidian/config.qml "$(sum hello)"
same_w "client-file: the cloud patches' config.qml" hello client-file homecloud/config.qml "$(sum hello)"
same_w "client-file: rmPaprika's app, no AppLoad" hello client-file rmpaprika/manifest.json "$(sum hello)"
appload_dir
same_w "client-file: rmPaprika's manifest" hello client-file rmpaprika/manifest.json "$(sum hello)"
same_w "client-file: rmPaprika's qml" hello client-file rmpaprika/rmpaprika.qml "$(sum hello)"
same_w "client-file: the converter (mode 755)" hello client-file rm-convert/rm-convert "$(sum hello)"
same_w "client-file: the converter's start hook (mode 755)" hello client-file rm-convert/rm-convert.sh "$(sum hello)"
same_w "client-file: the converter's entry" hello client-file rm-convert/rm-convert-3.29.qmd "$(sum hello)"
same_w "client-file: the wrong sum" hello client-file rmpaprika/icon.png "$(sum big)"
same_w "client-file: past 1 MiB" mib client-file rmpaprika/resources.rcc "$(sum mib)"
same_w "client-file: the converter past 1 MiB (up to 32 MiB)" mib client-file rm-convert/rm-convert "$(sum mib)"
same_w "client-file: not a file of the integrations" hello client-file rmpaprika/other "$(sum hello)"
same_w "client-file: a path out" hello client-file ../x "$(sum hello)"
fresh_w
xovi_dir
appload_dir
mkdir -p "$H/.config/rmobsidian"
echo old >"$H/.config/rmobsidian/config.qml"
echo old >"$H/xovi/exthome/qt-resource-rebuilder/rmobsidian-3.29.qmd"
trial_open
same_w "client-file: a trial keeps the entry" hello client-file rmobsidian/rmobsidian-3.29.qmd "$(sum hello)"
same_w "client-file: a trial does not keep a config.qml" hello client-file rmobsidian/config.qml "$(sum hello)"
same_w "client-file: a trial notes the converter, new" hello client-file rm-convert/rm-convert "$(sum hello)"
