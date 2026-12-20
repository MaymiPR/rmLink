//! Slice 3: data going out (`backup`, `backup-size`, `files-get`), byte for byte what `link.sh` sends.
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/data_out/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.

use super::Action;

pub const ACTIONS: &[Action] = &[];
