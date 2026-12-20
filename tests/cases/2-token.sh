# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, token and installed. Every value is made up.
conf=/home/root/.config/remarkable/xochitl.conf

fresh
put "$conf" '[General]\ndevicetoken=CHANGE_ME\n'
put /home/root/rmfakecloud/install.sh '#!/bin/sh\necho installer\n'
same "token: a token" token
same "installed: the installer's sum" installed
put "$conf" '[General]\ndevicetoken=\nusertoken=CHANGE_ME\n'
same "token: an empty one" token
