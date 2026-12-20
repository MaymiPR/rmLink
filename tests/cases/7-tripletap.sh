# shellcheck shell=bash disable=SC2154,SC2034,SC2016 # the harness's and 5-0-common.sh's; the stand-ins' own $0 and $n
# Sourced by tests/harness.sh: slice 7, tripletap and tripletap-file.

# --- tripletap-file: a pinned file of triple-tap, with its own sum. The pinned files are rmitchellscott's, which the
# repository does not carry, so a whole file is shown by keepawake-file, which takes any sum; here the refusals
main_sum=7d48bef7eaa29c47fdd2052b5c8feb6512b967d7026b532e0d2a111fc7331d0a
fresh_w
same_t "tripletap-file: not a pinned file" hello tripletap-file other.sh "$main_sum"
same_t "tripletap-file: a pinned name with another file's sum" hello tripletap-file enable.sh "$main_sum"
same_t "tripletap-file: the pinned sum, other bytes" hello tripletap-file main.sh "$main_sum"
same_t "tripletap-file: empty" empty tripletap-file main.sh "$main_sum"
same_t "tripletap-file: over 1 MiB" mib tripletap-file main.sh "$main_sum"
mkdir -p "$H/xovi-tripletap"
echo old >"$H/xovi-tripletap/main.sh"
same_t "tripletap-file: other bytes, the old file stays" hello tripletap-file main.sh "$main_sum"
program /home/root/xovi-tripletap/xovi-tripletap 'exit 0'
same_t "tripletap-file: the Rust triple-tap is there" hello tripletap-file main.sh "$main_sum"

# --- tripletap: triple-tap's enable.sh under the guard, mount-restore, the interface started through xovi's start
fresh_w
same_t "tripletap: not the pinned version" - tripletap v1.2.0
same_t "tripletap: no xovi" - tripletap v1.1.1
with_xovi
same_t "tripletap: no files" - tripletap v1.1.1
tripletap_files 'echo enabled; : > "$(dirname "$0")/enabled"'
rm "$H/xovi-tripletap/evtest"
same_t "tripletap: evtest is missing" - tripletap v1.1.1
echo evtest >"$H/xovi-tripletap/evtest"
same_t "tripletap: installed, the config made from the default" - tripletap v1.1.1
echo mine >"$H/xovi-tripletap/config"
same_t "tripletap: installed again, its config kept" - tripletap v1.1.1
program /home/root/xovi-tripletap/xovi-tripletap 'exit 0'
same_t "tripletap: the Rust triple-tap is there" - tripletap v1.1.1

fresh_w
with_xovi
tripletap_files 'for n in 1 2 3 4 5 6 7; do echo "line $n"; done; echo "to errors" >&2; exit 3'
same_t "tripletap: enable.sh fails: its last 5 lines, restored, started again" - tripletap v1.1.1

fresh_w
with_xovi
tripletap_files 'exit 0'
: >"$root/sd/crash-on-stop"
same_t "tripletap: the interface crashed on its way out" - tripletap v1.1.1

fresh_w
with_xovi
tripletap_files 'exit 0'
echo 2 >"$root/sd/nrestarts"
same_t "tripletap refused: the interface restarted by itself" - tripletap v1.1.1

fresh_w
with_xovi
tripletap_files 'exit 0'
: >"$root/sd/nomask"
same_t "tripletap refused: the masks cannot be put up" - tripletap v1.1.1

fresh_w
with_xovi
tripletap_files 'exit 0'
rm "$root/home/root/.vellum/bin/mount-restore"
same_t "tripletap: no Vellum, nothing to restore" - tripletap v1.1.1

# cut off while enable.sh runs (the link dropped): it runs to its end, then the run ends with 1 and no line, without
# mount-restore or the start; the masks are lifted on the way out
for sig in TERM HUP; do
    fresh_w
    with_xovi
    tripletap_files 'sleep 3; : > "$(dirname "$0")/enabled"'
    CUT=$sig same_held "tripletap cut off by $sig while enable.sh runs" tripletap v1.1.1
done
