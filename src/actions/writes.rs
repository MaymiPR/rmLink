//! Slice 5: the writes that do not stop the interface (`files-put`, `files-mkdir`, `files-rename`, `files-delete`,
//! `client-file`, `client-remove`, `patch`, `code`, `installer`).
//!
//! Only this slice edits this file. Anything that touches the lock, the start notes, the crash guard's masks, the
//! trial folder or the stopped marker goes through [`crate::safety`], never code of its own: every write here calls
//! [`crate::safety::held`] first and does nothing else with the lock.
//! Each does what its arm in `tablet/link.sh` does,
//! with the same lines, exit codes and files on disk; `tests/harness-writes.sh` proves it against the script.
//!
//! Every path they write is checked as the script checks it, never more loosely: a file arrives whole (a size cap,
//! and its sha256 or its size checked before it is moved over the old one), and the Files tool writes only under
//! /home/root, judged on the real folder a path is in, never in the link's own folders or the tablet's.
//!
//! link.sh's quirks, kept on purpose (docs/INTERFACE.md lists them):
//! - `files-rename` splits the new name at spaces before it checks it, so a new name with a space is refused as
//!   "not a path the link takes".
//! - `patch`, `installer` and `client-file` print their line even when the last move fails (the script does not
//!   check it), and a move onto a folder moves the file into it.
//! - `client-remove` says "removed" whether or not there was anything to remove.

use super::Action;
use crate::facts;
use crate::safety::{self, Held};
use crate::sys;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};

/// How an action ends when it does not end well: the line for the server's log and the exit code.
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

type Done = Result<String, Stop>;

/// The two pinned releases of ddvk's rmfakecloud-proxy installer (v0.0.11: the Paper Pro family's, then reMarkable
/// 1 and 2's).
pub const INSTALLERS: [&str; 2] = [
    "837fef38dacebf196b0ff012b59c10440f3ff23a2270d7c70b4f01aa6a608535",
    "aefa10e7c9924f8157bac899bb92173f916f842b6b5e830303adce2204afb227",
];
const PATCHES: [&str; 2] = ["homecloud-3.29.qmd", "pairing-3.29.qmd"];
const CLIENT_FILES: [&str; 12] = [
    "rmobsidian/rmobsidian-3.29.qmd",
    "rmpaprika/rmpaprika-sidebar-3.29.qmd",
    "rmobsidian/config.qml",
    "rmpaprika/config.qml",
    "homecloud/config.qml",
    "rmpaprika/manifest.json",
    "rmpaprika/icon.png",
    "rmpaprika/resources.rcc",
    "rmpaprika/rmpaprika.qml",
    "rm-convert/rm-convert",
    "rm-convert/rm-convert.sh",
    "rm-convert/rm-convert-3.29.qmd",
];
const CLIENT_REMOVES: [&str; 3] = [
    "rmobsidian/archive-cloud.svg",
    "rmobsidian/archive-server.svg",
    "rmpaprika/appload",
];

pub const ACTIONS: &[Action] = &[
    Action {
        name: "files-put",
        words: (1, 2),
        run: |w| act("files-put", w),
    },
    Action {
        name: "files-mkdir",
        words: (0, 0),
        run: |w| act("files-mkdir", w),
    },
    Action {
        name: "files-rename",
        words: (0, 0),
        run: |w| act("files-rename", w),
    },
    Action {
        name: "files-delete",
        words: (0, 0),
        run: |w| act("files-delete", w),
    },
    Action {
        name: "client-file",
        words: (1, 2),
        run: |w| act("client-file", w),
    },
    Action {
        name: "client-remove",
        words: (1, 1),
        run: |w| act("client-remove", w),
    },
    Action {
        name: "patch",
        words: (1, 2),
        run: |w| act("patch", w),
    },
    Action {
        name: "code",
        words: (1, 1),
        run: |w| act("code", w),
    },
    Action {
        name: "installer",
        words: (1, 1),
        run: |w| act("installer", w),
    },
];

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
    match run(&held, action, words, &mut std::io::stdin().lock()) {
        Ok(line) => {
            crate::say(&line);
            0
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

/// A size word: digits only and at most 12 of them.
fn size_word(w: &str) -> bool {
    !w.is_empty() && w.len() <= 12 && w.bytes().all(|c| c.is_ascii_digit())
}

/// The script's checks of an action's words, in its order, before the lock, once `main` has counted them: a sum that
/// is a sum, and each action's exact form. `words` holds the words after the action.
pub fn check(action: &str, words: &[&str]) -> Result<(), Stop> {
    let arg = words.first().copied().unwrap_or("");
    let want = words.get(1).copied().unwrap_or("");
    if matches!(action, "patch" | "client-file")
        && !want.is_empty()
        && (want.len() != 64 || !sum_word(want))
    {
        return Err(stop(2, "homecloud-link: not a sha256"));
    }
    let ok = match action {
        "patch" => PATCHES.contains(&arg),
        "code" => arg.len() == 8 && arg.bytes().all(|c| c.is_ascii_lowercase()),
        "installer" => INSTALLERS.contains(&arg),
        "client-file" => CLIENT_FILES.contains(&arg),
        "client-remove" => CLIENT_REMOVES.contains(&arg),
        "files-put" => size_word(arg) && matches!(want, "" | "replace"),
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

/// Runs one of this slice's actions, its words checked. The input is the server's: a path on its first lines for the
/// Files tool, the file's bytes for the others.
pub fn run(held: &Held, action: &str, words: &[&str], input: &mut dyn BufRead) -> Done {
    let arg = words.first().copied().unwrap_or("");
    let want = words.get(1).copied().unwrap_or("");
    match action {
        "patch" => patch(held, arg, want, input),
        "code" => code(arg),
        "installer" => installer(held, arg, input),
        "client-file" => client_file(held, arg, want, input),
        "client-remove" => client_remove(arg),
        _ => files(held, action, arg, want, input),
    }
}

// --- the tablet's tools, as the script meets them

/// The text the C library gives an error, as BusyBox's tools print it after the colon.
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

/// `rm -f path`: gone or not there is the same; nothing is said, as with `rm -f` of a missing file.
fn rm_f(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// BusyBox's `mv src dest`: into `dest` when it is a folder (followed), else by a rename over it. A move that fails
/// says so as BusyBox does and gives false.
fn mv(src: &Path, dest: &Path) -> bool {
    let to = if dest.is_dir() {
        dest.join(src.file_name().unwrap_or_default())
    } else {
        dest.to_path_buf()
    };
    match std::fs::rename(src, &to) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("mv: can't rename '{}': {}", src.display(), errtext(&e));
            false
        }
    }
}

/// BusyBox's `mkdir -p path`: each missing folder in turn; the one that cannot be made is named.
fn mkdir_p(path: &Path) -> bool {
    let mut at = PathBuf::new();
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
                return false;
            }
        }
    }
    true
}

#[cfg(target_os = "linux")]
fn chmod(path: &Path, mode: u32) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).is_ok()
}
#[cfg(not(target_os = "linux"))]
fn chmod(_path: &Path, _mode: u32) -> bool {
    true
}

/// `[ -x path ]`: the running user may run it.
fn executable(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(c) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
            return false;
        };
        // SAFETY: access reads the NUL-terminated path and changes nothing
        unsafe { libc::access(c.as_ptr(), libc::X_OK) == 0 }
    }
    #[cfg(not(target_os = "linux"))]
    path.is_file()
}

fn sync() {
    #[cfg(target_os = "linux")]
    // SAFETY: sync has no arguments and no preconditions
    unsafe {
        libc::sync()
    };
}

/// `[ -e path ] || [ -L path ]`: there, as anything, a dangling link included.
fn there(path: &Path) -> bool {
    path.exists() || path.symlink_metadata().is_ok()
}

/// Up to `most` bytes of the input, as `dd bs=65536 count=most/65536 iflag=fullblock` reads them, into `to`, with a
/// safe point between blocks: `Ok(None)` when a signal of the trap came (the link dropped), what was read so far left
/// in `to`, as the script's `dd` leaves it before its trap runs.
fn copy_in(
    held: &Held,
    input: &mut dyn Read,
    to: &Path,
    most: u64,
) -> std::io::Result<Option<u64>> {
    let mut file = std::fs::File::create(to)?;
    let mut buf = vec![0u8; 65536];
    let mut n = 0u64;
    while n < most {
        if held.go_on().is_err() {
            file.flush()?;
            return Ok(None);
        }
        let want = (most - n).min(buf.len() as u64) as usize;
        let got = match input.read(&mut buf[..want]) {
            Ok(0) => break,
            Ok(k) => k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        file.write_all(&buf[..got])?;
        n += got as u64;
    }
    file.flush()?;
    if held.go_on().is_err() {
        return Ok(None);
    }
    Ok(Some(n))
}

fn sha256_of(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 65536];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// The script's `receive`: the input, at most `most` bytes, into `path.homecloud`, kept only when it is not empty
/// and its sha256 is `sum`; otherwise it is removed and the old file stays (exit 4).
fn receive(
    held: &Held,
    path: &Path,
    most: u64,
    sum: &str,
    input: &mut dyn Read,
) -> Result<PathBuf, Stop> {
    let part = with_suffix(path, ".homecloud");
    rm_f(&part);
    if let Ok(None) = copy_in(held, input, &part, most) {
        // the link dropped: the script's trap ends the run with 1 and leaves the part, which the next receive removes
        return Err(stop(1, ""));
    }
    let whole = std::fs::metadata(&part).is_ok_and(|m| m.len() > 0);
    if !whole || sha256_of(&part).as_deref() != Some(sum) {
        rm_f(&part);
        return Err(stop(
            4,
            format!(
                "homecloud-link: {} did not arrive whole; the old file stays",
                path.display()
            ),
        ));
    }
    Ok(part)
}

/// The trial's `keep_old`, before a file is replaced while a trial is open: the safety core's guard, which alone
/// writes the trial folder, given the path as the tablet names it.
fn keep_old(held: &Held, path: &Path) -> Result<(), Stop> {
    held.keep_old(&tablet(path))
        .map_err(|r| stop(r.code, r.line.to_string()))
}

/// The path as the tablet names it: without the harness's test folder in front.
fn tablet(path: &Path) -> String {
    let root = sys::at("");
    if root.as_os_str().is_empty() {
        return path.display().to_string();
    }
    match path.strip_prefix(&root) {
        Ok(rest) => format!("/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

// --- patch, code, installer, client-file, client-remove

const MIB: u64 = 1_048_576;

fn patch(held: &Held, arg: &str, want: &str, input: &mut dyn Read) -> Done {
    let xovi = sys::at("/home/root/xovi/exthome/qt-resource-rebuilder");
    if !xovi.is_dir() {
        return Err(stop(
            1,
            "homecloud-link: xovi with qt-resource-rebuilder is not installed",
        ));
    }
    let to = xovi.join(arg);
    let part = receive(held, &to, MIB, want, input)?;
    keep_old(held, &to)?;
    mv(&part, &to);
    Ok(format!("homecloud-link written {}", to.display()))
}

fn code(arg: &str) -> Done {
    let pair = sys::at("/home/root/.config/homecloud/pair-code");
    mkdir_p(pair.parent().unwrap_or(Path::new("/")));
    let wrote = {
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(target_os = "linux")]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        o.open(&pair)
            .and_then(|mut f| f.write_all(format!("{arg}\n").as_bytes()))
    };
    if wrote.is_err() || sys::read_value(&pair) != arg {
        return Err(stop(4, "homecloud-link: the pairing code was not written"));
    }
    Ok(format!("homecloud-link written {}", pair.display()))
}

fn installer(held: &Held, arg: &str, input: &mut dyn Read) -> Done {
    let dir = sys::at("/home/root/rmfakecloud");
    if executable(&dir.join("rmfakecloud-proxy")) && dir.join("proxy.yml").is_file() {
        return Err(stop(
            5,
            "homecloud-link: rmfakecloud-proxy-rs is on the tablet: the Go proxy does not replace it",
        ));
    }
    mkdir_p(&dir);
    let to = dir.join("install.sh");
    let part = receive(held, &to, 8 * MIB, arg, input)?;
    chmod(&part, 0o755);
    mv(&part, &to);
    Ok(format!("homecloud-link written {}", to.display()))
}

fn client_file(held: &Held, arg: &str, want: &str, input: &mut dyn Read) -> Done {
    let xovi = sys::at("/home/root/xovi/exthome/qt-resource-rebuilder");
    let appload = sys::at("/home/root/xovi/exthome/appload");
    let rest = arg.split_once('/').map_or("", |(_, r)| r);
    let to = match arg {
        "rmobsidian/rmobsidian-3.29.qmd" | "rmpaprika/rmpaprika-sidebar-3.29.qmd" => {
            xovi.join(rest)
        }
        "rmobsidian/config.qml" | "rmpaprika/config.qml" | "homecloud/config.qml" => {
            sys::at("/home/root/.config").join(arg)
        }
        "rmpaprika/manifest.json" | "rmpaprika/icon.png" | "rmpaprika/resources.rcc" => {
            appload.join(arg)
        }
        "rmpaprika/rmpaprika.qml" => sys::at("/home/root/.local/share").join(arg),
        "rm-convert/rm-convert" => sys::at("/home/root/rm-convert/rm-convert"),
        "rm-convert/rm-convert.sh" => sys::at("/home/root/xovi/scripts/post-start/rm-convert.sh"),
        "rm-convert/rm-convert-3.29.qmd" => xovi.join("rm-convert-3.29.qmd"),
        _ => return Err(stop(2, "homecloud-link: not a file of the integrations")),
    };
    let most = if arg == "rm-convert/rm-convert" {
        32 * MIB
    } else {
        MIB
    };
    if to.starts_with(&xovi) && !xovi.is_dir() {
        return Err(stop(
            1,
            "homecloud-link: xovi with qt-resource-rebuilder is not installed",
        ));
    }
    if to.starts_with(&appload) && !appload.is_dir() {
        return Err(stop(1, "homecloud-link: AppLoad is not installed"));
    }
    mkdir_p(to.parent().unwrap_or(Path::new("/")));
    let part = receive(held, &to, most, want, input)?;
    let config = arg.ends_with("/config.qml");
    if config {
        chmod(&part, 0o600);
    } else if arg.starts_with("rm-convert/rm-convert") && !arg.ends_with(".qmd") {
        chmod(&part, 0o755);
    }
    if !config {
        keep_old(held, &to)?;
    }
    mv(&part, &to);
    Ok(format!("homecloud-link written {}", to.display()))
}

fn client_remove(arg: &str) -> Done {
    match arg {
        "rmobsidian/archive-cloud.svg" | "rmobsidian/archive-server.svg" => {
            let p = sys::at("/home/root/.config").join(arg);
            if let Err(e) = std::fs::remove_file(&p) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    eprintln!("rm: can't remove '{}': {}", p.display(), errtext(&e));
                }
            }
        }
        "rmpaprika/appload" => {
            let app = sys::at("/home/root/xovi/exthome/appload/rmpaprika");
            if app.is_dir() {
                let backup = sys::at("/home/root/.homecloud/backup");
                mkdir_p(&backup);
                let kept = backup.join("appload-rmpaprika");
                let _ = std::fs::remove_dir_all(&kept).or_else(|_| std::fs::remove_file(&kept));
                mv(&app, &kept);
            }
        }
        _ => return Err(stop(2, "homecloud-link: not a file the link removes")),
    }
    Ok(format!("homecloud-link removed {arg}"))
}

// --- the Files tool

/// One line of the input as the shell's `IFS= read -r` reads it: None when the input ends before any byte.
fn read_line(input: &mut dyn BufRead) -> Option<Vec<u8>> {
    let mut line = Vec::new();
    match input.read_until(b'\n', &mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => {
            if line.last() == Some(&b'\n') {
                line.pop();
            }
            Some(line)
        }
    }
}

/// An absolute path without control characters or bytes past ASCII, without `.` or `..` parts or `//`, of at most
/// 1024 bytes.
fn plain(p: &[u8]) -> Option<&str> {
    let s = std::str::from_utf8(p).ok()?;
    let ok = s.starts_with('/')
        && !s.contains("/./")
        && !s.contains("/../")
        && !s.ends_with("/.")
        && !s.ends_with("/..")
        && !s.contains("//")
        && s.bytes().all(|c| (b' '..=b'~').contains(&c))
        && s.len() <= 1024;
    ok.then_some(s)
}

/// A path that may be written: plain; its folder, followed to where it really is, is /home/root or under it; and it
/// is neither the link's own (.ssh, .homecloud) nor one of the tablet's folders, nor the interface's settings.
fn writable(p: &str) -> bool {
    if plain(p.as_bytes()).is_none() {
        return false;
    }
    let (dir, name) = p.rsplit_once('/').unwrap_or(("", p));
    if name.is_empty() {
        return false;
    }
    let Some(w) = realpath(&format!("{dir}/")) else {
        return false;
    };
    let w = w.trim_end_matches('/');
    let s = format!("{w}/{name}/");
    let home = sys::at("/home/root").to_string_lossy().into_owned();
    let under = |rest: &str| format!("{home}/{rest}");
    if s.starts_with(&under(".ssh/")) || s.starts_with(&under(".homecloud/")) {
        return false;
    }
    let tablets = [
        ".local/",
        ".config/",
        ".local/share/",
        ".local/share/remarkable/",
        ".local/share/remarkable/xochitl/",
        ".config/remarkable/",
        ".config/remarkable/xochitl.conf/",
    ];
    if tablets.iter().any(|t| s == under(t)) {
        return false;
    }
    s.len() > home.len() + 1 && s.starts_with(&under(""))
}

/// BusyBox's `realpath`, which works as coreutils' does: every part followed to where it really is; a last part
/// that does not exist is kept as it is when the folder it would be in exists (a dangling link's target likewise).
fn realpath(p: &str) -> Option<String> {
    match std::fs::canonicalize(p) {
        Ok(r) => return Some(r.to_string_lossy().into_owned()),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return None,
        Err(_) => {}
    }
    if let Ok(target) = std::fs::read_link(p) {
        let t = target.to_string_lossy();
        if t.starts_with('/') {
            return realpath(&t);
        }
        let (dir, _) = p.rsplit_once('/')?;
        let base = realpath(if dir.is_empty() { "/" } else { dir })?;
        return realpath(&format!("{}/{t}", base.trim_end_matches('/')));
    }
    let stripped = p.trim_end_matches('/');
    let stripped = if stripped.is_empty() {
        &p[..1]
    } else {
        stripped
    };
    match stripped.rfind('/') {
        Some(0) => Some(stripped.to_string()),
        Some(k) => {
            let base = std::fs::canonicalize(&stripped[..k]).ok()?;
            Some(format!(
                "{}/{}",
                base.to_string_lossy().trim_end_matches('/'),
                &stripped[k + 1..]
            ))
        }
        None => None,
    }
}

fn files(held: &Held, action: &str, size: &str, want: &str, input: &mut dyn BufRead) -> Done {
    let one = read_line(input).ok_or_else(|| stop(2, "homecloud-link: no path"))?;
    let mut two = None;
    if action == "files-rename" {
        two = Some(read_line(input).ok_or_else(|| stop(2, "homecloud-link: no new name"))?);
    }
    // `for p in "$one" $two`: the new name unquoted, so split at spaces (no other blank can pass plain), each part
    // checked on its own
    let mut each: Vec<&[u8]> = vec![&one];
    if let Some(t) = &two {
        each.extend(t.split(|&c| c == b' ').filter(|w| !w.is_empty()));
    }
    if each.iter().any(|p| plain(p).is_none()) {
        return Err(stop(2, "homecloud-link: not a path the link takes"));
    }
    let one = String::from_utf8_lossy(&one).into_owned();
    let p1 = Path::new(&one);
    match action {
        "files-put" => {
            if !writable(&one) {
                return Err(stop(
                    2,
                    "homecloud-link: only files under /home/root are written",
                ));
            }
            if p1.is_dir() {
                return Err(stop(4, "homecloud-link: a folder has that name"));
            }
            if there(p1) && want != "replace" {
                return Err(stop(
                    7,
                    "homecloud-link: that name is taken: confirm to replace it",
                ));
            }
            let dir = &one[..one.rfind('/').unwrap_or(0)];
            stale_parts(Path::new(&format!("{dir}/")));
            let size: u64 = size.parse().unwrap_or(0);
            let room = facts::free_kb(Path::new(&format!("{dir}/")));
            match room.parse::<u64>() {
                Ok(r) if r >= size / 1024 + 16384 => {}
                _ => {
                    return Err(stop(
                        4,
                        "homecloud-link: there is not room for it on the tablet",
                    ))
                }
            }
            let part = PathBuf::from(format!("{dir}/.homecloud-upload.{}", std::process::id()));
            let got = copy_in(held, input, &part, (size / 65536 + 1) * 65536);
            let fail = |line: &str| {
                rm_f(&part);
                stop(4, line)
            };
            if let Ok(None) = got {
                // the link dropped: the script's trap removes the part and ends the run with 1, saying nothing
                rm_f(&part);
                return Err(stop(1, ""));
            }
            if got.is_err() && !part.exists() {
                return Err(fail("homecloud-link: the file could not be written"));
            }
            if std::fs::metadata(&part).map(|m| m.len()).ok() != Some(size) {
                return Err(fail("homecloud-link: the file did not arrive whole"));
            }
            if let Err(e) = std::fs::rename(&part, p1) {
                eprintln!("mv: can't rename '{}': {}", part.display(), errtext(&e));
                return Err(fail(""));
            }
            sync();
            let n = std::fs::symlink_metadata(p1).map(|m| m.len()).unwrap_or(0);
            Ok(format!("homecloud-link files-put {n}"))
        }
        "files-mkdir" => {
            if !writable(&one) {
                return Err(stop(
                    2,
                    "homecloud-link: only folders under /home/root are made",
                ));
            }
            if p1.exists() {
                return Err(stop(4, "homecloud-link: that name is taken"));
            }
            if let Err(e) = std::fs::create_dir(p1) {
                eprintln!("mkdir: can't create directory '{one}': {}", errtext(&e));
                return Err(stop(4, ""));
            }
            Ok("homecloud-link files-mkdir".into())
        }
        "files-rename" => {
            let two = String::from_utf8_lossy(two.as_deref().unwrap_or_default()).into_owned();
            if !writable(&one) || !writable(&two) {
                return Err(stop(
                    2,
                    "homecloud-link: only what is under /home/root is renamed",
                ));
            }
            if !there(p1) {
                return Err(stop(4, "homecloud-link: no such file"));
            }
            let p2 = Path::new(&two);
            if p2.exists() {
                return Err(stop(4, "homecloud-link: that name is taken"));
            }
            if !mv(p1, p2) {
                return Err(stop(4, ""));
            }
            Ok("homecloud-link files-rename".into())
        }
        _ => {
            if !writable(&one) {
                return Err(stop(
                    2,
                    "homecloud-link: only what is under /home/root is deleted",
                ));
            }
            let link = p1
                .symlink_metadata()
                .is_ok_and(|m| m.file_type().is_symlink());
            if link || p1.is_file() {
                if let Err(e) = std::fs::remove_file(p1) {
                    eprintln!("rm: can't remove '{one}': {}", errtext(&e));
                    return Err(stop(4, ""));
                }
            } else if p1.is_dir() {
                if std::fs::remove_dir(p1).is_err() {
                    return Err(stop(4, "homecloud-link: the folder is not empty"));
                }
            } else {
                return Err(stop(4, "homecloud-link: no such file"));
            }
            Ok("homecloud-link files-delete".into())
        }
    }
}

/// Parts an upload cut off left behind in `dir`: only one writer runs at a time, so any there is stale.
fn stale_parts(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name();
        if name.to_string_lossy().starts_with(".homecloud-upload.") && e.path().is_file() {
            rm_f(&e.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_as_the_script_checks_them() {
        let sum = "a".repeat(64);
        assert!(check("files-put", &["6"]).is_ok());
        assert!(check("files-put", &["6", "replace"]).is_ok());
        assert_eq!(check("files-put", &["6", "yes"]).unwrap_err().code, 2);
        assert_eq!(check("files-put", &["1000000000000"]).unwrap_err().code, 2);
        // how many words each takes is main's check, from the rows
        let words = |n: &str| ACTIONS.iter().find(|a| a.name == n).unwrap().words;
        assert_eq!(words("files-put"), (1, 2));
        assert_eq!(words("files-mkdir"), (0, 0));
        assert_eq!(words("code"), (1, 1));
        assert!(check("patch", &["homecloud-3.29.qmd", &sum]).is_ok());
        assert!(check("patch", &["homecloud-3.29.qmd"]).is_ok());
        assert_eq!(
            check("patch", &["homecloud-3.29.qmd", "abc"])
                .unwrap_err()
                .line,
            "homecloud-link: not a sha256"
        );
        assert_eq!(
            check("patch", &["other.qmd", &sum]).unwrap_err().line,
            "homecloud-link: patch takes other words"
        );
        assert!(check("code", &["abcdefgh"]).is_ok());
        assert!(check("code", &["abcdefgH"]).is_err() && check("code", &["abcdefg"]).is_err());
        assert!(check("installer", &[INSTALLERS[1]]).is_ok());
        assert!(check("installer", &[&sum]).is_err());
        assert!(check("client-remove", &["rmpaprika/appload"]).is_ok());
        assert!(check("client-file", &["rmpaprika/other", &sum]).is_err());
    }

    #[test]
    fn plain_paths() {
        assert!(plain(b"/home/root/a b").is_some());
        for bad in [
            &b"home/root/a"[..],
            b"/home/root/./a",
            b"/home/root/../a",
            b"/home/root/.",
            b"/home/root/..",
            b"/home//root",
            b"/home/root/a\tb",
            b"/home/root/caf\xc3\xa9",
            b"",
        ] {
            assert!(plain(bad).is_none(), "{bad:?}");
        }
        assert!(plain(format!("/{}", "a".repeat(1023)).as_bytes()).is_some());
        assert!(plain(format!("/{}", "a".repeat(1024)).as_bytes()).is_none());
    }

    #[test]
    fn a_line_as_read_reads_it() {
        let mut i: &[u8] = b"/a\n/b";
        assert_eq!(read_line(&mut i), Some(b"/a".to_vec()));
        assert_eq!(read_line(&mut i), Some(b"/b".to_vec()));
        assert_eq!(read_line(&mut i), None);
        let mut e: &[u8] = b"\n";
        assert_eq!(read_line(&mut e), Some(vec![]));
    }
}
