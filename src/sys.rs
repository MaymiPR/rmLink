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

/// A path as the tablet names it: a harness build takes its test folder off the front again, so a path read back
/// from the file system (a link followed) is judged by its place on the tablet.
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

/// What a program prints on its standard output and whether it ended with exit code 0, its errors left out as the
/// script's `2>/dev/null` does; None when it cannot be run.
pub fn output(tool: &OsStr, args: &[&OsStr]) -> Option<(Vec<u8>, bool)> {
    Command::new(tool)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|o| (o.stdout, o.status.success()))
}

/// The same under `timeout SECONDS`, as the script runs a program that may hang; run plainly where the tablet has
/// no `timeout`.
pub fn output_within(seconds: &str, tool: &OsStr, args: &[&OsStr]) -> Option<(Vec<u8>, bool)> {
    let mut all: Vec<&OsStr> = vec![seconds.as_ref(), tool];
    all.extend_from_slice(args);
    output("timeout".as_ref(), &all).or_else(|| output(tool, args))
}

/// Runs a program with this program's own output and errors, as the script runs one whose output is the action's
/// (in the folder `dir` when given), and gives its exit code as the shell gives it.
pub fn through(tool: &OsStr, args: &[&OsStr], dir: Option<&Path>) -> u8 {
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let mut c = Command::new(tool);
    c.args(args).stdin(Stdio::null());
    if let Some(d) = dir {
        c.current_dir(d);
    }
    match c.status() {
        Ok(s) => code_of(s),
        Err(_) => {
            eprintln!("rmlink: {}: not found", tool.to_string_lossy());
            127
        }
    }
}

fn code_of(s: std::process::ExitStatus) -> u8 {
    if let Some(c) = s.code() {
        return c as u8;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = s.signal() {
            return (128 + sig) as u8;
        }
    }
    1
}

/// Whether the shell's `[ -x PATH ]` holds: the file is there and this process may run it.
pub fn executable(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(c) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
            return false;
        };
        // SAFETY: access only reads the NUL-terminated path it is given
        unsafe { libc::access(c.as_ptr(), libc::X_OK) == 0 }
    }
    #[cfg(not(target_os = "linux"))]
    {
        path.exists()
    }
}

/// Where the shell's `command -v NAME` finds a program on PATH, or None.
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|d| !d.as_os_str().is_empty())
        .map(|d| d.join(name))
        .find(|p| p.is_file() && executable(p))
}

/// A path from the bytes a file or a program gave.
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
