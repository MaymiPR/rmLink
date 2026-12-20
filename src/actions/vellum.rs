//! Slice 8: Vellum (`vellum-add`, `vellum-del`, `vellum-upgrade`, `vellum-reenable`, `vellum-install`,
//! `vellum-uninstall`); its unit runs `link.sh`, which runs this program.
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/vellum/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.

use super::Action;

pub const ACTIONS: &[Action] = &[];
