# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, replaced-list. Every value is made up.

fresh
put /home/root/.homecloud/swap.journal 'src x\n'
put /home/root/.homecloud/replaced/20261201T000000Z.12/a.metadata '{}\n'
put /home/root/.homecloud/replaced/20261201T000000Z.12/b.metadata '{}\n'
put /home/root/.homecloud/replaced/20261201T000000Z.12/b.content '{}\n'
put /home/root/.homecloud/replaced/20261215T000000Z.7/.keep 'x\n'
put /home/root/.homecloud/replaced/a-file 'x\n'
same "replaced-list: two folders, a swap pending" replaced-list
