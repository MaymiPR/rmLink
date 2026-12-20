# shellcheck shell=bash disable=SC2154,SC2034 # the harness's and 5-0-common.sh's
# Sourced by tests/harness.sh: slice 5, installer.

# --- installer: ddvk's proxy installer, a pinned release only
rmpro=837fef38dacebf196b0ff012b59c10440f3ff23a2270d7c70b4f01aa6a608535
fresh_w
same_w "installer: not the pinned release" hello installer "$(sum hello)"
same_w "installer: the pinned sum, other bytes" hello installer "$rmpro"
same_w "installer: empty" empty installer "$rmpro"
mkdir -p "$H/rmfakecloud"
: >"$H/rmfakecloud/proxy.yml"
printf '#!/bin/sh\n' >"$H/rmfakecloud/rmfakecloud-proxy"
same_w "installer: the Rust proxy is there, not executable" hello installer "$rmpro"
chmod 755 "$H/rmfakecloud/rmfakecloud-proxy"
same_w "installer: the Rust proxy is there" hello installer "$rmpro"
