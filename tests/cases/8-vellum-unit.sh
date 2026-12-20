# shellcheck shell=bash disable=SC2154 # $root and $now are the harness's
# Sourced by tests/harness.sh after 8-0-vellum.sh (its helpers): slice 8, the unit's half of a Vellum action,
# `link.sh --vellum-unit` against rmlink in the unit. Each case compares the lines, the exit code, the calls that
# change systemd, the files in /run, the unit's files and log, the snapshot, Vellum's packages and world, and each
# run of Vellum's unit. A case that ends with the interface judged waits 15 s on each side, as `settle` does.

eval "$(declare -f left | sed '1s/^left /left_before_8 /')"
left() {
    left_before_8
    unit_left
}

# an add that goes through: Vellum runs, the interface runs and settles, the counter is reset once
fresh
unit_here
same_unit "unit: vellum-add goes through" vellum-add tripletap

# Vellum fails: the add is taken back and the interface started without the mods
fresh
unit_here
echo 1 > "$root/sd/vellum-add"
same_unit "unit: vellum-add fails and is taken back" vellum-add tripletap

# another version than planned: taken back with code 7
fresh
unit_here
echo 1.1-r0 > "$root/sd/vellum-version"
same_unit "unit: vellum-add installs another version than planned" vellum-add tripletap 1.2-r0

# two names removed at once, through xovi's start with the mods loaded
fresh
with_xovi
unit_here
same_unit "unit: vellum-del of two names, with xovi" vellum-del appload,xovi

# the index cannot be updated: said, and the upgrade goes on from the one it has
fresh
unit_here
echo 1 > "$root/sd/vellum-update"
same_unit "unit: vellum-upgrade all, update failed" vellum-upgrade all

# reenable: its status's last line, lower case letters only
fresh
unit_here
echo "Reenable: OK, all mods set up" > "$root/sd/reenable-says"
same_unit "unit: vellum-reenable says its status" vellum-reenable

# uninstall: what was kept goes once Vellum is gone
fresh
unit_here
echo ended > "$root/home/root/.homecloud/vellum/homecloud-before.state"
same_unit "unit: vellum-uninstall keep" vellum-uninstall keep

# an earlier action that did not finish is taken back first
fresh
unit_here
echo kept > "$root/home/root/.homecloud/vellum/homecloud-before.state"
printf '%s\n' appload > "$root/home/root/.homecloud/vellum/homecloud-before.world"
printf '%s\n' "appload 0.2.0-r0" > "$root/home/root/.homecloud/vellum/homecloud-before.installed"
same_unit "unit: an earlier action is taken back first" vellum-del xovi

# an earlier action whose take back fails: nothing else runs, code 4
fresh
unit_here
echo failed > "$root/home/root/.homecloud/vellum/homecloud-before.state"
cp "$root/home/root/.vellum/etc/apk/world" "$root/home/root/.homecloud/vellum/homecloud-before.world"
printf '%s\n' "appload 0.2.1-r0" "xovi 0.3-r0" > "$root/home/root/.homecloud/vellum/homecloud-before.installed"
echo 1 > "$root/sd/vellum-fix"
same_unit "unit: an earlier take back fails" vellum-add tripletap

# what Vellum has cannot be kept: nothing changes, code 4
fresh
unit_here
rm -f "$root/home/root/.vellum/lib/apk/db/installed"
same_unit "unit: what Vellum has cannot be kept" vellum-add tripletap

# each run of Vellum ended at its limit: said, the take back fails too
fresh
unit_here
: > "$root/sd/kill-run"
same_unit "unit: every run of Vellum ended at its limit" vellum-add tripletap

# a hook stopped the interface and three starts are in the last 10 minutes: it is not started again (held)
fresh
unit_here
: > "$root/sd/inactive"
printf '%s\n' $((now - 300)) $((now - 200)) $((now - 100)) > "$root/run/homecloud-link.starts"
same_unit "unit: no room to start the interface again" vellum-add tripletap

# the installer runs with bash, onto a tablet without Vellum
fresh
unit_here
rm -rf "$root/home/root/.vellum"
printf 'mkdir -p "%s/home/root/.vellum/bin"\necho installed\n' "$root" > "$root/home/root/.homecloud/vellum/vellum-bootstrap.sh"
same_unit "unit: vellum-install runs the installer" vellum-install ae062f89dad4e3d5e6e44c1314293d966013a0d75a875e689503a5d005a61b53

# the installer ended at its limit: said, code 1
fresh
unit_here
rm -rf "$root/home/root/.vellum"
: > "$root/home/root/.homecloud/vellum/vellum-bootstrap.sh"
: > "$root/sd/kill-run"
same_unit "unit: vellum-install ended at its limit" vellum-install ae062f89dad4e3d5e6e44c1314293d966013a0d75a875e689503a5d005a61b53

# cut off while a run of Vellum goes (a dropped link, the unit ended): the run's unit is stopped, the masks lifted
for sig in TERM HUP; do
    fresh
    unit_here
    printf '#!/bin/sh\nsleep 3\nexit 0\n' > "$root/home/root/.vellum/bin/vellum"
    CUT=$sig same_unit "unit: cut off by $sig while Vellum runs" vellum-add tripletap
done

# cut off while the unit stops the interface to take an add back, with 3 starts in the last 10 minutes: the marker
# goes and the interface stays stopped, no 4th start (the unit's finish, start_left in the safety core)
fresh
unit_here
echo 1 > "$root/sd/vellum-add"
: > "$root/sd/slow-stop"
printf '%s\n' $((now - 300)) $((now - 200)) $((now - 100)) > "$root/run/homecloud-link.starts"
CUT=TERM same_unit "unit: cut off while the interface stops, no room to start it" vellum-add tripletap

eval "$(declare -f left_before_8 | sed '1s/^left_before_8 /left /')"
unset -f left_before_8
