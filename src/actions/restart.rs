//! Slice 4: `restart`, the first action that stops and starts the interface, through [`crate::safety`].
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/restart/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.

use super::Action;
use crate::safety;

const RESTART: Action = Action {
    name: "restart",
    words: (0, 0),
    run: restart,
};

#[cfg(not(feature = "harness"))]
pub const ACTIONS: &[Action] = &[RESTART];

/// A harness build also has `harness-stopped-then <how>`: the interface stopped under the guard, then the program
/// ends by `say` to a closed output (`say`), a panic (`panic`) or SIGKILL (`kill`), so the harness sees what each
/// way out leaves. Never in a tablet's build.
#[cfg(feature = "harness")]
pub const ACTIONS: &[Action] = &[
    RESTART,
    Action {
        name: "harness-stopped-then",
        words: (1, 1),
        run: stopped_then,
    },
];

#[cfg(feature = "harness")]
fn stopped_then(words: &[&str]) -> u8 {
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    let stopped = match held.stop_ui() {
        Ok(s) => s,
        Err(r) => return r.report(),
    };
    match words[0] {
        "say" => {
            crate::say("homecloud-link said into a closed output");
            if let Err(r) = held.go_on() {
                return r.report();
            }
        }
        "panic" => panic!("a panic while the interface is stopped"),
        #[cfg(target_os = "linux")]
        "kill" => {
            // SAFETY: raise with a signal number has no preconditions
            unsafe { libc::raise(libc::SIGKILL) };
        }
        _ => {}
    }
    stopped.start();
    0
}

/// `restart`: the interface restarts, through xovi's start when xovi is there, so the mods load. A signal of the trap
/// that comes once the interface is started again ends the run with 1 after its line, as the script's does: its trap
/// waits for `$(loaded)`, and the line, to finish.
fn restart(_: &[&str]) -> u8 {
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    if let Err(r) = held.steady() {
        return r.report();
    }
    let started = match held.stop_ui() {
        Ok(stopped) => stopped.start(),
        Err(r) => return r.report(),
    };
    let line = format!(
        "homecloud-link restarted {}{}",
        held.loaded().as_str(),
        if started.crashed { " crashed" } else { "" }
    );
    let cut = held.go_on().is_err();
    // the masks are lifted before the line, as the script lifts them on its way out after it: the line is the last
    // thing said either way
    drop(held);
    crate::say(&line);
    u8::from(cut)
}
