# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, conf-read. Every value is made up.
conf=/home/root/.config/remarkable/xochitl.conf

fresh
put "$conf" "[General]\nAutoUpdate=false\nWebInterfaceEnabled=true\nSleepScreenPath=/home/root/x.png\nwifiPassword=CHANGE_ME\nusertoken=CHANGE_ME\nLongValue=$(printf 'v%.0s' $(seq 1 320))\nTabbed=a\tb\nGeometry=@ByteArray(made up)\nnot a setting\n[wifinetworks]\nHome=CHANGE_ME\n[bad section]\nHidden=1\n[Paper]\nTemplate=Blank\n"
put /home/root/.homecloud/backup/xochitl.conf.20261201T000000Z.000001 'x\n'
put /home/root/.homecloud/backup/xochitl.conf.20261202T000000Z.000001 'x\n'
mkdir -p "$root/home/root/.homecloud/backup/xochitl.conf.a-folder"
same "conf-read: plain, hidden and long settings, two copies" conf-read
