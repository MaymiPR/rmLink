# shellcheck shell=bash disable=SC2154,SC2034,SC2016 # the harness's and 5-0-common.sh's; the stand-ins' own $n
# Sourced by tests/harness.sh: slice 7, proxy and rs-proxy.

# ddvk's installer, with the body given, and Vellum's mount-restore, which notes that it ran
installer_is() { # the installer's body
    program /home/root/rmfakecloud/install.sh "$1"
    program /home/root/.vellum/bin/mount-restore ": > \"$root/restored\""
}

# --- proxy: the words, before the lock
fresh_w
same_t "proxy: not an address" - proxy example.com
same_t "proxy: an address of the proxy itself" - proxy https://my.remarkable.com
same_t "proxy: a loopback address" - proxy http://127.0.0.1:3000
same_t "proxy: a character it does not take" - proxy 'https://example.com/?a=1'

# --- proxy: the installer under the guard, mount-restore, xovi's start
fresh_w
same_t "proxy: no installer" - proxy https://example.com
installer_is 'echo "installing $2"; : > "$(dirname "$0")/installed"'
same_t "proxy: installed, no xovi: nothing started" - proxy https://example.com
with_xovi
same_t "proxy: installed, started again through xovi" - proxy https://example.com
mkdir -p "$H/rmfakecloud"
: >"$H/rmfakecloud/proxy.yml"
program /home/root/rmfakecloud/rmfakecloud-proxy 'exit 0'
same_t "proxy: rmfakecloud-proxy-rs is there" - proxy https://example.com

fresh_w
with_xovi
installer_is 'for n in 1 2 3 4 5 6; do echo "step $n"; done; echo "no room" >&2; exit 2'
same_t "proxy: the installer fails: its last 5 lines, restored, started again" - proxy https://example.com

fresh_w
installer_is 'exit 1'
same_t "proxy: the installer fails, no xovi: nothing started" - proxy https://example.com

fresh_w
with_xovi
installer_is 'exit 0'
: >"$root/sd/crash-on-stop"
same_t "proxy: the interface crashed on its way out" - proxy https://example.com

fresh_w
with_xovi
installer_is 'exit 0'
echo 2 >"$root/sd/nrestarts"
same_t "proxy refused: the interface restarted by itself" - proxy https://example.com

# steady first, before the start counter is reset: an interface failing by itself refuses with 3, no reset-failed
fresh_w
with_xovi
installer_is 'exit 0'
: >"$root/sd/failed"
same_t "proxy refused: the interface fails by itself, nothing reset" - proxy https://example.com

# cut off while the installer runs: it runs to its end, then the run ends with 1 and no line
for sig in TERM HUP; do
    fresh_w
    with_xovi
    installer_is 'sleep 3'
    CUT=$sig same_held "proxy cut off by $sig while the installer runs" proxy https://example.com
done

# --- rs-proxy: the words, then only a build this link pins is run
fresh_w
same_t "rs-proxy: not install" - rs-proxy update https://example.com
same_t "rs-proxy: no address" - rs-proxy install
same_t "rs-proxy: an address of the proxy itself" - rs-proxy install https://localhost:8080
same_t "rs-proxy: not there" - rs-proxy install https://example.com
program /home/root/rmfakecloud/rmfakecloud-proxy 'echo "rmfakecloud-proxy installed restart=no"; : > "$0.ran"'
same_t "rs-proxy: no proxy.yml, so not there" - rs-proxy install https://example.com
: >"$H/rmfakecloud/proxy.yml"
same_t "rs-proxy: a build this link does not pin is not run" - rs-proxy install https://example.com
