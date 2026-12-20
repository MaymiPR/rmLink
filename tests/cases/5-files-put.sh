# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 5, files-put.

# --- files-put: the path on the first line, then the file's bytes
fresh_w
input_w put-hello '%s\nhello\n' "@H@/notes/hello.txt"
same_w "files-put: a new file" put-hello files-put 6
fresh_w
same_w "files-put: fewer bytes than its size leaves nothing" put-hello files-put 9
fresh_w
same_w "files-put: more bytes than its size leaves nothing" put-hello files-put 3
fresh_w
same_w "files-put: more than one block" put-big files-put 70000
fresh_w
same_w "files-put: an empty file" put-empty files-put 0
fresh_w
echo old >"$H/notes/hello.txt"
same_w "files-put: a name taken, not confirmed" put-hello files-put 6
fresh_w
echo old >"$H/notes/hello.txt"
chmod 600 "$H/notes/hello.txt"
same_w "files-put: a name taken, replaced" put-hello files-put 6 replace
fresh_w
mkdir "$H/notes/hello.txt"
same_w "files-put: a folder has the name" put-hello files-put 6 replace
fresh_w
: >"$H/notes/.homecloud-upload.123"
: >"$H/notes/.homecloud-upload.x"
same_w "files-put: parts a cut upload left are removed" put-hello files-put 6
fresh_w
same_w "files-put: a size that is not a number" put-hello files-put 6x
same_w "files-put: a size of 13 digits" put-hello files-put 1000000000000
same_w "files-put: a second word that is not replace" put-hello files-put 6 yes
same_w "files-put: no size" put-hello files-put
same_w "files-put: no input" - files-put 6
same_w "files-put: an empty path" empty files-put 0
fresh_w
for p in notes/../.ssh/x notes/./x notes//x notes/x/. notes/.. ; do
    input_w put-odd '%s\nhello\n' "@H@/$p"
    same_w "files-put: a path with $p" put-odd files-put 6
done
input_w put-rel 'notes/hello.txt\nhello\n'
same_w "files-put: a relative path" put-rel files-put 6
input_w put-tab '%s\nhello\n' "@H@/notes/a	b"
same_w "files-put: a control character in the path" put-tab files-put 6
input_w put-utf '%s/caf\xc3\xa9\nhello\n' "@H@/notes"
same_w "files-put: a byte past ASCII in the path" put-utf files-put 6
input_w put-long '%s/%01100d\nhello\n' "@H@/notes" 0
same_w "files-put: a path past 1024 bytes" put-long files-put 6
for p in /etc/passwd "$root/etc/x" "$root/home/x" "$H" "$H/" "$H/.ssh/authorized_keys" "$H/.homecloud/link.sh" \
    "$H/.homecloud/x/y" "$H/.local" "$H/.config" "$H/.local/share" "$H/.local/share/remarkable" \
    "$H/.local/share/remarkable/xochitl" "$H/.config/remarkable" "$H/.config/remarkable/xochitl.conf" \
    "$H/notes/missing/x" "$H/.ssh"; do
    input_w put-out '%s\nhello\n' "$p"
    same_w "files-put: refused at ${p#"$root"}" put-out files-put 6 replace
done
fresh_w
echo "a file" >"$H/notes/afile"
input_w put-under-file '%s\nhello\n' "@H@/notes/afile/x"
same_w "files-put: a folder that is a file" put-under-file files-put 6
fresh_w
ln -s "$root/etc" "$H/out"
mkdir -p "$root/etc"
input_w put-link-out '%s\nhello\n' "@H@/out/x"
same_w "files-put: through a link that leads out of /home/root" put-link-out files-put 6
fresh_w
ln -s "$H/.ssh" "$H/keys"
input_w put-link-ssh '%s\nhello\n' "@H@/keys/authorized_keys"
same_w "files-put: through a link that leads to .ssh" put-link-ssh files-put 6 replace
fresh_w
ln -s "$H/notes" "$H/also"
input_w put-link-in '%s\nhello\n' "@H@/also/hello.txt"
same_w "files-put: through a link that stays in /home/root" put-link-in files-put 6
fresh_w
mkdir -p "$H/.config/rmobsidian"
input_w put-config '%s\nhello\n' "@H@/.config/rmobsidian/config.qml"
same_w "files-put: a file in a folder of .config" put-config files-put 6
fresh_w
ln -s nowhere "$H/notes/dangling"
input_w put-dangling '%s\nhello\n' "@H@/notes/dangling"
same_w "files-put: a dangling link, not confirmed" put-dangling files-put 6
same_w "files-put: a dangling link, replaced" put-dangling files-put 6 replace
