# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 7, converter-remove.

fresh_w
same_t "converter-remove: nothing there" - converter-remove
xovi_dir
mkdir -p "$H/xovi/scripts/post-start" "$H/rm-convert/kept"
echo qmd >"$H/xovi/exthome/qt-resource-rebuilder/rm-convert-3.29.qmd"
echo hook >"$H/xovi/scripts/post-start/rm-convert.sh"
echo program >"$H/rm-convert/rm-convert"
echo a document >"$H/rm-convert/kept/note.pdf"
same_t "converter-remove: its files, its documents stay" - converter-remove
answer "stop rm-convert" "Failed to stop rm-convert.service: Unit rm-convert.service not loaded." 5
same_t "converter-remove: systemctl says what it could not do" - converter-remove
same_t "converter-remove: a word too many" - converter-remove now
