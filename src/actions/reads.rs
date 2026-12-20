//! Slice 2: the read-only actions (`system`, `pieces`, `configs`, `clients`, `guard`, `steady`, `vellum-state`,
//! `vellum-log`, `os-state`, `files-list`, `replaced-list`, `conf-read`, `templates`, `program`, `installed`, `token`,
//! `tripletap-version` and the `state` forms of Keep awake, Tailscale and Tailnet SSH). They write nothing.
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/reads/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.

use super::Action;

pub const ACTIONS: &[Action] = &[];
