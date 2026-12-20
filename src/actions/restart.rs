//! Slice 4: `restart`, the first action that stops and starts the interface, through [`crate::safety`].
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/restart/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.

use super::Action;
use crate::safety;

pub const ACTIONS: &[Action] = &[Action {
    name: "restart",
    words: (0, 0),
    run: restart,
}];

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
