# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $agent and failed are the harness's; the helpers are 9-0-slots.sh's
# Sourced by tests/harness.sh: slice 9, the words of the OS actions and a tablet whose slots the link does not know.

# the words, checked before anything is looked at
os_fresh
refuse 2 "os-check without a slot" - os-check
refuse 2 "os-check of slot 4" - os-check 4
refuse 2 "os-check with two words" - os-check 2 3
refuse 2 "os-done with a word" - os-done now
refuse 2 "os-install without words" - os-install
refuse 2 "os-install with a size only" - os-install 12
refuse 2 "os-install with a short sum" - os-install 12 abc
refuse 2 "os-install with a sum in capitals" - os-install 12 "$(echo "$sum" | tr a-f A-F)"
refuse 2 "os-install with a size that is not a number" - os-install x "$sum"
refuse 2 "os-install with a size of 13 digits" - os-install 9999999999999 "$sum"
refuse 2 "os-switch without a slot" - os-switch
refuse 2 "os-switch of slot 1" - os-switch 1
refuse 2 "os-switch with a seen state of another form" - os-switch 2 x/y
refuse 2 "os-reboot without what was seen" - os-reboot 2
refuse 2 "os-reboot with a word" - os-reboot now 3.28.0.2/"$(bootsum_of 0)"
refuse 2 "os-reboot with a short sum" - os-reboot 2 3.28.0.2/abc
refuse 2 "os-reboot with capitals in its sum" - os-reboot 2 3.28.0.2/"$(bootsum_of 0 | tr a-f A-F)"

# a tablet the link does not know the slots of
os_fresh
rm "$root/usr/sbin/rootdev"
refuse 6 "no rootdev" - os-check 2
os_fresh
rm "$root/usr/sbin/swupdate-from-image-file"
refuse 6 "no stock updater" - os-done
os_fresh
echo /dev/mmcblk0p1 > "$root/active"
refuse 6 "running from a slot the link does not know" - os-check 2
