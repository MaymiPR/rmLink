# shellcheck shell=bash disable=SC2154,SC2034 # $root, $now, $input and $before are the harness's
# Sourced by tests/harness.sh: slice 2, vellum-log. Every value is made up.

fresh
mkdir -p "$root/home/root/.homecloud/vellum"
seq 1 250 | sed 's/^/line /' > "$root/home/root/.homecloud/vellum/homecloud-vellum.log"
printf 'the last line, without its break' >> "$root/home/root/.homecloud/vellum/homecloud-vellum.log"
printf '1\n' > "$root/home/root/.homecloud/vellum/homecloud-vellum.code"
answer "is-active --quiet homecloud-vellum.service" "" 0
same "vellum-log: the last 200 lines, still running, code 1" vellum-log
