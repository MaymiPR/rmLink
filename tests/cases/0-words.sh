# shellcheck shell=bash disable=SC2154 # $root and $now are the harness's
# Sourced by tests/harness.sh: slice 0, words and actions the link refuses. Uses its fresh, supply, same, $root and $now.

fresh
# shellcheck disable=SC2016 # a dollar sign the link refuses
same "a word that is not the link's" 'fa$cts'
same "an action that is not the link's" nothing-here
