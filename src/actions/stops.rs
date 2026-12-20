//! Slice 6: the actions that stop the interface (`conf-set`, `conf-restore`, `sleep-screen`, `unpair`, `stock`,
//! `hashtab-rebuild`, `xovi-debug`), each through [`crate::safety::Held::stop_ui`].
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/stops/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.

use super::Action;

pub const ACTIONS: &[Action] = &[];
