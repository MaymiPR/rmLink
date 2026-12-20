//! Slice 8: Vellum (`vellum-add`, `vellum-del`, `vellum-upgrade`, `vellum-reenable`, `vellum-install`,
//! `vellum-uninstall`); its unit runs `link.sh`, which runs this program.
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/vellum/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.
//!
//! Each action is `tablet/link.sh`'s arm, step for step, in two halves as the script has them:
//!
//! - **the run the link starts** ([`outer`]): the words checked in their exact form, the unit's files moved once
//!   out of Vellum's folder (`vmoved`), Vellum there (or, for an install, not there), the interface steady, no other
//!   Vellum unit running, room for two starts, the installer received whole, then the whole action handed to a
//!   transient unit, `homecloud-vellum`, which runs the link's script, and the unit's log passed on;
//! - **the unit** ([`unit`]): the rest, under the guard and the lock the unit takes over, so a dropped link stops
//!   none of it. The link's script runs in the unit (`link.sh --vellum-unit`), takes the lock over from the run that
//!   started it, and runs this program with `HOMECLOUD_UNIT=vellum`; the safety core then follows the unit's rules
//!   ([`safety::held_by_unit`]): no reset while it runs, each start counted before it is made, one reset at the end.
//!
//! Kept as the script has them: the unit's own lines go to its log (its standard output), so `vellum-reenable` reads
//! the status from the log's last line; `HOME=/home/root` for the installer is the real path, also in the harness,
//! where the script's rewriting leaves it alone; a run of Vellum that leaves no step file was ended at its limit, and
//! its code is 1.
//!
//! The guards it keeps, with the script's values: each run of Vellum in a unit of its own with `RuntimeMaxSec=600`
//! and `MemoryMax=256M`, the whole unit with `RuntimeMaxSec=7200`; the installer only with the pinned sha256 and at
//! most 64 KiB; the unit's files in the link's own folder, never in Vellum's (Vellum's uninstall deletes its folder);
//! at most 3 starts of the interface in 10 minutes, counted before each one.

use super::Action;
use crate::safety::{self, Held, Refused};
use crate::{say, state, sys};
use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const ACTIONS: &[Action] = &[
    Action {
        name: "vellum-add",
        words: (1, 2),
        run: |w| run("vellum-add", w),
    },
    Action {
        name: "vellum-del",
        words: (1, 1),
        run: |w| run("vellum-del", w),
    },
    Action {
        name: "vellum-upgrade",
        words: (1, 2),
        run: |w| run("vellum-upgrade", w),
    },
    Action {
        name: "vellum-reenable",
        words: (0, 0),
        run: |w| run("vellum-reenable", w),
    },
    Action {
        name: "vellum-uninstall",
        words: (1, 1),
        run: |w| run("vellum-uninstall", w),
    },
    Action {
        name: "vellum-install",
        words: (1, 1),
        run: |w| run("vellum-install", w),
    },
];

/// Vellum's own folder: its program, its apk database and its world.
const VELLUM: &str = "/home/root/.vellum";
/// The link's own folder for the unit's files (from dispatcher 78).
const VSTATE: &str = "/home/root/.homecloud/vellum";
/// The unit that carries the whole action, and (with `-run`) the one each run of Vellum gets.
const VUNIT: &str = "homecloud-vellum";
/// The link's script, which the unit runs.
const LINK: &str = "/home/root/.homecloud/link.sh";
/// The only release of Vellum's installer (vellum-cli's bootstrap.sh) the link runs.
const VBOOT_SUM: &str = "ae062f89dad4e3d5e6e44c1314293d966013a0d75a875e689503a5d005a61b53";
/// The whole unit's time limit in seconds.
const VTOTAL: u32 = 7200;
/// Each run of Vellum's time and memory limits.
const VTIME: u32 = 600;
const VMEM: &str = "256M";
const UI: &str = "xochitl.service";
/// The unit's files, moved once from Vellum's own folder, where dispatchers up to 77 kept them (`vmoved`).
const MOVED: [&str; 5] = [
    "homecloud-vellum.log",
    "homecloud-vellum.code",
    "homecloud-before.state",
    "homecloud-before.world",
    "homecloud-before.installed",
];

fn vstate(name: &str) -> PathBuf {
    sys::at(VSTATE).join(name)
}

/// A line to standard error and the exit code, as the arm's `echo ... >&2; exit n`.
fn no(line: &str, code: u8) -> u8 {
    eprintln!("{line}");
    code
}

fn run(action: &str, words: &[&str]) -> u8 {
    let arg = words.first().copied().unwrap_or("");
    let want = words.get(1).copied().unwrap_or("");
    if let Err(code) = check(action, arg, want) {
        return code;
    }
    if std::env::var_os("HOMECLOUD_UNIT").is_some_and(|v| v == "vellum") {
        unit(action, arg, want)
    } else {
        outer(action, arg, want)
    }
}

/// The words in their exact form, as the script checks them before the lock: first its checks of the actions from
/// dispatcher 59, then each action's own (`nope`).
fn check(action: &str, arg: &str, want: &str) -> Result<(), u8> {
    match action {
        "vellum-uninstall" if !matches!(arg, "keep" | "all") => {
            return Err(no("homecloud-link: vellum-uninstall takes keep or all", 2));
        }
        "vellum-install" if arg != VBOOT_SUM => {
            return Err(no(
                "homecloud-link: not the pinned release of Vellum's installer",
                2,
            ));
        }
        "vellum-add" | "vellum-del" | "vellum-upgrade"
            if arg == "all" && (action != "vellum-upgrade" || !want.is_empty()) =>
        {
            return Err(no(
                "homecloud-link: all is for vellum-upgrade only, with no version",
                2,
            ));
        }
        _ => {}
    }
    let nope = || no(&format!("homecloud-link: {action} takes other words"), 2);
    let name_char = |c: u8| c.is_ascii_alphanumeric() || b"._+-".contains(&c);
    match action {
        "vellum-add" | "vellum-upgrade" => {
            if !arg.bytes().all(name_char)
                || !want.bytes().all(name_char)
                || arg.len() > 64
                || want.len() > 64
            {
                return Err(nope());
            }
        }
        "vellum-del" => {
            // one name, or up to 16 joined by commas: no empty one, each starting with a letter or digit (never read
            // as an option), each of at most 64 characters, all not among them
            let names: Vec<&str> = arg.split(',').collect();
            if arg.is_empty()
                || names.iter().any(|n| n.is_empty())
                || names
                    .iter()
                    .any(|n| !n.as_bytes()[0].is_ascii_alphanumeric())
                || !arg.bytes().all(|c| name_char(c) || c == b',')
                || !want.is_empty()
                || names.len() > 16
                || names.iter().any(|n| n.len() > 64 || *n == "all")
            {
                return Err(nope());
            }
        }
        _ => {}
    }
    Ok(())
}

/// The run the link starts: everything up to the unit, then the unit's log passed on.
fn outer(action: &str, arg: &str, want: &str) -> u8 {
    let held = match safety::held() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    vmoved();
    if let Err(code) = there(action) {
        return code;
    }
    if let Err(r) = held.steady() {
        return r.report();
    }
    // a run a dropped link left going is still Vellum's
    if active(&format!("{VUNIT}.service")) || active(&format!("{VUNIT}-run.service")) {
        return no("homecloud-link: another Vellum action runs", 5);
    }
    // an action may start the interface twice (after Vellum, and after taking it back), and one start stays for a
    // crash restart; without a journal to read, the link's own notes count alone, and it says so
    if !sys::ok("journalctl", &["-q", "-n", "0"]) {
        eprintln!("homecloud-link: the journal cannot be read; the interface's starts are counted from the link's notes alone");
    }
    if held.recent() >= 2 {
        eprintln!(
            "homecloud-link: the interface was started {} times in the last 10 minutes; try again later",
            held.recent()
        );
        say(&starts_line(&held));
        return 4;
    }
    mkdir_p(&sys::at(VSTATE));
    // the installer arrives whole and pinned before anything runs; the unit gets no input of its own
    if action == "vellum-install" {
        let boot = vstate("vellum-bootstrap.sh");
        if let Err(code) = receive(&boot, 65536, VBOOT_SUM, &mut std::io::stdin().lock()) {
            return code;
        }
        mv_f(&with_suffix(&boot, ".homecloud"), &boot);
    }
    let log = vstate("homecloud-vellum.log");
    if let Err(e) = fs::File::create(&log) {
        eprintln!("sh: can't create {}: {}", log.display(), busybox_why(&e));
    }
    let _ = fs::remove_file(vstate("homecloud-vellum.code"));
    // the whole action in its own unit, the link's script in it, which takes the lock over from the script that runs
    // this program: this run only waits for it and passes on what it said
    let parent = safety::Id::of(sys::parent());
    let unit = format!("--unit={VUNIT}");
    let out = format!("StandardOutput=append:{}", log.display());
    let err = format!("StandardError=append:{}", log.display());
    let total = format!("RuntimeMaxSec={VTOTAL}");
    let command = format!("--setenv=SSH_ORIGINAL_COMMAND={action} {arg} {want}");
    let from = format!("--setenv=HOMECLOUD_PARENT={}", parent.as_str());
    let _ = Command::new("systemd-run")
        .args([
            unit.as_str(),
            "--collect",
            "--wait",
            "--quiet",
            "-p",
            "StandardInput=null",
            "-p",
            &out,
            "-p",
            &err,
            "-p",
            &total,
            "--setenv=PATH=/usr/sbin:/usr/bin:/sbin:/bin",
            &command,
            &from,
            "/bin/sh",
        ])
        .arg(sys::at(LINK))
        .arg("--vellum-unit")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let said = fs::read(&log).unwrap_or_default();
    pass(&said);
    if !said
        .split(|&b| b == b'\n')
        .any(|l| l.starts_with(b"homecloud-link vellum "))
    {
        return no(
            "homecloud-link: the Vellum unit ended without saying how",
            4,
        );
    }
    0
}

/// The unit's half: from here on this is the unit, which holds the lock and the guard until it ends, whatever becomes
/// of the link. Its last line says the code, the interface after it and whether it was taken back.
fn unit(action: &str, arg: &str, want: &str) -> u8 {
    let held = match safety::held_by_unit() {
        Ok(h) => h,
        Err(r) => return r.report(),
    };
    vmoved();
    if let Err(code) = there(action) {
        return code;
    }
    if let Err(r) = held.guard() {
        return r.report();
    }
    let mut u = Unit {
        held: &held,
        seen: when(),
        crashes: restarts(),
    };
    // whether the interface ran with the mods before the action: one that ran without them (a stock interface, or the
    // first install of xovi's extensions) does not load what Vellum adds until its next start, so then it is judged
    // alone
    let modsin = mods_in();
    match u.finish(action, arg, want, modsin) {
        Ok(code) => code,
        Err(r) => r.report(),
    }
}

/// What the unit keeps between its steps: the interface's last start time and restart count, for `look`.
struct Unit<'a> {
    held: &'a Held,
    seen: String,
    crashes: String,
}

impl Unit<'_> {
    fn finish(&mut self, action: &str, arg: &str, want: &str, modsin: bool) -> Result<u8, Refused> {
        let snap = |s: &str| vstate(&format!("homecloud-before.{s}"));
        let mut ui = "running";
        let mut back = "none";
        // an earlier action that did not finish (a power cut, a unit ended at its limit), or whose take back failed,
        // is taken back first, from what it kept, before anything overwrites that
        let earlier = sys::read_value(&snap("state"));
        if matches!(earlier.as_str(), "kept" | "failed")
            && action != "vellum-uninstall"
            && action != "vellum-install"
        {
            say("homecloud-link: an earlier Vellum action did not finish; it is taken back first");
            if self.take_back()? {
                back = "earlier";
            } else {
                eprintln!(
                    "homecloud-link: the earlier action could not be taken back; nothing else runs"
                );
                // an interface that runs is left as it is; one that does not is started without the mods
                ui = if sys::ok("systemctl", &["is-active", "--quiet", UI]) {
                    "running"
                } else {
                    self.plain_ui()?
                };
                write_line(&vstate("homecloud-vellum.code"), "4");
                say(&format!(
                    "homecloud-link vellum {action} {arg} code=4 ui={ui} back=failed"
                ));
                return Ok(0);
            }
        }
        self.held.go_on()?;
        // what Vellum has now, kept to take the action back, and noted as kept until the action ends; an install has
        // nothing to keep (Vellum's installer removes what it made when it fails)
        if action != "vellum-install" {
            if keep(&snap("world"), &snap("installed")) {
                write_line(&snap("state"), "kept");
                sync();
            } else {
                eprintln!("homecloud-link: what Vellum has could not be kept, so nothing changes");
                write_line(&vstate("homecloud-vellum.code"), "4");
                say(&format!(
                    "homecloud-link vellum {action} {arg} code=4 ui={ui} back={back}"
                ));
                return Ok(0);
            }
        }
        self.held.go_on()?;
        let mut code: u8;
        match action {
            "vellum-add" => {
                if self.vel(&["update"])? != 0 {
                    say("homecloud-link: vellum update failed; adding from the index it has");
                }
                code = self.vel(&["add", arg])?;
            }
            "vellum-del" => {
                // one or more names, given apart, each checked before the lock
                let mut words = vec!["del"];
                words.extend(arg.split(','));
                code = self.vel(&words)?;
            }
            "vellum-upgrade" => {
                if self.vel(&["update"])? != 0 {
                    say("homecloud-link: vellum update failed; upgrading from the index it has");
                }
                code = if arg == "all" {
                    self.vel(&["upgrade", "-y"])?
                } else {
                    self.vel(&["upgrade", "-y", arg])?
                };
            }
            "vellum-reenable" => {
                code = self.vel(&["reenable"])?;
                // only the status says how it went: reenable itself always ends with 0; its last line is in the log
                self.vel(&["reenable", "status"])?;
                let log = fs::read(vstate("homecloud-vellum.log")).unwrap_or_default();
                let last = last_line(&log);
                let lower: String = last
                    .iter()
                    .filter(|c| c.is_ascii_lowercase())
                    .map(|&c| c as char)
                    .collect();
                say(&format!("homecloud-link reenable {lower}"));
            }
            "vellum-uninstall" => {
                code = if arg == "all" {
                    self.vel(&["self", "uninstall", "--all", "-y"])?
                } else {
                    self.vel(&["self", "uninstall", "-y"])?
                };
            }
            _ => {
                code = self.boot()?;
            }
        }
        // the interface runs again: a hook that stopped it does not leave it down; starting counts as running
        let now = sys::run("systemctl", &["is-active", UI].map(OsStr::new));
        let now = now.trim_end_matches('\n');
        if !matches!(now, "active" | "activating" | "reloading") {
            if self.ui_on(false) {
                ui = "started";
                if !sys::ok("systemctl", &["is-active", "--quiet", UI]) {
                    ui = "down";
                }
            } else {
                ui = "held";
            }
        }
        self.held.go_on()?;
        // add, upgrade and del are taken back when Vellum failed, installed another version than planned, or left an
        // interface that does not settle
        match action {
            "vellum-add" | "vellum-del" | "vellum-upgrade" => {
                let mut undo = false;
                if code != 0 {
                    eprintln!(
                        "homecloud-link: vellum ended with {code}; {action} {arg} is taken back"
                    );
                    undo = true;
                } else if !want.is_empty() {
                    let got = version_of(arg);
                    if got != want {
                        let got = if got.is_empty() { "nothing" } else { &got };
                        eprintln!("homecloud-link: Vellum installed {arg} {got}, not {want}");
                        code = 7;
                        undo = true;
                    }
                }
                // an interface that was not started again and ran without the mods is judged alone: what Vellum
                // added loads at its next start
                let judge = !modsin && ui == "running";
                if !undo && (ui == "held" || !self.held.settle(judge)) {
                    eprintln!("homecloud-link: the interface did not settle after {action} {arg}; it is taken back");
                    code = 7;
                    undo = true;
                }
                if undo {
                    if self.take_back()? {
                        back = "taken";
                    } else {
                        back = "failed";
                        if code == 0 {
                            code = 7;
                        }
                    }
                    ui = self.plain_ui()?;
                } else {
                    write_line(&snap("state"), "ended");
                }
            }
            "vellum-reenable" => write_line(&snap("state"), "ended"),
            "vellum-install" => {
                // a take back kept from a Vellum that is gone would put the next action's world onto the new one
                if code == 0 {
                    for s in ["state", "world", "installed"] {
                        let _ = fs::remove_file(snap(s));
                    }
                }
            }
            _ => {
                // what was kept stays until Vellum is gone
                if code == 0 {
                    for s in ["state", "world", "installed"] {
                        let _ = fs::remove_file(snap(s));
                    }
                } else {
                    write_line(&snap("state"), "ended");
                }
            }
        }
        // the one reset of the interface's start counter, once the action is over and the interface runs and has
        // settled, still under the guard: a later crash of the interface then finds the counter as the link leaves it
        if matches!(ui, "running" | "started" | "restored") {
            self.held.unit_reset();
        }
        sync();
        write_line(&vstate("homecloud-vellum.code"), &code.to_string());
        say(&format!(
            "homecloud-link vellum {action} {arg} code={code} ui={ui} back={back}"
        ));
        Ok(0)
    }

    /// Each start of the interface (`ui_on`): none that would be the 4th in 10 minutes, as the unit counts them.
    fn ui_on(&self, plain: bool) -> bool {
        if self.held.unit_start(plain) {
            return true;
        }
        eprintln!(
            "homecloud-link: the interface was started {} times in the last 10 minutes; it is not started again now, so a crash restart stays possible: start it from the tablet's page in 10 minutes",
            self.held.recent()
        );
        false
    }

    /// The interface without the mods after a take back, judged alone (`plain_ui`): restored, down, or held when
    /// there is no room to start it.
    fn plain_ui(&self) -> Result<&'static str, Refused> {
        let stopped = self.held.stop_ui()?;
        if stopped.unit_start(true) {
            Ok(if self.held.settle(true) {
                "restored"
            } else {
                "down"
            })
        } else {
            eprintln!(
                "homecloud-link: the interface was started {} times in the last 10 minutes; it is not started again now, so a crash restart stays possible: start it from the tablet's page in 10 minutes",
                self.held.recent()
            );
            Ok("held")
        }
    }

    /// The starts systemd or a recipe's hook made while Vellum ran (`look`): its restarts, or another start time,
    /// each noted.
    fn look(&mut self) {
        let now = when();
        let c = restarts();
        match (c.parse::<i64>(), self.crashes.parse::<i64>()) {
            (Ok(c), Ok(mut seen)) if c > seen => {
                while seen < c {
                    self.held.noted();
                    seen += 1;
                }
            }
            _ if now != self.seen => self.held.noted(),
            _ => {}
        }
        self.seen = now;
        self.crashes = c;
    }

    /// Vellum in a unit of its own, with its limits, its own folder first on its `PATH` and no input (`vel`): its
    /// exit code, or 1 when it was ended at its limit.
    fn vel(&mut self, words: &[&str]) -> Result<u8, Refused> {
        let v = sys::at(VELLUM).join("bin/vellum");
        let path = format!(
            "--setenv=PATH={}/bin:/usr/sbin:/usr/bin:/sbin:/bin",
            sys::at(VELLUM).display()
        );
        let mut args: Vec<std::ffi::OsString> = vec![path.into()];
        args.push("/bin/sh".into());
        args.push("-c".into());
        args.push(step_script().into());
        args.push(v.into_os_string());
        args.extend(words.iter().map(|w| (*w).into()));
        self.run_step(args)?;
        let c = step_code(2431);
        if c.is_none() {
            say(&format!(
                "homecloud-link: vellum {} was ended at its time or memory limit",
                words[0]
            ));
        }
        Ok(c.unwrap_or(1))
    }

    /// Vellum's installer in a unit of its own, with the same limits and no input (`boot`); it writes Vellum's folder
    /// and two lines of /home/root/.bashrc, and starts nothing.
    fn boot(&mut self) -> Result<u8, Refused> {
        let boot = vstate("vellum-bootstrap.sh");
        let script = format!(
            "bash \"$0\"; echo $? >\"{}\"",
            vstate("homecloud-vellum.step").display()
        );
        let args: Vec<std::ffi::OsString> = vec![
            "--setenv=PATH=/usr/sbin:/usr/bin:/sbin:/bin".into(),
            // the real path, as the script's own rewriting in the harness leaves it
            "--setenv=HOME=/home/root".into(),
            "/bin/sh".into(),
            "-c".into(),
            script.into(),
            boot.clone().into_os_string(),
        ];
        self.run_step_then(args, &[&boot])?;
        let c = step_code(2446);
        if c.is_none() {
            say("homecloud-link: Vellum's installer was ended at its time or memory limit");
        }
        Ok(c.unwrap_or(1))
    }

    fn run_step(&mut self, tail: Vec<std::ffi::OsString>) -> Result<(), Refused> {
        self.run_step_then(tail, &[])
    }

    /// One run in the `homecloud-vellum-run` unit: the step file removed, the running note made, the unit run and
    /// waited for, then the note (and `also`) removed and the starts it made noted.
    fn run_step_then(
        &mut self,
        tail: Vec<std::ffi::OsString>,
        also: &[&Path],
    ) -> Result<(), Refused> {
        let step = vstate("homecloud-vellum.step");
        let running = with_suffix(&step, ".running");
        let log = vstate("homecloud-vellum.log");
        let _ = fs::remove_file(&step);
        if let Err(e) = fs::File::create(&running) {
            eprintln!(
                "sh: can't create {}: {}",
                running.display(),
                busybox_why(&e)
            );
        }
        let out = format!("StandardOutput=append:{}", log.display());
        let err = format!("StandardError=append:{}", log.display());
        let time = format!("RuntimeMaxSec={VTIME}");
        let mem = format!("MemoryMax={VMEM}");
        let _ = Command::new("systemd-run")
            .args([
                format!("--unit={VUNIT}-run").as_str(),
                "--collect",
                "--wait",
                "--quiet",
                "-p",
                "StandardInput=null",
                "-p",
                &out,
                "-p",
                &err,
                "-p",
                &time,
                "-p",
                &mem,
            ])
            .args(tail)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        // the script's trap runs once the waited-for run is back: nothing more of this step
        self.held.go_on()?;
        let _ = fs::remove_file(&running);
        for p in also {
            let _ = fs::remove_file(p);
        }
        self.look();
        Ok(())
    }

    /// What Vellum had, back (`take_back`): the world as it was and every package at the version it had, then checked
    /// against what was kept; false when any of that fails.
    fn take_back(&mut self) -> Result<bool, Refused> {
        let snap = |s: &str| vstate(&format!("homecloud-before.{s}"));
        let world = sys::at(VELLUM).join("etc/apk/world");
        let mut ok = cp(&snap("world"), &world);
        ok &= self.vel(&["fix"])? == 0;
        let kept = fs::read(snap("installed")).unwrap_or_default();
        let kept = String::from_utf8_lossy(&kept).into_owned();
        let now = installed().unwrap_or_default();
        let mut pins: Vec<String> = Vec::new();
        for line in kept.lines() {
            // `read -r name was`: the first word, and the rest without the blanks before it
            let line = line.trim_start_matches([' ', '\t']);
            let (name, was) = match line.split_once([' ', '\t']) {
                Some((n, w)) => (
                    n,
                    w.trim_start_matches([' ', '\t'])
                        .trim_end_matches([' ', '\t']),
                ),
                None => (line.trim_end_matches([' ', '\t']), ""),
            };
            let has = now
                .lines()
                .find_map(|l| {
                    let mut w = l.split_whitespace();
                    (w.next() == Some(name)).then(|| w.next().unwrap_or("").to_string())
                })
                .unwrap_or_default();
            if has != was {
                pins.push(format!("{name}={was}"));
            }
        }
        if !pins.is_empty() {
            let mut words = vec!["add"];
            words.extend(pins.iter().map(String::as_str));
            ok &= self.vel(&words)? == 0;
        }
        ok &= cp(&snap("world"), &world);
        let mut a: Vec<String> = installed()
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect();
        let mut b: Vec<String> = kept.lines().map(String::from).collect();
        a.sort();
        b.sort();
        ok &= a == b;
        ok &= sys::read_value(&world) == sys::read_value(&snap("world"));
        write_line(&snap("state"), if ok { "restored" } else { "failed" });
        sync();
        Ok(ok)
    }
}

/// The `sh -c` script each run of Vellum gets: Vellum with its words, then its code into the step file.
fn step_script() -> String {
    format!(
        "\"$0\" \"$@\"; echo $? >\"{}\"",
        vstate("homecloud-vellum.step").display()
    )
}

/// The code a run left in the step file (`tr -dc 0-9 <step 2>/dev/null`), none when it left none. Kept as the script
/// has it: the input is opened before the error output goes, so a missing step file is said by the shell, with the
/// script's path and the line of `vel` (2431) or `boot` (2446) in the pinned link.sh, as BusyBox's ash says it.
fn step_code(line: u32) -> Option<u8> {
    let step = vstate("homecloud-vellum.step");
    let text = match fs::read(&step) {
        Ok(t) => t,
        Err(e) => {
            eprintln!(
                "{}: line {line}: can't open {}: {}",
                sys::at(LINK).display(),
                step.display(),
                ash_why(&e)
            );
            return None;
        }
    };
    let digits: String = text
        .iter()
        .filter(|c| c.is_ascii_digit())
        .map(|&c| c as char)
        .collect();
    if digits.is_empty() {
        return None;
    }
    // `return n` in the script keeps the low 8 bits
    Some(
        digits
            .trim_start_matches('0')
            .parse::<u64>()
            .map_or(0, |n| (n % 256) as u8),
    )
}

/// What Vellum has installed, `name version` a line, from its apk database (`installed`); none when the database
/// cannot be read, where the script's awk fails.
fn installed() -> Option<String> {
    let db = fs::read(sys::at(VELLUM).join("lib/apk/db/installed")).ok()?;
    let db = String::from_utf8_lossy(&db);
    let mut out = String::new();
    let mut p = "";
    for l in db.lines() {
        if let Some(rest) = l.strip_prefix("P:") {
            p = rest;
        }
        if let Some(rest) = l.strip_prefix("V:") {
            out.push_str(&format!("{p} {rest}\n"));
        }
    }
    Some(out)
}

/// The version Vellum has installed of `name`, empty when none.
fn version_of(name: &str) -> String {
    installed()
        .unwrap_or_default()
        .lines()
        .find_map(|l| {
            let mut w = l.split_whitespace();
            (w.next() == Some(name)).then(|| w.next().unwrap_or("").to_string())
        })
        .unwrap_or_default()
}

/// What Vellum has now, kept beside the unit's files: the world and the installed list, each written to `.new` and
/// renamed over the old one; false when any step fails.
fn keep(world: &Path, list: &Path) -> bool {
    let w_new = with_suffix(world, ".new");
    let l_new = with_suffix(list, ".new");
    if fs::copy(sys::at(VELLUM).join("etc/apk/world"), &w_new).is_err() {
        return false;
    }
    // `installed >file`: the file is made even when the database cannot be read, and the keeping fails
    let now = installed();
    if fs::write(&l_new, now.as_deref().unwrap_or("")).is_err() || now.is_none() {
        return false;
    }
    fs::rename(&w_new, world).is_ok() && fs::rename(&l_new, list).is_ok()
}

/// The interface's last start, as systemd says it.
fn when() -> String {
    sys::run(
        "systemctl",
        &["show", "-p", "ActiveEnterTimestampMonotonic", "--value", UI].map(OsStr::new),
    )
    .trim_end_matches('\n')
    .to_string()
}

/// The interface's restarts since its last start, 0 when systemd says nothing.
fn restarts() -> String {
    let n = sys::run(
        "systemctl",
        &["show", "-p", "NRestarts", "--value", UI].map(OsStr::new),
    );
    let n = n.trim_end_matches('\n');
    if n.is_empty() {
        "0".into()
    } else {
        n.into()
    }
}

/// Whether the running interface has xovi loaded (`pidof xochitl` and its maps).
fn mods_in() -> bool {
    let out = Command::new("pidof")
        .arg("xochitl")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let Ok(out) = out else { return false };
    if !out.status.success() {
        return false;
    }
    let pid = String::from_utf8_lossy(&out.stdout);
    let pid = pid.trim_end_matches('\n');
    let maps = fs::read(sys::at(&format!("/proc/{pid}/maps"))).unwrap_or_default();
    maps.windows(4).any(|w| w == b"xovi")
}

/// The last line of a file's text, as `tail -n 1` gives it, without its line break.
fn last_line(text: &[u8]) -> &[u8] {
    let t = text.strip_suffix(b"\n").unwrap_or(text);
    match t.iter().rposition(|&b| b == b'\n') {
        Some(i) => &t[i + 1..],
        None => t,
    }
}

/// `echo line >file`, with the shell's message when it cannot be written.
fn write_line(path: &Path, line: &str) {
    if let Err(e) = fs::write(path, format!("{line}\n")) {
        eprintln!("sh: can't create {}: {}", path.display(), busybox_why(&e));
    }
}

/// `cp from to`, with BusyBox's message; whether it worked.
fn cp(from: &Path, to: &Path) -> bool {
    if let Err(e) = fs::metadata(from) {
        eprintln!("cp: can't stat '{}': {}", from.display(), busybox_why(&e));
        return false;
    }
    match fs::copy(from, to) {
        Ok(_) => true,
        Err(e) => {
            eprintln!("cp: can't create '{}': {}", to.display(), busybox_why(&e));
            false
        }
    }
}

/// `sync`.
fn sync() {
    let _ = Command::new("sync")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Vellum there for an action on it, or, for an install, not there and bash there to run its installer.
fn there(action: &str) -> Result<(), u8> {
    if action == "vellum-install" {
        // only onto a tablet without Vellum, whose folder is gone too; the installer is a bash script
        if sys::at(VELLUM).exists() {
            return Err(no("homecloud-link: Vellum is installed", 6));
        }
        if !on_path("bash") {
            return Err(no(
                "homecloud-link: the tablet has no bash for Vellum's installer",
                2,
            ));
        }
    } else if !executable(&sys::at(VELLUM).join("bin/vellum")) {
        return Err(no("homecloud-link: Vellum is not installed", 6));
    }
    Ok(())
}

/// The starts line: how many starts the last 10 minutes hold, and in how many seconds a Vellum action is let
/// through (`starts_line`, with `clear_in`).
fn starts_line(held: &Held) -> String {
    let n = held.recent();
    let mut c = 0;
    if n >= 2 {
        c = clear_in().max(1);
    }
    format!("homecloud-link starts count={n} clear-in={c}")
}

/// The seconds until fewer than 2 starts are in the last 10 minutes, by the notes and by the journal, the later of
/// the two (`clear_in`).
fn clear_in() -> i64 {
    let now = sys::now();
    let ours = state::Starts::read(&sys::at(state::STARTS)).times_since(now - 600);
    let a = state::second_leaves(&ours, now);
    let journal = sys::run(
        "journalctl",
        &[
            "-q",
            "-o",
            "short-unix",
            "MESSAGE_ID=39f53479d3a045ac8e11786248231fbf",
            "UNIT=xochitl.service",
            "--since=-600s",
        ]
        .map(OsStr::new),
    );
    let b = state::second_leaves(&state::journal_times(&journal), now);
    a.max(b)
}

/// The unit's files, moved once from Vellum's own folder (`vmoved`).
fn vmoved() {
    let old = sys::at(VELLUM).join("state");
    let new = sys::at(VSTATE);
    for f in MOVED {
        if old.join(f).exists() && !new.join(f).exists() && mkdir_p(&new) {
            mv_f(&old.join(f), &new.join(f));
        }
    }
}

/// `systemctl is-active --quiet unit`.
fn active(unit: &str) -> bool {
    sys::ok("systemctl", &["is-active", "--quiet", unit])
}

/// The input, at most `most` bytes, into `<path>.homecloud`, kept only when its sha256 is `sum` (`receive`): an input
/// that did not arrive whole leaves the old file in place.
fn receive(path: &Path, most: u64, sum: &str, input: &mut dyn Read) -> Result<(), u8> {
    let part = with_suffix(path, ".homecloud");
    let _ = fs::remove_file(&part);
    if let Ok(mut f) = fs::File::create(&part) {
        // dd bs=65536 count=most/65536 iflag=fullblock: whole blocks, at most `most` bytes
        let mut left = most - most % 65536;
        let mut buf = vec![0u8; 65536];
        while left > 0 {
            let want = buf.len().min(left as usize);
            let n = match input.read(&mut buf[..want]) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            if f.write_all(&buf[..n]).is_err() {
                break;
            }
            left -= n as u64;
        }
    }
    let whole = fs::metadata(&part).is_ok_and(|m| m.len() > 0);
    if !whole || sha256_of(&part).as_deref() != Some(sum) {
        let _ = fs::remove_file(&part);
        return Err(no(
            &format!(
                "homecloud-link: {} did not arrive whole; the old file stays",
                path.display()
            ),
            4,
        ));
    }
    Ok(())
}

fn sha256_of(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let bytes = fs::read(path).ok()?;
    Some(
        Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Bytes to the output as they are (Vellum's own lines); a closed output ends the program as `say` does.
fn pass(bytes: &[u8]) {
    let mut out = std::io::stdout().lock();
    if out.write_all(bytes).and_then(|()| out.flush()).is_err() {
        std::process::exit(1);
    }
}

/// `command -v tool`: an executable file of that name in a folder of `PATH`.
fn on_path(tool: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| executable(&d.join(tool))))
}

/// `[ -x path ]` for a file.
fn executable(p: &Path) -> bool {
    let Ok(m) = fs::metadata(p) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        m.is_file() && m.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        m.is_file()
    }
}

/// BusyBox's words for why a call on a path failed, which the shell lets through.
fn busybox_why(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "Permission denied".into(),
        std::io::ErrorKind::NotFound => "No such file or directory".into(),
        std::io::ErrorKind::AlreadyExists => "File exists".into(),
        _ => e.to_string(),
    }
}

/// Why a redirection failed, in BusyBox ash's own words.
fn ash_why(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "permission denied".into(),
        std::io::ErrorKind::NotFound => "no such file".into(),
        _ => e.to_string(),
    }
}

/// `mkdir -p dir`, with BusyBox's message; whether it is there now.
fn mkdir_p(dir: &Path) -> bool {
    match fs::create_dir_all(dir) {
        Ok(()) => true,
        Err(e) => {
            eprintln!(
                "mkdir: can't create directory '{}': {}",
                dir.display(),
                busybox_why(&e)
            );
            false
        }
    }
}

/// `mv -f from to`, with BusyBox's message.
fn mv_f(from: &Path, to: &Path) {
    if let Err(e) = fs::rename(from, to) {
        eprintln!("mv: can't rename '{}': {}", from.display(), busybox_why(&e));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_in_their_exact_form() {
        fn ok(a: &str, x: &str, w: &str) -> bool {
            check(a, x, w).is_ok()
        }
        assert!(ok("vellum-add", "appload", ""));
        assert!(ok("vellum-add", "appload", "0.2.1-r0"));
        assert!(ok("vellum-upgrade", "all", ""));
        assert!(!ok("vellum-upgrade", "all", "1"));
        assert!(!ok("vellum-add", "all", ""));
        assert!(!ok("vellum-del", "all", ""));
        assert!(!ok("vellum-del", "a,all", ""));
        assert!(ok("vellum-del", "a,b.c,d+e", ""));
        assert!(!ok("vellum-del", "a,,b", ""));
        assert!(!ok("vellum-del", ",a", "") && !ok("vellum-del", "a,", ""));
        assert!(!ok("vellum-del", "a,-b", "") && !ok("vellum-del", "_a", ""));
        assert!(!ok("vellum-del", &["p"; 17].join(","), ""));
        assert!(ok("vellum-del", &["p"; 16].join(","), ""));
        assert!(!ok("vellum-add", &"a".repeat(65), "") && ok("vellum-add", &"a".repeat(64), ""));
        assert!(!ok("vellum-add", "a:b", "") && !ok("vellum-add", "a", "1/2"));
        assert!(ok("vellum-uninstall", "keep", "") && ok("vellum-uninstall", "all", ""));
        assert!(!ok("vellum-uninstall", "some", ""));
        assert!(ok("vellum-install", VBOOT_SUM, ""));
        assert!(!ok("vellum-install", &"0".repeat(64), ""));
        assert!(ok("vellum-reenable", "", ""));
    }
}
