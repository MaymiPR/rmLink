# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now and $failed are the harness's
# Sourced by tests/harness.sh: slice 8's helpers for the cases in 8-vellum-*.sh. No case runs here.
# shellcheck disable=SC2329 # the helpers are called from the other files of slice 8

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

# the unit's world, for the cases of the unit's half: Vellum's program a stand-in that says its words, keeps its
# packages in $root/sd/pkgs ("name version" a line) and writes them as apk's database and world after each run,
# and exits with the code in $root/sd/vellum-<first word> (0 when there is none, and then changes nothing); add
# installs "name=version" at that version and "name" at $root/sd/vellum-version (else 1.0-r0); fix keeps only what
# the world names; reenable status says $root/sd/reenable-says. systemd-run runs its command with its --setenv
# words, its output appended to the log, or, while $root/sd/kill-run is there, ends it at its limit (nothing runs).
# systemctl says "active" or "inactive" for is-active, stop and start of the interface make it so, and show answers
# the start time from $root/sd/when; a stop of the interface takes 5 s while $root/sd/slow-stop is there.
unit_here() {
    local v="$root/home/root/.vellum"
    mkdir -p "$v/bin" "$v/lib/apk/db" "$v/etc/apk" "$root/home/root/.homecloud/vellum"
    printf '%s\n' "appload 0.2.1-r0" "xovi 0.3-r0" > "$root/sd/pkgs"
    cat > "$v/bin/vellum" <<STAND
#!/bin/sh
echo "vellum \$*"
c=\$(cat "$root/sd/vellum-\$1" 2>/dev/null || echo 0)
[ "\$c" = 0 ] || exit "\$c"
case \$1 in
    add)
        shift
        for p in "\$@"; do
            n=\${p%%=*}
            if [ "\$n" != "\$p" ]; then ver=\${p#*=}; else ver=\$(cat "$root/sd/vellum-version" 2>/dev/null || echo 1.0-r0); fi
            grep -v "^\$n " "$root/sd/pkgs" > "$root/sd/pkgs.new"; echo "\$n \$ver" >> "$root/sd/pkgs.new"; mv "$root/sd/pkgs.new" "$root/sd/pkgs"
            grep -qx "\$n" "$v/etc/apk/world" || echo "\$n" >> "$v/etc/apk/world"
        done
        ;;
    del)
        shift
        for n in "\$@"; do
            grep -v "^\$n " "$root/sd/pkgs" > "$root/sd/pkgs.new"; mv "$root/sd/pkgs.new" "$root/sd/pkgs"
            grep -vx "\$n" "$v/etc/apk/world" > "$v/etc/apk/world.new"; mv "$v/etc/apk/world.new" "$v/etc/apk/world"
        done
        ;;
    fix)
        while read -r n ver; do grep -qx "\$n" "$v/etc/apk/world" && echo "\$n \$ver"; done < "$root/sd/pkgs" > "$root/sd/pkgs.new"
        mv "$root/sd/pkgs.new" "$root/sd/pkgs"
        ;;
    reenable) [ "\${2:-}" != status ] || cat "$root/sd/reenable-says" 2>/dev/null ;;
    self) rm -rf "$v" ; exit 0 ;;
esac
while read -r n ver; do printf 'P:%s\nV:%s\n\n' "\$n" "\$ver"; done < "$root/sd/pkgs" > "$v/lib/apk/db/installed"
STAND
    chmod +x "$v/bin/vellum"
    printf '%s\n' appload xovi > "$v/etc/apk/world"
    while read -r n ver; do printf 'P:%s\nV:%s\n\n' "$n" "$ver"; done < "$root/sd/pkgs" > "$v/lib/apk/db/installed"
    echo 100 > "$root/sd/when"
    cat > "$root/bin/systemd-run" <<STAND
#!/bin/sh
echo "systemd-run \$*" | sed "s#$root#ROOT#g" >> "$root/calls"
log=/dev/null
for a in "\$@"; do case \$a in StandardOutput=append:*) log=\${a#StandardOutput=append:} ;; esac; done
[ ! -f "$root/sd/kill-run" ] || exit 1
(
    while [ \$# -gt 0 ]; do
        case \$1 in
            --unit=* | --collect | --wait | --quiet) shift ;;
            -p) shift 2 ;;
            --setenv=*) export "\${1#--setenv=}"; shift ;;
            *) break ;;
        esac
    done
    "\$@"
) >> "\$log" 2>&1
STAND
    cat > "$root/bin/systemctl" <<STAND
#!/bin/sh
echo "systemctl \$*" >> "$root/calls"
case "\$1 \${2:-} \${3:-}" in
    "is-active --quiet xochitl.service") [ ! -f "$root/sd/inactive" ] ;;
    "is-active xochitl.service "*) if [ -f "$root/sd/inactive" ]; then echo inactive; exit 3; fi; echo active ;;
    "is-active"*) exit 3 ;;
    "is-failed"*) [ -f "$root/sd/failed" ] ;;
    "show -p ActiveEnterTimestampMonotonic") cat "$root/sd/when" ;;
    "show"*) cat "$root/sd/nrestarts" 2>/dev/null || echo 0 ;;
    "mask"*) [ ! -f "$root/sd/nomask" ] ;;
    "stop xochitl.service"*) [ ! -f "$root/sd/slow-stop" ] || sleep 5; : > "$root/sd/inactive" ;;
    "start xochitl.service"*) rm -f "$root/sd/inactive"; echo \$((\$(cat "$root/sd/when") + 1)) > "$root/sd/when" ;;
esac
exit 0
STAND
    # xovi's start starts the interface too
    if [ -f "$root/home/root/xovi/start" ]; then
        printf '#!/bin/sh\necho xovi start >> "%s/calls"\nrm -f "%s/sd/inactive"\n' "$root" "$root" > "$root/home/root/xovi/start"
    fi
    chmod +x "$root/bin/systemd-run" "$root/bin/systemctl"
}
# the unit's half: link.sh --vellum-unit, which takes the lock over from the run named in HOMECLOUD_PARENT (a live
# stand-in that holds it), against rmlink with HOMECLOUD_UNIT=vellum run by a stand-in for the script that has taken
# it over; each on its own copy of the test folder, comparing the lines, the exit code and what each left
same_unit() { # name, action words...
    local name=$1 shell_out agent_out shell_code=0 agent_code=0 shell_left agent_left holder id
    shift
    # the unit runs the script from the link's folder, the path its messages name
    cp "$root/link.sh" "$root/home/root/.homecloud/link.sh"
    rm -rf "$root.copy"
    cp -a "$root" "$root.copy"
    sleep 300 &
    holder=$!
    id="$holder $(cat "$root/proc/sys/kernel/random/boot_id") $(sed 's/.*) //' "/proc/$holder/stat" | cut -d' ' -f20)"
    echo "$id" > "$root/run/homecloud-link.lock"
    shell_out=$(SSH_ORIGINAL_COMMAND="$*" HOMECLOUD_PARENT="$id" cut_off sh "$root/home/root/.homecloud/link.sh" --vellum-unit 2>&1) || shell_code=$?
    shell_left=$(left)
    rm -rf "$root"
    mv "$root.copy" "$root"
    # shellcheck disable=SC2016 # the stand-in's own $$ and $@
    agent_out=$(RMLINK_TEST_ROOT="$root" RMLINK_TEST_NOW="$now" HOMECLOUD_UNIT=vellum PATH="$root/bin:$PATH" cut_off sh -c '
        echo "$$ $(cat "$RMLINK_TEST_ROOT/proc/sys/kernel/random/boot_id") $(sed "s/.*) //" /proc/$$/stat | cut -d" " -f20)" \
            > "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        "$@"
        c=$?
        rm -f "$RMLINK_TEST_ROOT/run/homecloud-link.lock"
        exit $c' rmlink "$agent" "$@" 2>&1) || agent_code=$?
    agent_left=$(left)
    kill "$holder" 2>/dev/null || true
    if [ "$shell_out" = "$agent_out" ] && [ "$shell_code" = "$agent_code" ] && [ "$shell_left" = "$agent_left" ]; then
        echo "same: $name: $(echo "$agent_out" | tail -n 1)"
    else
        echo "DIFFERENT: $name"
        echo "  link.sh ($shell_code): $shell_out"
        while read -r l; do echo "    $l"; done <<< "$shell_left"
        echo "  rmlink  ($agent_code): $agent_out"
        while read -r l; do echo "    $l"; done <<< "$agent_left"
        failed=1
    fi
}
# what the unit left besides `left`'s: the unit's files, its log and code, the snapshot, Vellum's packages and world
unit_left() {
    vellum_files
    local d="$root/home/root/.homecloud/vellum"
    for f in homecloud-vellum.log homecloud-vellum.code homecloud-before.state homecloud-before.world homecloud-before.installed; do
        [ ! -f "$d/$f" ] || sed "s#$root#ROOT#g; s#^#$f: #" "$d/$f"
    done
    [ ! -f "$root/sd/pkgs" ] || sed 's#^#package: #' "$root/sd/pkgs"
    [ ! -f "$root/home/root/.vellum/etc/apk/world" ] || sed 's#^#world: #' "$root/home/root/.vellum/etc/apk/world"
    grep -E '^systemd-run ' "$root/calls" 2>/dev/null || true
}
