//! Slice 7: the tool installs (`rs-proxy`, `proxy`, `tripletap-file`, `tripletap`, `keepawake*`,
//! `tailscale-file`, `tailscale-setup`, `updates`, `tailnet-ssh`, `converter-remove`); system files through the
//! shared `persist` crate.
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/tools/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.

use super::Action;

pub const ACTIONS: &[Action] = &[];
