# shellcheck shell=bash disable=SC2154 # $root and $now are the harness's
# Sourced by tests/harness.sh: slice 8, the run of a Vellum action the link starts, up to the unit it hands the
# action to. Each case compares the lines, the exit code, the calls that change systemd, the files left in /run, and
# the unit's files in the link's folder and in Vellum's. The unit itself is a stand-in here: it writes what it was
# started with into its log, and the line the unit would end with.

# Vellum's program (it does nothing here), every unit inactive, and a stand-in for systemd-run that writes each of
# its words on a line of the log (StandardOutput=append:<log>), with the test folder, the script's path and the run
# HOMECLOUD_PARENT names written plainly, then the line in $root/sd/unit-says, if there is one
vellum_here() {
    mkdir -p "$root/home/root/.vellum/bin"
    printf '#!/bin/sh\nexit 0\n' > "$root/home/root/.vellum/bin/vellum"
    chmod +x "$root/home/root/.vellum/bin/vellum"
    : > "$root/sd/inactive"
    cat > "$root/bin/systemd-run" <<STAND
#!/bin/sh
echo "systemd-run \$*" >> "$root/calls"
log=
for a in "\$@"; do case \$a in StandardOutput=append:*) log=\${a#StandardOutput=append:} ;; esac; done
[ -n "\$log" ] || exit 1
for a in "\$@"; do
    case \$a in
        --setenv=HOMECLOUD_PARENT=*)
            if [ "\${a#--setenv=HOMECLOUD_PARENT=}" = "\$(cat "$root/run/homecloud-link.lock")" ]; then
                a="--setenv=HOMECLOUD_PARENT=(the run that holds the lock)"
            else
                a="--setenv=HOMECLOUD_PARENT=(another run)"
            fi
            ;;
        "$root/link.sh" | "$root/home/root/.homecloud/link.sh") a="(the link's script)" ;;
    esac
    echo "unit word: \$a" | sed "s#$root#ROOT#g" >> "\$log"
done
[ ! -f "$root/sd/unit-says" ] || cat "$root/sd/unit-says" >> "\$log"
STAND
    chmod +x "$root/bin/systemd-run"
}
# the unit's files: what the link's folder and Vellum's state folder hold, and the code file
vellum_files() {
    for d in "$root/home/root/.homecloud/vellum" "$root/home/root/.vellum/state"; do
        [ ! -d "$d" ] || (cd "$d" && find . -type f | sort | sed "s#^\.#${d#"$root"}#")
    done
}
# same_held, with the unit's files compared too: `left` adds them for the cases of this file only
eval "$(declare -f left | sed '1s/^left /left_before_8 /')"
left() {
    left_before_8
    vellum_files
}

# words the link refuses before the lock, in the script's order
fresh
same "vellum-uninstall takes keep or all" vellum-uninstall some
same "vellum-install takes the pinned installer's sum only" vellum-install 0000000000000000000000000000000000000000000000000000000000000000
same "vellum-add all is refused" vellum-add all
same "vellum-upgrade all takes no version" vellum-upgrade all 1.0
same "vellum-del all is refused among names" vellum-del a,all
same "vellum-del: an empty name" vellum-del a,,b
same "vellum-del: a name read as an option" vellum-del a,-b
same "vellum-del: seventeen names" vellum-del a,b,c,d,e,f,g,h,i,j,k,l,m,n,o,p,q
same "vellum-add: a colon in a name" vellum-add a:b
same "vellum-add: a name of 65 characters" vellum-add aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
same "vellum-reenable takes no word" vellum-reenable now
same "vellum-del takes one word" vellum-del a b

# refused under the lock, nothing handed to a unit
fresh
same_held "vellum-add: Vellum is not installed" vellum-add appload

fresh
vellum_here
same_held "vellum-install: Vellum is installed" vellum-install ae062f89dad4e3d5e6e44c1314293d966013a0d75a875e689503a5d005a61b53 < /dev/null

fresh
vellum_here
: > "$root/sd/failed"
same_held "vellum-add: the interface is failing by itself" vellum-add appload

fresh
vellum_here
rm -f "$root/sd/inactive"
same_held "vellum-add: another Vellum unit runs" vellum-add appload

fresh
vellum_here
printf '%s\n' $((now - 100)) $((now - 50)) > "$root/journal"
same_held "vellum-add: two starts in the last 10 minutes" vellum-add appload

fresh
vellum_here
printf '%s\n' $((now - 300)) $((now - 20)) $((now - 10)) > "$root/run/homecloud-link.starts"
same_held "vellum-del: three starts noted by the link" vellum-del appload

# the installer that did not arrive whole: nothing, then one that is not the pinned one
fresh
vellum_here
rm -rf "$root/home/root/.vellum"
same_held "vellum-install: no installer arrived" vellum-install ae062f89dad4e3d5e6e44c1314293d966013a0d75a875e689503a5d005a61b53 < /dev/null

fresh
vellum_here
rm -rf "$root/home/root/.vellum"
echo 'echo not the installer' > "$root/not-the-installer"
same_held "vellum-install: an installer that is not the pinned one" vellum-install ae062f89dad4e3d5e6e44c1314293d966013a0d75a875e689503a5d005a61b53 < "$root/not-the-installer"

# handed to the unit: the words it is started with, the log passed on, and the unit's files moved once out of
# Vellum's folder
fresh
vellum_here
echo "homecloud-link vellum vellum-add appload code=0 ui=running back=none" > "$root/sd/unit-says"
mkdir -p "$root/home/root/.vellum/state"
echo kept > "$root/home/root/.vellum/state/homecloud-before.state"
echo 0 > "$root/home/root/.vellum/state/homecloud-vellum.code"
same_held "vellum-add handed to the unit, old files moved" vellum-add appload

fresh
vellum_here
echo "homecloud-link vellum vellum-upgrade all code=0 ui=running back=none" > "$root/sd/unit-says"
same_held "vellum-upgrade all handed to the unit" vellum-upgrade all

fresh
vellum_here
echo "homecloud-link vellum vellum-add appload 0.2.1-r0 code=0 ui=running back=none" > "$root/sd/unit-says"
same_held "vellum-add of a planned version handed to the unit" vellum-add appload 0.2.1-r0

fresh
vellum_here
same_held "the unit ended without saying how" vellum-reenable

fresh
vellum_here
echo "homecloud-link vellum vellum-uninstall keep code=0 ui=running back=none" > "$root/sd/unit-says"
same_held "vellum-uninstall keep handed to the unit" vellum-uninstall keep

eval "$(declare -f left_before_8 | sed '1s/^left_before_8 /left /')"
unset -f left_before_8
