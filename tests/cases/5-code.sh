# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 5, code.

# --- code: a pairing code of eight letters
fresh_w
same_w "code: written" - code abcdefgh
same_w "code: written again" - code hgfedcba
same_w "code: seven letters" - code abcdefg
same_w "code: a capital" - code abcdefgH
same_w "code: a digit" - code abcdefg1
# (a folder or a file in the code's way: the shell's own redirection error comes first, which only ash prints; the
# unit tests cover the code's exit 4 there)
