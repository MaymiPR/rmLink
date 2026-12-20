//! Slice 9: the OS actions (`os-check`, `os-install`, `os-done`, `os-switch`, `os-reboot`), with the battery guard.
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/os/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.

use super::Action;

pub const ACTIONS: &[Action] = &[];
