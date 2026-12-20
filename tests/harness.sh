#!/usr/bin/env bash
# The equivalence harness: runs rmfakecloud-rs's tablet/link.sh and rmlink on the same test folder and compares what
# each prints and its exit code, action by action. An action moves to rmlink only when this passes for it.
#
#   tests/harness.sh <link.sh> <rmlink built with --features harness>
#
# The script is the one tests/link.sh.pin names (commit and sha256), checked here before anything runs. It runs as
# rmfakecloud-rs's own tests run it: with the tablet's paths rewritten into the test folder and the stand-ins there
# first on PATH. CI runs this with BusyBox first on PATH too, as the tablet's shell and tools are BusyBox.
#
# Every value here is made up: no token, key, address or name of a real tablet.
set -euo pipefail
cd "$(dirname "$0")/.."
link=$1
agent=$2
want=$(cut -d' ' -f2 tests/link.sh.pin)
have=$(sha256sum "$link" | cut -d' ' -f1)
[ "$have" = "$want" ] || { echo "harness: $link is not the pinned script ($have, pinned $want)"; exit 1; }
test_line=$("$agent" self-test)
grep -q ' harness$' <<< "$test_line" || { echo "harness: $agent is not a harness build"; exit 1; }

now=1800000000
failed=0
root=
# what each side printed, kept out of the test folder
work=$(mktemp -d)
# the action's input, and a function run before each side for an action that changes what it reads (none by default)
input=
before=

# a fresh test folder: the stand-ins and the script with its paths rewritten into it.
# - date (the clock) and journalctl (the starts it lists, from the file journal: one time in seconds a line);
# - systemctl, which answers what a case set with `answer`, and exit code 1 for anything else;
# - uname (aarch64 unless the file uname says otherwise), pidof (the file pidof, else nothing and exit 1), ip (the
#   file ip) and df (a fixed room).
# BusyBox's shell runs its own applets before any on PATH, so the script's calls of date, uname, pidof, ip and df are
# rewritten to name the stand-ins. The tablet's /etc and /usr are rewritten where a path starts (not inside
# "$vellum/etc", which is the folder's own), and so is /sys (not inside /proc/sys), and the boot partitions by name.
fresh() {
    [ -z "$root" ] || rm -rf "$root"
    root=$(mktemp -d)
    mkdir -p "$root/bin" "$root/run" "$root/home/root" "$root/sys/class/power_supply" "$root/proc/sys/kernel/random" \
        "$root/systemd" "$root/etc/systemd/system" "$root/usr/sbin" "$root/usr/bin" "$root/dev"
    echo 0f1e2d3c-aaaa-bbbb-cccc-0123456789ab > "$root/proc/sys/kernel/random/boot_id"
    : > "$root/journal"
    : > "$work/input"
    input=
    before=
    # shellcheck disable=SC2016 # the stand-in's own $1 and $@
    printf '#!/bin/sh\nif [ "$1" = +%%s ]; then echo %s; else exec busybox date "$@"; fi\n' "$now" > "$root/bin/date"
    cat > "$root/bin/journalctl" <<STAND
#!/bin/sh
case " \$* " in
    *" short-unix "*) while read -r t; do echo "\$t.000000 tablet systemd[1]: Started xochitl.service"; done < "$root/journal" ;;
    *) while read -r t; do echo "Started xochitl.service"; done < "$root/journal" ;;
esac
STAND
    cat > "$root/bin/systemctl" <<STAND
#!/bin/sh
k=\$(printf '%s' "\$*" | tr ' /' '__')
[ -f "$root/systemd/\$k.code" ] || exit 1
cat "$root/systemd/\$k"
exit "\$(cat "$root/systemd/\$k.code")"
STAND
    printf '#!/bin/sh\ncat "%s/uname" 2>/dev/null || echo aarch64\n' "$root" > "$root/bin/uname"
    printf '#!/bin/sh\n[ -f "%s/pidof" ] || exit 1\ncat "%s/pidof"\n' "$root" "$root" > "$root/bin/pidof"
    printf '#!/bin/sh\ncat "%s/ip" 2>/dev/null\nexit 0\n' "$root" > "$root/bin/ip"
    # a fixed room under /home/root: the runner's own changes as the cases write their files
    printf '#!/bin/sh\necho "Filesystem 1024-blocks Used Available Capacity Mounted on"\necho "/dev/root 1000 10 990 1%%%% /"\n' > "$root/bin/df"
    chmod +x "$root/bin/"*
    sed -e "1a PATH=\"$root/bin:\$PATH\"" -e "s#date +%s#$root/bin/date +%s#g" \
        -e "s#\([^A-Za-z0-9_.\$}-]\)/etc/#\1$root/etc/#g" -e "s#\([^A-Za-z0-9_.\$}-]\)/usr/#\1$root/usr/#g" \
        -e "s#/dev/mmcblk0boot#$root/dev/mmcblk0boot#g" -e "s#uname -m#$root/bin/uname -m#g" \
        -e "s#pidof xochitl#$root/bin/pidof xochitl#g" -e "s#ip -4 -o addr#$root/bin/ip -4 -o addr#g" -e "s#df -kP#$root/bin/df -kP#g" \
        -e "s#/home/root/#$root/home/root/#g" -e "s#\([^A-Za-z0-9_.\$}-]\)/sys/#\1$root/sys/#g" \
        -e "s#/run/homecloud#$root/run/homecloud#g" -e "s#\"/proc/#\"$root/proc/#g" "$link" > "$root/link.sh"
}
supply() { # name, then file=value pairs
    local d="$root/sys/class/power_supply/$1"
    shift
    mkdir -p "$d"
    for kv in "$@"; do echo "${kv#*=}" > "$d/${kv%%=*}"; done
}
answer() { # systemctl's words, what it prints (nothing when empty), its exit code
    local k
    k=$(printf '%s' "$1" | tr ' /' '__')
    if [ -n "$2" ]; then printf '%s\n' "$2" > "$root/systemd/$k"; else : > "$root/systemd/$k"; fi
    echo "$3" > "$root/systemd/$k.code"
}
put() { # a file on the tablet, its folders made, with the text given (printf's format)
    mkdir -p "$(dirname "$root$1")"
    # shellcheck disable=SC2059 # the text is the format, as the cases write it
    printf -- "$2" > "$root$1"
}
program() { # a program on the tablet: its path and the body of its script
    mkdir -p "$(dirname "$root$1")"
    printf '#!/bin/sh\n%s\n' "$2" > "$root$1"
    chmod +x "$root$1"
}
# Each side's output and exit code must be the same byte for byte, and so must its errors, except the shell's own
# diagnostics ("<script>: line N: ..."): BusyBox's shell says "can't open" for a `<FILE 2>/dev/null` whose file is
# missing, as it opens the input before it sends errors away, which is the shell's and not the link's.
same() { # name, action words...
    local name=$1 shell_code=0 agent_code=0 first more side
    shift
    printf '%s' "$input" > "$work/input"
    [ -z "$before" ] || "$before"
    SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test < "$work/input" > "$work/shell" 2> "$work/shell.err" ||
        shell_code=$?
    [ -z "$before" ] || "$before"
    RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" PATH="$root/bin:$PATH" "$agent" "$@" < "$work/input" > "$work/agent" \
        2> "$work/agent.err" || agent_code=$?
    grep -v "^$root/link.sh: line [0-9]*: " "$work/shell.err" > "$work/shell.said" || true
    cp "$work/agent.err" "$work/agent.said"
    for side in shell agent; do cat "$work/$side.said" >> "$work/$side"; done
    if cmp -s "$work/shell" "$work/agent" && [ "$shell_code" = "$agent_code" ]; then
        first=$(head -n 1 "$work/agent" | cut -b1-200 | tr -c ' -~' '.')
        more=$(($(wc -l < "$work/agent") - 1))
        [ "$more" -gt 0 ] && first="$first (and $more lines more)"
        echo "same: $name ($agent_code): $first"
    else
        echo "DIFFERENT: $name"
        echo "  link.sh exit $shell_code, rmlink exit $agent_code; link.sh's output (<) against rmlink's (>):"
        diff "$work/shell" "$work/agent" | head -n 30 | tr -c ' -~\n' '.' || true
        echo "  the test folder's /run:"
        find "$root/run" -mindepth 1 | sed "s|^$root|    |"
        for f in "$root"/run/homecloud-link.*; do [ -f "$f" ] && echo "    ${f##*/}: $(head -c 200 "$f")"; done
        failed=1
    fi
}

# ---- facts ----

fresh
same "facts with nothing" facts

fresh
supply a-marker type=Battery scope=Device capacity=12
supply battery type=Battery capacity=80 status=Discharging
supply charger type=USB_PD online=0
printf '%s\n' $((now - 900)) $((now - 300)) $((now - 100)) > "$root/run/homecloud-link.starts"
same "facts: battery, two recent starts of the link's own" facts

fresh
supply battery type=Battery capacity=15 status=Discharging
supply usb type=USB online=1
echo $((now - 50)) > "$root/run/homecloud-link.starts"
printf '%s\n' $((now - 590)) $((now - 200)) $((now - 50)) > "$root/journal"
same "facts: charging, three starts in the journal" facts

fresh
supply battery type=Battery capacity=55 status=Full
printf '%s\n' $((now - 650)) $((now - 640)) > "$root/journal"
same "facts: two starts that already left the window" facts

fresh
supply mains type=Mains online=1
printf '%s\n' abc '' "$((now - 20)).5" $((now - 30)) > "$root/run/homecloud-link.starts"
same "facts: notes with a word, an empty line and a fraction; no battery" facts

# ---- the read-only actions (slice 2) ----

conf=/home/root/.config/remarkable/xochitl.conf
xovi=/home/root/xovi/exthome/qt-resource-rebuilder

fresh
same "token with no settings" token
same "installed with no installer" installed
same "tripletap-version with nothing" tripletap-version
same "clients with nothing" clients
same "configs with nothing" configs
same "guard with nothing left" guard
same "steady" steady
same "vellum-state without Vellum" vellum-state
same "vellum-log with nothing" vellum-log
same "replaced-list with nothing" replaced-list
same "conf-read with no settings" conf-read
same "os-state on a tablet without slots" os-state
same "tailscale-setup state with nothing" tailscale-setup state
same "tailnet-ssh state with nothing" tailnet-ssh state
same "keepawake status without the program" keepawake status
same "program without the interface" program
same "system with nothing" system
same "pieces with nothing" pieces
same "a read-only action with a word" system extra

fresh
put "$conf" '[General]\ndevicetoken=CHANGE_ME\n'
put /home/root/rmfakecloud/install.sh '#!/bin/sh\necho installer\n'
same "token: a token" token
same "installed: the installer's sum" installed
put "$conf" '[General]\ndevicetoken=\nusertoken=CHANGE_ME\n'
same "token: an empty one" token

fresh
put /home/root/xovi-tripletap/version.txt 'v1.1.1 (made up)\n'
same "tripletap-version: there, its service not enabled" tripletap-version
answer "is-enabled --quiet xovi-tripletap.service" "" 0
same "tripletap-version: enabled" tripletap-version

fresh
put "$xovi/rmobsidian-3.29.qmd" 'menu\n'
put /home/root/xovi/exthome/appload/rmpaprika/manifest.json '{"name":"made up"}\n'
same "clients: two of three" clients

fresh
put /home/root/.config/homecloud/config.qml '  property string url: "https://example.com:3000/a b"\n  property string token: "CHANGE_ME"\n'
put /home/root/.config/rmobsidian/config.qml 'property string url:"http://example.com/%%7e~x"\nproperty string token: ""\n'
put /home/root/.config/rmpaprika/config.qml 'nothing here\n'
same "configs: an address and a token, an address alone, neither" configs

fresh
touch "$root/run/homecloud-link.guard.cleared"
# shellcheck disable=SC2329 # run through $before
mark_cleared() { touch "$root/run/homecloud-link.guard.cleared"; }
before=mark_cleared
same "guard: masks a dead run left, cleared" guard
before=
# the harness itself is a run still going: its process id, this boot and its start time
started=$(sed 's/.*) //' "/proc/$$/stat" | cut -d' ' -f20)
# shellcheck disable=SC2329 # run through $before
mark_held() { echo "$$ 0f1e2d3c-aaaa-bbbb-cccc-0123456789ab $started" > "$root/run/homecloud-link.guard"; }
before=mark_held
same "guard: held by a run still going" guard
before=

fresh
answer "is-failed --quiet xochitl.service" "" 0
same "steady: the interface failed" steady
fresh
answer "show -p NRestarts --value xochitl.service" "2" 0
same "steady: restarted by itself" steady
answer "show -p NRestarts --value xochitl.service" "0" 0
same "steady: no restarts" steady

fresh
mkdir -p "$root/home/root/.homecloud/vellum"
seq 1 250 | sed 's/^/line /' > "$root/home/root/.homecloud/vellum/homecloud-vellum.log"
printf 'the last line, without its break' >> "$root/home/root/.homecloud/vellum/homecloud-vellum.log"
printf '1\n' > "$root/home/root/.homecloud/vellum/homecloud-vellum.code"
answer "is-active --quiet homecloud-vellum.service" "" 0
same "vellum-log: the last 200 lines, still running, code 1" vellum-log

fresh
program /home/root/.vellum/bin/vellum 'exit 0'
put /etc/os-release 'NAME=x\nIMG_VERSION="3.29.0.1"\n'
put /home/root/.vellum/state/osver '3.26.0.68\n'
mkdir -p "$root/sys/devices/soc0"
printf 'reMarkable Paper Pro Move\0' > "$root/sys/devices/soc0/machine"
put /home/root/.vellum/hooks/post-os-upgrade/10-reenable 'x\n'
put /home/root/.vellum/etc/apk/repositories '# a comment\n  https://example.com/vellum/main  extra\n\n\thttps://example.com/vellum/testing\n'
put /home/root/.vellum/etc/apk/keys/made-up.rsa.pub '-----BEGIN PUBLIC KEY-----\nAAAAmadeup\r\nBBBB madeup\n-----END PUBLIC KEY-----\n'
ln -s made-up.rsa.pub "$root/home/root/.vellum/etc/apk/keys/a-link.pub"
put /home/root/.homecloud/vellum/homecloud-before.state 'ended\n'
printf '%s\n' $((now - 100)) $((now - 50)) > "$root/run/homecloud-link.starts"
put /home/root/owned/present 'made up\n'
ln -s present "$root/home/root/owned/a-link"
r=${root#/}
put /home/root/.vellum/lib/apk/db/installed "P:xovi\nV:1.2.0-r0\nF:$r/home/root/owned\nR:present\nZ:Q1aaaa=\nR:a-link\nZ:Q1bbbb=\nR:gone\nZ:Q1cccc=\n\nP:appload\nV:0.5-r1\n"
put /home/root/.vellum/etc/apk/world 'xovi\n\nappload\n'
same "vellum-state: packages, files, keys, a stale setup, re-enable needed" vellum-state
mkdir -p "$root/etc/vellum"
touch "$root/etc/vellum/reenabled"
put /etc/os-release 'IMG_VERSION=3.26.0.68\n'
rm -f "$root/home/root/.homecloud/vellum/homecloud-before.state"
same "vellum-state: re-enabled, the same software, no snapshot" vellum-state

fresh
# shellcheck disable=SC2016 # the stand-in's own $1
program /usr/sbin/rootdev 'case $1 in --active) echo /dev/mmcblk0p2 ;; --next-boot) echo /dev/mmcblk0p2 ;; esac'
same "os-state: rootdev without the updater" os-state
program /usr/sbin/swupdate-from-image-file 'exit 0'
put /etc/os-release 'IMG_VERSION="3.29.0.1"\n'
put /etc/hwrevision 'chiappa 1.0\nsecond line\n'
mkdir -p "$root/sys/devices/platform/lpgpr"
echo 0 > "$root/sys/devices/platform/lpgpr/swu_status"
head -c 70000 /dev/zero | tr '\0' 'b' > "$root/dev/mmcblk0boot0"
answer "show -p ActiveState --value homecloud-swupdate" "active" 0
answer "show -p SubState --value homecloud-swupdate" "exited" 0
supply battery type=Battery capacity=64 status=Charging
same "os-state: slot 2 runs, an install done" os-state
answer "show -p ActiveState --value homecloud-swupdate" "failed" 0
rm -f "$root/dev/mmcblk0boot0"
same "os-state: an install failed, no boot partition" os-state
program /usr/sbin/rootdev 'echo /dev/sda1'
same "os-state: a slot the link does not know" os-state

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

fresh
put /home/root/.homecloud/swap.journal 'src x\n'
put /home/root/.homecloud/replaced/20261201T000000Z.12/a.metadata '{}\n'
put /home/root/.homecloud/replaced/20261201T000000Z.12/b.metadata '{}\n'
put /home/root/.homecloud/replaced/20261201T000000Z.12/b.content '{}\n'
put /home/root/.homecloud/replaced/20261215T000000Z.7/.keep 'x\n'
put /home/root/.homecloud/replaced/a-file 'x\n'
same "replaced-list: two folders, a swap pending" replaced-list

fresh
put "$conf" "[General]\nAutoUpdate=false\nWebInterfaceEnabled=true\nSleepScreenPath=/home/root/x.png\nwifiPassword=CHANGE_ME\nusertoken=CHANGE_ME\nLongValue=$(printf 'v%.0s' $(seq 1 320))\nTabbed=a\tb\nGeometry=@ByteArray(made up)\nnot a setting\n[wifinetworks]\nHome=CHANGE_ME\n[bad section]\nHidden=1\n[Paper]\nTemplate=Blank\n"
put /home/root/.homecloud/backup/xochitl.conf.20261201T000000Z.000001 'x\n'
put /home/root/.homecloud/backup/xochitl.conf.20261202T000000Z.000001 'x\n'
mkdir -p "$root/home/root/.homecloud/backup/xochitl.conf.a-folder"
same "conf-read: plain, hidden and long settings, two copies" conf-read

fresh
put /home/root/.homecloud/tailscale/version '1.104.5\n'
put /home/root/.homecloud/tailscale/result 'done\n'
put /home/root/.homecloud/tailscale/left 'vellum,old-unit!\n'
put /etc/systemd/system/homecloud-tailscaled.service '[Unit]\n'
answer "is-active homecloud-tailscaled" "active" 0
same "tailscale-setup state: installed, its unit at boot" tailscale-setup state

fresh
put /home/root/xovi/scripts/post-start/homecloud-ssh.sh '#!/bin/sh\n'
printf '4: tailscale0    inet 192.0.2.7/32 scope global tailscale0\\       valid_lft forever\n' > "$root/ip"
answer "is-active homecloud-ssh" "active" 0
printf '#!/bin/sh\ncase "$*" in "debug prefs") echo "{\\"RunSSH\\":   true}" ;; *) exit 1 ;; esac\n' > "$root/bin/tailscale"
chmod +x "$root/bin/tailscale"
same "tailnet-ssh state: the hook, its unit, Tailscale SSH on" tailnet-ssh state
printf '#!/bin/sh\nexit 1\n' > "$root/bin/tailscale"
same "tailnet-ssh state: Tailscale's settings not read" tailnet-ssh state

fresh
program /home/root/rmkeepawake/rmkeepawake 'echo "rmkeepawake status installed=yes switch=on holding=no reasons=none until=0 poked=0"; exit 0'
same "keepawake status: the program's own line" keepawake status

fresh
mkdir -p "$root/usr/share/remarkable/templates"
put /usr/share/remarkable/templates/Blank.template '{"made":"up"}\n'
put /usr/share/remarkable/templates/Lined.template '{"lines":1}\n'
put /usr/share/remarkable/templates/templates.json '{}\n'
put /usr/share/remarkable/templates/.hidden.template 'x\n'
same "templates: the .template files as tar makes them" templates
put /usr/bin/xochitl 'ELF made up\0with a zero\n'
same "program: the interface's program" program

fresh
put /etc/os-release 'NAME=x\nIMG_VERSION="3.29.0.1"\n'
# shellcheck disable=SC2016 # the stand-in's own $1
program /usr/sbin/rootdev 'case $1 in --active) echo /dev/mmcblk0p2 ;; --next-boot) echo /dev/mmcblk0p3 ;; esac'
mkdir -p "$root/sys/devices/platform/lpgpr"
echo 1 > "$root/sys/devices/platform/lpgpr/swu_status"
put "$conf" '[General]\nautoupdate=False\nWebInterfaceEnabled=true\nWebInterfaceEnabled=false\nSleepScreenPath=/home/root/x.png\n'
answer "is-active update-engine.service" "inactive" 3
answer "is-enabled update-engine.service" "masked" 1
answer "is-active rm-convert" "active" 0
printf 'HTAB made up head %.0s' $(seq 1 20) > "$root/hashtab.tmp"
mkdir -p "$root$xovi"
mv "$root/hashtab.tmp" "$root$xovi/hashtab"
echo 4242 > "$root/pidof"
put /proc/4242/maps '0000 r-xp /home/root/xovi/xovi.so\n'
put /home/root/xovi/xovi.so 'x'
put /home/root/xovi/extensions.d/qt-resource-rebuilder.so 'x'
program /home/root/.vellum/bin/vellum 'exit 0'
put /home/root/.vellum/lib/apk/db/installed 'P:xovi\nV:1.2.0-r0\nP:qt-resource-rebuilder\nV:0.4"x\nP:vellum\nV:0.9.1\n'
put /home/root/.vellum/state/osver '3.29.0.1\n'
program /home/root/.homecloud/tailscale/bin/tailscale 'echo "{\"BackendState\" :  \"Running\"}"'
same "system: a running tablet with mods, Vellum and Tailscale up" system
program /home/root/.homecloud/tailscale/bin/tailscale 'echo "{\"BackendState\": \"NeedsLogin\"}"'
rm -f "$root/pidof"
same "system: Tailscale down, the interface not running" system

fresh
put "$xovi/homecloud-3.29.qmd" 'a\n'
put "$xovi/pairing-3.29.qmd" 'b\n'
put /home/root/rm-convert/rm-convert 'c\n'
put /home/root/xovi-tripletap/version.txt 'v1.1.1\n'
answer "is-enabled --quiet xovi-tripletap.service" "" 0
program /home/root/rmfakecloud/rmfakecloud-proxy 'echo "other line"; echo "rmfakecloud-proxy status version=0.9.0 x version=1.0.0-rc.1 repair=needed"; echo "rmfakecloud-proxy statusx"'
put /home/root/rmfakecloud/proxy.yml 'made: up\n'
program /home/root/xovi-tripletap/xovi-tripletap 'echo "xovi-tripletap status installed=yes"'
program /home/root/.homecloud/tailscale/bin/tailscaled 'exit 0'
put /home/root/.homecloud/tailscale/version '1.104.5\n'
echo armv7l > "$root/uname"
same "pieces: the patches, both Rust tools, Tailscale to repair, no keep-awake build" pieces
rm -rf "$root/home/root/.homecloud/tailscale"
put /etc/systemd/system/tailscaled.service "[Service]\nExecStart=$root/home/root/.vellum/bin/tailscaled --port 41641\n"
program /home/root/rmkeepawake/rmkeepawake 'echo "rmkeepawake status installed=yes version=0.2.0"'
rm -f "$root/home/root/rmfakecloud/proxy.yml"
same "pieces: Vellum's Tailscale, keep-awake, the proxy without its settings" pieces
rm -f "$root/etc/systemd/system/tailscaled.service"
echo x86_64 > "$root/uname"
same "pieces: no Tailscale on a board without a build" pieces

fresh
# shellcheck disable=SC2016 # a dollar sign the link refuses
same "a word that is not the link's" 'fa$cts'
same "an action that is not the link's" nothing-here

# a closed output (the server gone): the program ends with exit code 1 and says nothing, never a panic. The reader
# of the pipe is gone before the program starts.
{
    sleep 1
    c=0
    RMLINK_TEST_ROOT="$root" "$agent" facts 2>"$root/said" || c=$?
    echo "$c" >"$root/code"
} | true
code=$(cat "$root/code")
said=$(cat "$root/said")
if [ "$code" = 1 ] && [ -z "$said" ]; then
    echo "same: a closed output ends it quietly with 1"
else
    echo "DIFFERENT: a closed output: exit $code, said: $said"
    failed=1
fi

rm -rf "$root" "$work"
exit "$failed"
