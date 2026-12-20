# shellcheck shell=bash disable=SC2154,SC2034 # $root and $now are the harness's; $conf and case6 are 6-0-tablet.sh's
# Sourced by tests/harness.sh: slice 6, `sleep-screen`. Uses 6-0-tablet.sh's case6 and its helpers.
inputs=$(mktemp -d)
printf '\211PNG\r\n\032\nrmlink test picture\n' > "$inputs/png"
png=$(sha256sum "$inputs/png" | cut -d' ' -f1)
printf 'GIF89a rmlink test picture\n' > "$inputs/gif"
gif=$(sha256sum "$inputs/gif" | cut -d' ' -f1)
input=$inputs/png
case6 "sleep-screen: a picture, its line added at the end of [General]" tablet sleep-screen "$png"
input=$inputs/png
case6 "sleep-screen: a picture in the place of another, its line replaced" \
    "tablet && mkdir -p home/root/.homecloud && echo old > home/root/.homecloud/sleep-screen.png && sed -i 's#^Language=#SleepScreenPath=/old.png\nLanguage=#' $conf" \
    sleep-screen "$png"
input=$inputs/png
case6 "sleep-screen: [General] is the last section" "tablet && sed -i '/^\[wifinetworks\]/,\$d' $conf" sleep-screen "$png"
input=$inputs/gif
case6 "sleep-screen: not a PNG" tablet sleep-screen "$gif"
input=$inputs/png
case6 "sleep-screen: the picture did not arrive whole" tablet sleep-screen "$gif"
input=$inputs/png
case6 "sleep-screen: the crash reboot cannot be masked" "tablet && : > ui/mask-fails" sleep-screen "$png"
input=$inputs/png
case6 "sleep-screen: the interface does not come up" "tablet && echo 1 > ui/breaks" sleep-screen "$png"
input=$inputs/png
case6 "sleep-screen: the interface fails by itself" "tablet && echo 1 > ui/nrestarts" sleep-screen "$png"
case6 "sleep-screen: reset takes the line and the picture away" \
    "tablet && mkdir -p home/root/.homecloud && echo old > home/root/.homecloud/sleep-screen.png && sed -i 's#^Language=#SleepScreenPath=/old.png\nLanguage=#' $conf" \
    sleep-screen reset
case6 "sleep-screen: reset with no picture set" tablet sleep-screen reset
case6 "sleep-screen: six copies before it" \
    "tablet && copies 20260101T000000Z.000001 20260101T000000Z.000002 20260102T000000Z.000001 20260103T000000Z.000001 20260104T000000Z.000001 20260105T000000Z.000001" \
    sleep-screen reset
case6 "sleep-screen: no [General]" "tablet && sed -i '/^\[General\]/d' $conf" sleep-screen reset
case6 "sleep-screen: no xochitl.conf" "tablet && rm $conf" sleep-screen reset
case6 "sleep-screen: neither reset nor a sum" tablet sleep-screen picture
input=$inputs/png
case6 "sleep-screen: the link's folder cannot be written, as on a full /home" \
    "tablet && mkdir -p home/root/.homecloud/backup && chmod 555 home/root/.homecloud" sleep-screen "$png"
rm -rf "$inputs"
