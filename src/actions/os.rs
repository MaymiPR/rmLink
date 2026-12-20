//! Slice 9: the OS actions of a Paper Pro on 3.22 or later, `os-check`, `os-install`, `os-done`, `os-switch` and
//! `os-reboot`, with the battery guard. The same lines, exit codes and tool calls, in the same order, as the arm of
//! `tablet/link.sh` they replace; the cases in tests/cases/9-*.sh prove it on stand-in slot tools.
//!
//! Only this slice edits this file. Everything that touches the lock, the crash guard's masks or a run that is ended
//! goes through [`crate::safety`]: every action starts with [`safety::held`] (the script takes the lock for all
//! five), checks [`Held::go_on`] after each tool as the script's trap runs once the tool in front has ended, refuses
//! on the battery with [`Held::enough_power`], and `os-reboot` holds the masks with [`Held::guard`] and keeps them
//! with [`Held::keep_masks`] only once the restart was asked for and no signal came.
//!
//! What they never do: touch the bootloader itself. `os-switch` only chooses which boot partition the next restart
//! starts (`mmc bootpart enable`), `os-install` hands a checked image to the tablet's own updater, and `os-reboot`
//! asks systemd for the restart. Each runs only when the server asks, which it does only on the owner's own confirmed
//! press, and never from the queue.
//!
//! Quirks of the script kept on purpose (each is in the harness):
//! - `os-check` of the running slot exits 2, as a word it does not take, though the words were right.
//! - A battery that says Full counts as charging: 20% is then enough.
//! - A boot partition that cannot be read gives the sha256 of nothing, not `none`.
//! - `os-switch` writes the slot's error count to 0 before `mmc` runs, and leaves it so when `mmc` fails.
//! - `os-switch` to the running slot checks neither the slot nor what was seen of it.
//! - A version is compared as awk compares it: a field that is not a number as text, so `none` counts as recent.
//! - An image size with a leading 0 is read as octal in the arithmetic and never matches the size `stat` says, so it
//!   is refused. One with an 8 or 9 in it, where the shell stops with an arithmetic error, is refused here with
//!   exit 2: the server never sends such a size.
//! - A size of 0 with the sha256 of nothing is a whole image: the updater gets an empty file, and refuses it itself.
//! - A run ended while the updater's unit is being started removes the image once `systemd-run` returns, as the
//!   script's trap does, even when the unit started.

use super::Action;
use crate::safety::{self, Held, Refused};
use crate::sys;
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const ACTIONS: &[Action] = &[
    Action {
        name: "os-check",
        words: (1, 1),
        run: os_check,
    },
    Action {
        name: "os-install",
        words: (1, 2),
        run: os_install,
    },
    Action {
        name: "os-done",
        words: (0, 0),
        run: os_done,
    },
    Action {
        name: "os-switch",
        words: (1, 2),
        run: os_switch,
    },
    Action {
        name: "os-reboot",
        words: (2, 2),
        run: os_reboot,
    },
];

fn os_check(w: &[&str]) -> u8 {
    act("os-check", w)
}
fn os_install(w: &[&str]) -> u8 {
    act("os-install", w)
}
fn os_done(w: &[&str]) -> u8 {
    act("os-done", w)
}
fn os_switch(w: &[&str]) -> u8 {
    act("os-switch", w)
}
fn os_reboot(w: &[&str]) -> u8 {
    act("os-reboot", w)
}

const UNIT: &str = "homecloud-swupdate";
const IMAGE: &str = "/home/root/.homecloud/os/image.swu";
const LPGPR: &str = "/sys/devices/platform/lpgpr";
const SLOT_AT: &str = "/run/homecloud-slot";

type Done = Result<u8, Refused>;

/// A refusal with the script's line and code.
fn no(code: u8, line: impl Into<String>) -> Refused {
    Refused {
        line: Cow::Owned(format!("homecloud-link: {}", line.into())),
        code,
    }
}

/// The words, the lock, then the action: as the script, which checks the words before it takes the lock. A signal
/// after the last step ends the run with 1, as the script's trap does.
fn act(action: &str, w: &[&str]) -> u8 {
    let arg = w.first().copied().unwrap_or("");
    let want = w.get(1).copied().unwrap_or("");
    if let Err(r) = words(action, arg, want) {
        return r.report();
    }
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    let code = match run(held, action, arg, want) {
        Ok(code) => code,
        Err(r) => r.report(),
    };
    if sys::cut() {
        1
    } else {
        code
    }
}

/// The words of an OS action after their count (which `main` checks): as the script checks them before its lock,
/// in its order and with its lines.
fn words(action: &str, arg: &str, want: &str) -> Result<(), Refused> {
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

// The tool helpers of this slice. The shared ones (output, call, executable, which) move to sys.rs with its shared
// pull request; `tool` stays a slice 9 rule: in a harness build a slot tool runs only from the test folder's bin.

/// Where a tool the script calls by its name is run from: found on PATH, or in a harness build only in the test
/// folder's `bin`, so a stand-in is the only tool that can run there and a missing one fails as a missing tool does
/// (BusyBox's shell would run its own applet before any on PATH, and a runner's own tool must never run in a case).
fn tool(name: &str) -> PathBuf {
    if sys::HARNESS {
        if let Some(root) = std::env::var_os("RMLINK_TEST_ROOT") {
            return Path::new(&root).join("bin").join(name);
        }
    }
    PathBuf::from(name)
}

/// Whether a file is there and may be run, as the shell's `[ -x file ]` says.
fn executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

/// Whether the shell finds a tool by its name, as `command -v name` does: where [`tool`] runs it from.
fn exists_tool(name: &str) -> bool {
    let at = tool(name);
    if at.is_absolute() {
        return executable(&at);
    }
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| executable(&d.join(name))))
}

/// A program's standard output and exit code, its errors left out (`$(program 2>/dev/null)`); nothing and the
/// shell's code when it cannot be run.
fn output<S: AsRef<OsStr>>(program: &OsStr, args: &[S]) -> (String, i32) {
    match Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        Ok(o) => (
            String::from_utf8_lossy(&o.stdout).into_owned(),
            code(o.status),
        ),
        Err(e) => (String::new(), missing(&e)),
    }
}

/// Where a called program's output and errors go: as the script's `>/dev/null 2>&1`, its `2>/dev/null`, or both to
/// the link as when the script redirects neither.
#[derive(Clone, Copy)]
enum To {
    Nowhere,
    Output,
    Both,
}

/// A program run with its output where `to` says, and its exit code as the shell's `$?` gives it: 127 when it is not
/// there, 126 when it cannot be run, 128 and the signal when one ended it.
fn call<S: AsRef<OsStr>>(program: &OsStr, args: &[S], to: To) -> i32 {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let (out, err) = match to {
        To::Nowhere => (Stdio::null(), Stdio::null()),
        To::Output => (Stdio::inherit(), Stdio::null()),
        To::Both => (Stdio::inherit(), Stdio::inherit()),
    };
    match Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .status()
    {
        Ok(s) => code(s),
        Err(e) => missing(&e),
    }
}

fn code(s: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(n) = s.signal() {
            return 128 + n;
        }
    }
    s.code().unwrap_or(1)
}

fn missing(e: &std::io::Error) -> i32 {
    if e.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    }
}

/// A file's whole text, empty when it cannot be read.
fn read_raw(path: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned()
}

/// A command's output as the shell's `$(...)` gives it: without its trailing line breaks.
fn value(s: &str) -> String {
    s.trim_end_matches('\n').to_string()
}

/// The shell's `chmod`, its failure ignored as the script ignores it.
fn chmod(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
}

/// Bytes to the output as they are, a last line without its line break included; a closed output as `say` meets it.
fn say_raw(bytes: &[u8]) {
    let mut out = std::io::stdout().lock();
    if out.write_all(bytes).and_then(|()| out.flush()).is_err() {
        if safety::guarding() {
            sys::set_cut();
            return;
        }
        std::process::exit(1);
    }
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

fn rootdev(word: &str) -> String {
    clean(&output(sys::at("/usr/sbin/rootdev").as_os_str(), &[word]).0)
}

fn read_slots(h: &Held) -> Result<Slots, Refused> {
    if !executable(&sys::at("/usr/sbin/rootdev"))
        || !executable(&sys::at("/usr/sbin/swupdate-from-image-file"))
    {
        return Err(no(6, "this tablet has no slots the link knows"));
    }
    let os = img_version(&sys::at("/etc/os-release"));
    let active = rootdev("--active");
    h.go_on()?;
    let next = rootdev("--next-boot");
    h.go_on()?;
    let pending = clean(&read_raw(&sys::at(&format!("{LPGPR}/swu_status"))));
    let hw_line = read_raw(&sys::at("/etc/hwrevision"));
    let hw = clean(&hw_line.split('\n').next().unwrap_or("").replace(' ', "/"));
    let other = match active.as_str() {
        "/dev/mmcblk0p2" => "3",
        "/dev/mmcblk0p3" => "2",
        _ => return Err(no(6, "the running slot is not one the link knows")),
    };
    let show = |p: &str| {
        let got = value(
            &output(
                tool("systemctl").as_os_str(),
                &["show", "-p", p, "--value", UNIT],
            )
            .0,
        );
        h.go_on().map(|()| got)
    };
    let install = match show("ActiveState")?.as_str() {
        "activating" | "active" | "reloading" | "deactivating" => {
            if show("SubState")? == "exited" {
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
fn version_of(h: &Held, n: &str) -> Result<String, Refused> {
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
    let mounted = call(tool("mount").as_os_str(), &args, To::Output) == 0;
    h.go_on()?;
    if mounted {
        version = img_version(&at.join("etc/os-release"));
        call(tool("umount").as_os_str(), &[at.as_os_str()], To::Output);
        h.go_on()?;
    }
    let _ = std::fs::remove_dir(&at);
    if version.is_empty() {
        version = "none".into();
    }
    Ok(version)
}

/// The slot's filesystem checked without writing (`e2fsck -fn`), then its version: `ok`, `unavailable` without
/// e2fsck, else `bad`.
fn slot(h: &Held, n: &str) -> Result<(String, String), Refused> {
    let dev = format!("/dev/mmcblk0p{n}");
    let fsck = match call(tool("e2fsck").as_os_str(), &["-fn", &dev], To::Nowhere) {
        0 => "ok",
        127 => "unavailable",
        _ => "bad",
    };
    h.go_on()?;
    Ok((fsck.into(), version_of(h, n)?))
}

/// Whether nothing holds slot `n`: not mounted, and fuser, which must be there, finds no process using it.
fn idle(h: &Held, n: &str) -> Result<bool, Refused> {
    let dev = format!("/dev/mmcblk0p{n} ");
    let mounts = read_raw(&sys::at("/proc/mounts"));
    if mounts.lines().any(|l| l.starts_with(&dev)) {
        return Ok(false);
    }
    if !exists_tool("fuser") {
        return Ok(false);
    }
    let held_open = call(
        tool("fuser").as_os_str(),
        &[format!("/dev/mmcblk0p{n}")],
        To::Nowhere,
    ) == 0;
    h.go_on()?;
    Ok(!held_open)
}

/// The action on the slots read, the lock held.
fn run(h: Held, action: &str, arg: &str, want: &str) -> Done {
    let s = read_slots(&h)?;
    match action {
        "os-check" => {
            if arg != s.other {
                return Err(no(2, "only the slot that is not running is checked"));
            }
            if s.install == "running" {
                return Err(no(4, "an install is writing that slot"));
            }
            let (fsck, version) = slot(&h, arg)?;
            crate::say(&format!(
                "homecloud-link os-check slot={arg} fsck={fsck} version={version} boot={}",
                bootsum(arg)
            ));
            Ok(0)
        }
        "os-install" => install(&h, &s, arg, want),
        "os-done" => done(&h, &s),
        "os-switch" => switch(&h, &s, arg, want),
        _ => reboot(h, &s, arg, want),
    }
}

/// An install that ended, read once: the updater's last lines, its unit stopped and the image removed.
fn done(h: &Held, s: &Slots) -> Done {
    if !matches!(s.install, "done" | "failed") {
        return Err(no(4, "no install has ended"));
    }
    let systemctl = tool("systemctl");
    let id = clean(
        &output(
            systemctl.as_os_str(),
            &["show", "-p", "InvocationID", "--value", UNIT],
        )
        .0,
    );
    h.go_on()?;
    if !id.is_empty() {
        let (log, _) = output(
            tool("journalctl").as_os_str(),
            &[
                "--no-pager",
                "-o",
                "cat",
                &format!("_SYSTEMD_INVOCATION_ID={id}"),
            ],
        );
        say_raw(&log_lines(&log));
        h.go_on()?;
    }
    call(systemctl.as_os_str(), &["stop", UNIT], To::Output);
    h.go_on()?;
    call(systemctl.as_os_str(), &["reset-failed", UNIT], To::Output);
    h.go_on()?;
    let _ = std::fs::remove_file(sys::at(IMAGE));
    let version = version_of(h, s.other)?;
    let pending = clean(&read_raw(&sys::at(&format!("{LPGPR}/swu_status"))));
    crate::say(&format!(
        "homecloud-link os-done result={} slot={} pending={pending} version={version} boot={}",
        s.install,
        s.other,
        bootsum(s.other)
    ));
    Ok(0)
}

fn install(h: &Held, s: &Slots, arg: &str, want: &str) -> Done {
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
    if !idle(h, s.other)? {
        return Err(no(
            4,
            "the other slot is mounted or held open, or fuser is missing to tell",
        ));
    }
    h.enough_power()?;
    let args = read_raw(&sys::at("/usr/lib/swupdate/conf.d/09-swupdate-args"));
    // the key file by the path the updater's file names, as it stands
    let key_ok =
        updater_key(&args).is_some_and(|k| std::fs::metadata(&k).is_ok_and(|m| m.len() > 0));
    if !key_ok {
        return Err(no(4, "the tablet's updater names no key to check an image's signature with, so nothing was installed"));
    }
    let free: i64 = crate::facts::free_kb(&sys::at("/home/root/"))
        .parse()
        .unwrap_or(0);
    h.go_on()?;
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
    chmod(&dir, 0o700);
    // the image and no more, removed again when the run is ended before the updater has it (the script's
    // upload_part, which its finish removes)
    let handed = upload(h, &image, arg, want, size);
    if handed.is_err() {
        let _ = std::fs::remove_file(&image);
    }
    handed?;
    crate::say(&format!(
        "homecloud-link os-install started slot={}",
        s.other
    ));
    Ok(0)
}

/// The image from the input to the updater's unit, as the script's `dd`, its checks and `systemd-run`; any refusal or
/// signal on the way leaves the image for the caller to remove.
fn upload(h: &Held, image: &Path, arg: &str, want: &str, size: i64) -> Result<(), Refused> {
    let limit = (size / 65536 + 1) as u64 * 65536;
    let mut got = 0u64;
    if let Ok(mut f) = std::fs::File::create(image) {
        let mut buf = vec![0u8; 65536];
        let mut input = std::io::stdin().lock();
        while got < limit {
            let n = (limit - got).min(buf.len() as u64) as usize;
            match input.read(&mut buf[..n]) {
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
        }
    }
    h.go_on()?;
    let size_now = std::fs::metadata(image)
        .map(|m| m.len().to_string())
        .unwrap_or_default();
    let sum_now = file_sum(image);
    h.go_on()?;
    if size_now != arg || sum_now != want {
        return Err(no(
            4,
            "the image did not arrive whole, so nothing was installed",
        ));
    }
    let systemctl = tool("systemctl");
    call(systemctl.as_os_str(), &["reset-failed", UNIT], To::Output);
    h.go_on()?;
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
    let started = call(tool("systemd-run").as_os_str(), &args, To::Nowhere);
    if started != 0 {
        return Err(no(4, "the updater did not start"));
    }
    // a signal while the unit started: the script's trap removes the image all the same
    h.go_on()
}

fn switch(h: &Held, s: &Slots, arg: &str, want: &str) -> Done {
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
        if !idle(h, arg)? {
            return Err(no(
                4,
                "that slot is mounted or held open, or fuser is missing to tell",
            ));
        }
        let (fsck, version) = slot(h, arg)?;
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
    let code = call(tool("mmc").as_os_str(), &args, To::Both);
    h.go_on()?;
    let now = rootdev("--next-boot");
    h.go_on()?;
    crate::say(&format!(
        "homecloud-link os-switch code={code} next={}",
        if now.is_empty() { "none" } else { &now }
    ));
    Ok(if now == format!("/dev/mmcblk0p{arg}") {
        0
    } else {
        4
    })
}

/// The restart that boots slot N, on the owner's own press: only into what os-switch would boot, with the battery
/// guard, and the crash guard held through the shutdown (its masks are in /run, which the restart empties).
fn reboot(h: Held, s: &Slots, arg: &str, want: &str) -> Done {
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
    if !idle(&h, arg)? {
        return Err(no(
            4,
            "that slot is mounted or held open, or fuser is missing to tell",
        ));
    }
    let (fsck, version) = slot(&h, arg)?;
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
    h.enough_power()?;
    h.guard()?;
    h.go_on()?;
    if call(tool("systemctl").as_os_str(), &["reboot"], To::Nowhere) != 0 {
        // the masks are lifted when the Held goes, after the line, as the script's finish
        return Err(no(4, "the tablet did not restart"));
    }
    // a signal while the restart was asked for: the script's trap lifts the masks, as dropping the Held does
    h.go_on()?;
    h.keep_masks();
    crate::say("homecloud-link os-reboot yes");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_say_the_scripts_counts() {
        let n = |name: &str| ACTIONS.iter().find(|a| a.name == name).map(|a| a.words);
        assert_eq!(n("os-check"), Some((1, 1)));
        assert_eq!(n("os-install"), Some((1, 2)));
        assert_eq!(n("os-done"), Some((0, 0)));
        assert_eq!(n("os-switch"), Some((1, 2)));
        assert_eq!(n("os-reboot"), Some((2, 2)));
    }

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
        let w =
            |a: &str, b: &str, c: &str, _n: usize| words(a, b, c).map_err(|r| r.line.into_owned());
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
