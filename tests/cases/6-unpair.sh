# shellcheck shell=bash disable=SC2154,SC2034 # $root and $now are the harness's; $conf and case6 are 6-0-tablet.sh's
# Sourced by tests/harness.sh: slice 6, `unpair`. Uses 6-0-tablet.sh's case6 and its helpers.
inputs=$(mktemp -d)
case6 "unpair: both tokens taken away, a copy kept first" tablet unpair
case6 "unpair: one token" "tablet && sed -i '/^usertoken=/d' $conf" unpair
case6 "unpair: the tokens are empty already" "tablet && sed -i 's/^\(devicetoken\|usertoken\)=.*/\1=/' $conf" unpair
case6 "unpair: no tokens, nothing restarted" "tablet && sed -i '/token=/d' $conf" unpair
case6 "unpair: it crashed on its way out" "tablet && : > ui/crash-on-stop" unpair
case6 "unpair: the interface fails by itself" "tablet && : > ui/failed" unpair
case6 "unpair: the crash reboot cannot be masked" "tablet && : > ui/mask-fails" unpair
case6 "unpair: the interface does not come up" "tablet && echo 1 > ui/breaks" unpair
case6 "unpair: no xochitl.conf" "tablet && rm $conf" unpair
case6 "unpair: a word too many" tablet unpair now
case6 "unpair: a xochitl.conf of the two tokens only" "tablet && printf 'devicetoken=CHANGE_ME\\nusertoken=CHANGE_ME\\n' > $conf" unpair
case6 "unpair: the folder of xochitl.conf cannot be written, as on a full /home" \
    "tablet && chmod 555 home/root/.config/remarkable" unpair
rm -rf "$inputs"
