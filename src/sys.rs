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

/// Where a tool the script calls by its name is run from: found on PATH, or in a harness build only in the test
/// folder's `bin`, so a stand-in is the only tool that can run there and a missing one fails as a missing tool does
/// (BusyBox's shell would run its own applet before any on PATH, and a runner's own tool must never run in a case).
pub fn tool(name: &str) -> PathBuf {
    if HARNESS {
        if let Some(root) = std::env::var_os("RMLINK_TEST_ROOT") {
            return Path::new(&root).join("bin").join(name);
        }
    }
    PathBuf::from(name)
}

/// Whether a file is there and may be run, as the shell's `[ -x file ]` says.
pub fn executable(path: &Path) -> bool {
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
pub fn exists_tool(name: &str) -> bool {
    let at = tool(name);
    if at.is_absolute() {
        return executable(&at);
    }
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| executable(&d.join(name))))
}

/// A program's standard output and exit code, its errors left out (`$(program 2>/dev/null)`); nothing and the
/// shell's code when it cannot be run.
pub fn output<S: AsRef<OsStr>>(program: &OsStr, args: &[S]) -> (String, i32) {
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
pub enum To {
    Nowhere,
    Output,
    Both,
}

/// A program run with its output where `to` says, and its exit code as the shell's `$?` gives it: 127 when it is not
/// there, 126 when it cannot be run, 128 and the signal when one ended it.
pub fn call<S: AsRef<OsStr>>(program: &OsStr, args: &[S], to: To) -> i32 {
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
pub fn read_raw(path: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned()
}

/// A command's output as the shell's `$(...)` gives it: without its trailing line breaks.
pub fn value(s: &str) -> String {
    s.trim_end_matches('\n').to_string()
}

/// The shell's `chmod`, its failure ignored as the script ignores it.
pub fn chmod(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
}
