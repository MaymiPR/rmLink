//! STAND-IN, to be deleted: the two guards of the slice 4 safety core that the OS actions call, the crash guard and
//! the battery guard, written here only so the OS actions can be proven against `tablet/link.sh` before that core is
//! merged. Slice 4's module owns them (with the lock, the start notes and the clearing of a run that is gone),
//! byte-compatible with the script. When it is merged in rmLink, this file goes and `os.rs` calls the real ones;
//! nothing else here is meant to stay.
//!
//! The shapes `os.rs` relies on:
//! - `hold() -> Result<Held, String>`: the crash guard put on, or the refusal's line (exit code 1). `Held::keep()`
//!   leaves the masks for the restart, which empties /run; dropping a `Held`, or a run ended by a signal while it
//!   holds, lifts them.
//! - `enough_power() -> Result<(), String>`: the battery guard, or the refusal's line (exit code 4).

use crate::facts;
use crate::sys;
use std::path::Path;

/// The units the tablet starts when the interface fails for good, one of which reboots it.
const ONFAILURE: [&str; 3] = [
    "remarkable-fail.service",
    "emergency.target",
    "rm-emergency.service",
];
const OWNER: &str = "/run/homecloud-link.guard";
const ETC_UNITS: &str = "/etc/systemd/system";

/// This run as the owner file holds it: its process id, the boot's id and its start time, as the script's `me`.
fn me() -> String {
    let boot = sys::read_value(&sys::at("/proc/sys/kernel/random/boot_id"));
    let stat = sys::read_raw(Path::new("/proc/self/stat"));
    let start = stat
        .rsplit_once(") ")
        .map(|(_, rest)| rest.split(' ').nth(19).unwrap_or(""))
        .unwrap_or("");
    format!("{} {boot} {start}", std::process::id())
}

/// Whether the masks hold: a unit of the list with its own file in /etc/systemd/system (not a link to /dev/null,
/// which masks it for good) is held off only when it requires at least one unit, and every unit it requires is in the
/// list too and has no file there.
fn held() -> bool {
    let etc = sys::at(ETC_UNITS);
    for u in ONFAILURE {
        let file = etc.join(u);
        if !file.exists() {
            continue;
        }
        if std::fs::read_link(&file).is_ok_and(|l| l == Path::new("/dev/null")) {
            continue;
        }
        let text = sys::read_raw(&file);
        let req: Vec<String> = text
            .lines()
            .filter_map(|l| l.trim_start_matches([' ', '\t']).strip_prefix("Requires="))
            .flat_map(|r| {
                r.split([' ', '\t'])
                    .filter(|w| !w.is_empty())
                    .map(str::to_string)
            })
            .collect();
        if req.is_empty() {
            return false;
        }
        for r in &req {
            if !ONFAILURE.contains(&r.as_str()) || etc.join(r).exists() {
                return false;
            }
        }
    }
    true
}

/// The script's `unguard`: the masks lifted and the owner removed.
fn unguard() {
    sys::guarded(None);
    let mut args = vec!["unmask", "--runtime"];
    args.extend(ONFAILURE);
    sys::call(sys::tool("systemctl").as_os_str(), &args, sys::To::Nowhere);
    let _ = std::fs::remove_file(sys::at(OWNER));
}

/// The crash guard while it holds.
pub struct Held {
    kept: bool,
}

impl Held {
    /// The masks stay for the restart, as the script's `guarded=` after `systemctl reboot`.
    pub fn keep(mut self) {
        self.kept = true;
        sys::guarded(None);
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if !self.kept {
            unguard();
        }
    }
}

/// The script's `guard`: the owner first (a run killed before it masks leaves an owner only, which the next run
/// clears), then the masks; the refusal's line when they cannot hold.
pub fn hold() -> Result<Held, String> {
    let owner = sys::at(OWNER);
    let _ = std::fs::write(&owner, format!("{}\n", me()));
    let mut args = vec!["mask", "--runtime"];
    args.extend(ONFAILURE);
    if !held() || sys::call(sys::tool("systemctl").as_os_str(), &args, sys::To::Nowhere) != 0 {
        let _ = std::fs::remove_file(&owner);
        return Err(
            "homecloud-link: the tablet's reboot on a crash could not be held off, so nothing restarts".into(),
        );
    }
    sys::guarded(Some(unguard));
    Ok(Held { kept: false })
}

/// The script's `enough_power`: 50% on battery, or 20% while charging; refused when the level is not read. The level
/// is read by `facts::power`, which slice 4's battery read replaces too.
pub fn enough_power() -> Result<(), String> {
    let Some((pct, on)) = facts::power(&sys::at("/sys/class/power_supply")) else {
        return Err("homecloud-link: the battery level could not be read, so this waits: plug in the charger and try again".into());
    };
    // the script's [ "$pct" -ge N ]: the digits as a number
    let level: u128 = pct.parse().unwrap_or(0);
    if on {
        if level < 20 {
            return Err(format!(
                "homecloud-link: Battery at {pct}% while charging. Wait until 20%."
            ));
        }
    } else if level < 50 {
        return Err(format!(
            "homecloud-link: Battery at {pct}%. Plug in the charger, or wait until 50%."
        ));
    }
    Ok(())
}
