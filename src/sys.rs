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
