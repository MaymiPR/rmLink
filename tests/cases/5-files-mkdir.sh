# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 5, files-mkdir.

# --- files-mkdir
fresh_w
input dir-new '%s\n' "@H@/notes/new"
same_w "files-mkdir: a new folder" dir-new files-mkdir
mkdir -p "$H/notes/new"
same_w "files-mkdir: the name is taken" dir-new files-mkdir
fresh_w
input dir-deep '%s\n' "@H@/notes/a/b"
same_w "files-mkdir: its folder is missing" dir-deep files-mkdir
input dir-out '%s\n' "@R@/etc"
same_w "files-mkdir: outside /home/root" dir-out files-mkdir
input dir-ssh '%s\n' "@H@/.ssh/more"
same_w "files-mkdir: inside .ssh" dir-ssh files-mkdir
input dir-dot '%s\n' "@H@/notes/.."
same_w "files-mkdir: a path with .." dir-dot files-mkdir
fresh_w
ln -s nowhere "$H/notes/dangling"
input dir-dangling '%s\n' "@H@/notes/dangling"
same_w "files-mkdir: a dangling link has the name" dir-dangling files-mkdir
same_w "files-mkdir: no input" - files-mkdir
same_w "files-mkdir: a word too many" dir-new files-mkdir x
