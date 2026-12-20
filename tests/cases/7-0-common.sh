# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh before the other cases of slice 7 (its name sorts first): what they share. They use
# slice 5's fresh_w, input_w, sum, at_run, tree, as_shim and cut_w, whose files sort before these.

# name, the input's name in $inputs (or -, none), then the action's words: as slice 5's same_w (the output, the exit
# code and what is left on disk), with systemctl's calls compared as the stop and start cases compare them (left:
# the calls that change systemd and the link's files in /run), not the read-only calls each side makes on its way
same_t() {
    local name=$1 in=$2 shell_out agent_out shell_code=0 agent_code=0 shell_tree agent_tree shell_left agent_left
    shift 2
    [ "$in" = - ] && in=/dev/null || in=$(at_run "$in")
    rm -rf "$root.before"
    cp -a "$root" "$root.before"
    shell_out=$(SSH_ORIGINAL_COMMAND="$*" sh "$root/link.sh" rmfakecloud-link-test <"$in" 2>&1) || shell_code=$?
    shell_tree=$(tree | grep -v '^\./calls ')
    shell_left=$(left)
    rm -rf "$root"
    mv "$root.before" "$root"
    agent_out=$(as_shim "$agent" "$@" <"$in" 2>&1) || agent_code=$?
    agent_tree=$(tree | grep -v '^\./calls ')
    agent_left=$(left)
    if [ "$shell_out" = "$agent_out" ] && [ "$shell_code" = "$agent_code" ] && [ "$shell_tree" = "$agent_tree" ] &&
        [ "$shell_left" = "$agent_left" ]; then
        echo "same: $name ($agent_code): $agent_out"
    else
        echo "DIFFERENT: $name"
        echo "  link.sh ($shell_code): $shell_out"
        echo "  rmlink  ($agent_code): $agent_out"
        [ "$shell_tree" = "$agent_tree" ] || diff <(echo "$shell_tree") <(echo "$agent_tree") | sed 's/^/  /' || true
        [ "$shell_left" = "$agent_left" ] || diff <(echo "$shell_left") <(echo "$agent_left") | sed 's/^/  left /' || true
        failed=1
    fi
}

# the tablet's bash, as triple-tap's enable.sh is run by it: the test folder's shell, so both sides run the same one
bash_standin() {
    printf '#!/bin/sh\nexec sh "$@"\n' >"$root/bin/bash"
    chmod +x "$root/bin/bash"
}
# triple-tap's files, with an enable.sh whose body is given (a script for sh), and Vellum's mount-restore, which
# notes that it ran
tripletap_files() { # enable.sh's body
    local t=$H/xovi-tripletap
    mkdir -p "$t"
    for f in main.sh config.default uninstall.sh xovi-tripletap.service evtest; do echo "$f" >"$t/$f"; done
    printf '%s\n' "$1" >"$t/enable.sh"
    program /home/root/.vellum/bin/mount-restore ": > \"$root/restored\""
    bash_standin
}
