# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; MASK is read by bytes
# Sourced by tests/harness.sh: slice 3, `files-get`: what is refused, kept back, asked twice for and sent.

fresh
h="$root/home/root"
mkdir -p "$h/.ssh" "$h/.config/remarkable" "$h/.config/tool" "$h/folder" "$h/.homecloud"
printf 'key' > "$h/.ssh/id"
printf 'own' > "$h/.homecloud/link.sh"
printf 'pem' > "$h/cert.pem"
printf 'token' > "$h/.config/remarkable/other.conf"
printf 'qml' > "$h/.config/tool/config.qml"
printf 'kept' > "$h/xochitl.conf.bak"
ln -s .ssh/id "$h/to-key"
ln -s gone "$h/to-nothing"
head -c 3000000 /dev/urandom > "$h/big.bin"
printf 'q' > "$h/we ird \$x *[a] '\"\\.txt"
printf 'n' > "$h/xy"
printf 'locked' > "$h/locked"
chmod 000 "$h/locked"
bytes "files-get with no input" "" files-get
bytes "files-get of an empty line" "$(input '\n')" files-get
bytes "files-get with a word too many" "$(input "$h/big.bin\n")" files-get x
bytes "files-get of a relative path" "$(input 'home/root/big.bin\n')" files-get
bytes "files-get of a path with a dot part" "$(input "$h/./big.bin\n")" files-get
bytes "files-get of a path with a dot-dot part" "$(input "$h/folder/../big.bin\n")" files-get
bytes "files-get of a path ending in a dot" "$(input "$h/.\n")" files-get
bytes "files-get of a path with two slashes" "$(input "$h//big.bin\n")" files-get
bytes "files-get of a path with a tab" "$(input "$h/a\tb\n")" files-get
bytes "files-get of a path not ASCII" "$(input "$h/\303\274\n")" files-get
bytes "files-get of a path over 1024 bytes" "$(input "$h/$(printf 'a%.0s' $(seq 1030))\n")" files-get
bytes "files-get of a key" "$(input "$h/.ssh/id\n")" files-get
bytes "files-get of a key not there" "$(input "$h/.ssh/nothing\n")" files-get
bytes "files-get of the link's own file" "$(input "$h/.homecloud/link.sh\nconfirmed\n")" files-get
bytes "files-get of a link to a key" "$(input "$h/to-key\n")" files-get
bytes "files-get of a .pem" "$(input "$h/cert.pem\n")" files-get
bytes "files-get of a settings copy" "$(input "$h/xochitl.conf.bak\n")" files-get
bytes "files-get of /etc/shadow" "$(input '/etc/shadow\n')" files-get
bytes "files-get of an open file of a process" "$(input '/proc/self/fd/0\n')" files-get
bytes "files-get of a folder" "$(input "$h/folder\n")" files-get
bytes "files-get of nothing there" "$(input "$h/nothing\n")" files-get
bytes "files-get of a link to nothing" "$(input "$h/to-nothing\n")" files-get
bytes "files-get of a cloud token, not confirmed" "$(input "$h/.config/remarkable/other.conf\n")" files-get
bytes "files-get of a cloud token, confirmed" "$(input "$h/.config/remarkable/other.conf\nconfirmed\n")" files-get
bytes "files-get of a cloud token, confirmed with no line break" "$(input "$h/.config/remarkable/other.conf\nconfirmed")" files-get
bytes "files-get of a cloud token, confirmed with a carriage return" "$(input "$h/.config/remarkable/other.conf\nconfirmed\r\n")" files-get
bytes "files-get of a config.qml, confirmed" "$(input "$h/.config/tool/config.qml\nconfirmed\n")" files-get
bytes "files-get of 3 MB of binary, the path with no line break" "$(input "$h/big.bin")" files-get
bytes "files-get of a name with odd characters" "$(input "$h/we ird \$x *[a] '\"\\\\.txt\n")" files-get
bytes "files-get of a path with a NUL byte in it" "$(input "$h/x\0y\n")" files-get
bytes "files-get of a file it cannot read" "$(input "$h/locked\n")" files-get
