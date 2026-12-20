# shellcheck shell=bash disable=SC2154,SC2034 # $root and $now are the harness's; $conf and case6 are 6-0-tablet.sh's
# Sourced by tests/harness.sh: slice 6, `conf-set`. Uses 6-0-tablet.sh's case6 and its helpers.
inputs=$(mktemp -d)
value 900
case6 "conf-set: one setting, a copy kept first" tablet conf-set General SleepTimeout
value 900
case6 "conf-set: a key added nowhere else, the section's other keys as they were" \
    "tablet && printf '%s\n' '[Other]' 'SleepTimeout=1' >> $conf" conf-set General SleepTimeout
value 900
case6 "conf-set: the interface does not come up with it, so the file is put back" "tablet && echo 1 > ui/breaks" \
    conf-set General SleepTimeout
value 900
case6 "conf-set: it restarts while it settles, so the file is put back" "tablet && : > ui/flaky" conf-set General SleepTimeout
value 900
case6 "conf-set: it crashed on its way out" "tablet && : > ui/crash-on-stop" conf-set General SleepTimeout
value 900
case6 "conf-set: the interface fails by itself" "tablet && echo 2 > ui/nrestarts" conf-set General SleepTimeout
value 900
case6 "conf-set: its unit failed" "tablet && : > ui/failed" conf-set General SleepTimeout
value 900
case6 "conf-set: the crash reboot cannot be masked" "tablet && : > ui/mask-fails" conf-set General SleepTimeout
value 900
case6 "conf-set: a unit's own file that needs a unit the masks do not hold" \
    "tablet && printf '[Unit]\nRequires=sysinit.target\n' > etc/systemd/system/emergency.target" conf-set General SleepTimeout
value 900
case6 "conf-set: a unit's own file whose needs are all held" \
    "tablet && printf '[Unit]\nRequires=rm-emergency.service\n' > etc/systemd/system/emergency.target" \
    conf-set General SleepTimeout
value 900
case6 "conf-set: a unit masked for good" "tablet && ln -s /dev/null etc/systemd/system/remarkable-fail.service" \
    conf-set General SleepTimeout
value 900
case6 "conf-set: three starts in the last 10 minutes, the counter reset before its own" \
    "tablet && printf '%s\n' $((now - 500)) $((now - 200)) $((now - 60)) | tee run/homecloud-link.starts > journal" \
    conf-set General SleepTimeout
value 900
case6 "conf-set: a low battery is not refused" \
    "tablet && mkdir -p sys/class/power_supply/battery && echo Battery > sys/class/power_supply/battery/type && echo 4 > sys/class/power_supply/battery/capacity && echo Discharging > sys/class/power_supply/battery/status" \
    conf-set General SleepTimeout
value 900
case6 "conf-set: without xovi" "tablet && rm home/root/xovi/start" conf-set General SleepTimeout
value 900
case6 "conf-set: six copies before it, the five newest stay" \
    "tablet && copies 20260101T000000Z.000001 20260101T000000Z.000002 20260102T000000Z.000001 20260103T000000Z.000001 20260104T000000Z.000001 20270115T080000Z.000003" \
    conf-set General SleepTimeout
value ''
case6 "conf-set: an empty value" tablet conf-set General SleepTimeout
value "$(printf '%0301d' 0)"
case6 "conf-set: a value of 301 characters" tablet conf-set General SleepTimeout
value "$(printf 'a\tb')"
case6 "conf-set: a value with a tab" tablet conf-set General SleepTimeout
value '@Variant(x)'
case6 "conf-set: a value that starts with @" tablet conf-set General SleepTimeout
value 900
case6 "conf-set: a setting whose value is typed" "tablet && sed -i 's/^Language=.*/Language=@ByteArray(en)/' $conf" \
    conf-set General Language
value 900
case6 "conf-set: no such setting" tablet conf-set General Nothing
value 900
case6 "conf-set: a key that holds a secret" tablet conf-set General devicetoken
value 900
case6 "conf-set: the Wi-Fi networks" tablet conf-set wifinetworks Name
value 900
case6 "conf-set: one word only" tablet conf-set General
value 900
case6 "conf-set: no xochitl.conf" "tablet && rm $conf" conf-set General SleepTimeout
value 900
case6 "conf-set: a xochitl.conf of mode 600 comes out with the mode a new file gets" "tablet && chmod 600 $conf" \
    conf-set General SleepTimeout
value 900
case6 "conf-set: the folder of xochitl.conf cannot be written, as on a full /home" \
    "tablet && chmod 555 home/root/.config/remarkable" conf-set General SleepTimeout
value 900
case6 "conf-set: a backup folder that cannot be written is made writable" \
    "tablet && mkdir -p home/root/.homecloud/backup && chmod 555 home/root/.homecloud/backup" conf-set General SleepTimeout
value 900
case6 "conf-set: the link's folder cannot be written, so no copy is kept" \
    "tablet && mkdir -p home/root/.homecloud && chmod 555 home/root/.homecloud" conf-set General SleepTimeout
rm -rf "$inputs"
