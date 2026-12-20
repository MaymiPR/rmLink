//! Slice 6: the actions that stop the interface (`conf-set`, `conf-restore`, `sleep-screen`, `unpair`, `stock`,
//! `hashtab-rebuild`, `xovi-debug`), each through [`crate::safety::Held::stop_ui`].
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/stops/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.
//!
//! Each action is `tablet/link.sh`'s arm, step for step: the same checks in the same order, the same copy of
//! xochitl.conf kept first, the same files written whole before they take the old one's place, the same lines and
//! exit codes, and the messages BusyBox's tools let through where the shell lets them through.

mod conf;

use super::Action;
use crate::safety::{self, Held, Started, Stopped};
use crate::{say, sys};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const ACTIONS: &[Action] = &[
    Action {
        name: "conf-set",
        words: (2, 2),
        run: conf_set,
    },
    Action {
        name: "conf-restore",
        words: (1, 1),
        run: conf_restore,
    },
    Action {
        name: "sleep-screen",
        words: (1, 1),
        run: sleep_screen,
    },
    Action {
        name: "unpair",
        words: (0, 0),
        run: unpair,
    },
    Action {
        name: "stock",
        words: (0, 0),
        run: stock,
    },
    Action {
        name: "hashtab-rebuild",
        words: (0, 0),
        run: hashtab_rebuild,
    },
    Action {
        name: "xovi-debug",
        words: (0, 0),
        run: xovi_debug,
    },
];

const CONF: &str = "/home/root/.config/remarkable/xochitl.conf";
const BACKUPS: &str = "/home/root/.homecloud/backup";
const PICTURE: &str = "/home/root/.homecloud/sleep-screen.png";
const NOT_KEPT: &str =
    "homecloud-link: the copy of xochitl.conf could not be kept, so nothing was changed";

/// A line to standard error and the exit code, as the arm's `echo ... >&2; exit n`.
fn no(line: &str, code: u8) -> u8 {
    eprintln!("{line}");
    code
}

/// The dispatcher's refusal of a word of the wrong form, before the lock.
fn nope(action: &str) -> u8 {
    no(&format!("homecloud-link: {action} takes other words"), 2)
}

/// Bytes to the output as they are (a tool's own lines); a closed output ends the program as `say` does.
fn pass(bytes: &[u8]) {
    let mut out = std::io::stdout().lock();
    if out.write_all(bytes).and_then(|()| out.flush()).is_err() {
        std::process::exit(1);
    }
}

/// `[ -f path ]`: a regular file, through a link.
fn is_file(p: &Path) -> bool {
    p.is_file()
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

/// BusyBox's message for a tool that failed on a path, which the shell lets through to the server.
fn tool_said(tool: &str, what: &str, path: &Path, e: &std::io::Error) {
    let why = match e.kind() {
        std::io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
        std::io::ErrorKind::NotFound => "No such file or directory".to_string(),
        std::io::ErrorKind::AlreadyExists => "File exists".to_string(),
        _ => e.to_string(),
    };
    if what.is_empty() {
        eprintln!("{tool}: {}: {why}", path.display());
    } else {
        eprintln!("{tool}: {what} '{}': {why}", path.display());
    }
}

/// `mkdir -p dir`.
fn mkdir_p(dir: &Path) {
    if let Err(e) = fs::create_dir_all(dir) {
        tool_said("mkdir", "can't create directory", dir, &e);
    }
}

/// `chmod mode path`.
fn chmod(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) = fs::set_permissions(path, fs::Permissions::from_mode(mode)) {
            tool_said("chmod", "", path, &e);
        }
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
}

/// `cp -p from to`: the bytes, the mode and the times kept.
fn cp_p(from: &Path, to: &Path) -> bool {
    let (bytes, meta) = match fs::read(from).and_then(|b| Ok((b, fs::metadata(from)?))) {
        Ok(x) => x,
        Err(e) => {
            tool_said("cp", "can't open", from, &e);
            return false;
        }
    };
    if let Err(e) = fs::write(to, &bytes) {
        tool_said("cp", "can't create", to, &e);
        return false;
    }
    let _ = fs::set_permissions(to, meta.permissions());
    if let (Ok(a), Ok(m)) = (meta.accessed(), meta.modified()) {
        if let Ok(f) = fs::File::options().write(true).open(to) {
            let _ = f.set_times(fs::FileTimes::new().set_accessed(a).set_modified(m));
        }
    }
    true
}

/// `mv -f from to`, in one rename.
fn mv(from: &Path, to: &Path) -> bool {
    fs::rename(from, to).is_ok()
}

/// `sync`.
fn sync() {
    #[cfg(target_os = "linux")]
    // SAFETY: sync takes no arguments and cannot fail
    unsafe {
        libc::sync();
    }
}

/// `path` with a suffix: `xochitl.conf.homecloud` and the like.
fn with(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// The copy of xochitl.conf kept before a change, in the link's backup folder, mode 600: its path, or None when it
/// could not be kept (the tool's line said).
fn keep_copy(conf: &Path, backups: &Path) -> Option<PathBuf> {
    let kept = conf::copy_name(backups, &conf::utc_stamp(sys::now()));
    if !cp_p(conf, &kept) {
        return None;
    }
    chmod(&kept, 0o600);
    Some(kept)
}

/// The five newest copies stay (`prune_copies`).
fn prune(backups: &Path) {
    for old in conf::old_copies(backups) {
        let _ = fs::remove_file(old);
    }
}

/// `steady`, then `guard; stop_ui`: the interface stopped by the safety core, or the exit code of its refusal.
fn stop(held: &Held) -> Result<Stopped<'_>, u8> {
    held.stop_ui().map_err(|r| r.report())
}

/// The last line of an arm, said once the masks are lifted, then exit 1 if a signal of the trap came meanwhile: the
/// script's trap waits for the line's `$(loaded)` and then ends the run with 1.
fn last(held: Held, line: String) -> u8 {
    let cut = held.go_on().is_err();
    drop(held);
    say(&line);
    u8::from(cut)
}

fn crashed(s: Started) -> &'static str {
    if s.crashed {
        " crashed"
    } else {
        ""
    }
}

/// The value of conf-set: one read of at most 512 bytes of the input (`dd bs=512 count=1`), its first line.
fn read_value() -> Vec<u8> {
    let mut buf = [0u8; 512];
    let n = std::io::stdin().lock().read(&mut buf).unwrap_or(0);
    buf[..n]
        .split(|&c| c == b'\n')
        .next()
        .unwrap_or(b"")
        .to_vec()
}

/// conf-set's words: a section and a key of letters, digits and _, the key no secret's, the section not the Wi-Fi
/// networks.
fn setting_words(sec: &str, key: &str) -> bool {
    let plain =
        |w: &str| !w.is_empty() && w.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    plain(sec)
        && plain(key)
        && !conf::secret(b"", key.as_bytes())
        && !sec.eq_ignore_ascii_case("wifinetworks")
}

/// conf-restore's word: `xochitl.conf.[0-9]*T[0-9]*Z.[0-9]*`, of letters, digits and dots, at most 60.
fn copy_word(w: &str) -> bool {
    let Some(rest) = w.strip_prefix("xochitl.conf.") else {
        return false;
    };
    // the glob: a digit, anything, T, a digit, anything, Z., a digit, anything
    let b = rest.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let glob = digit(0)
        && (1..b.len()).any(|t| {
            b[t] == b'T'
                && digit(t + 1)
                && (t + 2..b.len()).any(|z| b[z] == b'Z' && b.get(z + 1) == Some(&b'.') && digit(z + 2))
        });
    glob && w.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.') && w.len() <= 60
}

fn conf_set(words: &[&str]) -> u8 {
    if !setting_words(words[0], words[1]) {
        return nope("conf-set");
    }
    change(Change::Set(words[0], words[1]))
}

fn conf_restore(words: &[&str]) -> u8 {
    if !copy_word(words[0]) {
        return nope("conf-restore");
    }
    change(Change::Restore(words[0]))
}

#[derive(Clone, Copy)]
enum Change<'w> {
    Set(&'w str, &'w str),
    Restore(&'w str),
}

/// conf-set and conf-restore, one arm in link.sh: the change is made while the interface is stopped, in what it
/// wrote on its way out; the interface must then run steadily with it for 15 s, or the file as it was comes back.
fn change(what: Change) -> u8 {
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    let conf = sys::at(CONF);
    let backups = sys::at(BACKUPS);
    if !is_file(&conf) {
        return no("homecloud-link: the tablet has no xochitl.conf", 4);
    }
    let mut value = Vec::new();
    match what {
        Change::Set(sec, key) => {
            value = read_value();
            if value.len() > 300 || value.iter().any(|&c| !(b' '..=b'~').contains(&c)) {
                return no(
                    "homecloud-link: a value is one line of at most 300 plain characters",
                    2,
                );
            }
            // a value Qt reads as a typed one (@Variant, @ByteArray) is neither written nor replaced
            if value.first() == Some(&b'@') {
                return no("homecloud-link: a value cannot start with @", 2);
            }
            let now = fs::read(&conf).unwrap_or_default();
            if !conf::has(&now, sec.as_bytes(), key.as_bytes()) {
                return no("homecloud-link: xochitl.conf has no such setting", 4);
            }
            if conf::current(&now, sec.as_bytes(), key.as_bytes()).first() == Some(&b'@') {
                return no(
                    "homecloud-link: that setting holds a secret, which the link does not change",
                    2,
                );
            }
        }
        Change::Restore(name) => {
            let copy = backups.join(name);
            let ok = fs::metadata(&copy).map(|m| m.len() > 0).unwrap_or(false)
                && conf::lines(&fs::read(&copy).unwrap_or_default())
                    .iter()
                    .any(|l| l.starts_with(b"[General]"));
            if !ok {
                return no("homecloud-link: no such copy of xochitl.conf", 4);
            }
        }
    }
    if let Err(r) = held.steady() {
        return r.report();
    }
    mkdir_p(&backups);
    chmod(&backups, 0o700);
    let Some(kept) = keep_copy(&conf, &backups) else {
        return no(NOT_KEPT, 4);
    };
    let new = with(&conf, ".homecloud");
    // stop_ui, then the crash check and the reset of link.sh's arm, which the core's start does: nothing between
    // them calls systemd, so the order the tablet sees is the same
    let stopped = match stop(&held) {
        Ok(s) => s,
        Err(c) => return c,
    };
    if let Err(r) = held.go_on() {
        return r.report();
    }
    let mut failed: Option<&str> = None;
    let _ = fs::remove_file(&new);
    // the file as the interface wrote it on its way out, to put back when it does not run with the change
    let before = with(&conf, ".homecloud-before");
    let have_before = cp_p(&conf, &before);
    if !have_before {
        failed = Some("xochitl.conf could not be kept as it was, so nothing was changed");
    } else {
        let now = fs::read(&conf).unwrap_or_default();
        match what {
            Change::Set(sec, key) => {
                let (s, k) = (sec.as_bytes(), key.as_bytes());
                let out = conf::set_one(&now, s, k, &value);
                if fs::write(&new, &out).is_ok()
                    && conf::others(&now, s, k) == conf::others(&out, s, k)
                    && conf::current(&out, s, k) == value
                {
                    sync();
                    mv(&new, &conf);
                } else {
                    let _ = fs::remove_file(&new);
                    failed = Some(
                        "xochitl.conf did not come out as one changed line, so nothing was changed",
                    );
                }
            }
            Change::Restore(name) => {
                let copy = fs::read(backups.join(name)).unwrap_or_default();
                let out = conf::restore(&now, &copy);
                if fs::write(&new, &out).is_ok()
                    && conf::lines(&out)
                        .iter()
                        .any(|l| l.starts_with(b"[General]"))
                {
                    sync();
                    if !mv(&new, &conf) {
                        failed = Some("the copy could not be put back");
                    }
                } else {
                    let _ = fs::remove_file(&new);
                    failed = Some("the copy could not be put back");
                }
            }
        }
    }
    sync();
    if let Err(r) = held.go_on() {
        return r.report();
    }
    let up = stopped.start();
    let mut started = held.loaded();
    if let Err(r) = held.go_on() {
        return r.report();
    }
    let steady = failed.is_some() || held.settle(true);
    // a signal while it settles ends the run there, the file as it was kept beside it, as the script's trap does
    if let Err(r) = held.go_on() {
        return r.report();
    }
    if !steady {
        let again = match stop(&held) {
            Ok(s) => s,
            Err(c) => return c,
        };
        if cp_p(&before, &new) {
            sync();
            mv(&new, &conf);
        }
        sync();
        // the script's put-back is `reset` and the start with no crash check: what the core does for a Stopped that
        // is let go without start()
        drop(again);
        started = held.loaded();
        failed = Some(
            "the interface did not run steadily with the change, so xochitl.conf was put back as it was",
        );
    }
    if have_before {
        let _ = fs::remove_file(&before);
    }
    prune(&backups);
    if let Some(f) = failed {
        return no(&format!("homecloud-link: {f}"), 4);
    }
    let name = kept
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let action = match what {
        Change::Set(..) => "conf-set",
        Change::Restore(_) => "conf-restore",
    };
    let line = format!(
        "homecloud-link {action} backup={name} mods={}{}",
        started.as_str(),
        crashed(up)
    );
    last(held, line)
}

/// The picture from the input, at most 8 MiB, into `<picture>.homecloud`, kept only when its sha256 is `sum`
/// (`receive`): false, with the line said, when it did not arrive whole.
fn receive(picture: &Path, sum: &str) -> bool {
    use sha2::{Digest, Sha256};
    let part = with(picture, ".homecloud");
    let _ = fs::remove_file(&part);
    let mut bytes = Vec::new();
    let _ = std::io::stdin()
        .lock()
        .take(8 * 1024 * 1024)
        .read_to_end(&mut bytes);
    let got: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if fs::write(&part, &bytes).is_err() || bytes.is_empty() || got != sum {
        let _ = fs::remove_file(&part);
        eprintln!(
            "homecloud-link: {} did not arrive whole; the old file stays",
            picture.display()
        );
        return false;
    }
    true
}

fn sleep_screen(words: &[&str]) -> u8 {
    let arg = words[0];
    let sum = arg.len() == 64 && arg.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
    if arg != "reset" && !sum {
        return no(
            "homecloud-link: sleep-screen takes reset or the picture's sha256",
            2,
        );
    }
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    let conf = sys::at(CONF);
    let picture = sys::at(PICTURE);
    let backups = sys::at(BACKUPS);
    let text = fs::read(&conf).unwrap_or_default();
    if !conf::lines(&text).contains(&&b"[General]"[..]) {
        return no("homecloud-link: xochitl.conf has no [General] section", 4);
    }
    if let Err(r) = held.steady() {
        return r.report();
    }
    mkdir_p(&backups);
    let part = with(&picture, ".homecloud");
    let value: Vec<u8> = if arg != "reset" {
        if !receive(&picture, arg) {
            return 4;
        }
        let mut head = [0u8; 8];
        let n = fs::File::open(&part)
            .and_then(|mut f| f.read(&mut head))
            .unwrap_or(0);
        if !conf::is_png(&head[..n]) {
            let _ = fs::remove_file(&part);
            return no("homecloud-link: that is not a PNG", 4);
        }
        picture.as_os_str().as_encoded_bytes().to_vec()
    } else {
        Vec::new()
    };
    if keep_copy(&conf, &backups).is_none() {
        let _ = fs::remove_file(&part);
        return no(NOT_KEPT, 4);
    }
    prune(&backups);
    let stopped = match stop(&held) {
        Ok(s) => s,
        Err(c) => return c,
    };
    stopped.reset();
    if let Err(r) = held.go_on() {
        return r.report();
    }
    // the line under [General]: replaced, added at the section's end, or taken away for reset; nothing but that
    // line may differ, and the new picture takes the old one's place only with it
    let now = fs::read(&conf).unwrap_or_default();
    let out = conf::sleep_screen(&now, &value);
    let new = with(&conf, ".homecloud");
    let written = fs::write(&new, &out).is_ok();
    let before = with(&picture, ".before");
    let (mut changed, mut moved) = (false, false);
    let _ = fs::remove_file(&before);
    if written && conf::without_sleep_screen(&now) == conf::without_sleep_screen(&out) {
        sync();
        let placed = value.is_empty() || {
            moved = (!is_file(&picture) || cp_p(&picture, &before)) && mv(&part, &picture);
            moved
        };
        if placed {
            changed = mv(&new, &conf);
            sync();
        }
    }
    if changed {
        if value.is_empty() {
            let _ = fs::remove_file(&picture);
        }
    } else {
        let _ = fs::remove_file(&new);
        let _ = fs::remove_file(&part);
        // the picture as it was: the old one back, or none when there was none
        if moved {
            if is_file(&before) {
                mv(&before, &picture);
            } else {
                let _ = fs::remove_file(&picture);
            }
        }
    }
    let _ = fs::remove_file(&before);
    let up = stopped.start_ui();
    if !changed {
        return no(
            "homecloud-link: xochitl.conf did not come out as one changed line, so it stays as it was",
            4,
        );
    }
    let shown = if value.is_empty() {
        "reset".to_string()
    } else {
        picture.display().to_string()
    };
    let line = format!(
        "homecloud-link sleep-screen {shown} {}{}",
        held.loaded().as_str(),
        crashed(up)
    );
    last(held, line)
}

fn unpair(_: &[&str]) -> u8 {
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    let conf = sys::at(CONF);
    let backups = sys::at(BACKUPS);
    if !is_file(&conf) {
        return no("homecloud-link: the tablet has no xochitl.conf", 4);
    }
    // a tablet that holds neither token is left as it is, its interface not restarted
    if !conf::paired(&fs::read(&conf).unwrap_or_default()) {
        say("homecloud-link unpaired already");
        return 0;
    }
    if let Err(r) = held.steady() {
        return r.report();
    }
    mkdir_p(&backups);
    if keep_copy(&conf, &backups).is_none() {
        return no(NOT_KEPT, 4);
    }
    prune(&backups);
    let stopped = match stop(&held) {
        Ok(s) => s,
        Err(c) => return c,
    };
    stopped.reset();
    if let Err(r) = held.go_on() {
        return r.report();
    }
    // every other line as it was, the file whole before it takes the old one's place; grep -Ev keeping no line
    // fails, and the file stays (a xochitl.conf of the two tokens only is never unpaired)
    let new = with(&conf, ".homecloud");
    let now = fs::read(&conf).unwrap_or_default();
    let mut changed = false;
    if cp_p(&conf, &new) {
        let out = conf::unpaired(&now);
        if fs::write(&new, out.as_deref().unwrap_or(b"")).is_ok() && out.is_some() {
            sync();
            changed = mv(&new, &conf);
            sync();
        }
    }
    if !changed {
        let _ = fs::remove_file(&new);
    }
    let up = stopped.start_ui();
    if !changed {
        return no(
            "homecloud-link: xochitl.conf could not be written, so it stays as it was",
            4,
        );
    }
    let line = format!(
        "homecloud-link unpaired {}{}",
        held.loaded().as_str(),
        crashed(up)
    );
    last(held, line)
}

fn stock(_: &[&str]) -> u8 {
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    if let Err(r) = held.steady() {
        return r.report();
    }
    let stopped = match stop(&held) {
        Ok(s) => s,
        Err(c) => return c,
    };
    stopped.reset();
    if let Err(r) = held.go_on() {
        return r.report();
    }
    stopped.start_stock();
    let state = if sys::ok("systemctl", &["is-active", "--quiet", "xochitl.service"]) {
        "running"
    } else {
        "down"
    };
    last(held, format!("homecloud-link stock {state}"))
}

fn hashtab_rebuild(_: &[&str]) -> u8 {
    tool_run(
        "hashtab-rebuild",
        "/home/root/xovi/rebuild_hashtable",
        900,
        50,
    )
}

fn xovi_debug(_: &[&str]) -> u8 {
    tool_run("xovi-debug", "/home/root/xovi/debug", 30, 200)
}

/// The last `n` lines of `bytes`, as `tail -n` gives them.
fn tail(bytes: &[u8], n: usize) -> &[u8] {
    let body = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    let mut seen = 0;
    for (i, &c) in body.iter().enumerate().rev() {
        if c == b'\n' {
            seen += 1;
            if seen == n {
                return &bytes[i + 1..];
            }
        }
    }
    bytes
}

/// A tool's exit code as the shell's `$?` gives it: 128 and the signal for one killed by a signal.
/// What BusyBox's shell writes for a command a signal ended (not INT or PIPE), while the command's redirection is still
/// in place, so into the command's own log: the signal's name from the C library, and " (core dumped)".
fn signal_line(s: std::process::ExitStatus) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::ExitStatusExt;
        let sig = s.signal()?;
        if sig == libc::SIGINT || sig == libc::SIGPIPE {
            return None;
        }
        // SAFETY: strsignal gives a pointer to a NUL-terminated string the C library keeps; it is read at once
        let name = unsafe { std::ffi::CStr::from_ptr(libc::strsignal(sig)) }.to_string_lossy().into_owned();
        Some(format!("{name}{}\n", if s.core_dumped() { " (core dumped)" } else { "" }))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = s;
        None
    }
}

fn exit_code(s: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0))
    }
    #[cfg(not(unix))]
    {
        s.code().unwrap_or(1)
    }
}

/// hashtab-rebuild and xovi-debug: xovi's tool run with the interface stopped, under the tablet's own `timeout`,
/// reading no input, its output kept in a file and the last lines of it passed through; then the interface starts
/// with the mods.
fn tool_run(action: &str, tool: &str, limit: u32, lines: usize) -> u8 {
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    let tool = sys::at(tool);
    if !executable(&tool) {
        let name = tool
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        return no(&format!("homecloud-link: the tablet has no {name}"), 6);
    }
    if let Err(r) = held.steady() {
        return r.report();
    }
    let stopped = match stop(&held) {
        Ok(s) => s,
        Err(c) => return c,
    };
    stopped.reset();
    if let Err(r) = held.go_on() {
        return r.report();
    }
    let home = sys::at("/home/root/.homecloud");
    let out = home.join(format!("{action}.log"));
    mkdir_p(&home);
    let code = match fs::File::create(&out) {
        Ok(f) => {
            let err = f
                .try_clone()
                .map(Stdio::from)
                .unwrap_or_else(|_| Stdio::null());
            Command::new("timeout")
                .arg(limit.to_string())
                .arg(&tool)
                .stdin(Stdio::null())
                .stdout(f)
                .stderr(err)
                .status()
                .map(|s| {
                    if let Some(l) = signal_line(s) {
                        let _ = fs::OpenOptions::new()
                            .append(true)
                            .open(&out)
                            .and_then(|mut f| std::io::Write::write_all(&mut f, l.as_bytes()));
                    }
                    exit_code(s)
                })
                .unwrap_or(127)
        }
        Err(_) => 1,
    };
    // a signal while the tool ran ends the run once it is done, its log left, the interface started on the way out
    if let Err(r) = held.go_on() {
        return r.report();
    }
    pass(tail(&fs::read(&out).unwrap_or_default(), lines));
    let _ = fs::remove_file(&out);
    let up = stopped.start_ui();
    let line = format!(
        "homecloud-link {action} code={code} {}{}",
        held.loaded().as_str(),
        crashed(up)
    );
    last(held, line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_of_each_action() {
        assert!(setting_words("General", "SleepTimeout"));
        assert!(!setting_words("General", "devicetoken") && !setting_words("WifiNetworks", "x"));
        assert!(!setting_words("General", "") && !setting_words("Gen-eral", "x"));
        assert!(copy_word("xochitl.conf.20260101T000000Z.000001"));
        assert!(copy_word("xochitl.conf.1T1Z.1"));
        assert!(!copy_word("xochitl.conf") && !copy_word("xochitl.conf.1T1Z"));
        assert!(!copy_word("xochitl.conf.aT1Z.1") && !copy_word("xochitl.conf.1T1Z.1/x"));
    }

    #[test]
    fn the_last_lines_as_tail_gives_them() {
        assert_eq!(tail(b"a\nb\nc\n", 2), b"b\nc\n");
        assert_eq!(tail(b"a\nb\nc", 2), b"b\nc");
        assert_eq!(tail(b"a\n", 5), b"a\n");
        assert_eq!(tail(b"", 5), b"");
    }

    #[test]
    fn without_the_lock_every_action_refuses_before_it_changes_anything() {
        // run by the test, not by the link's script: the lock is not the parent's, so nothing is touched
        assert_eq!(stock(&[]), safety::Refused::BUSY.code);
        assert_eq!(conf_set(&["General", "devicetoken"]), 2);
        assert_eq!(sleep_screen(&["picture"]), 2);
    }
}
