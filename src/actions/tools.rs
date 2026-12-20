//! Slice 7: the tool installs (`rs-proxy`, `proxy`, `tripletap-file`, `tripletap`, `keepawake*`,
//! `tailscale-file`, `tailscale-setup`, `updates`, `tailnet-ssh`, `converter-remove`); system files through the
//! shared `persist` crate.
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/tools/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.
//!
//! Each does what its arm in `tablet/link.sh` does, with the same lines, exit codes and files on disk;
//! `tests/cases/7-*.sh` prove it against the script. The tools' own installers (triple-tap's `enable.sh`,
//! rmKeepAwake's program) write what they write in `/etc` themselves; the arms here write only under `/home/root`.
//!
//! The slice comes in two parts. This first part has the arms that rmfakecloud-rs's dispatchers 81 and 82 do not
//! change; `tailscale-file`, `tailscale-setup` and `tripletap-remove` follow once those are in the pinned script.
//!
//! link.sh's quirks, kept on purpose (docs/INTERFACE.md lists them):
//! - `tripletap` writes `version.txt` before `enable.sh` runs, and leaves it when `enable.sh` fails.
//! - `tripletap` cut off while `enable.sh` runs (the link dropped) ends once it is over, with 1 and no line, and does
//!   not run Vellum's mount-restore or start the interface: the script's trap is `exit 1`.
//! - `keepawake-setup` says the program's own output (an empty line when it said nothing) before its last line.
//! - `converter-remove` says "removed" whether or not there was anything to remove.
//! - `tripletap-file` and `keepawake-file` print their line even when the last move fails (the script does not check
//!   it); a failing `mkdir` or `mv` says BusyBox's own message first.

use super::Action;
use crate::safety::{self, Held};
use crate::sys::{self, receive, rm_f};
use std::ffi::OsStr;
use std::io::Read;
use std::path::Path;

const MIB: u64 = 1 << 20;
/// xovi's start: `xovi` in the script is this one being there to run.
const MODS: &str = "/home/root/xovi/start";
/// Vellum's mount-restore, which makes the system partition read-only again after a tool's own installer.
const RESTORE: &str = "/home/root/.vellum/bin/mount-restore";
const XOVI: &str = "/home/root/xovi/exthome/qt-resource-rebuilder";
const TRIPLETAP: &str = "/home/root/xovi-tripletap";
const TRIPLETAP_RS: &str = "/home/root/xovi-tripletap/xovi-tripletap";
const KEEPAWAKE_BIN: &str = "/home/root/rmkeepawake/rmkeepawake";
const KEEPAWAKE_NEW: &str = "/home/root/.homecloud/rmkeepawake.new";

/// The pinned files of rmitchellscott's xovi-tripletap v1.1.1 (GPL-3.0), each with its sha256: two builds of evtest.
const TRIPLETAP_FILES: [(&str, &str); 7] = [
    (
        "main.sh",
        "7d48bef7eaa29c47fdd2052b5c8feb6512b967d7026b532e0d2a111fc7331d0a",
    ),
    (
        "config.default",
        "82a3e184943d73b210d1b5cb8cb95a3c7049ec0bb4db4e6394f77cedde292cc5",
    ),
    (
        "enable.sh",
        "8cce83b9199f47c9b8cf2d4bb3ff90866e971f3f07d1313a9971d6bf3843a87d",
    ),
    (
        "uninstall.sh",
        "c8c1d8505306a2a7d9a4efdcc2402c1e4354d6dd45818a7f394ba60ca004c8c5",
    ),
    (
        "xovi-tripletap.service",
        "a2f8350dc66ec0b72d16ea3546dea4a2e9e7b0c86c25f5abc2d66e10f8e5260c",
    ),
    (
        "evtest",
        "bb2d491c93e3c7069f546c4f4545cee2beb87b85ef8b7883670716846c59591a",
    ),
    (
        "evtest",
        "be47f54ae1ba33875d1c7007cb18e8cd4a450ec48c2dd607f3abd154e2ddacee",
    ),
];
/// The files `tripletap` needs in its folder before it runs `enable.sh`, in the script's order.
const TRIPLETAP_NEEDS: [&str; 5] = [
    "main.sh",
    "config.default",
    "enable.sh",
    "xovi-tripletap.service",
    "evtest",
];

pub const ACTIONS: &[Action] = &[
    Action {
        name: "tripletap-file",
        words: (2, 2),
        run: |w| act("tripletap-file", w),
    },
    Action {
        name: "tripletap",
        words: (1, 1),
        run: |w| act("tripletap", w),
    },
    Action {
        name: "keepawake-file",
        words: (1, 1),
        run: |w| act("keepawake-file", w),
    },
    Action {
        name: "keepawake-setup",
        words: (1, 1),
        run: |w| act("keepawake-setup", w),
    },
    Action {
        name: "converter-remove",
        words: (0, 0),
        run: |w| act("converter-remove", w),
    },
];

/// How an action ends when it does not end well: the line for the server's log (none when the arm said its lines
/// already) and the exit code.
#[derive(Debug, PartialEq, Eq)]
pub struct Stop {
    pub code: u8,
    pub line: String,
}

fn stop(code: u8, line: impl Into<String>) -> Stop {
    Stop {
        code,
        line: line.into(),
    }
}

/// A refusal of the safety core or of a shared tool (`sys::receive`): its line and code, as they are.
impl From<safety::Refused> for Stop {
    fn from(r: safety::Refused) -> Stop {
        stop(r.code, r.line.to_string())
    }
}

type Done = Result<String, Stop>;

/// One of this slice's actions, as `link.sh` runs it: its words checked before the lock, then the lock the script
/// handed this run checked by the safety core, then the arm itself on the server's input.
fn act(action: &str, words: &[&str]) -> u8 {
    if let Err(e) = check(action, words) {
        eprintln!("{}", e.line);
        return e.code;
    }
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    let done = run(&held, action, words, &mut std::io::stdin().lock());
    // a signal of the trap at the end: the line is said, and the run ends with 1, as the script's trap does
    let cut = held.go_on().is_err();
    // the masks are lifted before the last line, as the script lifts them on its way out after it
    drop(held);
    match done {
        Ok(line) => {
            crate::say(&line);
            u8::from(cut)
        }
        Err(e) => {
            if !e.line.is_empty() {
                eprintln!("{}", e.line);
            }
            e.code
        }
    }
}

fn sum_word(w: &str) -> bool {
    w.len() == 64 && w.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
}

/// The script's checks of an action's words, before the lock, once `main` has counted them (`nope`).
pub fn check(action: &str, words: &[&str]) -> Result<(), Stop> {
    let arg = words.first().copied().unwrap_or("");
    let want = words.get(1).copied().unwrap_or("");
    let ok = match action {
        "tripletap" => arg == "v1.1.1",
        "keepawake-file" => sum_word(arg),
        "keepawake-setup" => matches!(arg, "install" | "repair" | "uninstall"),
        "tripletap-file" => TRIPLETAP_FILES.contains(&(arg, want)),
        _ => true,
    };
    if ok {
        Ok(())
    } else {
        Err(stop(
            2,
            format!("homecloud-link: {action} takes other words"),
        ))
    }
}

/// Runs one of this slice's actions, its words checked; the input is the file's bytes where one is sent.
pub fn run(held: &Held, action: &str, words: &[&str], input: &mut dyn Read) -> Done {
    let arg = words.first().copied().unwrap_or("");
    let want = words.get(1).copied().unwrap_or("");
    match action {
        "tripletap-file" => tripletap_file(held, arg, want, input),
        "tripletap" => tripletap(held, arg),
        "keepawake-file" => keepawake_file(held, arg, input),
        "keepawake-setup" => keepawake_setup(arg),
        "converter-remove" => converter_remove(),
        _ => Err(stop(2, "homecloud-link: not an action of the link")),
    }
}

// ---- the arms ----

/// `not_over_rs tripletap`: the shell triple-tap never replaces the Rust one.
fn not_over_rs_tripletap() -> Result<(), Stop> {
    if sys::executable(&sys::at(TRIPLETAP_RS)) {
        return Err(stop(
            5,
            "homecloud-link: xovi-tripletap-rs is on the tablet: the shell triple-tap does not replace it",
        ));
    }
    Ok(())
}

/// `tripletap-file`: one pinned file of triple-tap, from the input, at most 1 MB, into its folder.
fn tripletap_file(held: &Held, arg: &str, want: &str, input: &mut dyn Read) -> Done {
    not_over_rs_tripletap()?;
    let dir = sys::at(TRIPLETAP);
    mkdir_p(&dir);
    let to = dir.join(arg);
    let part = receive(held, &to, MIB, want, input)?;
    if arg.ends_with(".sh") || arg == "evtest" {
        chmod(&part, 0o755);
    }
    mv(&part, &to);
    Ok(format!("homecloud-link written {}", to.display()))
}

/// `tripletap`: triple-tap's own `enable.sh` (on a Paper Pro it makes the system partition writable and unmounts
/// /etc, copies its service into /etc/systemd/system and enables it), then Vellum's mount-restore and the interface
/// started again through xovi's start, so the mods load.
fn tripletap(held: &Held, arg: &str) -> Done {
    if arg != "v1.1.1" {
        return Err(stop(2, "homecloud-link: not the pinned triple-tap"));
    }
    not_over_rs_tripletap()?;
    if !xovi() {
        return Err(stop(1, "homecloud-link: xovi is not installed"));
    }
    let dir = sys::at(TRIPLETAP);
    for f in TRIPLETAP_NEEDS {
        if !dir.join(f).is_file() {
            return Err(stop(
                1,
                format!("homecloud-link: triple-tap's {f} is not on the tablet"),
            ));
        }
    }
    // the script's trap (`exit 1`) comes between its commands: a signal while one runs ends the run once it is
    // over, with 1 and no line, and what comes after it is not done (mount-restore and the start included; its
    // finish lifts the masks, as dropping `held` does)
    held.steady()?;
    held.go_on()?;
    held.guard()?;
    held.go_on()?;
    let config = dir.join("config");
    if !config.is_file() {
        let _ = std::fs::copy(dir.join("config.default"), &config);
    }
    let _ = std::fs::write(dir.join("version.txt"), format!("{arg}\n"));
    held.go_on()?;
    let enable = dir.join("enable.sh");
    let (said, code) = said_all(sys::tool("bash").as_os_str(), &[enable.as_os_str()]);
    held.go_on()?;
    if code != 0 {
        eprint!("{}", tail(&said, 5));
        held.go_on()?;
        restore();
        held.go_on()?;
        held.stop_ui()?.start();
        return Err(stop(1, ""));
    }
    restore();
    held.go_on()?;
    let started = held.stop_ui()?.start();
    Ok(format!(
        "homecloud-link tripletap installed {}{}",
        held.loaded().as_str(),
        crashed(started)
    ))
}

/// `keepawake-file`: rmKeepAwake's program for an install, from the input, at most 16 MB, kept only with the sha256
/// the server pinned; it is built for aarch64 only.
fn keepawake_file(held: &Held, arg: &str, input: &mut dyn Read) -> Done {
    let (machine, _) = sys::output(sys::tool("uname").as_os_str(), &["-m"]);
    if trimmed(&machine) != b"aarch64" {
        return Err(stop(
            5,
            "homecloud-link: Keep awake is built for the Paper Pro family only",
        ));
    }
    let to = sys::at(KEEPAWAKE_NEW);
    if let Some(parent) = to.parent() {
        mkdir_p(parent);
    }
    let part = receive(held, &to, 16 * MIB, arg, input)?;
    chmod(&part, 0o700);
    mv(&part, &to);
    Ok(format!("homecloud-link written {}", to.display()))
}

/// `keepawake-setup`: rmKeepAwake's own install (of the program just sent), repair or uninstall. Its output is said
/// as it came, then the link's line when its own lines say it went well.
fn keepawake_setup(arg: &str) -> Done {
    let prog = sys::at(if arg == "install" {
        KEEPAWAKE_NEW
    } else {
        KEEPAWAKE_BIN
    });
    if !sys::executable(&prog) {
        if arg == "install" {
            return Err(stop(1, "homecloud-link: Keep awake's program was not sent"));
        }
        return Err(stop(3, "homecloud-link: Keep awake is not installed"));
    }
    let (out, code) = said_all(prog.as_os_str(), &[OsStr::new(arg)]);
    if arg == "install" {
        rm_f(&sys::at(KEEPAWAKE_NEW));
    }
    // `printf '%s\n' "$out"`: the output without its trailing line breaks, and one line break
    let out = trimmed(&out);
    let mut shown = out.to_vec();
    shown.push(b'\n');
    crate::say_bytes(&shown);
    let well = out.split(|&b| b == b'\n').any(|l| {
        ["installed", "repaired", "uninstalled"]
            .iter()
            .any(|v| l.starts_with(format!("rmkeepawake {v} restart=no").as_bytes()))
    });
    if code != 0 || !well {
        let last = out.rsplit(|&b| b == b'\n').next().unwrap_or_default();
        return Err(stop(
            1,
            format!(
                "homecloud-link: Keep awake's {arg} failed: {}",
                String::from_utf8_lossy(last)
            ),
        ));
    }
    Ok(format!("homecloud-link keepawake {arg} done"))
}

/// `converter-remove`: rm-convert's Convert entry, start hook and program taken off and its unit stopped; the
/// documents it kept stay. The interface restarts afterwards, from the server.
fn converter_remove() -> Done {
    rm_f(&sys::at(&format!("{XOVI}/rm-convert-3.29.qmd")));
    rm_f(&sys::at("/home/root/xovi/scripts/post-start/rm-convert.sh"));
    rm_f(&sys::at("/home/root/rm-convert/rm-convert"));
    sys::pass("systemctl", &["stop", "rm-convert"], false);
    sys::pass("systemctl", &["reset-failed", "rm-convert"], false);
    Ok("homecloud-link removed rm-convert".into())
}

// ---- helpers this slice alone needs ----

/// `xovi`: xovi's start is there to run.
fn xovi() -> bool {
    sys::executable(&sys::at(MODS))
}

/// `if [ -x "$restore" ]; then "$restore" >/dev/null 2>&1; fi`
fn restore() {
    let r = sys::at(RESTORE);
    if sys::executable(&r) {
        sys::call(r.as_os_str(), &[] as &[&str], sys::To::Nowhere, None);
    }
}

fn crashed(started: safety::Started) -> &'static str {
    if started.crashed {
        " crashed"
    } else {
        ""
    }
}

/// An error as the C library words it (BusyBox's messages end with it).
fn errtext(e: &std::io::Error) -> String {
    #[cfg(target_os = "linux")]
    if let Some(n) = e.raw_os_error() {
        // SAFETY: strerror returns a pointer to a NUL-terminated string the C library owns, read at once
        return unsafe { std::ffi::CStr::from_ptr(libc::strerror(n)) }
            .to_string_lossy()
            .into_owned();
    }
    e.to_string()
}

/// BusyBox's `mkdir -p path`: each missing folder in turn; the one that cannot be made is named, and the arm goes
/// on, as the script's does.
fn mkdir_p(path: &Path) {
    let mut at = std::path::PathBuf::new();
    for part in path.components() {
        at.push(part);
        if at.is_dir() {
            continue;
        }
        if let Err(e) = std::fs::create_dir(&at) {
            if !at.is_dir() {
                eprintln!(
                    "mkdir: can't create directory '{}': {}",
                    at.display(),
                    errtext(&e)
                );
                return;
            }
        }
    }
}

/// BusyBox's `mv src dest`: into `dest` when it is a folder (followed), else by a rename over it. A move that fails
/// says so as BusyBox does, and the arm goes on to its line, as the script's does.
fn mv(src: &Path, dest: &Path) {
    let to = if dest.is_dir() {
        dest.join(src.file_name().unwrap_or_default())
    } else {
        dest.to_path_buf()
    };
    if let Err(e) = std::fs::rename(src, &to) {
        eprintln!("mv: can't rename '{}': {}", src.display(), errtext(&e));
    }
}

fn chmod(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
}

/// Bytes without their trailing line breaks, as `$(...)` gives a program's output.
fn trimmed(b: &[u8]) -> &[u8] {
    let mut end = b.len();
    while end > 0 && b[end - 1] == b'\n' {
        end -= 1;
    }
    &b[..end]
}

/// `printf '%s\n' "$said" | tail -n N`: the last N lines of what `$(...)` kept, each with its line break.
fn tail(said: &[u8], n: usize) -> String {
    let text = String::from_utf8_lossy(trimmed(said));
    let lines: Vec<&str> = text.split('\n').collect();
    let from = lines.len().saturating_sub(n);
    lines[from..].iter().map(|l| format!("{l}\n")).collect()
}

/// `said=$(program args </dev/null 2>&1)`: the program's output and its errors in one stream, in the order it wrote
/// them, and its exit code as the shell's `$?` gives it (127 when it is not there, 126 when it cannot be run).
fn said_all(program: &OsStr, args: &[&OsStr]) -> (Vec<u8>, i32) {
    use std::process::{Command, Stdio};
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null());
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::{FromRawFd, OwnedFd};
        let mut fds = [0i32; 2];
        // SAFETY: pipe writes two new descriptors into the array it is given
        if unsafe { libc::pipe(fds.as_mut_ptr()) } == 0 {
            // SAFETY: both descriptors are new and owned here alone
            let (r, w) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
            let Ok(w2) = w.try_clone() else {
                return (Vec::new(), 126);
            };
            c.stdout(Stdio::from(w)).stderr(Stdio::from(w2));
            let spawned = c.spawn();
            // the command holds the write ends: dropped with it, so the read ends when the program does
            drop(c);
            let mut child = match spawned {
                Ok(ch) => ch,
                Err(e) => return (Vec::new(), missing(&e)),
            };
            let mut out = Vec::new();
            let _ = std::fs::File::from(r).read_to_end(&mut out);
            let code = child.wait().map(exit_code).unwrap_or(1);
            return (out, code);
        }
    }
    match c.output() {
        Ok(o) => {
            let mut out = o.stdout;
            out.extend_from_slice(&o.stderr);
            (out, exit_code(o.status))
        }
        Err(e) => (Vec::new(), missing(&e)),
    }
}

fn exit_code(s: std::process::ExitStatus) -> i32 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_checked_as_the_script_checks_them() {
        assert!(check("tripletap", &["v1.1.1"]).is_ok());
        assert_eq!(
            check("tripletap", &["v1.2.0"]).unwrap_err().line,
            "homecloud-link: tripletap takes other words"
        );
        assert!(check("tripletap-file", &["main.sh", TRIPLETAP_FILES[0].1]).is_ok());
        assert!(check("tripletap-file", &["main.sh", TRIPLETAP_FILES[1].1]).is_err());
        assert!(check("tripletap-file", &["evtest", TRIPLETAP_FILES[6].1]).is_ok());
        assert!(check("keepawake-file", &[&"a".repeat(64)]).is_ok());
        assert!(check("keepawake-file", &[&"A".repeat(64)]).is_err());
        assert!(check("keepawake-setup", &["repair"]).is_ok());
        assert_eq!(check("keepawake-setup", &["status"]).unwrap_err().code, 2);
    }

    #[test]
    fn output_is_cut_as_the_shell_cuts_it() {
        assert_eq!(trimmed(b"a\nb\n\n"), b"a\nb");
        assert_eq!(tail(b"1\n2\n3\n4\n5\n6\n7\n", 5), "3\n4\n5\n6\n7\n");
        assert_eq!(tail(b"", 5), "\n");
    }

    #[cfg(unix)]
    #[test]
    fn a_program_s_output_and_errors_come_in_one_stream() {
        let (out, code) = said_all(
            OsStr::new("sh"),
            &[
                OsStr::new("-c"),
                OsStr::new("echo a; echo b >&2; echo c; exit 3"),
            ],
        );
        assert_eq!((out.as_slice(), code), (&b"a\nb\nc\n"[..], 3));
        assert_eq!(said_all(OsStr::new("/nowhere/at-all"), &[]).1, 127);
    }
}
