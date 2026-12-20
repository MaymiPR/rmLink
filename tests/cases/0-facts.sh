# shellcheck shell=bash disable=SC2154 # $root and $now are the harness's
# Sourced by tests/harness.sh: slice 0, `facts`. Uses its fresh, supply, same, $root and $now.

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
