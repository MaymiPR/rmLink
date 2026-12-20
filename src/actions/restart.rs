//! Slice 4: `restart`, the first action that stops and starts the interface, through [`crate::safety`].
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/restart/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.

use super::Action;
use crate::safety;

pub const ACTIONS: &[Action] = &[Action {
    name: "restart",
    run: restart,
}];

/// `restart`: the interface restarts, through xovi's start when xovi is there, so the mods load. Its words after the
/// name are not read, as the script's arm reads none.
fn restart(_: &[&str]) -> u8 {
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    let line = match restarted(&held) {
        Ok(line) => line,
        Err(r) => return r.report(),
    };
    // the masks are lifted before the line, as the script lifts them on its way out after it: the line is the last
    // thing said either way
    drop(held);
    crate::say(&line);
    0
}

fn restarted(held: &safety::Held) -> Result<String, safety::Refused> {
    held.steady()?;
    let started = held.stop_ui()?.start();
    held.go_on()?;
    let loaded = held.loaded();
    held.go_on()?;
    Ok(format!(
        "homecloud-link restarted {}{}",
        loaded.as_str(),
        if started.crashed { " crashed" } else { "" }
    ))
}
