# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, configs. Every value is made up.

fresh
put /home/root/.config/homecloud/config.qml '  property string url: "https://example.com:3000/a b"\n  property string token: "CHANGE_ME"\n'
put /home/root/.config/rmobsidian/config.qml 'property string url:"http://example.com/%%7e~x"\nproperty string token: ""\n'
put /home/root/.config/rmpaprika/config.qml 'nothing here\n'
same "configs: an address and a token, an address alone, neither" configs
