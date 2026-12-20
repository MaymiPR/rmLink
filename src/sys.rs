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

/// Where a tool the script calls by its name is run from: found on PATH, or in a harness build only in the test
/// folder's `bin`, so a stand-in is the only tool that can run there (a missing one fails as a missing tool does).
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

/// Whether the shell finds a tool by its name, as `command -v name` does.
pub fn exists_tool(name: &str) -> bool {
    let at = tool(name);
    if at.is_absolute() {
        return executable(&at);
    }
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| executable(&d.join(name))))
}

/// What a tool prints on its standard output, its errors left out, as the script's `2>/dev/null` does; empty when it
/// cannot be run.
pub fn run(name: &str, args: &[&OsStr]) -> String {
    output(tool(name).as_os_str(), args).0
}

/// A program's standard output and exit code, its errors left out; nothing and 127 when it cannot be run.
pub fn output<S: AsRef<OsStr>>(program: &OsStr, args: &[S]) -> (String, i32) {
    end_if_ended();
    let got = match Command::new(program)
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
    };
    end_if_ended();
    got
}

/// Where a called program's output and errors go: as the script's `>/dev/null 2>&1`, its `2>/dev/null`, or both to the
/// link as when the script redirects neither.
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
    end_if_ended();
    let got = match Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .status()
    {
        Ok(s) => code(s),
        Err(e) => missing(&e),
    };
    end_if_ended();
    got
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

/// One line to the output. The server may have gone (a dropped link closes the output): then the run ends at once
/// with exit code 1 through `end`, as the script's trap on PIPE does, and writes nothing more.
pub fn say(line: &str) {
    say_raw(format!("{line}\n").as_bytes());
}

/// Bytes to the output as they are, a last line without its line break included; ended as `say` is.
pub fn say_raw(bytes: &[u8]) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    if out.write_all(bytes).and_then(|()| out.flush()).is_err() {
        drop(out);
        end();
    }
}

static ENDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What a run that is ended still owes the tablet, in the order of the script's `finish`: the crash guard lifted,
/// then the part of an upload removed.
struct Owed {
    unguard: Option<fn()>,
    part: Option<PathBuf>,
}

static OWED: std::sync::Mutex<Owed> = std::sync::Mutex::new(Owed {
    unguard: None,
    part: None,
});

fn owed() -> std::sync::MutexGuard<'static, Owed> {
    OWED.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(target_os = "linux")]
extern "C" fn on_signal(_: libc::c_int) {
    // only a flag: the run ends at its next step, as a shell runs its trap once the tool in front has ended
    ENDED.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// The script's `trap 'exit 1' HUP INT TERM PIPE` with `finish` on the way out: from here a signal ends the run with
/// exit code 1, once the tool it waits on has ended, after what it owes is done. A read of the input is cut short by
/// it (no restart), so an upload ends at once.
pub fn trap_ends() {
    #[cfg(target_os = "linux")]
    // SAFETY: the handler only stores to an atomic; sigaction is given a zeroed struct with its handler and an empty
    // mask, and no SA_RESTART, so a blocked read returns EINTR
    unsafe {
        let mut act: libc::sigaction = std::mem::zeroed();
        act.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        libc::sigemptyset(&mut act.sa_mask);
        for sig in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT, libc::SIGPIPE] {
            libc::sigaction(sig, &act, std::ptr::null_mut());
        }
    }
}

/// Whether a signal ended the run.
pub fn ended() -> bool {
    ENDED.load(std::sync::atomic::Ordering::SeqCst)
}

/// Ends the run with exit code 1 when a signal came, after what it owes.
pub fn end_if_ended() {
    if ended() {
        end();
    }
}

/// The way out of an ended run: the crash guard lifted, the upload's part removed, exit code 1.
pub fn end() -> ! {
    // what it owes is done once, by the tools it calls too
    ENDED.store(false, std::sync::atomic::Ordering::SeqCst);
    let (unguard, part) = {
        let mut o = owed();
        (o.unguard.take(), o.part.take())
    };
    if let Some(f) = unguard {
        f();
    }
    if let Some(p) = part {
        let _ = std::fs::remove_file(p);
    }
    std::process::exit(1)
}

/// The file an upload is writing, removed when the run is ended before it is handed on; None once it is handed on or
/// removed.
pub fn upload_part(path: Option<&Path>) {
    owed().part = path.map(Path::to_path_buf);
}

/// What lifts the crash guard when the run is ended while it holds; None once it is lifted or kept for a restart.
pub fn guarded(unguard: Option<fn()>) {
    owed().unguard = unguard;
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
