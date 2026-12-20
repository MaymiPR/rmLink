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
| `backup-size` | none | `homecloud-link backup-size used=<KiB> free=<KiB>`: what `du -sk` says the documents folder holds and what `df -kP` says is free under `/home/root`, `0` when either cannot say; read only, with no lock |
| `backup` | none | no line: the tar of the documents folder and the settings, on the standard output and nothing else, made by the tablet's own `tar` in `/home/root` as `tar -cf - .local/share/remarkable/xochitl .homecloud/send/xochitl.conf`. The settings go as a copy without their `[wifinetworks]` section (any case, a header line exactly `[name]`), made by the tablet's `awk`, for the owner alone, and removed however the run ends. Only under the lock the script took and handed over: else `homecloud-link: another action runs on the tablet`, exit 5. Exit code: tar's; 4 with `homecloud-link: the tablet has no documents folder`, or when the copy cannot be made; 1 when the script ends it |
| `files-get` | none; the path on the first line of the input, `confirmed` on the second | no line: the file's bytes, sent by the tablet's `cat`. Exit 2 with `homecloud-link: no path`, `homecloud-link: not a path the link takes` (not absolute, a `.` or `..` part, `//`, not printable ASCII, over 1024 bytes) or `homecloud-link: kept back: it holds a key, a password or the link's own files`; 4 with `homecloud-link: not a file`; 7 with `homecloud-link: it holds a cloud token: confirm to download it`. A failed read is cat's message and code |
| `version` | none | the version, for example `0.1.0` |
| `restart` | none | `homecloud-link restarted yes\|no\|none[ crashed]`: whether the interface, started again (through xovi's start where xovi is there), loaded xovi, and " crashed" when it crashed on its way out. Needs the lock its script took (5 otherwise); 3 when the interface fails by itself; 1 when the crash reboot cannot be held off. A signal once it is started again: the line, then 1 |
| `os-check` | the slot that is not running, `2` or `3` | `homecloud-link os-check slot=<n> fsck=ok\|bad\|unavailable version=<version>\|none boot=<sha256>`: the slot's filesystem checked without writing (`e2fsck -fn`), its version read with the slot mounted read only, and the sha256 of its boot partition's first MiB |
| `os-install` | the image's size in bytes and its sha256; the image on the input | `homecloud-link os-install started slot=<n>`: the image is checked whole, then the tablet's own updater runs it in the unit `homecloud-swupdate`, so a dropped link does not stop it |
| `os-done` | none | the updater's last 20 lines, each as `log <line>`, then `homecloud-link os-done result=done\|failed slot=<n> pending=<swu_status> version=<version>\|none boot=<sha256>`; the unit is stopped and the image removed |
| `os-switch` | `2` or `3`, and for the other slot `<version>/<boot sha256>` as `os-check` saw it | `homecloud-link os-switch code=<mmc's exit code> next=<device>\|none`, exit code 4 when the slot that starts next is not the one asked for |
| `os-reboot` | the slot that starts next and `<version>/<boot sha256>` as `os-check` saw it | `homecloud-link os-reboot yes`: the restart is asked for, with the crash guard held through the shutdown |

### The read-only actions

Each prints what the arm of the same name in `tablet/link.sh` prints, with its exit code, and the harness proves it
on the same test folder. They run beside anything, with no lock, and write nothing, except `guard`, which removes
the marker it reports. They take no words, except the three that take `state` or `status`; any other count of words
ends with `homecloud-link: ACTION takes 0 to 0 words` (or `1 to 1`) and exit code 2.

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

A word that is not plain (letters, digits and `._/:+,-`, not starting with `-`, at most 256 bytes; a comma only in
the second word of `vellum-del` and `link-keys-drop`) ends with `homecloud-link: not a word of the link`, more than
three words with `homecloud-link: an action takes two arguments at most`, and any other action with
`homecloud-link: not an action of the link`, all with exit code 2. An action given more or fewer words than it takes ends
with `homecloud-link: <action> takes <least> to <most> words`, exit code 2.

While `backup` or `files-get` sends, a HUP, INT or TERM ends the tool that sends (`tar`, `awk` or `cat`), waits
until it has gone and ends the program with exit code 1, the settings' copy removed first. The script, by contrast,
lets the tool finish before its own trap runs.

## The OS actions

They run on a Paper Pro on 3.22 or later only, each on the owner's own confirmed press: the server never sends one
by itself or from a queue. They never write the bootloader. `os-switch` chooses which boot partition the next restart
starts (`mmc bootpart enable`), `os-install` hands a checked image to the tablet's own updater, and `os-reboot` asks
systemd for the restart. A tablet without `/usr/sbin/rootdev` and `/usr/sbin/swupdate-from-image-file`, or running
from a slot other than `/dev/mmcblk0p2` or `p3`, ends with exit code 6.

Each refuses, with exit code 4 and nothing written, in this order:

- `os-install`: before 3.22; an install not yet read with `os-done`; another slot starting next; the other slot
  mounted or held open, or no `fuser` to tell; the battery (below); no key named after `-k` in the updater's
  arguments, outside a comment, in a file with something in it; less room under /home/root than the image and 64 MiB;
  an image of another size or sha256 (removed); an updater that does not start (the image removed).
- `os-switch`: a model other than the Paper Pro Move; before 3.22; the slot already starting next; an install
  writing; an installed update waiting; for the other slot, held open, a filesystem with errors, no version, a version
  before 3.22, or not as it was seen; a boot partition with no bootloader header.
- `os-reboot`: an install writing or failed; nothing waiting for a restart; another slot than the one next; before
  3.22; the slot held open, with errors, before 3.22 or not as it was seen; no bootloader header; the battery; a crash
  guard that cannot hold (exit code 1); a restart that does not come (the guard lifted again).

The battery: 50% on battery, or 20% while charging (a charger online, or the battery saying Charging or Full); a level
that cannot be read refuses too.

Each takes the lock its script took (5 otherwise). A run ended by TERM, HUP, INT or a closed link ends as the
script's trap does: once the tool it waits on has ended, with exit code 1, the crash guard lifted and the part of an
image that arrived removed.

These are the script's own ways, kept as they are:

- `os-check` of the running slot exits with 2, as a word it does not take.
- A battery that says Full counts as charging, so 20% is enough then.
- A boot partition that cannot be read gives the sha256 of nothing, not `none`.
- `os-switch` sets the slot's error count to 0 before `mmc` runs, and it stays so when `mmc` fails.
- `os-switch` back to the running slot checks neither that slot nor what was seen of it.
- A version is compared as awk compares it: a field that is not a number as text, so `none` or `3x` counts as 3.22
  or later.
- A size of 0 with the sha256 of nothing is a whole image: the updater gets an empty file and refuses it itself.
- A run ended while the updater's unit is being started removes the image once `systemd-run` returns, even when
  the unit started.

Where rmlink differs from the script, and the server never sends what tells them apart:

- An image size with a leading 0 and an 8 or 9 in it ends with exit code 2 and rmlink's line where the script's
  arithmetic stops with its own error; both refuse it.
