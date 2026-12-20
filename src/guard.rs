//! The crash guard, as `tablet/link.sh` holds it for a restart into another slot: the tablet's own reboot on a crash
//! (its OnFailure units) masked in /run for as long as the run needs it, with the run's owner file beside the masks.
//! The shared safety core (the lock, the guard and the clearing of a run that is gone) comes with slice 4; this is
//! the part of it the OS actions call, in the same shape, until it replaces this file.

use crate::sys;
use std::path::Path;

/// The units the tablet starts when the interface fails for good, one of which reboots it.
pub const ONFAILURE: [&str; 3] = [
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

/// The guard while it holds. Dropped, it lifts the masks again, as the script's `unguard` on its way out; kept, it
/// stays for the restart, which empties /run.
pub struct Held {
    kept: bool,
}

impl Held {
    pub fn keep(mut self) {
        self.kept = true;
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if !self.kept {
            let mut args = vec!["unmask", "--runtime"];
            args.extend(ONFAILURE);
            sys::call(sys::tool("systemctl").as_os_str(), &args, sys::To::Nowhere);
            let _ = std::fs::remove_file(sys::at(OWNER));
        }
    }
}

/// The masks put on, the owner first: a run killed before it masks leaves an owner only, which the next run clears.
/// The refusal's line when they cannot hold.
pub fn hold() -> Result<Held, String> {
    let owner = sys::at(OWNER);
    let _ = std::fs::write(&owner, format!("{}\n", me()));
    let mut args = vec!["mask", "--runtime"];
    args.extend(ONFAILURE);
    if !held() || sys::call(sys::tool("systemctl").as_os_str(), &args, sys::To::Nowhere) != 0 {
        let _ = std::fs::remove_file(&owner);
        return Err("homecloud-link: the tablet's reboot on a crash could not be held off, so nothing restarts".into());
    }
    Ok(Held { kept: false })
}
