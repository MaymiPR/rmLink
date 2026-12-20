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
| `conf-set` | section, key; the value as the input's first line | `homecloud-link conf-set backup=<copy> mods=<yes\|no\|none>[ crashed]`: one setting of xochitl.conf changed while the interface is stopped, a copy kept first; put back when the interface does not run steadily with it for 15 s (exit 4) |
| `conf-restore` | a copy's name | `homecloud-link conf-restore backup=<copy> mods=<yes\|no\|none>[ crashed]`: a copy put back with the current secrets kept, as `conf-set` |
| `sleep-screen` | `reset`, or the PNG's sha256 with the picture as the input (at most 8 MiB) | `homecloud-link sleep-screen <picture path>\|reset <yes\|no\|none>[ crashed]` |
| `unpair` | none | `homecloud-link unpaired <yes\|no\|none>[ crashed]`, or `homecloud-link unpaired already` with nothing restarted |
| `stock` | none | `homecloud-link stock running\|down`: the interface without the mods |
| `hashtab-rebuild`, `xovi-debug` | none | the tool's last 50 or 200 lines, then `homecloud-link <action> code=<its exit code> <yes\|no\|none>[ crashed]`; exit 6 when the tablet has no such tool |
| `files-put` | `<size> [replace]` | `homecloud-link files-put <size>`. The input is the path on its first line, then the file's bytes. The file is written beside its place as `.homecloud-upload.<pid>` and moved over it only when exactly `<size>` bytes arrived; a name already taken needs `replace` (else exit 7) |
| `files-mkdir` | none | `homecloud-link files-mkdir`; the path on the input's first line |
| `files-rename` | none | `homecloud-link files-rename`; the path, then the new path, one a line |
| `files-delete` | none | `homecloud-link files-delete`: a file, a link or an empty folder; the path on the input's first line |
| `patch` | `homecloud-3.29.qmd\|pairing-3.29.qmd [sha256]` | `homecloud-link written <path>`: the input, at most 1 MiB, into xovi's qt-resource-rebuilder |
| `client-file` | `<one of the integrations' files> [sha256]` | `homecloud-link written <path>`: the input, at most 1 MiB (the converter's program 32 MiB), into its one place; a `config.qml` gets mode 600, the converter's program and start hook 755 |
| `installer` | `<sha256 of a pinned release>` | `homecloud-link written <path>`: ddvk's proxy installer, at most 8 MiB, mode 755; refused with exit 5 where rmfakecloud-proxy-rs is |
| `code` | eight small letters | `homecloud-link written <path>`: the pairing code, mode 600 |
| `client-remove` | `rmobsidian/archive-cloud.svg\|rmobsidian/archive-server.svg\|rmpaprika/appload` | `homecloud-link removed <word>` |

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

### The writes

The files `patch`, `client-file` and `installer` receive arrive whole or not at all: at most their cap is read into
`<path>.homecloud`, which is kept only when it is not empty and its sha256 is the one given; otherwise it is removed,
the old file stays and the action ends with `homecloud-link: <path> did not arrive whole; the old file stays` and
exit code 4. While a trial is open, `patch` and `client-file` (not a `config.qml`) first keep the file they
replace in the trial folder, through the safety core's guard and in the link script's format; a copy that fails ends
with `homecloud-link: <path> could not be kept for putting back, so it was not replaced` and exit code 4.

The Files tool's paths are absolute, of printable ASCII, at most 1024 bytes, without `.` or `..` parts or `//`
(else `homecloud-link: not a path the link takes`, exit 2). Only what is under /home/root is written, judged on the
real folder the path is in, so a link does not lead out of it; never in `.ssh` or `.homecloud`, never one of the
tablet's folders (`.config`, `.local`, `.local/share`, `.local/share/remarkable`, its `xochitl`, `.config/remarkable`)
or the interface's settings file (exit 2).

Kept as the link's script does them:

- `files-rename` splits the new name at spaces before it checks it, so a new name with a space is refused as not a
  path the link takes.
- `patch`, `client-file` and `installer` print their line even when the last move fails, and a move onto a folder
  moves the file into it.
- `client-remove` says `removed` whether or not there was anything to remove.
- Where a tool of the tablet fails (`mv`, `mkdir`, `rm`), its own BusyBox message comes first, as from the script.

## Quirks kept

The actions that stop the interface do what `tablet/link.sh` does, its oddities too, so that the shell and this
program leave a tablet in the same state:

- `conf-set` and `conf-restore` write xochitl.conf as a new file, so it gets the mode a new file gets, not its old
  one; `sleep-screen` does the same. `unpair` keeps the old mode.
- The copy of xochitl.conf is kept before the crash guard is set, so a guard that cannot hold leaves a new copy.
  `conf-set` and `conf-restore` make the backup folder mode 700 (a folder that could not be written becomes
  writable); `sleep-screen` and `unpair` do not.
- `sleep-screen` is not judged by a settle: a picture the interface does not run with stays. A guard that cannot
  hold leaves the received picture as `sleep-screen.png.homecloud`.
- `unpair` cannot unpair a xochitl.conf that holds the two tokens only: nothing is left to write, and it says the
  file could not be written.
- None of them refuses on a low battery, and none checks the room for another start: they reset the start counter
  before each start of their own, as `link.sh` does.
- `conf-set` reads its value with one read of at most 512 bytes and keeps the first line.
- A tool's own error (`mkdir`, `chmod`, `cp`) reaches the server in BusyBox's words, as from the shell.
- A dropped link while a tool runs (`hashtab-rebuild`, `xovi-debug`) waits for the tool, then starts the interface;
  the tool's log stays in `/home/root/.homecloud/`.
