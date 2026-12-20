# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 5, files-rename.

# --- files-rename: two paths, one a line
fresh_w
echo a >"$H/notes/a"
input_w ren '%s\n%s\n' "@H@/notes/a" "@H@/notes/b"
same_w "files-rename: a file" ren files-rename
fresh_w
echo a >"$H/notes/a"
echo b >"$H/notes/b"
same_w "files-rename: the new name is taken" ren files-rename
fresh_w
same_w "files-rename: no such file" ren files-rename
fresh_w
echo a >"$H/notes/a"
input_w ren-space '%s\n%s\n' "@H@/notes/a" "@H@/notes/b c"
same_w "files-rename: a new name with a space (refused, as link.sh splits it)" ren-space files-rename
input_w ren-one '%s\n' "@H@/notes/a"
same_w "files-rename: no new name" ren-one files-rename
input_w ren-empty '%s\n\n' "@H@/notes/a"
same_w "files-rename: an empty new name" ren-empty files-rename
input_w ren-out '%s\n%s\n' "@H@/notes/a" "@R@/etc-a"
same_w "files-rename: out of /home/root" ren-out files-rename
input_w ren-ssh '%s\n%s\n' "@H@/.ssh/authorized_keys" "@H@/notes/k"
same_w "files-rename: out of .ssh" ren-ssh files-rename
input_w ren-conf '%s\n%s\n' "@H@/notes/a" "@H@/.config/remarkable/xochitl.conf"
same_w "files-rename: onto the interface's settings" ren-conf files-rename
fresh_w
mkdir "$H/notes/d"
echo x >"$H/notes/d/x"
input_w ren-dir '%s\n%s\n' "@H@/notes/d" "@H@/notes/e"
same_w "files-rename: a folder" ren-dir files-rename
fresh_w
ln -s nowhere "$H/notes/a"
same_w "files-rename: a dangling link" ren files-rename
input_w ren-nl-end '%s\n%s' "@H@/notes/a" "@H@/notes/b"
same_w "files-rename: no line break after the new name" ren-nl-end files-rename
