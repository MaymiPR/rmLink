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
//! | `guard` alone, then `guarded=` before a reboot | [`Held::guard`], [`Held::keep_masks`] |
//! | `enough_power` | [`Held::enough_power`] |
//! | `keep_old` (a file kept while a trial is open) | [`Held::keep_old`] |
//! | stock's start, `start_ui` after an action's own work | [`Stopped::start_stock`], [`Stopped::start_ui`] |
//!
//! Every way out lets go of what this run holds:
//!
//! - a return, `?` or a signal of the trap at a safe point ([`Held::go_on`]): the destructors, in order;
//! - a closed output: [`crate::say`] does not end the program while a guard is up, it notes the cut instead, and the
//!   action ends at its next safe point through the destructors;
//! - a panic (the release profile aborts): a panic hook does the same clean-up before the abort ([`emergency`]);
//! - SIGKILL, or a signal the program cannot note: nothing here runs. The marker and the masks' owner name this
//!   program, and the script's `after_agent` (rmfakecloud-rs, from dispatcher 83) starts the interface, lifts the masks
//!   and removes both once this program is gone; a run of an older script clears them at its next action.
//!
//! The swap journal and the trial's put back stay wholly in the script: this program never writes the journal, and
//! the script finishes an open one before it hands over, so no interface this program starts can meet a document half
//! swapped. [`Held::keep_old`] only adds to an open trial's list, in the script's format.
//!
//! The Vellum unit (slice 8) is `link.sh --vellum-unit` in a transient unit, which takes the lock over from the run
//! that started it (`take_over`, in the script) and runs this program as its child; [`held_by_unit`] checks the
//! hand-over as [`held`] does and marks the run as the unit's. It then follows the script's `worker` rules:
//!
//! | Shell (`tablet/link.sh`, `worker` set) | Here |
//! |---|---|
//! | `reset` does nothing while the unit runs | every reset here, while [`unit`] |
//! | `noted` | [`Held::noted`] |
//! | `ui_on`: `room`, `noted`, then started (plainly or through xovi's start) | [`Held::unit_start`], [`Stopped::unit_start`] |
//! | `finish`: an interface it stopped started only with `room`, after `noted` | dropping a [`Stopped`] in the unit |
//! | `finish`: `systemctl stop homecloud-vellum-run.service && rm -f <step>.running` | dropping the [`Held`] in the unit, before `unguard` |
//! | the one reset at the end (`reset-failed`, the notes emptied) | [`Held::unit_reset`] |
//!
//! [`Held::room`] is for the Vellum unit, which counts starts before each one: no other action of the script refuses
//! on it, so no other action here calls it. The root partition made writable and read-only again (the shared `persist`
//! crate) comes with slice 7 as [`Held::system_write`].

use crate::{state, sys};
use std::borrow::Cow;
use std::cell::Cell;
use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

const LOCK: &str = "/run/homecloud-link.lock";
const OWNER: &str = "/run/homecloud-link.guard";
const STOPPED: &str = "/run/homecloud-link.stopped";
const BOOT_ID: &str = "/proc/sys/kernel/random/boot_id";
const ETC_UNITS: &str = "/etc/systemd/system";
const MODS: &str = "/home/root/xovi/start";
const STOCK: &str = "/home/root/xovi/stock";
const TRIAL: &str = "/home/root/.homecloud/trial";
const UI: &str = "xochitl.service";
/// The unit each run of Vellum gets, inside the Vellum unit, and the note that one runs.
const VUNIT_RUN: &str = "homecloud-vellum-run.service";
const VSTEP_RUNNING: &str = "/home/root/.homecloud/vellum/homecloud-vellum.step.running";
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
    pub line: Cow<'static, str>,
    pub code: u8,
}

impl Refused {
    /// Another action holds the tablet: the lock is not the script's that runs this program.
    pub const BUSY: Refused = Refused {
        line: Cow::Borrowed("homecloud-link: another action runs on the tablet"),
        code: 5,
    };
    /// `failing`.
    pub const FAILING: Refused = Refused {
        line: Cow::Borrowed("homecloud-link: the interface is failing by itself"),
        code: 3,
    };
    /// `guard`, when the masks cannot hold.
    pub const UNGUARDED: Refused = Refused {
        line: Cow::Borrowed("homecloud-link: the tablet's reboot on a crash could not be held off, so nothing restarts"),
        code: 1,
    };
    /// A signal of the trap came: the run ends with 1 and says nothing, as the script's `exit 1` does.
    pub const CUT: Refused = Refused {
        line: Cow::Borrowed(""),
        code: 1,
    };
    /// The stopped marker could not be written: nothing is stopped, as the clean-up after a kill needs it.
    pub const UNMARKED: Refused = Refused {
        line: Cow::Borrowed(
            "homecloud-link: the interface could not be marked as stopped, so nothing restarts",
        ),
        code: 1,
    };
    /// A guard a later slice brings, not in this build.
    pub const NOT_YET: Refused = Refused {
        line: Cow::Borrowed("rmlink: this guard is not in this build"),
        code: 1,
    };

    fn owned(line: String, code: u8) -> Refused {
        Refused {
            line: Cow::Owned(line),
            code,
        }
    }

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
        f.write_str(&self.line)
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
#[must_use = "dropping it lifts the masks at once"]
pub struct Held {
    me: Id,
    guarded: Cell<bool>,
}

/// Checks that the script that runs this program took the lock and holds it now (the hand-over); refuses as a second
/// action is refused otherwise. An action that writes anything calls this first; a read-only action never does.
pub fn held() -> Result<Held, Refused> {
    sys::note_signals();
    on_panic();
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

/// [`held`], for the Vellum unit: the script in the unit took the lock over from the run that started it and runs
/// this program; from here on the run follows the unit's rules (see the table above).
pub fn held_by_unit() -> Result<Held, Refused> {
    let h = held()?;
    UNIT.store(true, Ordering::SeqCst);
    Ok(h)
}

/// Whether this run is the Vellum unit's.
pub fn unit() -> bool {
    UNIT.load(Ordering::SeqCst)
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

    /// `reset` without a stop, as the script's arms call it while the interface runs (`proxy`, `rs-proxy`): the
    /// failed state and start counter cleared, the start noted.
    pub fn reset(&self) {
        reset();
    }

    /// The interface starts in the last 10 minutes (`recent`): the more of the link's own notes and the journal's
    /// starts of the interface's unit.
    pub fn recent(&self) -> usize {
        recent()
    }

    /// Room for one more start: fewer than 3 in 10 minutes (`room`).
    pub fn room(&self) -> bool {
        self.recent() < 3
    }

    /// One start of the interface noted (`noted`): a start the unit makes, or one systemd or a hook made while
    /// Vellum ran.
    pub fn noted(&self) {
        noted();
    }

    /// The unit's `ui_on` for an interface it did not stop: with room for one more start ([`Held::room`]), the start
    /// noted, then started plainly (`plain`, or no xovi) or through xovi's start. False, with nothing done, when there
    /// is no room; the caller says so.
    pub fn unit_start(&self, plain: bool) -> bool {
        if !self.room() {
            return false;
        }
        noted();
        start_unit_ui(plain);
        true
    }

    /// The unit's one reset, once its action is over and the interface runs: the failed state cleared and the notes
    /// emptied.
    pub fn unit_reset(&self) {
        // the unit's one reset at its end: no other action resets this way
        if !unit() {
            debug_assert!(false, "unit_reset outside the Vellum unit");
            return;
        }
        sys::pass("systemctl", &["reset-failed", UI], false);
        let _ = std::fs::write(sys::at(state::STARTS), "");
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
        if std::fs::write(sys::at(STOPPED), format!("{}\n", self.me.as_str())).is_err() {
            self.unguard();
            return Err(Refused::UNMARKED);
        }
        STOPPED_NOW.store(true, Ordering::SeqCst);
        sys::pass("systemctl", &["stop", UI], false);
        Ok(Stopped {
            held: self,
            started: false,
        })
    }

    /// The crash reboot masked under this run's name (`guard`), once a run: for an action that restarts the tablet
    /// itself (`os-reboot`) without stopping the interface first. [`Held::stop_ui`] does it too. Refused with the
    /// script's line, the owner removed and nothing masked, when the masks cannot hold.
    pub fn guard(&self) -> Result<(), Refused> {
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
        MASKED.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// `unguard`: the masks lifted and their owner removed.
    fn unguard(&self) {
        // after a panic's clean-up the masks are lifted already
        if self.guarded.replace(false) && MASKED.swap(false, Ordering::SeqCst) {
            unmask();
        }
    }

    /// The masks kept up past this program (`guarded=` before `systemctl reboot`): the tablet restarts with them, and
    /// a reboot empties /run. Only after the reboot was asked for.
    pub fn keep_masks(self) {
        self.guarded.set(false);
        MASKED.store(false, Ordering::SeqCst);
    }

    /// `enough_power`, for a write that must not lose power midway (an OS install, a restart into another slot): 50%
    /// on battery, or 20% while charging; refused with the script's lines (4) otherwise, and when the level is not
    /// read.
    pub fn enough_power(&self) -> Result<(), Refused> {
        let Some((pct, on)) = crate::facts::power(&sys::at("/sys/class/power_supply")) else {
            return Err(Refused::owned(
                "homecloud-link: the battery level could not be read, so this waits: plug in the charger and try again"
                    .into(),
                4,
            ));
        };
        let n: u64 = pct.parse().unwrap_or(0);
        if on && n < 20 {
            return Err(Refused::owned(
                format!("homecloud-link: Battery at {pct}% while charging. Wait until 20%."),
                4,
            ));
        }
        if !on && n < 50 {
            return Err(Refused::owned(
                format!(
                    "homecloud-link: Battery at {pct}%. Plug in the charger, or wait until 50%."
                ),
                4,
            ));
        }
        Ok(())
    }

    /// `keep_old`: while a trial is open, the file at `path` as it is now is kept (or noted as absent) before it is
    /// first replaced, in the trial's own format (`<n> <path>` or `- <path>` in its list, the copy named `<n>`).
    pub fn keep_old(&self, path: &str) -> Result<(), Refused> {
        let trial = sys::at(TRIAL);
        if !trial.join("open").is_file() {
            return Ok(());
        }
        let list = trial.join("list");
        let text = std::fs::read(&list).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        if text
            .lines()
            .any(|l| l.split_whitespace().nth(1) == Some(path))
        {
            return Ok(());
        }
        let file = sys::at(path);
        let line = if file.is_file() {
            let n = text.bytes().filter(|&b| b == b'\n').count();
            if sys::copy_keeping(&file, &trial.join(n.to_string())).is_err() {
                return Err(Refused::owned(
                    format!("homecloud-link: {path} could not be kept for putting back, so it was not replaced"),
                    4,
                ));
            }
            format!("{n} {path}\n")
        } else {
            format!("- {path}\n")
        };
        use std::io::Write;
        // the record is what puts the file back: without it the file is not replaced
        std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&list)
            .and_then(|mut f| f.write_all(line.as_bytes()))
            .map_err(|_| {
                Refused::owned(
                    format!("homecloud-link: {path} could not be kept for putting back, so it was not replaced"),
                    4,
                )
            })?;
        Ok(())
    }

    /// A system file written with the root partition writable in a private mount namespace, read-only again after:
    /// the shared `persist` crate, which slice 7 brings. Refuses until then.
    pub fn system_write<T>(&self, _write: impl FnOnce() -> T) -> Result<T, Refused> {
        Err(Refused::NOT_YET)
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
    /// `unguard`: the masks lifted and their owner removed, on every way out; in the unit, the run of Vellum stopped
    /// first, so nothing writes once the lock is let go.
    fn drop(&mut self) {
        stop_unit_run();
        self.unguard();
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
#[must_use = "dropping it starts the interface at once"]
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
    /// `reset` while the interface is stopped, before an action's own work: the failed state and start counter
    /// cleared, the start noted.
    pub fn reset(&self) {
        reset();
    }

    /// The unit's `ui_on` for an interface it stopped, then `started_ui`: with room, the start noted and the interface
    /// started (plainly when `plain`, or no xovi); without, it stays stopped, as the script leaves it, and the marker
    /// goes, as the script has none. Whether it was started.
    pub fn unit_start(mut self, plain: bool) -> bool {
        let on = self.held.unit_start(plain);
        self.started();
        on
    }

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
        self.started();
        Started { crashed }
    }

    /// The script's whole `start_ui` after an action's own work: the interface stopped again (under the same guard),
    /// then [`Stopped::start`].
    pub fn start_ui(self) -> Started {
        sys::pass("systemctl", &["stop", UI], false);
        self.start()
    }

    /// `stock`'s start: the interface without the mods, through xovi's own stock start where it is there (its output
    /// left out), else plainly; no crash check.
    pub fn start_stock(mut self) {
        let stock = sys::at(STOCK);
        if executable(&stock) {
            sys::ok(&stock.to_string_lossy(), &[]);
        } else {
            sys::pass("systemctl", &["start", UI], true);
        }
        self.started();
    }

    fn started(&mut self) {
        let _ = std::fs::remove_file(sys::at(STOPPED));
        STOPPED_NOW.store(false, Ordering::SeqCst);
        self.started = true;
        let _ = self.held;
    }
}

impl Drop for Stopped<'_> {
    /// `finish` for an interface this run stopped and did not start: the counter reset, then started.
    fn drop(&mut self) {
        // after a panic's clean-up the interface is started already
        if !self.started && STOPPED_NOW.load(Ordering::SeqCst) {
            start_left();
        }
    }
}

/// Whether a guard is up now (masks, or an interface stopped): [`crate::say`] then notes a closed output as a cut
/// instead of ending the program.
pub fn guarding() -> bool {
    MASKED.load(Ordering::SeqCst) || STOPPED_NOW.load(Ordering::SeqCst)
}

static MASKED: AtomicBool = AtomicBool::new(false);
static STOPPED_NOW: AtomicBool = AtomicBool::new(false);
static UNIT: AtomicBool = AtomicBool::new(false);

/// `recent`: the more of the link's own notes and the journal's starts of the interface's unit in the last 10
/// minutes.
fn recent() -> usize {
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

/// `noted`: one time in seconds added to the start notes.
fn noted() {
    use std::io::Write;
    let _ = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(sys::at(state::STARTS))
        .and_then(|mut f| writeln!(f, "{}", sys::now()));
}

/// The unit's `ui_on` start: plainly (`systemctl start`, its errors let through) when `plain` or without xovi, else
/// through xovi's start, its output left out.
fn start_unit_ui(plain: bool) {
    if plain || !xovi() {
        sys::pass("systemctl", &["start", UI], true);
    } else {
        sys::ok(&sys::at(MODS).to_string_lossy(), &[]);
    }
}

/// In the unit, `finish`'s `systemctl stop homecloud-vellum-run.service >/dev/null 2>&1 && rm -f <step>.running`: a
/// unit ended at its own limit stops Vellum's run first.
fn stop_unit_run() {
    if unit() && sys::ok("systemctl", &["stop", VUNIT_RUN]) {
        let _ = std::fs::remove_file(sys::at(VSTEP_RUNNING));
    }
}

/// What a panic leaves (the release profile aborts, and no destructor runs): an interface this run stopped is started,
/// the unit's run of Vellum stopped, then the masks lifted, as `finish` does.
pub fn emergency() {
    if STOPPED_NOW.swap(false, Ordering::SeqCst) {
        start_left();
    }
    stop_unit_run();
    if MASKED.swap(false, Ordering::SeqCst) {
        unmask();
    }
}

fn on_panic() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            emergency();
            before(info);
        }));
    });
}

/// `finish`'s start of an interface this run stopped and did not start: the counter reset, then started, output left
/// out; the marker removed. In the unit: started only with room for one more start, after `noted`.
fn start_left() {
    if unit() {
        // the script's own guard against a 4th start in 10 minutes: an interface left stopped by the unit is started
        // from the tablet's page, as the unit's message says
        if recent() < 3 {
            noted();
            if xovi() {
                sys::ok(&sys::at(MODS).to_string_lossy(), &[]);
            } else {
                sys::ok("systemctl", &["start", UI]);
            }
        }
        let _ = std::fs::remove_file(sys::at(STOPPED));
        STOPPED_NOW.store(false, Ordering::SeqCst);
        return;
    }
    reset();
    if xovi() {
        sys::ok(&sys::at(MODS).to_string_lossy(), &[]);
    } else {
        sys::ok("systemctl", &["start", UI]);
    }
    let _ = std::fs::remove_file(sys::at(STOPPED));
    STOPPED_NOW.store(false, Ordering::SeqCst);
}

fn unmask() {
    let mut args = vec!["unmask", "--runtime"];
    args.extend(ONFAILURE);
    sys::ok("systemctl", &args);
    let _ = std::fs::remove_file(sys::at(OWNER));
}

/// `reset`: the interface's failed state and start rate counter cleared, and the start noted, the notes replaced by
/// this one time (the counter starts again from it). Nothing while the Vellum unit runs: it counts its starts with
/// `noted` and resets once at its end ([`Held::unit_reset`]).
fn reset() {
    if unit() {
        return;
    }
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
    executable(&sys::at(MODS))
}

/// `[ -x ]`: a file with an execute bit.
fn executable(p: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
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
