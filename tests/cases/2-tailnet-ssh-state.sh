# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, tailnet-ssh state. Every value is made up.

fresh
put /home/root/xovi/scripts/post-start/homecloud-ssh.sh '#!/bin/sh\n'
printf '4: tailscale0    inet 192.0.2.7/32 scope global tailscale0\\       valid_lft forever\n' > "$root/ip"
answer "is-active homecloud-ssh" "active" 0
printf '#!/bin/sh\ncase "$*" in "debug prefs") echo "{\\"RunSSH\\":   true}" ;; *) exit 1 ;; esac\n' > "$root/bin/tailscale"
chmod +x "$root/bin/tailscale"
same "tailnet-ssh state: the hook, its unit, Tailscale SSH on" tailnet-ssh state
printf '#!/bin/sh\nexit 1\n' > "$root/bin/tailscale"
same "tailnet-ssh state: Tailscale's settings not read" tailnet-ssh state
