//! The safety core (slice 4, track E): the one module that reads or writes the files `link.sh` shares with this
//! program, byte for byte in the shell's format (the plan's "One format on disk"), and the guards every action that
//! stops the interface goes through. No other module writes the lock, the masks' owner, the start notes or the
//! stopped marker, or stops or starts `xochitl`: they call this. `crate::state` holds the parsing it shares with
//! `facts`, and belongs to it.
//!
//! What stays in `link.sh` for good, and is never done here: taking the lock and taking over a dead run's
//! (`take_lock`), the clean-up of a cut-off run (the trial, the swap journal, masks and an interface a dead run
//! left), Restore, and the agent's own install. By the time this program runs, `link.sh` holds the lock for it and
//! has written this program's identity into it; [`held`] checks that before anything is written.
//!
//! Until slice 4 merges every guard here refuses with [`Refused::NOT_YET`], so an action of slices 5 to 9 built on
//! them can be written and tested against the signatures, and does nothing on a tablet.
//!
//! | Shell (`tablet/link.sh`) | Here |
//! |---|---|
//! | `me`, `alive` | [`Id::me`], [`Id::alive`] |
//! | `held` | [`held`] |
//! | `recent`, `room` | [`Held::recent`], [`Held::room`] |
//! | `steady` | [`Held::steady`] |
//! | `guard`, `unguard` | inside [`Held::stop_ui`] and [`Stopped::start`] |
//! | `stop_ui`, `start_ui` (with `reset`), the marker `/run/homecloud-link.stopped` | [`Held::stop_ui`], [`Stopped::start`] |
//! | `settle` | [`Stopped::settle`] |

use std::fmt;

/// A guard said no: the line `link.sh` prints to standard error for the same case, and its exit code. The action
/// prints it with `eprintln!` and returns the code, and has changed nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub line: &'static str,
    pub code: u8,
}

impl Refused {
    /// The stubs' answer until slice 4 fills them in.
    pub const NOT_YET: Refused = Refused {
        line: "rmlink: the safety core is not in this build",
        code: 1,
    };
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.line)
    }
}

/// A run, as the lock, the masks' owner and the stopped marker name it: process id, boot id, and the start time from
/// field 22 of `/proc/<pid>/stat`, three words on one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id {
    pub pid: u32,
    pub boot: String,
    pub start: u64,
}

impl Id {
    /// This program's own identity (`me`).
    pub fn me() -> Result<Id, Refused> {
        Err(Refused::NOT_YET)
    }

    /// Whether the run named is still alive in this boot (`alive`).
    pub fn alive(&self) -> bool {
        true
    }
}

/// Proof that `/run/homecloud-link.lock` names this program: only [`held`] makes one, and every write that needs the
/// lock takes it. Never sent between threads, never kept past the action.
#[derive(Debug)]
pub struct Held {
    _me: Id,
}

/// Checks that `link.sh` handed this run the lock, as its `held` does; refuses with its line otherwise. An action that
/// writes anything calls this first; a read-only action never does.
pub fn held() -> Result<Held, Refused> {
    Err(Refused::NOT_YET)
}

impl Held {
    /// The interface starts the link caused in the last 10 minutes, from the start notes and the journal (`recent`).
    pub fn recent(&self) -> u32 {
        u32::MAX
    }

    /// Room for one more start: fewer than 3 in 10 minutes (`room`); refuses with the shell's line otherwise.
    pub fn room(&self) -> Result<(), Refused> {
        Err(Refused::NOT_YET)
    }

    /// The interface is not failing by itself (`steady`); one that is, is left alone.
    pub fn steady(&self) -> bool {
        false
    }

    /// Stops the interface: masks the crash reboot (owner file naming this run; refused when the masks cannot hold),
    /// writes the stopped marker, stops `xochitl`. Checks [`Held::room`] and [`Held::steady`] first.
    pub fn stop_ui(&self) -> Result<Stopped<'_>, Refused> {
        Err(Refused::NOT_YET)
    }
}

/// The interface is stopped by this run. [`Stopped::start`] or [`Stopped::settle`] starts it again; dropped without
/// either (an early return, TERM at a safe point) it is started on the way out, so no path leaves it stopped.
#[derive(Debug)]
pub struct Stopped<'a> {
    _held: &'a Held,
}

impl Stopped<'_> {
    /// Starts the interface again (`start_ui`): resets the failed state, notes the start, starts `xochitl`, lifts the
    /// masks and removes the marker, in the shell's order.
    pub fn start(self) -> Result<(), Refused> {
        Err(Refused::NOT_YET)
    }

    /// [`Stopped::start`], then judged good only after 15 s running with no restart (`settle`).
    pub fn settle(self) -> Result<(), Refused> {
        Err(Refused::NOT_YET)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn until_slice_4_every_guard_refuses() {
        assert_eq!(held().unwrap_err(), Refused::NOT_YET);
        assert_eq!(Id::me().unwrap_err(), Refused::NOT_YET);
    }
}
