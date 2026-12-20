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

/// How a tool is run beside the plain case: the folder it runs in, a file for its output, and a work file a signal
/// removes before the program ends (the file the script's own clean-up removes).
#[derive(Default)]
pub struct With<'a> {
    pub dir: Option<&'a std::path::Path>,
    pub out: Option<std::fs::File>,
    pub part: Option<&'a std::path::Path>,
}

/// A tool that sends its bytes straight to the server, as the script runs it: the same standard input, output (or
/// `with.out`) and errors, so its bytes never pass through this program and none are held in memory. While it runs, a
/// HUP, INT or TERM ends it, waits until it has gone, removes `with.part` and ends this program with exit code 1;
/// the handlers there before are put back once it ended. Its exit code as `$?` says it; a tool ended by a closed
/// output (PIPE) gives 1, as the script's trap does.
pub fn stream(tool: &str, args: &[&OsStr], with: With<'_>) -> u8 {
    let mut cmd = Command::new(tool);
    cmd.args(args);
    if let Some(d) = with.dir {
        cmd.current_dir(d);
    }
    if let Some(f) = with.out {
        cmd.stdout(f);
    }
    let held = ending::hold(with.part);
    let code = match cmd.spawn() {
        Ok(mut c) => {
            ending::child(c.id());
            let status = c.wait();
            ending::child(0);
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

/// A HUP, INT or TERM while a tool streams: its signal handler ends the tool and waits for it, removes the work file
/// and ends this program with exit code 1, with calls safe in a handler (kill, waitpid, unlink, _exit). Before and
/// after a stream the handlers are what they were (the safety core's, which only note the signal).
mod ending {
    #[cfg(target_os = "linux")]
    use std::sync::atomic::{AtomicI32, AtomicPtr, Ordering};

    #[cfg(target_os = "linux")]
    static CHILD: AtomicI32 = AtomicI32::new(0);
    #[cfg(target_os = "linux")]
    static PART: AtomicPtr<libc::c_char> = AtomicPtr::new(std::ptr::null_mut());
    #[cfg(target_os = "linux")]
    const SIGNALS: [libc::c_int; 3] = [libc::SIGHUP, libc::SIGINT, libc::SIGTERM];

    #[cfg(target_os = "linux")]
    extern "C" fn on_signal(_: libc::c_int) {
        // SAFETY: kill, waitpid, unlink and _exit are async-signal-safe; the tool is this program's own child; PART
        // is null or a C string that is never freed
        unsafe {
            let pid = CHILD.load(Ordering::SeqCst);
            if pid > 0 {
                libc::kill(pid, libc::SIGTERM);
                // gone before this program is: whoever waits for it then finds no tool still writing
                libc::waitpid(pid, std::ptr::null_mut(), 0);
            }
            let p = PART.load(Ordering::SeqCst);
            if !p.is_null() {
                libc::unlink(p);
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

    pub fn hold(part: Option<&std::path::Path>) -> Held {
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::ffi::OsStrExt;
            if let Some(p) = part {
                if let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) {
                    // leaked on purpose: a handler may read it at any time, and one run makes one
                    PART.store(c.into_raw(), Ordering::SeqCst);
                }
            }
            // SAFETY: zeroed sigaction structs with a plain handler and an empty mask are valid; the previous ones are
            // kept to put back; sigprocmask only blocks the three signals for this thread until child() unblocks them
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
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = part;
            Held {}
        }
    }

    /// The tool's id (0 once it ended); the first call lets the held signals through.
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

    impl Drop for Held {
        fn drop(&mut self) {
            child(0);
            #[cfg(target_os = "linux")]
            {
                // the work file is the caller's again: it removes it itself
                PART.store(std::ptr::null_mut(), Ordering::SeqCst);
                // SAFETY: putting back the handlers sigaction gave in hold()
                unsafe {
                    for (i, s) in SIGNALS.into_iter().enumerate() {
                        libc::sigaction(s, &self.before[i], std::ptr::null_mut());
                    }
                }
            }
        }
    }
}
