# rmlink's interface

What the link's script (`tablet/link.sh` in rmfakecloud-rs) and the server rely on. A later version may add actions
and fields; a reader ignores what it does not know.

## How it is run

`rmlink <action> [words]`, by the link's script only, as root, after the script has checked the words, taken the
lock when the action writes, and checked this program's sha256. Each line for the server starts with
`homecloud-link`, as the script's own lines do.

It ends with the script that runs it: the kernel sends it TERM when the script is gone. A closed output (the
server gone) ends it with exit code 1, and it writes nothing more.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | done |
| 1 | failed |
| 2 | a word or an action it does not take: nothing was run |
| 3 | the interface fails by itself, so nothing was started |
| 4 | not done, and nothing changed |
| 5 | another action runs on the tablet |
| 6 | a piece it needs is missing |

## Actions

| Action | Words | Last line |
|---|---|---|
| `self-test` | none | `rmlink ok <version> <sha256>`: the sha256 of the program's own file, which the script compares with the sum it was sent before it puts the program in place |
| `facts` | none | `homecloud-link facts battery=<percent>/<1 charging, 0 not>\|none clock=<unix seconds> home-free=<KB> starts=<n> clear-in=<seconds>`, beside anything and with no lock; `starts` are the interface's starts in this boot's last 10 minutes (the more of the link's own notes and the journal), `clear-in` the seconds until fewer than 2 remain (at least 1 while 2 or more do) |
| `version` | none | the version, for example `0.1.0` |

### The read-only actions

Each prints what the arm of the same name in `tablet/link.sh` prints, with its exit code, and the harness proves it
on the same test folder. They run beside anything, with no lock, and write nothing, except `guard`, which removes
the marker it reports. They take no words, except the three that take `state` or `status`; any other count of words
ends with `homecloud-link: ACTION takes 0 to 0 words` and exit code 2.

| Action | Words | Last line, and the lines before it |
|---|---|---|
| `token` | none | `homecloud-link token yes\|no`: whether the settings hold a device token, never the token |
| `installed` | none | `homecloud-link installed <sha256>\|none`: the Go proxy's installer |
| `templates` | none | the page templates as a tar stream, made by the tablet's own `tar` with the script's words; exit code 1 without the folder |
| `program` | none | the interface's program, byte for byte; exit code 1 without it |
| `tripletap-version` | none | `homecloud-link tripletap <version>\|none`: the shell triple-tap while its service is enabled |
| `system` | none | `homecloud-link system os= active= next= pending= autoupdate= engine= engineboot= mods= xovi= xoviversion= qrr= qrrversion= appload= apploadversion= hashtab= vellum= vellumversion= vellumos= hashtabhead= converter= webui= sleepscreen= tailscale=` |
| `pieces` | none | `homecloud-link pieces homecloud= pairing= rmobsidian= rmpaprika= sidebar= installer= tripletap= converter= proxyrs= tripletaprs= keepawake= tailscale=` |
| `configs` | none | `homecloud-link configs homecloud=<address>,<token's sha256> rmobsidian=... rmpaprika=...`, `none` for what is not there |
| `clients` | none | `homecloud-link clients <sha256>\|none <sha256>\|none <sha256>\|none` |
| `guard` | none | `homecloud-link guard none\|cleared\|held` |
| `steady` | none | `homecloud-link steady`, or exit code 3 when the interface fails by itself |
| `vellum-state` | none | `homecloud-link vellum-state present=no`, or `present=yes os= osver= arch= machine= reenable= stale=` followed by `repo`, `key`, `snapshot`, `homecloud-link starts`, `installed`, `world` and `file` lines |
| `vellum-log` | none | the last 200 lines of the last Vellum run, then `homecloud-link vellum-log running=yes\|no code=<n>\|none` |
| `os-state` | none | `homecloud-link os-state os= active= next= pending= other= install= hw= boot= battery=`; exit code 6 on a tablet without the two slots |
| `files-list` | none; the folder on the input's first line | `homecloud-link files`, then `<kind> <size> <time> <name>` for each entry; exit code 2 for a path the link does not take, 4 for no folder |
| `replaced-list` | none | `homecloud-link replaced`, `swap pending` when a put back was cut off, then `r <folder> <documents> <KB>`, newest first |
| `conf-read` | none | `homecloud-link conf`, then `set`, `hidden` and `copy` lines; exit code 4 without the settings |
| `tailscale-setup` | `state` | `homecloud-link tailscale-setup state version= active= boot= last= left=` |
| `tailnet-ssh` | `state` | `homecloud-link tailnet-ssh hook= unit= address= tssh=` |
| `keepawake` | `status` | rmKeepAwake's own status line and exit code, or its `installed=no` line with exit code 3 when it is not there |

Where rmlink differs from the script, on purpose:

- `templates` without the templates folder says it in rmlink's words, where the script's `cd` says it in the shell's;
  the exit code is 1 in both.
- `vellum-state` and `vellum-log` do not move the Vellum unit's files out of Vellum's folder, as the script's
  `vmoved` does for a dispatcher older than 78: the server's floor is above it.
- `guard` never meets the file of a dead run: the script clears such masks itself before it hands any action over.

A word that is not plain (letters, digits and `._/:+,-`, not starting with `-`, at most 256 bytes; a comma only in
the second word of `vellum-del` and `link-keys-drop`) ends with `homecloud-link: not a word of the link`, more than
three words with `homecloud-link: an action takes two arguments at most`, and any other action with
`homecloud-link: not an action of the link`, all with exit code 2.
