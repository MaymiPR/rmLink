# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, files-list, which reads its folder from the input. Every value is made up.

fresh
d=$root/home/root/docs
mkdir -p "$d/folder" "$root/home/root/.config/made-up"
put /home/root/docs/plain.txt 'made up\n'
put /home/root/docs/.hidden 'x\n'
put /home/root/docs/..dots 'x\n'
put /home/root/docs/cert.pem 'x\n'
ln -s plain.txt "$d/a-link"
ln -s nowhere "$d/broken"
put "/home/root/docs/tab$(printf '\t')name" 'x\n'
put /home/root/.config/made-up/config.qml 'x\n'
ln -s "$root/home/root/.config/made-up/config.qml" "$d/to-config"
input="$d/"
same "files-list: a folder of each kind" files-list
input="$root/home/root/.config/made-up"
same "files-list: a settings folder" files-list
input="$d/none"
same "files-list: no such folder" files-list
input=home
same "files-list: a path that is not absolute" files-list
input="$d/../docs"
same "files-list: a path with .." files-list
input=
same "files-list: no path" files-list
