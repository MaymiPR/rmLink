//! The tablet's own tools, run for slice 3 as the script runs them: their output read, or their bytes sent straight
//! to the server. Only `data_out` uses these.

use std::ffi::OsStr;
use std::process::{Command, Stdio};

/// What a tool prints on its standard output as bytes, its errors left out, and whether it ended with 0; nothing
/// and false when it cannot be run. As the script's `x=$(tool 2>/dev/null) || ...`.
pub fn run_status(tool: &str, args: &[&OsStr]) -> (Vec<u8>, bool) {
    Command::new(tool)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| (o.stdout, o.status.success()))
        .unwrap_or_default()
}

/// Bytes as a shell's `$(...)` keeps them: without their trailing line breaks.
pub fn trim_breaks(mut b: Vec<u8>) -> Vec<u8> {
    while b.last() == Some(&b'\n') {
        b.pop();
    }
    b
}

/// Whether a tool was ended by PIPE: its output was closed.
fn closed_output(status: std::process::ExitStatus) -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::ExitStatusExt;
        status.signal() == Some(libc::SIGPIPE)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = status;
        false
    }
}

/// The exit code of a tool as the script's `$?` gives it: its own code, or 128 and the signal that ended it.
pub fn code_of(status: std::process::ExitStatus) -> u8 {
    if let Some(c) = status.code() {
        return c as u8;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(s) = status.signal() {
            return (128 + s) as u8;
        }
    }
    1
}

/// A tool that sends its bytes straight to the server, as the script runs it: the same standard input, output and
/// errors, so its bytes never pass through this program and none are held in memory. While it runs, a HUP, INT or
/// TERM ends it and this program with exit code 1. Its exit code as `$?` says it.
pub fn stream(tool: &str, args: &[&OsStr]) -> u8 {
    let mut cmd = Command::new(tool);
    cmd.args(args);
    let held = ending::hold();
    let child = cmd.spawn();
    let code = match child {
        Ok(mut c) => {
            ending::child(c.id());
            let status = c.wait();
            ending::child(0);
            // a closed output ends the tool with PIPE; the script's trap then ends with 1, as this program does
            match status {
                Ok(s) if closed_output(s) => 1,
                Ok(s) => code_of(s),
                Err(_) => 1,
            }
        }
        // as the shell says a tool it cannot find, with its code
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("{tool}: not found");
            127
        }
        Err(e) => {
            eprintln!("{tool}: {e}");
            126
        }
    };
    drop(held);
    code
}

/// A HUP, INT or TERM while a tool streams: its signal handler ends the tool and this program with exit code 1, with
/// calls safe in a handler (kill, waitpid, _exit), the tool gone before this program ends. Outside a stream the signals
/// keep their default, which ends the program as before.
mod ending {
    #[cfg(target_os = "linux")]
    use std::sync::atomic::{AtomicI32, Ordering};

    #[cfg(target_os = "linux")]
    static CHILD: AtomicI32 = AtomicI32::new(0);

    #[cfg(target_os = "linux")]
    extern "C" fn on_signal(_: libc::c_int) {
        // SAFETY: kill, waitpid and _exit are async-signal-safe; the tool is this program's own child
        unsafe {
            let pid = CHILD.load(Ordering::SeqCst);
            if pid > 0 {
                libc::kill(pid, libc::SIGTERM);
                // gone before this program is: whoever waits for it then finds no tool still writing
                libc::waitpid(pid, std::ptr::null_mut(), 0);
            }
            libc::_exit(1);
        }
    }

    /// The handler is in place, with the signals held while the tool is started so that its id is known before one
    /// is handled; a tool started by std begins with no signal held and the default handlers.
    pub struct Held;

    pub fn hold() -> Held {
        #[cfg(target_os = "linux")]
        {
            // SAFETY: a zeroed sigaction with a plain handler and an empty mask is valid; sigprocmask only blocks the
            // three signals for this thread until child() unblocks them
            unsafe {
                let mut sa: libc::sigaction = std::mem::zeroed();
                sa.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
                libc::sigemptyset(&mut sa.sa_mask);
                let mut set: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut set);
                for s in [libc::SIGHUP, libc::SIGINT, libc::SIGTERM] {
                    libc::sigaction(s, &sa, std::ptr::null_mut());
                    libc::sigaddset(&mut set, s);
                }
                libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
            }
        }
        Held
    }

    /// The tool's id (0 once it ended); the first call lets the held signals through.
    pub fn child(pid: u32) {
        #[cfg(target_os = "linux")]
        // SAFETY: unblocking the three signals blocked in hold() on this thread
        unsafe {
            CHILD.store(pid as i32, Ordering::SeqCst);
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            for s in [libc::SIGHUP, libc::SIGINT, libc::SIGTERM] {
                libc::sigaddset(&mut set, s);
            }
            libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
        }
        #[cfg(not(target_os = "linux"))]
        let _ = pid;
    }

    impl Drop for Held {
        fn drop(&mut self) {
            child(0);
        }
    }
}
