# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's
# Sourced by tests/harness.sh: slice 3, `backup` under the lock link.sh hands over: the tar of the documents and the
# settings without their Wi-Fi networks, compared byte for byte; the copy gone after each run.

docs() { # a documents folder with odd names, nested folders, an empty one, a link, hidden files and binary bytes
    local d="$root/home/root/.local/share/remarkable/xochitl"
    mkdir -p "$d/0a1b-uuid" "$d/empty" "$d/sp ace" "$d/ünï"
    printf '{"visibleName":"A"}' > "$d/0a1b-uuid.metadata"
    head -c 300000 /dev/urandom > "$d/0a1b-uuid/page.rm"
    printf 'x\0y\n' > "$d/.hidden"
    printf 'q' > "$d/sp ace/we ird \$x *[a] '\"\\.txt"
    : > "$d/ünï/zero"
    ln -s 0a1b-uuid.metadata "$d/link"
    chmod 640 "$d/0a1b-uuid.metadata"
    find "$d" -exec touch -h -d @$((now - 86400)) {} +
}
settings() { # the settings file's text, as printf's %b
    mkdir -p "$root/home/root/.config/remarkable"
    printf '%b' "$1" > "$root/home/root/.config/remarkable/xochitl.conf"
}
fresh
bytes_held "backup with no documents folder" backup
docs
bytes_held "backup of the documents, no settings" backup
settings '[General]\nwifinetworks=1\ndevicetoken=CHANGE_ME\n[WifiNetworks]\n1\\\\ssid=CHANGE_ME\n1\\\\password=CHANGE_ME\n[Wifinetworks]\nx=1\n[WiFiNetworks] \nkept=space after\n[wifinetworks]\r\nkept=carriage return\n[\nlone=bracket\n[Other]\nback=1'
bytes_held "backup with the settings: Wi-Fi sections left out, the script's way" backup
mkdir -p "$root/home/root/.homecloud/send"
printf 'stale and longer than the copy\n%.0s' $(seq 100) > "$root/home/root/.homecloud/send/xochitl.conf"
chmod 644 "$root/home/root/.homecloud/send/xochitl.conf"
bytes_held "backup over a copy a cut-off run left, its mode kept" backup
conf="$root/home/root/.config/remarkable/xochitl.conf"
mkdir -p "$root/elsewhere"
mv "$conf" "$root/elsewhere/conf"
ln -s "$root/elsewhere/conf" "$conf"
bytes_held "backup with the settings a link" backup
rm "$conf"
mkdir "$conf"
bytes_held "backup with the settings a folder (left out)" backup
rmdir "$conf"
settings '[General]\na=1\n'
ln -sf /dev/full "$root/home/root/.homecloud/send/xochitl.conf"
bytes_held "backup when the copy cannot be written (a full disk)" backup
rm -f "$root/home/root/.homecloud/send/xochitl.conf"
# shellcheck disable=SC2016 # run by bytes_held, on each side's folder
BEFORE='chmod 000 "$root/home/root/.local/share/remarkable/xochitl/0a1b-uuid/page.rm"'
# shellcheck disable=SC2016 # the same
AFTER='chmod 644 "$root/home/root/.local/share/remarkable/xochitl/0a1b-uuid/page.rm"'
bytes_held "backup of a document it cannot read" backup
BEFORE='' AFTER=''
GROW="$root/home/root/.local/share/remarkable/xochitl/0a1b-uuid/page.rm"
bytes_held "backup of a document that grows while it is read" backup
GROW=
