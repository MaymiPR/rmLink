//! Slice 8: Vellum (`vellum-add`, `vellum-del`, `vellum-upgrade`, `vellum-reenable`, `vellum-install`,
//! `vellum-uninstall`); its unit runs `link.sh`, which runs this program.
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/vellum/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.
//!
//! Each action is `tablet/link.sh`'s arm, step for step, in two halves as the script has them:
//!
//! - **the run the link starts** ([`outer`]): the words checked in their exact form, the unit's files moved once
//!   out of Vellum's folder (`vmoved`), Vellum there (or, for an install, not there), the interface steady, no other
//!   Vellum unit running, room for two starts, the installer received whole, then the whole action handed to a
//!   transient unit, `homecloud-vellum`, which runs the link's script, and the unit's log passed on;
//! - **the unit**: the rest, under the guard and the lock the unit takes over, so a dropped link stops none of it.
//!
//! The guards it keeps, with the script's values: each run of Vellum in a unit of its own with `RuntimeMaxSec=600`
//! and `MemoryMax=256M`, the whole unit with `RuntimeMaxSec=7200`; the installer only with the pinned sha256 and at
//! most 64 KiB; the unit's files in the link's own folder, never in Vellum's (Vellum's uninstall deletes its folder);
//! at most 3 starts of the interface in 10 minutes, counted before each one.

use super::Action;
use crate::safety::{self, Held};
use crate::{say, state, sys};
use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const ACTIONS: &[Action] = &[
    Action {
        name: "vellum-add",
        words: (1, 2),
        run: |w| run("vellum-add", w),
    },
    Action {
        name: "vellum-del",
        words: (1, 1),
        run: |w| run("vellum-del", w),
    },
    Action {
        name: "vellum-upgrade",
        words: (1, 2),
        run: |w| run("vellum-upgrade", w),
    },
    Action {
        name: "vellum-reenable",
        words: (0, 0),
        run: |w| run("vellum-reenable", w),
    },
    Action {
        name: "vellum-uninstall",
        words: (1, 1),
        run: |w| run("vellum-uninstall", w),
    },
    Action {
        name: "vellum-install",
        words: (1, 1),
        run: |w| run("vellum-install", w),
    },
];

/// Vellum's own folder: its program, its apk database and its world.
const VELLUM: &str = "/home/root/.vellum";
/// The link's own folder for the unit's files (from dispatcher 78).
const VSTATE: &str = "/home/root/.homecloud/vellum";
/// The unit that carries the whole action, and (with `-run`) the one each run of Vellum gets.
const VUNIT: &str = "homecloud-vellum";
/// The link's script, which the unit runs.
const LINK: &str = "/home/root/.homecloud/link.sh";
/// The only release of Vellum's installer (vellum-cli's bootstrap.sh) the link runs.
const VBOOT_SUM: &str = "ae062f89dad4e3d5e6e44c1314293d966013a0d75a875e689503a5d005a61b53";
/// The whole unit's time limit in seconds.
const VTOTAL: u32 = 7200;
/// The unit's files, moved once from Vellum's own folder, where dispatchers up to 77 kept them (`vmoved`).
const MOVED: [&str; 5] = [
    "homecloud-vellum.log",
    "homecloud-vellum.code",
    "homecloud-before.state",
    "homecloud-before.world",
    "homecloud-before.installed",
];

fn vstate(name: &str) -> PathBuf {
    sys::at(VSTATE).join(name)
}

/// A line to standard error and the exit code, as the arm's `echo ... >&2; exit n`.
fn no(line: &str, code: u8) -> u8 {
    eprintln!("{line}");
    code
}

fn run(action: &str, words: &[&str]) -> u8 {
    let arg = words.first().copied().unwrap_or("");
    let want = words.get(1).copied().unwrap_or("");
    if let Err(code) = check(action, arg, want) {
        return code;
    }
    outer(action, arg, want)
}

/// The words in their exact form, as the script checks them before the lock: first its checks of the actions from
/// dispatcher 59, then each action's own (`nope`).
fn check(action: &str, arg: &str, want: &str) -> Result<(), u8> {
    match action {
        "vellum-uninstall" if !matches!(arg, "keep" | "all") => {
            return Err(no("homecloud-link: vellum-uninstall takes keep or all", 2));
        }
        "vellum-install" if arg != VBOOT_SUM => {
            return Err(no(
                "homecloud-link: not the pinned release of Vellum's installer",
                2,
            ));
        }
        "vellum-add" | "vellum-del" | "vellum-upgrade"
            if arg == "all" && (action != "vellum-upgrade" || !want.is_empty()) =>
        {
            return Err(no(
                "homecloud-link: all is for vellum-upgrade only, with no version",
                2,
            ));
        }
        _ => {}
    }
    let nope = || no(&format!("homecloud-link: {action} takes other words"), 2);
    let name_char = |c: u8| c.is_ascii_alphanumeric() || b"._+-".contains(&c);
    match action {
        "vellum-add" | "vellum-upgrade" => {
            if !arg.bytes().all(name_char)
                || !want.bytes().all(name_char)
                || arg.len() > 64
                || want.len() > 64
            {
                return Err(nope());
            }
        }
        "vellum-del" => {
            // one name, or up to 16 joined by commas: no empty one, each starting with a letter or digit (never read
            // as an option), each of at most 64 characters, all not among them
            let names: Vec<&str> = arg.split(',').collect();
            if arg.is_empty()
                || names.iter().any(|n| n.is_empty())
                || names
                    .iter()
                    .any(|n| !n.as_bytes()[0].is_ascii_alphanumeric())
                || !arg.bytes().all(|c| name_char(c) || c == b',')
                || !want.is_empty()
                || names.len() > 16
                || names.iter().any(|n| n.len() > 64 || *n == "all")
            {
                return Err(nope());
            }
        }
        _ => {}
    }
    Ok(())
}

/// The run the link starts: everything up to the unit, then the unit's log passed on.
fn outer(action: &str, arg: &str, want: &str) -> u8 {
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    vmoved();
    if let Err(code) = there(action) {
        return code;
    }
    if let Err(r) = held.steady() {
        return r.report();
    }
    // a run a dropped link left going is still Vellum's
    if active(&format!("{VUNIT}.service")) || active(&format!("{VUNIT}-run.service")) {
        return no("homecloud-link: another Vellum action runs", 5);
    }
    // an action may start the interface twice (after Vellum, and after taking it back), and one start stays for a
    // crash restart; without a journal to read, the link's own notes count alone, and it says so
    if !sys::ok("journalctl", &["-q", "-n", "0"]) {
        eprintln!("homecloud-link: the journal cannot be read; the interface's starts are counted from the link's notes alone");
    }
    if held.recent() >= 2 {
        eprintln!(
            "homecloud-link: the interface was started {} times in the last 10 minutes; try again later",
            held.recent()
        );
        say(&starts_line(&held));
        return 4;
    }
    mkdir_p(&sys::at(VSTATE));
    // the installer arrives whole and pinned before anything runs; the unit gets no input of its own
    if action == "vellum-install" {
        let boot = vstate("vellum-bootstrap.sh");
        if let Err(code) = receive(&boot, 65536, VBOOT_SUM, &mut std::io::stdin().lock()) {
            return code;
        }
        mv_f(&with_suffix(&boot, ".homecloud"), &boot);
    }
    let log = vstate("homecloud-vellum.log");
    if let Err(e) = fs::File::create(&log) {
        eprintln!("sh: can't create {}: {}", log.display(), busybox_why(&e));
    }
    let _ = fs::remove_file(vstate("homecloud-vellum.code"));
    // the whole action in its own unit, the link's script in it, which takes the lock over from the script that runs
    // this program: this run only waits for it and passes on what it said
    let parent = safety::Id::of(sys::parent());
    let unit = format!("--unit={VUNIT}");
    let out = format!("StandardOutput=append:{}", log.display());
    let err = format!("StandardError=append:{}", log.display());
    let total = format!("RuntimeMaxSec={VTOTAL}");
    let command = format!("--setenv=SSH_ORIGINAL_COMMAND={action} {arg} {want}");
    let from = format!("--setenv=HOMECLOUD_PARENT={}", parent.as_str());
    let _ = Command::new("systemd-run")
        .args([
            unit.as_str(),
            "--collect",
            "--wait",
            "--quiet",
            "-p",
            "StandardInput=null",
            "-p",
            &out,
            "-p",
            &err,
            "-p",
            &total,
            "--setenv=PATH=/usr/sbin:/usr/bin:/sbin:/bin",
            &command,
            &from,
            "/bin/sh",
        ])
        .arg(sys::at(LINK))
        .arg("--vellum-unit")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let said = fs::read(&log).unwrap_or_default();
    pass(&said);
    if !said
        .split(|&b| b == b'\n')
        .any(|l| l.starts_with(b"homecloud-link vellum "))
    {
        return no("homecloud-link: the Vellum unit ended without saying how", 4);
    }
    0
}

/// Vellum there for an action on it, or, for an install, not there and bash there to run its installer.
fn there(action: &str) -> Result<(), u8> {
    if action == "vellum-install" {
        // only onto a tablet without Vellum, whose folder is gone too; the installer is a bash script
        if sys::at(VELLUM).exists() {
            return Err(no("homecloud-link: Vellum is installed", 6));
        }
        if !on_path("bash") {
            return Err(no(
                "homecloud-link: the tablet has no bash for Vellum's installer",
                2,
            ));
        }
    } else if !executable(&sys::at(VELLUM).join("bin/vellum")) {
        return Err(no("homecloud-link: Vellum is not installed", 6));
    }
    Ok(())
}

/// The starts line: how many starts the last 10 minutes hold, and in how many seconds a Vellum action is let
/// through (`starts_line`, with `clear_in`).
fn starts_line(held: &Held) -> String {
    let n = held.recent();
    let mut c = 0;
    if n >= 2 {
        c = clear_in().max(1);
    }
    format!("homecloud-link starts count={n} clear-in={c}")
}

/// The seconds until fewer than 2 starts are in the last 10 minutes, by the notes and by the journal, the later of
/// the two (`clear_in`).
fn clear_in() -> i64 {
    let now = sys::now();
    let ours = state::Starts::read(&sys::at(state::STARTS)).times_since(now - 600);
    let a = state::second_leaves(&ours, now);
    let journal = sys::run(
        "journalctl",
        &[
            "-q",
            "-o",
            "short-unix",
            "MESSAGE_ID=39f53479d3a045ac8e11786248231fbf",
            "UNIT=xochitl.service",
            "--since=-600s",
        ]
        .map(OsStr::new),
    );
    let b = state::second_leaves(&state::journal_times(&journal), now);
    a.max(b)
}

/// The unit's files, moved once from Vellum's own folder (`vmoved`).
fn vmoved() {
    let old = sys::at(VELLUM).join("state");
    let new = sys::at(VSTATE);
    for f in MOVED {
        if old.join(f).exists() && !new.join(f).exists() && mkdir_p(&new) {
            mv_f(&old.join(f), &new.join(f));
        }
    }
}

/// `systemctl is-active --quiet unit`.
fn active(unit: &str) -> bool {
    sys::ok("systemctl", &["is-active", "--quiet", unit])
}

/// The input, at most `most` bytes, into `<path>.homecloud`, kept only when its sha256 is `sum` (`receive`): an input
/// that did not arrive whole leaves the old file in place.
fn receive(path: &Path, most: u64, sum: &str, input: &mut dyn Read) -> Result<(), u8> {
    let part = with_suffix(path, ".homecloud");
    let _ = fs::remove_file(&part);
    if let Ok(mut f) = fs::File::create(&part) {
        // dd bs=65536 count=most/65536 iflag=fullblock: whole blocks, at most `most` bytes
        let mut left = most - most % 65536;
        let mut buf = vec![0u8; 65536];
        while left > 0 {
            let want = buf.len().min(left as usize);
            let n = match input.read(&mut buf[..want]) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            if f.write_all(&buf[..n]).is_err() {
                break;
            }
            left -= n as u64;
        }
    }
    let whole = fs::metadata(&part).is_ok_and(|m| m.len() > 0);
    if !whole || sha256_of(&part).as_deref() != Some(sum) {
        let _ = fs::remove_file(&part);
        return Err(no(
            &format!(
                "homecloud-link: {} did not arrive whole; the old file stays",
                path.display()
            ),
            4,
        ));
    }
    Ok(())
}

fn sha256_of(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let bytes = fs::read(path).ok()?;
    Some(
        Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Bytes to the output as they are (Vellum's own lines); a closed output ends the program as `say` does.
fn pass(bytes: &[u8]) {
    let mut out = std::io::stdout().lock();
    if out.write_all(bytes).and_then(|()| out.flush()).is_err() {
        std::process::exit(1);
    }
}

/// `command -v tool`: an executable file of that name in a folder of `PATH`.
fn on_path(tool: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| executable(&d.join(tool))))
}

/// `[ -x path ]` for a file.
fn executable(p: &Path) -> bool {
    let Ok(m) = fs::metadata(p) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        m.is_file() && m.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        m.is_file()
    }
}

/// BusyBox's words for why a call on a path failed, which the shell lets through.
fn busybox_why(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "Permission denied".into(),
        std::io::ErrorKind::NotFound => "No such file or directory".into(),
        std::io::ErrorKind::AlreadyExists => "File exists".into(),
        _ => e.to_string(),
    }
}

/// `mkdir -p dir`, with BusyBox's message; whether it is there now.
fn mkdir_p(dir: &Path) -> bool {
    match fs::create_dir_all(dir) {
        Ok(()) => true,
        Err(e) => {
            eprintln!(
                "mkdir: can't create directory '{}': {}",
                dir.display(),
                busybox_why(&e)
            );
            false
        }
    }
}

/// `mv -f from to`, with BusyBox's message.
fn mv_f(from: &Path, to: &Path) {
    if let Err(e) = fs::rename(from, to) {
        eprintln!("mv: can't rename '{}': {}", from.display(), busybox_why(&e));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_in_their_exact_form() {
        fn ok(a: &str, x: &str, w: &str) -> bool {
            check(a, x, w).is_ok()
        }
        assert!(ok("vellum-add", "appload", ""));
        assert!(ok("vellum-add", "appload", "0.2.1-r0"));
        assert!(ok("vellum-upgrade", "all", ""));
        assert!(!ok("vellum-upgrade", "all", "1"));
        assert!(!ok("vellum-add", "all", ""));
        assert!(!ok("vellum-del", "all", ""));
        assert!(!ok("vellum-del", "a,all", ""));
        assert!(ok("vellum-del", "a,b.c,d+e", ""));
        assert!(!ok("vellum-del", "a,,b", ""));
        assert!(!ok("vellum-del", ",a", "") && !ok("vellum-del", "a,", ""));
        assert!(!ok("vellum-del", "a,-b", "") && !ok("vellum-del", "_a", ""));
        assert!(!ok("vellum-del", &["p"; 17].join(","), ""));
        assert!(ok("vellum-del", &["p"; 16].join(","), ""));
        assert!(!ok("vellum-add", &"a".repeat(65), "") && ok("vellum-add", &"a".repeat(64), ""));
        assert!(!ok("vellum-add", "a:b", "") && !ok("vellum-add", "a", "1/2"));
        assert!(ok("vellum-uninstall", "keep", "") && ok("vellum-uninstall", "all", ""));
        assert!(!ok("vellum-uninstall", "some", ""));
        assert!(ok("vellum-install", VBOOT_SUM, ""));
        assert!(!ok("vellum-install", &"0".repeat(64), ""));
        assert!(ok("vellum-reenable", "", ""));
    }
}
