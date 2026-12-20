# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 5, files-delete.

# --- files-delete
fresh_w
echo a >"$H/notes/a"
input_w del '%s\n' "@H@/notes/a"
same_w "files-delete: a file" del files-delete
same_w "files-delete: no such file" del files-delete
fresh_w
mkdir "$H/notes/a"
same_w "files-delete: an empty folder" del files-delete
fresh_w
mkdir "$H/notes/a"
echo x >"$H/notes/a/x"
same_w "files-delete: a folder with something in it" del files-delete
fresh_w
ln -s "$H/notes" "$H/notes/a"
same_w "files-delete: a link to a folder (the link goes)" del files-delete
fresh_w
ln -s nowhere "$H/notes/a"
same_w "files-delete: a dangling link" del files-delete
input_w del-home '%s\n' "@H@"
same_w "files-delete: /home/root itself" del-home files-delete
input_w del-key '%s\n' "@H@/.ssh/authorized_keys"
same_w "files-delete: the link's key" del-key files-delete
input_w del-link-sh '%s\n' "@H@/.homecloud/link.sh"
same_w "files-delete: the link's script" del-link-sh files-delete
input_w del-xochitl '%s\n' "@H@/.local/share/remarkable/xochitl"
same_w "files-delete: the documents' folder" del-xochitl files-delete
fresh_w
mkfifo "$H/notes/a"
same_w "files-delete: something that is not a file, link or folder" del files-delete
