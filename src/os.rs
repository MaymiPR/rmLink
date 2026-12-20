//! The OS actions of a Paper Pro on 3.22 or later: `os-check`, `os-install`, `os-done`, `os-switch` and `os-reboot`
//! (`os-state` only reads and stays in the script for now). The same lines, exit codes and tool calls, in the same
//! order, as the arm of `tablet/link.sh` they replace; tests/harness_os.sh proves it on fake slot tools.
//!
//! What they never do: touch the bootloader itself. `os-switch` only chooses which boot partition the next restart
//! starts (`mmc bootpart enable`), `os-install` hands a checked image to the tablet's own updater, and `os-reboot` asks
//! systemd for the restart. Each runs only when the server asks, which it does only on the owner's own confirmed
//! press, and never from the queue.
//!
//! Quirks of the script kept on purpose (each is in the harness):
//! - `os-check` of the running slot exits 2, as a word it does not take, though the words were right.
//! - A charger that says Full counts as charging: 20% is then enough.
//! - A missing boot partition gives the sha256 of nothing, not `none`.
//! - `os-switch` writes the slot's error count to 0 before `mmc` runs, and leaves it so when `mmc` fails.
//! - `os-switch` to the running slot checks neither the slot nor what was seen of it.
//! - An image size with a leading 0 is read as octal in the arithmetic, as the shell does, and then never matches the
//!   size `stat` says, so it is refused. A size of a leading 0 with an 8 or 9 in it, where the shell stops with an
//!   arithmetic error, is refused here with exit 2: the server never sends such a size.
//! - A version is compared as awk compares it: a field that is not a number as text, so `none` counts as recent.
//! - A size of 0 with the sha256 of nothing is a whole image: the updater gets an empty file, and refuses it itself.
//! - A run ended while the updater's unit is being started removes the image once `systemd-run` returns, as the
//!   script's trap does, even when the unit started.
//!
//! The guards come from the slice 4 safety core (`stand_in.rs` until it is merged): the crash guard and the battery
//! guard. The lock is taken by the link's script before this program runs. A run ended by a signal ends as the
//! script's trap: once the tool it waits on has ended, with the crash guard lifted and the upload's part removed.

use crate::facts;
use crate::stand_in as core;
use crate::sys;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use sys::To;

/// A refusal: the line said on the standard error and the exit code.
#[derive(Debug, PartialEq)]
pub struct Refusal(pub u8, pub String);

fn no(code: u8, line: impl Into<String>) -> Refusal {
    Refusal(code, format!("homecloud-link: {}", line.into()))
}

type Done = Result<u8, Refusal>;

const UNIT: &str = "homecloud-swupdate";
const IMAGE: &str = "/home/root/.homecloud/os/image.swu";
const LPGPR: &str = "/sys/devices/platform/lpgpr";
const SLOT_AT: &str = "/run/homecloud-slot";

pub const ACTIONS: [&str; 5] = [
    "os-check",
    "os-install",
    "os-done",
    "os-switch",
    "os-reboot",
];

/// A shell pattern (`case`) against a word: `*`, `?` and `[...]` with ranges and `!`.
pub fn glob(p: &[u8], s: &[u8]) -> bool {
    match p.first() {
        None => s.is_empty(),
        Some(b'*') => (0..=s.len()).any(|i| glob(&p[1..], &s[i..])),
        Some(b'?') => !s.is_empty() && glob(&p[1..], &s[1..]),
        Some(b'[') => {
            let Some(c) = s.first() else { return false };
            let mut i = 1;
            let neg = p.get(1) == Some(&b'!');
            if neg {
                i += 1;
            }
            let mut hit = false;
            let start = i;
            while i < p.len() && (p[i] != b']' || i == start) {
                if i + 2 < p.len() && p[i + 1] == b'-' && p[i + 2] != b']' {
                    hit |= p[i] <= *c && *c <= p[i + 2];
                    i += 3;
                } else {
                    hit |= p[i] == *c;
                    i += 1;
                }
            }
            if i >= p.len() {
                // no closing bracket: the bracket is a plain character
                return *c == b'[' && glob(&p[1..], &s[1..]);
            }
            hit != neg && glob(&p[i + 1..], &s[1..])
        }
        Some(&ch) => s.first() == Some(&ch) && glob(&p[1..], &s[1..]),
    }
}

fn g(p: &str, s: &str) -> bool {
    glob(p.as_bytes(), s.as_bytes())
}

/// The script's `size_word`: digits only, at most 12 of them.
fn size_word(w: &str) -> bool {
    !w.is_empty() && w.bytes().all(|c| c.is_ascii_digit()) && w.len() <= 12
}

/// The script's `sum_word`: 64 lower-case hex digits.
fn sum_word(w: &str) -> bool {
    w.len() == 64 && w.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// The words of an OS action, checked as the script checks them before its lock, in its order and with its lines.
pub fn words(action: &str, arg: &str, want: &str, n: usize) -> Result<(), Refusal> {
    let (least, most) = match action {
        "os-done" => (0, 0),
        "os-check" => (1, 1),
        "os-install" | "os-switch" => (1, 2),
        _ => (2, 2),
    };
    if n < least || n > most {
        return Err(no(2, format!("{action} takes {least} to {most} words")));
    }
    if action == "os-install" {
        let w = if want.is_empty() || want.len() == 64 {
            want
        } else {
            "x"
        };
        if w.bytes().any(|c| !matches!(c, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(no(2, "not a sha256"));
        }
    }
    let nope = || Err(no(2, format!("{action} takes other words")));
    let slot = matches!(arg, "2" | "3");
    match action {
        "os-check" if !slot => nope(),
        "os-switch" if !slot || !(want.is_empty() || g("[0-9]*/[0-9a-z]*", want)) => nope(),
        "os-reboot"
            if !slot
                || !g(&format!("[0-9]*.[0-9]*/{}", "?".repeat(64)), want)
                || want
                    .bytes()
                    .any(|c| !matches!(c, b'0'..=b'9' | b'.' | b'/' | b'a'..=b'f')) =>
        {
            nope()
        }
        "os-install" if !(size_word(arg) && sum_word(want)) => nope(),
        _ => Ok(()),
    }
}

/// The script's `clean`: the plain characters of a value, at most 64 of them.
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '/' | '_' | '-'))
        .take(64)
        .collect()
}

/// The version in an os-release file, as `sed -n 's/^IMG_VERSION=//p' | tr -d '"' | clean` reads it.
fn img_version(path: &Path) -> String {
    let text = String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned();
    let found: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("IMG_VERSION="))
        .collect();
    clean(&found.join("\n").replace('"', ""))
}

/// At least 3.22: awk's `$1 > 3 || ($1 == 3 && $2 >= 22)` on the version's dot-separated fields. As awk compares
/// them: a field that looks like a number as a number, any other as text against "3" and "22" (so `none` or `3x`
/// counts as recent, as it does in the script), and a field that is not there as 0.
fn recent(version: &str) -> bool {
    use std::cmp::Ordering;
    let line = version.lines().next().unwrap_or("");
    let f: Vec<&str> = if line.is_empty() {
        Vec::new()
    } else {
        line.split('.').collect()
    };
    let cmp = |i: usize, n: f64| -> Ordering {
        let Some(w) = f.get(i) else {
            return 0f64.total_cmp(&n);
        };
        let t = w.trim_matches([' ', '\t']);
        let numeric = !t.is_empty()
            && t.bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'+' | b'-' | b'e' | b'E'))
            && t.parse::<f64>().is_ok();
        if numeric {
            t.parse::<f64>().unwrap_or(0.0).total_cmp(&n)
        } else {
            w.as_bytes().cmp(n.to_string().as_bytes())
        }
    };
    cmp(0, 3.0) == Ordering::Greater
        || (cmp(0, 3.0) == Ordering::Equal && cmp(1, 22.0) != Ordering::Less)
}

/// A file's sha256, read a block at a time (an image is larger than the tablet's memory); empty when it cannot be read.
fn file_sum(path: &Path) -> String {
    let Ok(mut f) = std::fs::File::open(path) else {
        return String::new();
    };
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 65536];
    loop {
        match f.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => h.update(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return String::new(),
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The boot partition that goes with a slot, as the tablet names it.
fn bootdev(slot: &str) -> &'static str {
    if slot == "3" {
        "/dev/mmcblk0boot1"
    } else {
        "/dev/mmcblk0boot0"
    }
}

/// The sha256 of a boot partition's first MiB, as `dd bs=65536 count=16 | sha256sum` gives it; a partition that
/// cannot be read gives the sum of nothing, as the pipe does.
fn bootsum(slot: &str) -> String {
    let mut first = Vec::new();
    if let Ok(f) = std::fs::File::open(sys::at(bootdev(slot))) {
        let _ = f.take(16 * 65536).read_to_end(&mut first);
    }
    Sha256::digest(&first)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Whether a boot partition starts with an i.MX 9 container header (version 0, tag 0x87), on a Paper Pro Move only.
fn bootable(hw: &str, dev: &str) -> bool {
    if !g("chiappa/*", hw) {
        return false;
    }
    let mut head = Vec::new();
    if let Ok(f) = std::fs::File::open(sys::at(dev)) {
        let _ = f.take(4).read_to_end(&mut head);
    }
    let hex: String = head.iter().map(|b| format!("{b:02x}")).collect();
    g("00????87", &hex)
}

/// What the slots look like now, read as the script reads it before any OS action.
struct Slots {
    os: String,
    active: String,
    next: String,
    pending: String,
    hw: String,
    other: &'static str,
    install: &'static str,
}

fn read_slots() -> Result<Slots, Refusal> {
    if !sys::executable(&sys::at("/usr/sbin/rootdev"))
        || !sys::executable(&sys::at("/usr/sbin/swupdate-from-image-file"))
    {
        return Err(no(6, "this tablet has no slots the link knows"));
    }
    let rootdev = |w: &str| clean(&sys::output(sys::at("/usr/sbin/rootdev").as_os_str(), &[w]).0);
    let os = img_version(&sys::at("/etc/os-release"));
    let active = rootdev("--active");
    let next = rootdev("--next-boot");
    let pending = clean(&sys::read_raw(&sys::at(&format!("{LPGPR}/swu_status"))));
    let hw_line = sys::read_raw(&sys::at("/etc/hwrevision"));
    let hw = clean(&hw_line.split('\n').next().unwrap_or("").replace(' ', "/"));
    let other = match active.as_str() {
        "/dev/mmcblk0p2" => "3",
        "/dev/mmcblk0p3" => "2",
        _ => return Err(no(6, "the running slot is not one the link knows")),
    };
    let show = |p: &str| {
        sys::value(
            &sys::output(
                sys::tool("systemctl").as_os_str(),
                &["show", "-p", p, "--value", UNIT],
            )
            .0,
        )
    };
    let install = match show("ActiveState").as_str() {
        "activating" | "active" | "reloading" | "deactivating" => {
            if show("SubState") == "exited" {
                "done"
            } else {
                "running"
            }
        }
        "failed" => "failed",
        _ => "none",
    };
    Ok(Slots {
        os,
        active,
        next,
        pending,
        hw,
        other,
        install,
    })
}

/// The version slot `n` holds: mounted read only (`ro,noload`, so no journal is replayed) under /run to read it.
fn version_of(n: &str) -> String {
    let dev = format!("/dev/mmcblk0p{n}");
    let at = sys::at(SLOT_AT);
    let _ = std::fs::create_dir_all(&at);
    let mut version = "none".to_string();
    let args: [&std::ffi::OsStr; 4] = [
        "-o".as_ref(),
        "ro,noload".as_ref(),
        dev.as_ref(),
        at.as_os_str(),
    ];
    if sys::call(sys::tool("mount").as_os_str(), &args, To::Output) == 0 {
        version = img_version(&at.join("etc/os-release"));
        sys::call(
            sys::tool("umount").as_os_str(),
            &[at.as_os_str()],
            To::Output,
        );
    }
    let _ = std::fs::remove_dir(&at);
    if version.is_empty() {
        version = "none".into();
    }
    version
}

/// The slot's filesystem checked without writing (`e2fsck -fn`), then its version: `ok`, `unavailable` without
/// e2fsck, else `bad`.
fn slot(n: &str) -> (String, String) {
    let dev = format!("/dev/mmcblk0p{n}");
    let fsck = match sys::call(sys::tool("e2fsck").as_os_str(), &["-fn", &dev], To::Nowhere) {
        0 => "ok",
        127 => "unavailable",
        _ => "bad",
    };
    (fsck.into(), version_of(n))
}

/// Whether nothing holds slot `n`: not mounted, and fuser, which must be there, finds no process using it.
fn idle(n: &str) -> bool {
    let dev = format!("/dev/mmcblk0p{n} ");
    let mounts =
        String::from_utf8_lossy(&std::fs::read(sys::at("/proc/mounts")).unwrap_or_default())
            .into_owned();
    if mounts.lines().any(|l| l.starts_with(&dev)) {
        return false;
    }
    if !sys::exists_tool("fuser") {
        return false;
    }
    sys::call(
        sys::tool("fuser").as_os_str(),
        &[format!("/dev/mmcblk0p{n}")],
        To::Nowhere,
    ) != 0
}

/// The battery guard of the slice 4 core: a refusal of it ends with exit code 4.
fn enough_power() -> Result<(), Refusal> {
    core::enough_power().map_err(|line| Refusal(4, line))
}

/// The key the stock updater checks an image's signature with: the path after `-k` in its arguments file, outside a
/// comment, as the script's grep and sed find it.
fn updater_key(text: &str) -> Option<String> {
    for line in text.lines() {
        if line.trim_start_matches([' ', '\t']).starts_with('#') {
            continue;
        }
        // s/[[:space:]]#.*//: from the first blank followed by # on
        let b = line.as_bytes();
        let cut = (1..b.len())
            .find(|&i| b[i] == b'#' && b[i - 1].is_ascii_whitespace())
            .map(|i| i - 1);
        let l = &line[..cut.unwrap_or(line.len())];
        let lb = l.as_bytes();
        // s/.*-k[[:space:]][[:space:]]*\(\/[^[:space:]"$]*\).*/\1/p: the last -k that one or more blanks and a / follow
        let mut found = None;
        for i in 0..lb.len().saturating_sub(1) {
            if lb[i] == b'-' && lb[i + 1] == b'k' {
                let mut j = i + 2;
                while j < lb.len() && lb[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j > i + 2 && j < lb.len() && lb[j] == b'/' {
                    let mut k = j;
                    while k < lb.len()
                        && !lb[k].is_ascii_whitespace()
                        && lb[k] != b'"'
                        && lb[k] != b'$'
                    {
                        k += 1;
                    }
                    found = Some(l[j..k].to_string());
                }
            }
        }
        if found.is_some() {
            return found;
        }
    }
    None
}

/// A number as the shell's arithmetic reads it: a leading 0 makes it octal. None where the shell stops with an error.
fn shell_number(w: &str) -> Option<i64> {
    if w.len() > 1 && w.starts_with('0') {
        i64::from_str_radix(w, 8).ok()
    } else {
        w.parse().ok()
    }
}

pub fn run(action: &str, arg: &str, want: &str) -> Done {
    sys::trap_ends();
    let s = read_slots()?;
    match action {
        "os-check" => {
            if arg != s.other {
                return Err(no(2, "only the slot that is not running is checked"));
            }
            if s.install == "running" {
                return Err(no(4, "an install is writing that slot"));
            }
            let (fsck, version) = slot(arg);
            sys::say(&format!(
                "homecloud-link os-check slot={arg} fsck={fsck} version={version} boot={}",
                bootsum(arg)
            ));
            Ok(0)
        }
        "os-install" => install(&s, arg, want),
        "os-done" => {
            if !matches!(s.install, "done" | "failed") {
                return Err(no(4, "no install has ended"));
            }
            let systemctl = sys::tool("systemctl");
            let id = clean(
                &sys::output(
                    systemctl.as_os_str(),
                    &["show", "-p", "InvocationID", "--value", UNIT],
                )
                .0,
            );
            if !id.is_empty() {
                let (log, _) = sys::output(
                    sys::tool("journalctl").as_os_str(),
                    &[
                        "--no-pager",
                        "-o",
                        "cat",
                        &format!("_SYSTEMD_INVOCATION_ID={id}"),
                    ],
                );
                sys::say_raw(&log_lines(&log));
            }
            sys::call(systemctl.as_os_str(), &["stop", UNIT], To::Output);
            sys::call(systemctl.as_os_str(), &["reset-failed", UNIT], To::Output);
            let _ = std::fs::remove_file(sys::at(IMAGE));
            let version = version_of(s.other);
            let pending = clean(&sys::read_raw(&sys::at(&format!("{LPGPR}/swu_status"))));
            sys::say(&format!(
                "homecloud-link os-done result={} slot={} pending={pending} version={version} boot={}",
                s.install,
                s.other,
                bootsum(s.other)
            ));
            Ok(0)
        }
        "os-switch" => switch(&s, arg, want),
        "os-reboot" => reboot(&s, arg, want),
        _ => Err(no(2, "not an action of the link")),
    }
}

/// The install unit's last 20 lines, as `tail -n 20 | tr -cd ' -~\n' | sed 's/^/log /'` gives them: a last line
/// without its line break stays without one.
fn log_lines(text: &str) -> Vec<u8> {
    let b = text.as_bytes();
    let mut starts: Vec<usize> = vec![0];
    for (i, &c) in b.iter().enumerate() {
        if c == b'\n' && i + 1 < b.len() {
            starts.push(i + 1);
        }
    }
    if b.is_empty() {
        return Vec::new();
    }
    let from = starts[starts.len().saturating_sub(20)];
    let kept: Vec<u8> = b[from..]
        .iter()
        .copied()
        .filter(|&c| c == b'\n' || (b' '..=b'~').contains(&c))
        .collect();
    let mut out = Vec::new();
    let mut at_start = true;
    for c in kept {
        if at_start {
            out.extend_from_slice(b"log ");
        }
        out.push(c);
        at_start = c == b'\n';
    }
    out
}

fn install(s: &Slots, arg: &str, want: &str) -> Done {
    if !size_word(arg) {
        return Err(no(2, "os-install takes the image's size and sha256"));
    }
    if !sum_word(want) {
        return Err(no(2, "os-install takes the image's size and sha256"));
    }
    if !recent(&s.os) {
        return Err(no(4, "an image is installed here only on 3.22 or later"));
    }
    if s.install != "none" {
        return Err(no(4, "an install ran and is not read yet"));
    }
    if s.pending == "1" || s.active != s.next {
        return Err(no(
            4,
            "the tablet already starts another slot at its next restart",
        ));
    }
    if !idle(s.other) {
        return Err(no(
            4,
            "the other slot is mounted or held open, or fuser is missing to tell",
        ));
    }
    enough_power()?;
    let args = sys::read_raw(&sys::at("/usr/lib/swupdate/conf.d/09-swupdate-args"));
    // the key file by the path the updater's file names, as it stands
    let key_ok =
        updater_key(&args).is_some_and(|k| std::fs::metadata(&k).is_ok_and(|m| m.len() > 0));
    if !key_ok {
        return Err(no(4, "the tablet's updater names no key to check an image's signature with, so nothing was installed"));
    }
    let free: i64 = facts::free_kb(&sys::at("/home/root/")).parse().unwrap_or(0);
    // where the shell's arithmetic first reads the size: a leading 0 with an 8 or 9 stops it there
    let Some(size) = shell_number(arg) else {
        return Err(no(2, "os-install takes the image's size and sha256"));
    };
    if free < size / 1024 + 65536 {
        return Err(no(
            4,
            format!(
                "the tablet has {} MB free and the image needs {} MB",
                free / 1024,
                size / 1048576 + 64
            ),
        ));
    }
    let image = sys::at(IMAGE);
    let dir = image
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let _ = std::fs::create_dir_all(&dir);
    sys::chmod(&dir, 0o700);
    // the image and no more, removed again when the run is ended before the updater has it
    sys::upload_part(Some(&image));
    let limit = (size / 65536 + 1) as u64 * 65536;
    let mut got = 0u64;
    if let Ok(mut f) = std::fs::File::create(&image) {
        let mut buf = vec![0u8; 65536];
        let mut input = std::io::stdin().lock();
        while got < limit {
            let want_n = (limit - got).min(buf.len() as u64) as usize;
            match input.read(&mut buf[..want_n]) {
                Ok(0) => break,
                Ok(n) => {
                    if f.write_all(&buf[..n]).is_err() {
                        break;
                    }
                    got += n as u64;
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
            sys::end_if_ended();
        }
    }
    sys::end_if_ended();
    let size_now = std::fs::metadata(&image)
        .map(|m| m.len().to_string())
        .unwrap_or_default();
    let sum_now = file_sum(&image);
    if size_now != arg || sum_now != want {
        let _ = std::fs::remove_file(&image);
        sys::upload_part(None);
        return Err(no(
            4,
            "the image did not arrive whole, so nothing was installed",
        ));
    }
    let systemctl = sys::tool("systemctl");
    sys::call(systemctl.as_os_str(), &["reset-failed", UNIT], To::Output);
    let unit = format!("--unit={UNIT}");
    let updater = sys::at("/usr/sbin/swupdate-from-image-file");
    let args: [&std::ffi::OsStr; 6] = [
        "--no-block".as_ref(),
        "--remain-after-exit".as_ref(),
        unit.as_ref(),
        "--service-type=oneshot".as_ref(),
        updater.as_os_str(),
        image.as_os_str(),
    ];
    let started = sys::call(sys::tool("systemd-run").as_os_str(), &args, To::Nowhere);
    if started != 0 {
        let _ = std::fs::remove_file(&image);
        sys::upload_part(None);
        return Err(no(4, "the updater did not start"));
    }
    sys::upload_part(None);
    sys::say(&format!(
        "homecloud-link os-install started slot={}",
        s.other
    ));
    Ok(0)
}

fn switch(s: &Slots, arg: &str, want: &str) -> Done {
    if !g("chiappa/*", &s.hw) {
        return Err(no(
            4,
            "switching the boot slot is not supported on this model",
        ));
    }
    if !recent(&s.os) {
        return Err(no(
            4,
            "the boot slot is switched here only on 3.22 or later",
        ));
    }
    if s.next == format!("/dev/mmcblk0p{arg}") {
        return Err(no(4, "that slot already starts next"));
    }
    if s.install == "running" {
        return Err(no(4, "an install is writing the other slot"));
    }
    if s.pending == "1" {
        return Err(no(4, "an installed update waits for the next restart"));
    }
    if arg == s.other {
        if !idle(arg) {
            return Err(no(
                4,
                "that slot is mounted or held open, or fuser is missing to tell",
            ));
        }
        let (fsck, version) = slot(arg);
        if fsck != "ok" || version == "none" {
            return Err(no(4, format!("slot {arg} did not pass its check (filesystem {fsck}, version {version}), so nothing was switched")));
        }
        if !recent(&version) {
            return Err(no(
                4,
                format!("slot {arg} holds {version}, older than 3.22, so nothing was switched"),
            ));
        }
        if want != format!("{version}/{}", bootsum(arg)) {
            return Err(no(
                4,
                format!(
                    "slot {arg} changed since it was last seen working, so nothing was switched"
                ),
            ));
        }
    }
    let bdev = bootdev(arg);
    if !bootable(&s.hw, bdev) {
        let name = bdev.rsplit('/').next().unwrap_or(bdev);
        return Err(no(
            4,
            format!("{name} holds no bootloader image the link knows, so nothing was switched"),
        ));
    }
    let ab = if arg == "3" { "b" } else { "a" };
    let _ = std::fs::write(sys::at(&format!("{LPGPR}/root{ab}_errcnt")), "0\n");
    let (part, dev) = if arg == "2" {
        ("1", "/dev/mmcblk0boot0")
    } else {
        ("2", "/dev/mmcblk0boot1")
    };
    let dev = sys::at(dev);
    let args: [&std::ffi::OsStr; 5] = [
        "bootpart".as_ref(),
        "enable".as_ref(),
        part.as_ref(),
        "0".as_ref(),
        dev.as_os_str(),
    ];
    let code = sys::call(sys::tool("mmc").as_os_str(), &args, To::Both);
    let now = clean(&sys::output(sys::at("/usr/sbin/rootdev").as_os_str(), &["--next-boot"]).0);
    sys::say(&format!(
        "homecloud-link os-switch code={code} next={}",
        if now.is_empty() { "none" } else { &now }
    ));
    Ok(if now == format!("/dev/mmcblk0p{arg}") {
        0
    } else {
        4
    })
}

fn reboot(s: &Slots, arg: &str, want: &str) -> Done {
    if s.install == "running" {
        return Err(no(4, "an install is writing the other slot"));
    }
    if s.install == "failed" {
        return Err(no(
            4,
            format!(
                "the last install into slot {} failed, so the tablet is not restarted into it",
                s.other
            ),
        ));
    }
    if s.pending != "1" && s.active == s.next {
        return Err(no(4, "nothing waits for a restart"));
    }
    if arg != s.other {
        return Err(no(
            4,
            format!("the restart boots slot {}, not {arg}", s.other),
        ));
    }
    if !recent(&s.os) {
        return Err(no(4, "the tablet is restarted here only on 3.22 or later"));
    }
    if !idle(arg) {
        return Err(no(
            4,
            "that slot is mounted or held open, or fuser is missing to tell",
        ));
    }
    let (fsck, version) = slot(arg);
    if fsck != "ok" || version == "none" || !recent(&version) {
        return Err(no(4, format!("slot {arg} did not pass its check (filesystem {fsck}, version {version}), so nothing restarts")));
    }
    if want != format!("{version}/{}", bootsum(arg)) {
        return Err(no(
            4,
            format!("slot {arg} is not as it was seen working, so nothing restarts"),
        ));
    }
    let bdev = bootdev(arg);
    if !bootable(&s.hw, bdev) {
        let name = bdev.rsplit('/').next().unwrap_or(bdev);
        return Err(no(
            4,
            format!("{name} holds no bootloader image the link knows, so nothing restarts"),
        ));
    }
    enough_power()?;
    // the crash guard holds through the shutdown: its masks are in /run, which the restart empties
    let held = core::hold().map_err(|line| Refusal(1, line))?;
    if sys::call(sys::tool("systemctl").as_os_str(), &["reboot"], To::Nowhere) != 0 {
        drop(held);
        return Err(no(4, "the tablet did not restart"));
    }
    held.keep();
    sys::say("homecloud-link os-reboot yes");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_patterns() {
        assert!(g("[0-9]*/[0-9a-z]*", "3.28.0.2/abc"));
        assert!(g("[0-9]*/[0-9a-z]*", "3//a"), "the star takes a slash");
        assert!(
            !g("[0-9]*/[0-9a-z]*", "x/abc")
                && !g("[0-9]*/[0-9a-z]*", "3/")
                && !g("[0-9]*/[0-9a-z]*", "3/A")
        );
        assert!(g("00????87", "00200287") && !g("00????87", "0020028"));
        assert!(g("chiappa/*", "chiappa/1.0") && !g("chiappa/*", "rm2/1.0"));
        assert!(g("[!0-9]", "a") && !g("[!0-9]", "5"));
    }

    #[test]
    fn the_words_in_the_scripts_order() {
        let sum = "a".repeat(64);
        let w = |a: &str, b: &str, c: &str, n| words(a, b, c, n).map_err(|r| r.1);
        assert_eq!(
            w("os-check", "", "", 0),
            Err("homecloud-link: os-check takes 1 to 1 words".into())
        );
        assert_eq!(
            w("os-check", "4", "", 1),
            Err("homecloud-link: os-check takes other words".into())
        );
        assert_eq!(
            w("os-install", "12", "abc", 2),
            Err("homecloud-link: not a sha256".into())
        );
        assert_eq!(
            w("os-install", "12", &"A".repeat(64), 2),
            Err("homecloud-link: not a sha256".into())
        );
        assert_eq!(
            w("os-install", "12", "", 1),
            Err("homecloud-link: os-install takes other words".into())
        );
        assert_eq!(
            w("os-install", "9999999999999", &sum, 2),
            Err("homecloud-link: os-install takes other words".into())
        );
        assert!(w("os-install", "12", &sum, 2).is_ok());
        assert!(w("os-switch", "3", "", 1).is_ok() && w("os-switch", "2", "3.28/abc", 2).is_ok());
        assert!(w("os-switch", "2", "x/y", 2).is_err());
        assert!(w("os-reboot", "2", &format!("3.28.0.2/{sum}"), 2).is_ok());
        assert!(w("os-reboot", "2", "3.28.0.2/abc", 2).is_err());
        assert!(w("os-reboot", "2", &format!("3.28.0.2/{}", "A".repeat(64)), 2).is_err());
        assert_eq!(
            w("os-done", "now", "", 1),
            Err("homecloud-link: os-done takes 0 to 0 words".into())
        );
    }

    #[test]
    fn versions_keys_and_logs() {
        assert!(recent("3.22.0.1") && recent("4.0") && recent("3.29.1.0") && recent("4"));
        assert!(!recent("3.21.9") && !recent("") && !recent("3") && !recent("2.x"));
        // as awk: words that are not numbers are compared as text
        assert!(recent("none") && recent("3x.1") && recent("3.x"));
        assert_eq!(updater_key("# -k /etc/a.pem"), None);
        assert_eq!(updater_key("SWUPDATE_ARGS=\"-v\" # -k /etc/a.pem"), None);
        assert_eq!(updater_key("SWUPDATE_ARGS=\"-k $KEY\""), None);
        assert_eq!(
            updater_key("A=\"-k /a.pem -k  /b.pem\"").as_deref(),
            Some("/b.pem"),
            "the last -k, as sed's greedy match"
        );
        assert_eq!(shell_number("0200000"), Some(65536));
        assert_eq!(shell_number("09"), None);
        assert_eq!(shell_number("200000"), Some(200000));
        let many: String = (1..=25).map(|i| format!("line {i}\n")).collect();
        let out = String::from_utf8(log_lines(&many)).unwrap();
        assert!(
            out.starts_with("log line 6\n")
                && out.ends_with("log line 25\n")
                && out.lines().count() == 20
        );
        assert_eq!(log_lines("a\tb\u{1}c\nlast"), b"log abc\nlog last".to_vec());
        assert_eq!(log_lines(""), Vec::<u8>::new());
    }
}
