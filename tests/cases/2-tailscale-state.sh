# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, tailscale-setup state. Every value is made up.

fresh
put /home/root/.homecloud/tailscale/version '1.104.5\n'
put /home/root/.homecloud/tailscale/result 'done\n'
put /home/root/.homecloud/tailscale/left 'vellum,old-unit!\n'
put /etc/systemd/system/homecloud-tailscaled.service '[Unit]\n'
answer "is-active homecloud-tailscaled" "active" 0
same "tailscale-setup state: installed, its unit at boot" tailscale-setup state
