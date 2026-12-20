//! The safety core (slice 4, track E): the one module that reads or writes the files `link.sh` shares with this
//! program, byte for byte in the shell's format (the plan's "One format on disk"), and the guards every action that
//! stops the interface goes through. No other module writes the lock, the masks' owner, the start notes or the
//! stopped marker, or stops or starts `xochitl`: they call this. `crate::state` holds the parsing it shares with
//! `facts`, and belongs to it.
//!
//! What stays in `link.sh` for good, and is never done here: taking the lock and taking over a dead run's
//! (`take_lock`), the clean-up of a cut-off run (the trial, the swap journal, masks and an interface a dead run
//! left), Restore, and the agent's own install. The script takes the lock under its own name and runs this program
//! as its child; [`held`] checks that the lock names that script before anything is written. What this program
//! holds itself (the masks, the stopped marker) names this program, so the script lets it go after a kill
//! (`after_agent`) and only then.
//!
//! The order of every step is the script's, so a run cut off at any point leaves what a cut-off script leaves:
//!
//! | Shell (`tablet/link.sh`) | Here |
//! |---|---|
//! | `me`, `alive` | [`Id::me`], [`Id::of`], [`Id::alive`] |
//! | `take_lock` (by the script), then the hand-over | [`held`] |
//! | `recent`, `room` | [`Held::recent`], [`Held::room`] |
//! | `steady`, `failing` | [`Held::steady`] |
//! | `held`, `guard`, `unguard` | [`Held::stop_ui`]; let go when the [`Held`] is dropped |
//! | `stop_ui`, the marker `/run/homecloud-link.stopped` | [`Held::stop_ui`] |
//! | `start_ui` with `reset`, `started_ui` | [`Stopped::start`] |
//! | `finish`, for an interface left stopped | dropping a [`Stopped`] that was not started |
//! | `loaded`, `settle` | [`Held::loaded`], [`Held::settle`] |
//! | the trap on HUP, INT, TERM, PIPE | [`Held::go_on`] at each safe point |
//!
//! Not here: the Vellum unit's own rules (`worker`: no reset while it runs, `noted`), which slice 8 adds through
//! this module.

use crate::{state, sys};
use std::cell::Cell;
use std::fmt;

const LOCK: &str = "/run/homecloud-link.lock";
const OWNER: &str = "/run/homecloud-link.guard";
const STOPPED: &str = "/run/homecloud-link.stopped";
const BOOT_ID: &str = "/proc/sys/kernel/random/boot_id";
const ETC_UNITS: &str = "/etc/systemd/system";
const MODS: &str = "/home/root/xovi/start";
const UI: &str = "xochitl.service";
/// The units the interface's `OnFailure=` starts, which reboot the tablet, and the service `emergency.target`
/// requires.
const ONFAILURE: [&str; 3] = [
    "remarkable-fail.service",
    "emergency.target",
    "rm-emergency.service",
];
/// systemd's "Started" message.
const STARTED: &str = "MESSAGE_ID=39f53479d3a045ac8e11786248231fbf";

/// A guard said no: the line `link.sh` prints to standard error for the same case, and its exit code. The action
/// prints it with `eprintln!` (nothing when it is empty) and returns the code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub line: &'static str,
    pub code: u8,
}

impl Refused {
    /// Another action holds the tablet: the lock is not the script's that runs this program.
    pub const BUSY: Refused = Refused {
        line: "homecloud-link: another action runs on the tablet",
        code: 5,
    };
    /// `failing`.
    pub const FAILING: Refused = Refused {
        line: "homecloud-link: the interface is failing by itself",
        code: 3,
    };
    /// `guard`, when the masks cannot hold.
    pub const UNGUARDED: Refused = Refused {
        line: "homecloud-link: the tablet's reboot on a crash could not be held off, so nothing restarts",
        code: 1,
    };
    /// A signal of the trap came: the run ends with 1 and says nothing, as the script's `exit 1` does.
    pub const CUT: Refused = Refused { line: "", code: 1 };

    /// Says the line, if any, and gives the exit code.
    pub fn report(&self) -> u8 {
        if !self.line.is_empty() {
            eprintln!("{}", self.line);
        }
        self.code
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.line)
    }
}

/// A run, as the lock, the masks' owner and the stopped marker name it: process id, boot id, and the start time from
/// field 22 of `/proc/<pid>/stat`, three words on one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id(String);

impl Id {
    /// The run with this process id, as the script's `me` writes it: `pid boot start`, the start empty when the
    /// process is gone. The boot id is read where the script reads it (a test folder in the harness); the process's
    /// own file always from the real `/proc`, as the script's unquoted `/proc/$$/stat` is.
    pub fn of(pid: u32) -> Id {
        let boot = sys::read_value(&sys::at(BOOT_ID));
        Id(format!("{pid} {boot} {}", start_time(pid)))
    }

    /// This program (`me`).
    pub fn me() -> Id {
        Id::of(std::process::id())
    }

    /// Whether the run a file names still goes (`alive`): a process id, this boot, and the same start time.
    pub fn alive(text: &str) -> bool {
        let w: Vec<&str> = text.split_whitespace().collect();
        let boot = sys::read_value(&sys::at(BOOT_ID));
        match w.as_slice() {
            [pid, b, start, ..] => {
                *b == boot && pid.parse::<u32>().is_ok_and(|p| start_time(p) == *start)
            }
            _ => false,
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Field 22 of `/proc/<pid>/stat` (the 20th word after the command's closing parenthesis), as
/// `sed 's/.*) //' | cut -d' ' -f20` gives it; empty when there is none.
fn start_time(pid: u32) -> String {
    let stat = std::fs::read(format!("/proc/{pid}/stat")).unwrap_or_default();
    let stat = String::from_utf8_lossy(&stat);
    let line = stat.lines().next().unwrap_or("");
    let rest = match line.rfind(") ") {
        Some(i) => &line[i + 2..],
        None => line,
    };
    rest.split(' ').nth(19).unwrap_or("").to_string()
}

/// Proof that `/run/homecloud-link.lock` names the script that runs this program: only [`held`] makes one, and every
/// write that needs the lock takes it. The masks it puts up are lifted when it is dropped (`unguard`).
#[derive(Debug)]
pub struct Held {
    me: Id,
    guarded: Cell<bool>,
}

/// Checks that the script that runs this program took the lock and holds it now (the hand-over); refuses as a second
/// action is refused otherwise. An action that writes anything calls this first; a read-only action never does.
pub fn held() -> Result<Held, Refused> {
    sys::note_signals();
    let parent = Id::of(sys::parent());
    let lock = sys::read_value(&sys::at(LOCK));
    let words = parent.as_str().split(' ').filter(|w| !w.is_empty()).count();
    if words != 3 || lock != parent.as_str() {
        return Err(Refused::BUSY);
    }
    Ok(Held {
        me: Id::me(),
        guarded: Cell::new(false),
    })
}

impl Held {
    /// A safe point: Ok to go on, or [`Refused::CUT`] when a signal of the trap came. An action calls it between
    /// steps, never inside a rename or between a journal line and the step it names.
    pub fn go_on(&self) -> Result<(), Refused> {
        if sys::cut() {
            Err(Refused::CUT)
        } else {
            Ok(())
        }
    }

    /// The interface starts in the last 10 minutes (`recent`): the more of the link's own notes and the journal's
    /// starts of the interface's unit.
    pub fn recent(&self) -> usize {
        let ours = state::Starts::read(&sys::at(state::STARTS)).since(sys::now() - 600);
        let theirs = sys::run(
            "journalctl",
            &[
                "-q",
                "-o",
                "cat",
                STARTED,
                "UNIT=xochitl.service",
                "--since=-600s",
            ]
            .map(std::ffi::OsStr::new),
        )
        .bytes()
        .filter(|&b| b == b'\n')
        .count();
        ours.max(theirs)
    }

    /// Room for one more start: fewer than 3 in 10 minutes (`room`).
    pub fn room(&self) -> bool {
        self.recent() < 3
    }

    /// An interface that fails by itself (its unit failed, or systemd restarted it since its last start) is left
    /// alone (`steady`).
    pub fn steady(&self) -> Result<(), Refused> {
        if sys::ok("systemctl", &["is-failed", "--quiet", UI]) {
            return Err(Refused::FAILING);
        }
        let n = restarts();
        if !n.is_empty() && n != "0" {
            return Err(Refused::FAILING);
        }
        Ok(())
    }

    /// Stops the interface (`start_ui`'s first half): the crash reboot masked under this run's name (`guard`, once a
    /// run), then the stopped marker, then `xochitl` stopped. Refused, with nothing changed, when the masks cannot
    /// hold. The caller has checked [`Held::steady`] where the script's arm does.
    pub fn stop_ui(&self) -> Result<Stopped<'_>, Refused> {
        self.go_on()?;
        self.guard()?;
        self.go_on()?;
        // the marker before the stop: a run killed between the two leaves a marker of a dead run, and the next run
        // starts an interface that may be running already, which does no harm
        let _ = std::fs::write(sys::at(STOPPED), format!("{}\n", self.me.as_str()));
        sys::pass("systemctl", &["stop", UI], false);
        Ok(Stopped {
            held: self,
            started: false,
        })
    }

    fn guard(&self) -> Result<(), Refused> {
        if self.guarded.get() {
            return Ok(());
        }
        // the owner first: a run killed before it masks leaves an owner only, which the next run clears harmlessly
        let owner = sys::at(OWNER);
        let _ = std::fs::write(&owner, format!("{}\n", self.me.as_str()));
        let mut args = vec!["mask", "--runtime"];
        args.extend(ONFAILURE);
        if !masks_hold() || !sys::ok("systemctl", &args) {
            let _ = std::fs::remove_file(&owner);
            return Err(Refused::UNGUARDED);
        }
        self.guarded.set(true);
        Ok(())
    }

    /// Whether the running interface loaded xovi (`loaded`): waits up to 20 s for it, a signal of the trap or not, as
    /// the script's `$(loaded)` does.
    pub fn loaded(&self) -> Loaded {
        if !xovi() {
            return Loaded::None;
        }
        for _ in 0..20 {
            let pid = sys::run("pidof", &[std::ffi::OsStr::new("xochitl")]);
            let pid = pid.trim_end_matches('\n');
            if !pid.is_empty() {
                let maps = std::fs::read(sys::at(&format!("/proc/{pid}/maps"))).unwrap_or_default();
                if maps.windows(4).any(|w| w == b"xovi") {
                    return Loaded::Yes;
                }
            }
            sys::sleep_1();
        }
        Loaded::No
    }

    /// The interface runs (with the mods where xovi is there, unless `ui_only`) and keeps running for 15 s with no
    /// restart (`settle`).
    pub fn settle(&self, ui_only: bool) -> bool {
        if !ui_only && self.loaded() == Loaded::No {
            return false;
        }
        let n0 = restarts();
        for _ in 0..15 {
            sys::sleep_1();
            if sys::cut()
                || !sys::ok("systemctl", &["is-active", "--quiet", UI])
                || restarts() != n0
            {
                return false;
            }
        }
        true
    }
}

impl Drop for Held {
    /// `unguard`: the masks lifted and their owner removed, on every way out.
    fn drop(&mut self) {
        if self.guarded.get() {
            let mut args = vec!["unmask", "--runtime"];
            args.extend(ONFAILURE);
            sys::ok("systemctl", &args);
            let _ = std::fs::remove_file(sys::at(OWNER));
            self.guarded.set(false);
        }
    }
}

/// What [`Held::loaded`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loaded {
    Yes,
    No,
    None,
}

impl Loaded {
    pub fn as_str(self) -> &'static str {
        match self {
            Loaded::Yes => "yes",
            Loaded::No => "no",
            Loaded::None => "none",
        }
    }
}

/// The interface, stopped by this run. [`Stopped::start`] starts it again; dropped without that (an early return, a
/// signal at a safe point) it is started on the way out, as the script's `finish` does, so no path leaves it
/// stopped.
#[derive(Debug)]
pub struct Stopped<'a> {
    held: &'a Held,
    started: bool,
}

/// The interface started again: whether it had crashed on its way out (`crashed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Started {
    pub crashed: bool,
}

impl Stopped<'_> {
    /// Starts the interface again (`start_ui`'s second half): a crash on its way out noted, the start counter reset
    /// and the start noted (`reset`), then started through xovi's start, or plainly, and the marker removed
    /// (`started_ui`). The masks stay up until the [`Held`] goes.
    pub fn start(mut self) -> Started {
        let crashed = sys::ok("systemctl", &["is-failed", "--quiet", UI]);
        reset();
        if xovi() {
            sys::ok(&sys::at(MODS).to_string_lossy(), &[]);
        } else {
            sys::pass("systemctl", &["start", UI], true);
        }
        let _ = std::fs::remove_file(sys::at(STOPPED));
        self.started = true;
        let _ = self.held;
        Started { crashed }
    }
}

impl Drop for Stopped<'_> {
    /// `finish` for an interface this run stopped and did not start: the counter reset, then started.
    fn drop(&mut self) {
        if !self.started {
            reset();
            if xovi() {
                sys::ok(&sys::at(MODS).to_string_lossy(), &[]);
            } else {
                sys::ok("systemctl", &["start", UI]);
            }
            let _ = std::fs::remove_file(sys::at(STOPPED));
        }
    }
}

/// `reset`: the interface's failed state and start rate counter cleared, and the start noted, the notes replaced by
/// this one time (the counter starts again from it).
fn reset() {
    sys::pass("systemctl", &["reset-failed", UI], false);
    let _ = std::fs::write(sys::at(state::STARTS), format!("{}\n", sys::now()));
}

/// `systemctl show -p NRestarts --value` of the interface, its line break taken off.
fn restarts() -> String {
    sys::run(
        "systemctl",
        &["show", "-p", "NRestarts", "--value", UI].map(std::ffi::OsStr::new),
    )
    .trim_end_matches('\n')
    .to_string()
}

/// Whether the tablet has xovi, whose start loads the mods (`xovi`: an executable file).
fn xovi() -> bool {
    let p = sys::at(MODS);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(&p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        p.is_file()
    }
}

/// Whether a runtime mask holds (`held`): a unit of the list with its own file in /etc/systemd/system (not a link to
/// /dev/null) is held off only when it requires at least one unit, and every unit it requires is in the list and has
/// no file there.
fn masks_hold() -> bool {
    let dir = sys::at(ETC_UNITS);
    for u in ONFAILURE {
        let f = dir.join(u);
        if std::fs::symlink_metadata(&f).is_err() || !f.exists() {
            // `[ -e ]` follows a link: a dangling one is not there
            continue;
        }
        if std::fs::read_link(&f).is_ok_and(|t| t.as_os_str() == "/dev/null") {
            continue;
        }
        let text = std::fs::read(&f).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let req: Vec<&str> = text
            .lines()
            .filter_map(|l| l.trim_start_matches([' ', '\t']).strip_prefix("Requires="))
            .flat_map(|r| r.split(' '))
            .filter(|w| !w.is_empty())
            .collect();
        if req.is_empty() {
            return false;
        }
        for r in req {
            if !ONFAILURE.contains(&r) || dir.join(r).exists() {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_that_is_not_the_scripts_is_refused() {
        // the test runner's parent wrote no lock here
        assert_eq!(held().unwrap_err(), Refused::BUSY);
        assert_eq!(Refused::CUT.report(), 1);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_run_is_named_as_the_script_names_it() {
        let me = Id::me();
        let w: Vec<&str> = me.as_str().split(' ').collect();
        assert_eq!(w[0], std::process::id().to_string());
        assert!(!w[2].is_empty() && w[2].bytes().all(|c| c.is_ascii_digit()));
        assert!(Id::alive(me.as_str()));
        assert!(!Id::alive(&format!("{} {} 1", w[0], w[1])));
        assert!(!Id::alive("") && !Id::alive("1 2"));
    }
}
