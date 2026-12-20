//! The tablet as the program meets it: its paths, its tools and its clock. A build with the `harness` feature reads
//! the paths under `RMLINK_TEST_ROOT` and the clock from `RMLINK_TEST_NOW`, so the harness can run it beside the
//! shell script on the same test folder; a release is never built with it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

// a release build is never a harness build: the profile the tablets get cannot be built with the feature
#[cfg(all(feature = "harness", not(debug_assertions)))]
compile_error!("the harness feature is for the test build only, never a release build");

/// Whether this is a harness build, which `self-test` says so that one is never installed.
pub const HARNESS: bool = cfg!(feature = "harness");

/// A path on the tablet (absolute), where this run reads it.
pub fn at(path: &str) -> PathBuf {
    if HARNESS {
        if let Some(root) = std::env::var_os("RMLINK_TEST_ROOT") {
            return Path::new(&root).join(path.trim_start_matches('/'));
        }
    }
    PathBuf::from(path)
}

/// The time in seconds since 1970, as `date +%s` says it.
pub fn now() -> i64 {
    if HARNESS {
        if let Some(t) = std::env::var("RMLINK_TEST_NOW")
            .ok()
            .and_then(|v| v.parse().ok())
        {
            return t;
        }
    }
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// A file's text as a shell's `$(cat file 2>/dev/null)` gives it: without its trailing line breaks, empty when it
/// cannot be read.
pub fn read_value(path: &Path) -> String {
    let text = std::fs::read(path).unwrap_or_default();
    let mut s = String::from_utf8_lossy(&text).into_owned();
    while s.ends_with('\n') {
        s.pop();
    }
    s
}

/// What a tool prints on its standard output, its errors left out, as the script's `2>/dev/null` does; empty when it
/// cannot be run.
pub fn run(tool: &str, args: &[&OsStr]) -> String {
    Command::new(tool)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// The program ends with the link's script that runs it: TERM when the script is gone, even when it was killed with
/// no trap of its own (SIGKILL, its session torn down). A script already gone before this call ends it at once.
pub fn end_with_parent() {
    #[cfg(target_os = "linux")]
    // SAFETY: prctl with PR_SET_PDEATHSIG takes a signal number and changes nothing but this process's own setting;
    // getppid and raise have no preconditions
    unsafe {
        let parent = libc::getppid();
        libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
        if libc::getppid() != parent {
            libc::raise(libc::SIGTERM);
        }
    }
}

// The helpers below are the ones two or more slices run tools and read paths with (slices 2 and 9 first); each is
// allowed to be unused until the first slice that calls it merges.

/// A path as the tablet names it: a harness build takes its test folder off the front again, so a path read back
/// from the file system (a link followed) is judged by its place on the tablet.
#[allow(dead_code)]
pub fn on_tablet(path: &Path) -> PathBuf {
    if HARNESS {
        if let Some(root) = std::env::var_os("RMLINK_TEST_ROOT") {
            if let Ok(rest) = path.strip_prefix(&root) {
                return Path::new("/").join(rest);
            }
        }
    }
    path.to_path_buf()
}

/// A program's standard output, byte for byte, and its exit code as the shell's `$?` gives it, its errors left out
/// as the script's `2>/dev/null` does: nothing and 127 when it is not there, 126 when it cannot be run, 128 and the
/// signal when one ended it.
#[allow(dead_code)]
pub fn output<S: AsRef<OsStr>>(program: &OsStr, args: &[S]) -> (Vec<u8>, i32) {
    match Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        Ok(o) => (o.stdout, code(o.status)),
        Err(e) => (Vec::new(), missing(&e)),
    }
}

/// [`output`] under `timeout SECONDS`, as the script runs a program that may hang; run plainly where the tablet has no
/// `timeout`.
#[allow(dead_code)]
pub fn output_within<S: AsRef<OsStr>>(seconds: u32, program: &OsStr, args: &[S]) -> (Vec<u8>, i32) {
    if which("timeout").is_none() {
        return output(program, args);
    }
    let secs = seconds.to_string();
    let mut all: Vec<&OsStr> = vec![OsStr::new(&secs), program];
    all.extend(args.iter().map(AsRef::as_ref));
    output(OsStr::new("timeout"), &all)
}

/// Where a called program's output and errors go: as the script's `>/dev/null 2>&1`, its `2>/dev/null`, or both to
/// the link as when the script redirects neither.
#[allow(dead_code)]
#[derive(Clone, Copy)]
pub enum To {
    Nowhere,
    Output,
    Both,
}

/// A program run with its output where `to` says, in the folder `dir` when given (the script's `cd DIR && ...`), and
/// its exit code as the shell's `$?` gives it (see [`output`]).
#[allow(dead_code)]
pub fn call<S: AsRef<OsStr>>(program: &OsStr, args: &[S], to: To, dir: Option<&Path>) -> i32 {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let (out, err) = match to {
        To::Nowhere => (Stdio::null(), Stdio::null()),
        To::Output => (Stdio::inherit(), Stdio::null()),
        To::Both => (Stdio::inherit(), Stdio::inherit()),
    };
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null()).stdout(out).stderr(err);
    if let Some(d) = dir {
        c.current_dir(d);
    }
    match c.status() {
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

/// Whether a file is there and may be run (a folder: entered), as the shell's `[ -x file ]` says for root.
#[allow(dead_code)]
pub fn executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.exists()
    }
}

/// Where the shell's `command -v NAME` finds a program on PATH, or None; in a harness build, only in the test
/// folder's `bin`, as [`tool`] runs it.
#[allow(dead_code)]
pub fn which(name: &str) -> Option<PathBuf> {
    let at = tool(name);
    if at.is_absolute() {
        return (at.is_file() && executable(&at)).then_some(at);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|d| !d.as_os_str().is_empty())
        .map(|d| d.join(name))
        .find(|p| p.is_file() && executable(p))
}

/// Where a tool the script calls by its name is run from: found on PATH, or in a harness build only in the test
/// folder's `bin`, so a stand-in is the only tool that can run there and a missing one fails as a missing tool does
/// (BusyBox's shell would run its own applet before any on PATH, and a runner's own tool must never run in a case).
#[allow(dead_code)]
pub fn tool(name: &str) -> PathBuf {
    if HARNESS {
        if let Some(root) = std::env::var_os("RMLINK_TEST_ROOT") {
            return Path::new(&root).join("bin").join(name);
        }
    }
    PathBuf::from(name)
}

/// A path from the bytes a file or a program gave.
#[allow(dead_code)]
pub fn path_of(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(OsStr::from_bytes(bytes))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
    }
}

/// Whether a tool ran and exited 0, its output left out (`>/dev/null 2>&1`), as a shell's `if tool ...` asks.
pub fn ok(tool: &str, args: &[&str]) -> bool {
    Command::new(tool)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Runs a tool with its standard output going where this program's goes and its errors left out (`2>/dev/null`),
/// as the script runs the tools whose output it does not redirect; whether it exited 0.
pub fn pass(tool: &str, args: &[&str], errors: bool) -> bool {
    Command::new(tool)
        .args(args)
        .stdin(Stdio::null())
        .stderr(if errors {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .status()
        .is_ok_and(|s| s.success())
}

/// The parent's process id: the link's script that runs this program.
pub fn parent() -> u32 {
    #[cfg(unix)]
    {
        std::os::unix::process::parent_id()
    }
    #[cfg(not(unix))]
    {
        0
    }
}

static CUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// HUP, INT, TERM and PIPE (the script's trap list) are noted instead of ending the program, so it stops at its next
/// safe point with its guards let go in order: [`cut`] says when one came.
pub fn note_signals() {
    #[cfg(target_os = "linux")]
    {
        extern "C" fn noted(_: libc::c_int) {
            CUT.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        for s in [libc::SIGHUP, libc::SIGINT, libc::SIGTERM, libc::SIGPIPE] {
            // SAFETY: the handler only stores to an atomic, which is async-signal-safe; sigaction with a zeroed,
            // then filled, struct is the documented way to install it
            unsafe {
                let mut a: libc::sigaction = std::mem::zeroed();
                a.sa_sigaction = noted as extern "C" fn(libc::c_int) as usize;
                a.sa_flags = libc::SA_RESTART;
                libc::sigemptyset(&mut a.sa_mask);
                libc::sigaction(s, &a, std::ptr::null_mut());
            }
        }
    }
}

/// Notes a cut as a signal would: a closed output while a guard is up.
pub fn set_cut() {
    CUT.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// `cp -p`: the file copied with its mode and times.
pub fn copy_keeping(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::copy(from, to)?;
    let meta = std::fs::metadata(from)?;
    if let Ok(t) = meta.modified() {
        std::fs::File::options()
            .write(true)
            .open(to)?
            .set_modified(t)?;
    }
    Ok(())
}

/// Whether one of the trap's signals came since [`note_signals`].
pub fn cut() -> bool {
    CUT.load(std::sync::atomic::Ordering::SeqCst)
}

/// One second, as the script's `sleep 1`; the harness's clock does not move, so its waits are not shortened.
pub fn sleep_1() {
    std::thread::sleep(std::time::Duration::from_secs(1));
}

/// A path with `suffix` added to its file name (`path.homecloud`).
#[allow(dead_code)]
pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// `rm -f path`: gone or not there is the same; nothing is said, as with `rm -f` of a missing file.
#[allow(dead_code)]
pub fn rm_f(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// A file's sha256 in hex, as `sha256sum` gives it; None when it cannot be read.
#[allow(dead_code)]
pub fn sha256_of(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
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

/// Up to `most` bytes of the input, as `dd bs=65536 count=most/65536 iflag=fullblock` reads them, into `to`, with a
/// safe point between blocks: `Ok(None)` when a signal of the trap came (the link dropped), what was read so far left
/// in `to`, as the script's `dd` leaves it before its trap runs.
#[allow(dead_code)]
pub fn copy_in(
    held: &crate::safety::Held,
    input: &mut dyn std::io::Read,
    to: &Path,
    most: u64,
) -> std::io::Result<Option<u64>> {
    use std::io::Write;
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

/// The script's `receive`: the input, at most `most` bytes, into `path.homecloud`, which it gives back when it is not
/// empty and its sha256 is `sum`; otherwise the part is removed, the old file stays, and it refuses with the script's
/// line and exit code 4. On a cut it refuses with [`crate::safety::Refused::CUT`] and leaves the part, as the
/// script's trap does (the next receive removes it).
#[allow(dead_code)]
pub fn receive(
    held: &crate::safety::Held,
    path: &Path,
    most: u64,
    sum: &str,
    input: &mut dyn std::io::Read,
) -> Result<PathBuf, crate::safety::Refused> {
    use crate::safety::Refused;
    let part = with_suffix(path, ".homecloud");
    rm_f(&part);
    if let Ok(None) = copy_in(held, input, &part, most) {
        return Err(Refused::CUT);
    }
    let whole = std::fs::metadata(&part).is_ok_and(|m| m.len() > 0);
    if !whole || sha256_of(&part).as_deref() != Some(sum) {
        rm_f(&part);
        return Err(Refused {
            line: std::borrow::Cow::Owned(format!(
                "homecloud-link: {} did not arrive whole; the old file stays",
                path.display()
            )),
            code: 4,
        });
    }
    Ok(part)
}

/// The text the C library gives an error, as BusyBox's tools print it after the colon.
pub fn errtext(e: &std::io::Error) -> String {
    #[cfg(target_os = "linux")]
    if let Some(n) = e.raw_os_error() {
        // SAFETY: strerror returns a pointer to a NUL-terminated string the C library owns, read at once
        return unsafe { std::ffi::CStr::from_ptr(libc::strerror(n)) }
            .to_string_lossy()
            .into_owned();
    }
    e.to_string()
}

/// BusyBox's `mv src dest`: into `dest` when it is a folder (followed), else by a rename over it. A move that fails
/// says so as BusyBox does and gives false.
pub fn mv(src: &Path, dest: &Path) -> bool {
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
pub fn mkdir_p(path: &Path) -> bool {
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
pub fn chmod(path: &Path, mode: u32) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).is_ok()
}
#[cfg(not(target_os = "linux"))]
pub fn chmod(_path: &Path, _mode: u32) -> bool {
    true
}

// --- the copies of xochitl.conf the script keeps in .homecloud/backup

/// The name of a new copy of xochitl.conf in `dir`: `xochitl.conf.<UTC time>.<n>`, n one past the highest number a
/// copy of the same second has, in six digits; the names sort in the order the copies were made.
#[allow(dead_code)]
pub fn copy_name(dir: &Path, stamp: &str) -> PathBuf {
    let prefix = format!("xochitl.conf.{stamp}.");
    let mut c: u64 = 0;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(rest) = name.strip_prefix(&prefix) else {
            continue;
        };
        // ${f##*.}: the part after the last dot
        let n = rest.rsplit('.').next().unwrap_or("");
        if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let n = n.trim_start_matches('0');
        let v = if n.is_empty() {
            0
        } else {
            n.parse().unwrap_or(u64::MAX)
        };
        c = c.max(v);
    }
    dir.join(format!("{prefix}{:06}", c + 1))
}

/// The copies to remove so that the five newest of `dir` stay: the files named `xochitl.conf.*`, oldest first by
/// name, as the shell's glob sorts them.
#[allow(dead_code)]
pub fn old_copies(dir: &Path) -> Vec<PathBuf> {
    let mut names: Vec<Vec<u8>> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().into_encoded_bytes())
        .filter(|n| n.starts_with(b"xochitl.conf."))
        .collect();
    names.sort();
    let files: Vec<PathBuf> = names
        .into_iter()
        // SAFETY: the bytes came from into_encoded_bytes of an OsString on this platform
        .map(|n| dir.join(unsafe { std::ffi::OsString::from_encoded_bytes_unchecked(n) }))
        .filter(|p| p.is_file())
        .collect();
    let extra = files.len().saturating_sub(5);
    files.into_iter().take(extra).collect()
}

/// The UTC time as `date -u +%Y%m%dT%H%M%SZ` writes it.
#[allow(dead_code)]
pub fn utc_stamp(t: i64) -> String {
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    // the civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// `prune_copies`: the five newest copies of xochitl.conf in `dir` stay, the older ones are removed.
#[allow(dead_code)]
pub fn prune_copies(dir: &Path) {
    for old in old_copies(dir) {
        rm_f(&old);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_copies_of_the_settings_are_named_in_order_and_five_stay() {
        assert_eq!(utc_stamp(0), "19700101T000000Z");
        assert_eq!(utc_stamp(1_800_000_000), "20270115T080000Z");
        let d = std::env::temp_dir().join(format!("rmlink-sys-copies-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let s = "20270115T080000Z";
        assert_eq!(copy_name(&d, s), d.join(format!("xochitl.conf.{s}.000001")));
        for n in 1..=7 {
            std::fs::write(copy_name(&d, s), n.to_string()).unwrap();
        }
        assert_eq!(copy_name(&d, s), d.join(format!("xochitl.conf.{s}.000008")));
        prune_copies(&d);
        let mut left: Vec<String> = std::fs::read_dir(&d)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left.len(), 5);
        assert!(left[0].ends_with(".000003"), "the oldest go: {left:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn mkdir_p_and_mv_do_as_busybox() {
        let d = std::env::temp_dir().join(format!("rmlink-sys-fs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert!(mkdir_p(&d.join("a/b")) && mkdir_p(&d.join("a/b")) && d.join("a/b").is_dir());
        std::fs::write(d.join("f"), "x").unwrap();
        assert!(!mkdir_p(&d.join("f/c")), "a file in the way");
        assert!(
            mv(&d.join("f"), &d.join("a")) && d.join("a/f").is_file(),
            "into a folder"
        );
        assert!(
            mv(&d.join("a/f"), &d.join("g")) && d.join("g").is_file(),
            "by a rename"
        );
        assert!(
            !mv(&d.join("g"), &d.join("no/where")),
            "a missing parent is never made"
        );
        assert!(!errtext(&std::io::Error::from_raw_os_error(2)).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_program_s_output_and_code_are_the_shell_s() {
        assert_eq!(
            output(OsStr::new("sh"), &["-c", "printf 'a\\0b'; exit 3"]),
            (b"a\0b".to_vec(), 3)
        );
        assert_eq!(output(OsStr::new("/nowhere/at-all"), &[] as &[&str]).1, 127);
        assert_eq!(
            output(OsStr::new("sh"), &["-c", "kill -TERM $$"]).1,
            128 + 15
        );
        assert_eq!(
            call(
                OsStr::new("sh"),
                &["-c", "exit 4"],
                To::Nowhere,
                Some(Path::new("/"))
            ),
            4
        );
        assert!(
            which("sh").is_some_and(|p| executable(&p)) && which("no-such-tool-here").is_none()
        );
        assert_eq!(path_of(b"/home/root/a b"), PathBuf::from("/home/root/a b"));
        assert_eq!(
            with_suffix(Path::new("/a/b.qmd"), ".homecloud"),
            PathBuf::from("/a/b.qmd.homecloud")
        );
    }
}
