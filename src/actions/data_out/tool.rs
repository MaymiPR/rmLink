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

/// Everything written so far goes to the disk, as the script's `sync`.
pub fn sync() {
    #[cfg(target_os = "linux")]
    // SAFETY: sync takes nothing and cannot fail
    unsafe {
        libc::sync();
    }
}

/// How a tool is run beside the plain case: the folder it runs in, a file for its output, and whether the action
/// holds the lock ([`crate::safety::held`] noted the trap's signals).
#[derive(Default)]
pub struct With<'a> {
    pub dir: Option<&'a std::path::Path>,
    pub out: Option<std::fs::File>,
    pub held: bool,
}

/// A tool that sends its bytes straight to the server, as the script runs it: the same standard input, output (or
/// `with.out`) and errors, so its bytes never pass through this program and none are held in memory. Its exit code
/// as `$?` says it; a tool ended by a closed output (PIPE) gives 1, as the script's trap does.
///
/// A HUP, INT or TERM while it runs ends it (TERM) and waits until it has gone. With the lock held the signal is the
/// safety core's note ([`crate::sys::cut`]): this gives 1 and the action stops at its next safe point, so every guard
/// is let go in order. Without it (an action that holds nothing) a handler of its own ends the program with 1, and
/// the handlers before are put back after the tool.
pub fn stream(tool: &str, args: &[&OsStr], with: With<'_>) -> u8 {
    let mut cmd = Command::new(tool);
    cmd.args(args);
    if let Some(d) = with.dir {
        cmd.current_dir(d);
    }
    if let Some(f) = with.out {
        cmd.stdout(f);
    }
    if with.held {
        return noted(tool, cmd);
    }
    let held = ending::hold();
    let code = match cmd.spawn() {
        Ok(mut c) => {
            ending::child(c.id());
            match ending::reap(&mut c) {
                Ok(s) if closed_output(s) => 1,
                Ok(s) => code_of(s),
                Err(_) => 1,
            }
        }
        Err(e) => not_run(tool, e),
    };
    drop(held);
    code
}

/// The tool under the lock: watched until it ends, and ended (TERM, then waited for) once the safety core noted a
/// signal. It is never reaped before it is ended, so the TERM cannot reach another process.
fn noted(tool: &str, mut cmd: Command) -> u8 {
    let mut c = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return not_run(tool, e),
    };
    loop {
        match c.try_wait() {
            Ok(Some(_)) if crate::sys::cut() => return 1,
            Ok(Some(s)) if closed_output(s) => return 1,
            Ok(Some(s)) => return code_of(s),
            Ok(None) => {}
            Err(_) => return 1,
        }
        if crate::sys::cut() {
            #[cfg(unix)]
            // SAFETY: the tool is this program's own child and not reaped yet (try_wait said it runs)
            unsafe {
                libc::kill(c.id() as libc::pid_t, libc::SIGTERM);
            }
            #[cfg(not(unix))]
            let _ = c.kill();
            let _ = c.wait();
            return 1;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// A tool that cannot be started, as the shell says it, with its code.
fn not_run(tool: &str, e: std::io::Error) -> u8 {
    if e.kind() == std::io::ErrorKind::NotFound {
        eprintln!("{tool}: not found");
        127
    } else {
        eprintln!("{tool}: {e}");
        126
    }
}

/// A HUP, INT or TERM while a tool streams for an action that holds nothing: its signal handler ends the tool, waits
/// for it and ends this program with exit code 1, with calls safe in a handler (kill, waitpid, _exit). Before and
/// after a stream the handlers are what they were.
mod ending {
    #[cfg(target_os = "linux")]
    use std::sync::atomic::{AtomicI32, Ordering};

    #[cfg(target_os = "linux")]
    static CHILD: AtomicI32 = AtomicI32::new(0);
    #[cfg(target_os = "linux")]
    const SIGNALS: [libc::c_int; 3] = [libc::SIGHUP, libc::SIGINT, libc::SIGTERM];

    #[cfg(target_os = "linux")]
    extern "C" fn on_signal(_: libc::c_int) {
        // SAFETY: kill, waitpid and _exit are async-signal-safe; the pid is this program's own child, not reaped yet
        // (reap() clears it first)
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

    /// The handler in place for one stream, with the signals held while the tool is started so that its id is known
    /// before one is handled (a tool started by std begins with no signal held and the default handlers); the
    /// handlers it replaced, to put back.
    pub struct Held {
        #[cfg(target_os = "linux")]
        before: [libc::sigaction; 3],
    }

    pub fn hold() -> Held {
        #[cfg(target_os = "linux")]
        // SAFETY: zeroed sigaction structs with a plain handler and an empty mask are valid; the previous ones are kept
        // to put back; pthread_sigmask only blocks the three signals for this thread until child() unblocks them
        unsafe {
            let mut before: [libc::sigaction; 3] = std::mem::zeroed();
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
            libc::sigemptyset(&mut sa.sa_mask);
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            for (i, s) in SIGNALS.into_iter().enumerate() {
                libc::sigaction(s, &sa, &mut before[i]);
                libc::sigaddset(&mut set, s);
            }
            libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
            Held { before }
        }
        #[cfg(not(target_os = "linux"))]
        Held {}
    }

    /// The tool's id; the held signals go through from here.
    pub fn child(pid: u32) {
        #[cfg(target_os = "linux")]
        // SAFETY: unblocking the three signals blocked in hold() on this thread
        unsafe {
            CHILD.store(pid as i32, Ordering::SeqCst);
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            for s in SIGNALS {
                libc::sigaddset(&mut set, s);
            }
            libc::pthread_sigmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
        }
        #[cfg(not(target_os = "linux"))]
        let _ = pid;
    }

    /// Waits until the tool has ended, then forgets its id, then reaps it: a signal in between finds no id, so the
    /// handler never sends TERM to a pid that is no longer the tool's.
    pub fn reap(c: &mut std::process::Child) -> std::io::Result<std::process::ExitStatus> {
        #[cfg(target_os = "linux")]
        // SAFETY: waitid with WNOWAIT only waits for the program's own child to end and leaves it to be reaped
        unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            while libc::waitid(
                libc::P_PID,
                c.id() as libc::id_t,
                &mut info,
                libc::WEXITED | libc::WNOWAIT,
            ) != 0
                && std::io::Error::last_os_error().raw_os_error() == Some(libc::EINTR)
            {}
            CHILD.store(0, Ordering::SeqCst);
        }
        c.wait()
    }

    impl Drop for Held {
        fn drop(&mut self) {
            #[cfg(target_os = "linux")]
            // SAFETY: putting back the handlers sigaction gave in hold()
            unsafe {
                CHILD.store(0, Ordering::SeqCst);
                for (i, s) in SIGNALS.into_iter().enumerate() {
                    libc::sigaction(s, &self.before[i], std::ptr::null_mut());
                }
            }
        }
    }
}
