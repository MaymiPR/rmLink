//! `facts`: what the server's readiness and health check read, in one line, beside anything and with no lock. The
//! same line `tablet/link.sh` prints, made the same way: the tablet's own battery and whether it charges, its clock,
//! the room under /home/root in KB (from `df`, as the script reads it), and the interface's starts in this boot's
//! last 10 minutes with the seconds until fewer than 2 remain.

use crate::state::{self, Starts};
use crate::sys;
use std::path::Path;

/// The journal's message id of a unit's start, as systemd writes it.
pub const STARTED: &str = "MESSAGE_ID=39f53479d3a045ac8e11786248231fbf";

/// The tablet's own battery and whether it charges, as `(percent, charging)`: the first supply of type Battery that
/// is not a device's (scope Device: the pen's markers), with digits in its capacity; charging while it says Charging
/// or Full, or a Mains or USB supply is online. None when no such battery says its level.
pub fn power(dir: &Path) -> Option<(String, bool)> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.file_name().into_encoded_bytes())
        .filter(|n| !n.starts_with(b"."))
        .collect();
    names.sort();
    let mut pct = String::new();
    let mut on = false;
    for name in names {
        // SAFETY: the bytes came from into_encoded_bytes of an OsString on this platform
        let s = dir.join(unsafe { std::ffi::OsString::from_encoded_bytes_unchecked(name) });
        match sys::read_value(&s.join("type")).as_str() {
            "Battery" => {
                if sys::read_value(&s.join("scope")) == "Device" || !pct.is_empty() {
                    continue;
                }
                pct = std::fs::read(s.join("capacity"))
                    .map(|b| {
                        b.iter()
                            .filter(|c| c.is_ascii_digit())
                            .map(|&c| c as char)
                            .collect()
                    })
                    .unwrap_or_default();
                if matches!(
                    sys::read_value(&s.join("status")).as_str(),
                    "Charging" | "Full"
                ) {
                    on = true;
                }
            }
            t if (t == "Mains" || t == "USB" || t.starts_with("USB_"))
                && sys::read_value(&s.join("online")) == "1" =>
            {
                on = true;
            }
            _ => {}
        }
    }
    (!pct.is_empty()).then_some((pct, on))
}

/// The room left on the file system of `path` in KiB, as `df -kP` says it (the available column, read from the right
/// of the last line that has one); empty when df cannot say.
pub fn free_kb(path: &Path) -> String {
    let out = sys::run("df", &["-kP".as_ref(), path.as_os_str()]);
    let mut found = String::new();
    for line in out.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() >= 4 {
            let avail = f[f.len() - 3];
            if !avail.is_empty() && avail.bytes().all(|c| c.is_ascii_digit()) {
                found = avail.to_string();
            }
        }
    }
    found
}

/// The interface's starts in the journal over the last 10 minutes (of this boot only with `boot`), as `-o cat` lines
/// (one a start) and as their times.
fn journal(format: &str, boot: bool) -> String {
    let mut args = vec!["-q", "-o", format];
    if boot {
        args.push("-b");
    }
    args.extend([STARTED, "UNIT=xochitl.service", "--since=-600s"]);
    sys::run(
        "journalctl",
        &args.iter().map(std::ffi::OsStr::new).collect::<Vec<_>>(),
    )
}

/// The interface's starts in the last 10 minutes (the more of the link's own notes and the journal's, of this boot
/// only with `boot`) and the seconds until fewer than 2 remain (at least 1 while 2 or more do), as the script's
/// `recent` and `clear_in` count them. `facts` counts this boot's; Vellum's state counts the journal's whole.
pub fn starts(now: i64, boot: bool) -> (usize, i64) {
    let notes = Starts::read(&sys::at(state::STARTS));
    let ours = notes.since(now - 600);
    let theirs = journal("cat", boot).bytes().filter(|&b| b == b'\n').count();
    let n = ours.max(theirs);
    let mut clear = 0;
    if n >= 2 {
        let a = state::second_leaves(&notes.times_since(now - 600), now);
        let b = state::second_leaves(&state::journal_times(&journal("short-unix", boot)), now);
        clear = a.max(b).max(1);
    }
    (n, clear)
}

/// The `facts` line.
pub fn line(now: i64) -> String {
    let (n, clear) = starts(now, true);
    let battery = match power(&sys::at("/sys/class/power_supply")) {
        Some((pct, on)) => format!("{pct}/{}", u8::from(on)),
        None => "none".into(),
    };
    format!(
        "homecloud-link facts battery={battery} clock={now} home-free={} starts={n} clear-in={clear}",
        free_kb(&sys::at("/home/root/"))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply(dir: &Path, name: &str, files: &[(&str, &str)]) {
        let d = dir.join(name);
        std::fs::create_dir_all(&d).unwrap();
        for (f, v) in files {
            std::fs::write(d.join(f), format!("{v}\n")).unwrap();
        }
    }

    #[test]
    fn the_tablets_own_battery_and_whether_it_charges() {
        let dir = std::env::temp_dir().join(format!("rmlink-power-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(power(&dir), None);
        // the pen's marker comes first by name and is a device's: it is passed by
        supply(
            &dir,
            "a-marker",
            &[("type", "Battery"), ("scope", "Device"), ("capacity", "12")],
        );
        supply(
            &dir,
            "battery",
            &[
                ("type", "Battery"),
                ("capacity", "80"),
                ("status", "Discharging"),
            ],
        );
        supply(&dir, "charger", &[("type", "USB_PD"), ("online", "0")]);
        assert_eq!(power(&dir), Some(("80".into(), false)));
        supply(&dir, "charger", &[("type", "USB_PD"), ("online", "1")]);
        assert_eq!(power(&dir), Some(("80".into(), true)));
        supply(&dir, "charger", &[("type", "Wireless"), ("online", "1")]);
        supply(
            &dir,
            "battery",
            &[
                ("type", "Battery"),
                ("capacity", "4 2%"),
                ("status", "Full"),
            ],
        );
        assert_eq!(power(&dir), Some(("42".into(), true)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
