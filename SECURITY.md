# Security

rmLink runs as root on a reMarkable tablet, started by the link's script for the server's key. A way to make it do
anything the action it was given does not name, to write outside the files that action names, to run something an
attacker chose, or to get past one of the link's guards (the lock, the interface start limit, the battery check, the
crash-reboot hold), is a security bug.

Please report one privately with GitHub's **Report a vulnerability** button (Security tab > Advisories), not in a
public issue. Include the version, the tablet model and OS version, and the steps that trigger it. Leave out your own
host names, addresses, device ids and tokens.

Fixes go into `main` and the next release; only the newest release is supported. Releases are published on this
repository's Releases page with a `SHA256SUMS` file; no other download location is the project's.

After a report: an answer within 7 days, and a fix or a plan within 30. A fix is released before its details are
made public; the advisory then names the fixed version and credits the reporter, if they want that. How a fix is
made is in [CONTRIBUTING.md](https://github.com/MaymiPR/rmfakecloud-rs/blob/main/CONTRIBUTING.md#security-fixes).
