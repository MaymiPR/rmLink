//! Slice 5: the writes that do not stop the interface (`files-put`, `files-mkdir`, `files-rename`,
//! `files-delete`, `client-file`, `client-remove`, `patch`, `code`, `installer`).
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/writes/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.

use super::Action;

pub const ACTIONS: &[Action] = &[];
