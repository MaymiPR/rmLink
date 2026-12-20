# shellcheck shell=bash disable=SC2154,SC2034 # $root and $now are the harness's; $conf and case6 are 6-0-tablet.sh's
# Sourced by tests/harness.sh: slice 6, `conf-restore`. Uses 6-0-tablet.sh's case6 and its helpers.
inputs=$(mktemp -d)
case6 "conf-restore: a copy put back, the current secrets kept" \
    "tablet && copies 20260101T000000Z.000001 && sed -i -e 's/^devicetoken=.*/devicetoken=OLD_CHANGE_ME/' -e '/^\[wifinetworks\]/,\$d' home/root/.homecloud/backup/xochitl.conf.20260101T000000Z.000001" \
    conf-restore xochitl.conf.20260101T000000Z.000001
case6 "conf-restore: a copy with a secret the current file lacks" \
    "tablet && copies 20260101T000000Z.000001 && sed -i '/^usertoken=/d' $conf" conf-restore xochitl.conf.20260101T000000Z.000001
case6 "conf-restore: the interface does not come up with it" "tablet && copies 20260101T000000Z.000001 && echo 1 > ui/breaks" \
    conf-restore xochitl.conf.20260101T000000Z.000001
case6 "conf-restore: no such copy" tablet conf-restore xochitl.conf.20260101T000000Z.000001
case6 "conf-restore: a copy with no [General]" \
    "tablet && copies 20260101T000000Z.000001 && sed -i '/^\[General\]/d' home/root/.homecloud/backup/xochitl.conf.20260101T000000Z.000001" \
    conf-restore xochitl.conf.20260101T000000Z.000001
case6 "conf-restore: an empty copy" \
    "tablet && copies 20260101T000000Z.000001 && : > home/root/.homecloud/backup/xochitl.conf.20260101T000000Z.000001" \
    conf-restore xochitl.conf.20260101T000000Z.000001
case6 "conf-restore: not a copy's name" tablet conf-restore xochitl.conf
case6 "conf-restore: a name past the folder" tablet conf-restore xochitl.conf.1T1Z.1/x
case6 "conf-restore: an empty xochitl.conf" "tablet && copies 20260101T000000Z.000001 && : > $conf" \
    conf-restore xochitl.conf.20260101T000000Z.000001
case6 "conf-restore: the folder of xochitl.conf cannot be written" \
    "tablet && copies 20260101T000000Z.000001 && chmod 555 home/root/.config/remarkable" \
    conf-restore xochitl.conf.20260101T000000Z.000001
rm -rf "$inputs"
