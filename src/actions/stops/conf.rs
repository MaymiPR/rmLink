//! xochitl.conf as the link's script reads and writes it with awk and grep, byte for byte: its lines, its sections,
//! one setting changed, a copy put back with the current secrets kept, the sleep screen's line, the pairing's two
//! lines taken away, and the link's copies of the file. Everything here works on bytes and never on the disk, so the
//! actions in `stops.rs` decide what is written where.
//!
//! awk's rules that matter here: a record is a line without its line break, the last one too when the file does not
//! end with one; an empty file has no records; `print` writes each record with a line break. A line that starts with
//! `[` names the section `substr($0, 2, length($0) - 2)`, whatever its last character is.

use std::path::Path;

/// The records of a file as awk reads them.
pub fn lines(b: &[u8]) -> Vec<&[u8]> {
    if b.is_empty() {
        return Vec::new();
    }
    b.strip_suffix(b"\n")
        .unwrap_or(b)
        .split(|&c| c == b'\n')
        .collect()
}

/// Records written as awk's `print` writes them.
pub fn join<L: AsRef<[u8]>>(lines: &[L]) -> Vec<u8> {
    let mut out = Vec::new();
    for l in lines {
        out.extend_from_slice(l.as_ref());
        out.push(b'\n');
    }
    out
}

/// The section a line starts, as `substr($0, 2, length($0) - 2)`: None when it starts none.
fn section(line: &[u8]) -> Option<&[u8]> {
    if line.first() != Some(&b'[') {
        return None;
    }
    Some(if line.len() >= 2 {
        &line[1..line.len() - 1]
    } else {
        b""
    })
}

/// Whether a line is the setting `key` of the section `sec`: `s == sec && index($0, key "=") == 1`.
fn is_setting(s: &[u8], line: &[u8], sec: &[u8], key: &[u8]) -> bool {
    s == sec && line.starts_with(key) && line.get(key.len()) == Some(&b'=')
}

/// Each line with the section it is in (a section's own line is in the section it starts).
fn with_sections(b: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut s: &[u8] = b"";
    lines(b)
        .into_iter()
        .map(|l| {
            if let Some(n) = section(l) {
                s = n;
            }
            (s, l)
        })
        .collect()
}

/// Whether the file has the setting.
pub fn has(conf: &[u8], sec: &[u8], key: &[u8]) -> bool {
    with_sections(conf)
        .iter()
        .any(|(s, l)| is_setting(s, l, sec, key))
}

/// The setting's value, from its first line; empty when it has none, as `$(current ...)` gives it.
pub fn current(conf: &[u8], sec: &[u8], key: &[u8]) -> Vec<u8> {
    with_sections(conf)
        .iter()
        .find(|(s, l)| is_setting(s, l, sec, key))
        .map(|(_, l)| l[key.len() + 1..].to_vec())
        .unwrap_or_default()
}

/// Every line but the setting's, which must stay as they are.
pub fn others<'a>(conf: &'a [u8], sec: &[u8], key: &[u8]) -> Vec<&'a [u8]> {
    with_sections(conf)
        .into_iter()
        .filter(|(s, l)| !is_setting(s, l, sec, key))
        .map(|(_, l)| l)
        .collect()
}

/// The file with every line of the setting set to `value`.
pub fn set_one(conf: &[u8], sec: &[u8], key: &[u8], value: &[u8]) -> Vec<u8> {
    let out: Vec<Vec<u8>> = with_sections(conf)
        .into_iter()
        .map(|(s, l)| {
            if is_setting(s, l, sec, key) {
                [key, b"=", value].concat()
            } else {
                l.to_vec()
            }
        })
        .collect();
    join(&out)
}

/// A setting the link never changes or shows: a key with token, password, passphrase, secret, email or key in its
/// name, or any setting of the Wi-Fi networks.
pub fn secret(s: &[u8], k: &[u8]) -> bool {
    let k = k.to_ascii_lowercase();
    ["token", "password", "passphrase", "secret", "email", "key"]
        .iter()
        .any(|w| k.windows(w.len()).any(|x| x == w.as_bytes()))
        || s.eq_ignore_ascii_case(b"wifinetworks")
}

/// A copy put back with the current credentials: the script's awk over the current file, then the copy twice. The
/// copy's lines in its order; a secret of the copy becomes the current file's line of it, or goes when the current
/// file has none; a secret only the current file has follows its section's line, or comes at the end under its
/// section's line when the copy has no such section. A file with no lines does not count as one of the three, as
/// awk's `FNR == 1` never comes for it.
pub fn restore(cur: &[u8], copy: &[u8]) -> Vec<u8> {
    type Pair = (Vec<u8>, Vec<u8>);
    let mut f = 0;
    let mut n: Vec<Pair> = Vec::new(); // ks[i]: section and key, in order (sec[i] is its section)
    let mut cur_line: Vec<(Pair, Vec<u8>)> = Vec::new(); // cur[s, k], the last line of each
    let mut seen: Vec<Vec<u8>> = Vec::new();
    let mut have: Vec<Pair> = Vec::new();
    let mut hdr: Vec<Vec<u8>> = Vec::new();
    let mut out: Vec<Vec<u8>> = Vec::new();
    let get = |cur_line: &[(Pair, Vec<u8>)], p: &Pair| -> Option<Vec<u8>> {
        cur_line.iter().find(|(q, _)| q == p).map(|(_, l)| l.clone())
    };
    for file in [cur, copy, copy] {
        let mut s: Vec<u8> = Vec::new();
        for (i, line) in lines(file).into_iter().enumerate() {
            if i == 0 {
                f += 1;
                s.clear();
            }
            let head = section(line);
            if let Some(h) = head {
                s = h.to_vec();
            }
            let k: Vec<u8> = match line.iter().position(|&c| c == b'=') {
                Some(p) if head.is_none() && p > 0 => line[..p].to_vec(),
                _ => Vec::new(),
            };
            let pair = (s.clone(), k.clone());
            if f == 1 {
                if !k.is_empty() && secret(&s, &k) {
                    n.push(pair.clone());
                    match cur_line.iter_mut().find(|(q, _)| *q == pair) {
                        Some((_, l)) => *l = line.to_vec(),
                        None => cur_line.push((pair, line.to_vec())),
                    }
                }
                continue;
            }
            if f == 2 {
                if head.is_some() && !seen.contains(&s) {
                    seen.push(s.clone());
                }
                if !k.is_empty() && !have.contains(&pair) {
                    have.push(pair);
                }
                continue;
            }
            if head.is_some() {
                out.push(line.to_vec());
                for p in &n {
                    if p.0 == s && !have.contains(p) {
                        out.extend(get(&cur_line, p));
                    }
                }
                continue;
            }
            if !k.is_empty() && secret(&s, &k) {
                out.extend(get(&cur_line, &pair));
                continue;
            }
            out.push(line.to_vec());
        }
    }
    for p in &n {
        if !seen.contains(&p.0) {
            if !hdr.contains(&p.0) {
                out.push([b"[", &p.0[..], b"]"].concat());
                hdr.push(p.0.clone());
            }
            out.extend(get(&cur_line, p));
        }
    }
    join(&out)
}

/// The sleep screen's line under [General]: replaced where it is (any more of them go), else added at the end of
/// the section, before the next section's line; taken away when `value` is empty. The script's awk, line for line.
pub fn sleep_screen(conf: &[u8], value: &[u8]) -> Vec<u8> {
    let line = [b"SleepScreenPath=", value].concat();
    let (mut general, mut done) = (false, false);
    let mut out: Vec<Vec<u8>> = Vec::new();
    for l in lines(conf) {
        if l.first() == Some(&b'[') {
            if general && !done && !value.is_empty() {
                out.push(line.clone());
                done = true;
            }
            general = l == b"[General]";
        }
        if general && l.starts_with(b"SleepScreenPath=") {
            if !done && !value.is_empty() {
                out.push(line.clone());
            }
            done = true;
            continue;
        }
        out.push(l.to_vec());
    }
    if general && !done && !value.is_empty() {
        out.push(line);
    }
    join(&out)
}

/// The lines grep -v '^SleepScreenPath=' keeps: what must not change when the sleep screen does.
pub fn without_sleep_screen(conf: &[u8]) -> Vec<&[u8]> {
    lines(conf)
        .into_iter()
        .filter(|l| !l.starts_with(b"SleepScreenPath="))
        .collect()
}

/// A line of the pairing: `^(devicetoken|usertoken)=`.
fn pairing(l: &[u8]) -> bool {
    l.starts_with(b"devicetoken=") || l.starts_with(b"usertoken=")
}

/// Whether the tablet is paired: a line of the pairing with a value, `grep -Eq '^(devicetoken|usertoken)=.'`.
pub fn paired(conf: &[u8]) -> bool {
    lines(conf)
        .iter()
        .any(|l| pairing(l) && l.len() > l.iter().position(|&c| c == b'=').unwrap_or(0) + 1)
}

/// The file without the pairing's lines, as grep -Ev writes it; None where grep finds no line to keep and fails,
/// which the script takes as a write that failed.
pub fn unpaired(conf: &[u8]) -> Option<Vec<u8>> {
    let keep: Vec<&[u8]> = lines(conf).into_iter().filter(|l| !pairing(l)).collect();
    (!keep.is_empty()).then(|| join(&keep))
}

/// The name of a new copy of xochitl.conf in `dir`: `xochitl.conf.<UTC time>.<n>`, n one past the highest number a
/// copy of the same second has, in six digits; the names sort in the order the copies were made.
pub fn copy_name(dir: &Path, stamp: &str) -> std::path::PathBuf {
    let prefix = format!("xochitl.conf.{stamp}.");
    let mut c: u64 = 0;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(rest) = name.strip_prefix(&prefix) else {
            continue;
        };
        // ${f##*.}: the part after the last dot
        let n = rest.rsplit('.').next().unwrap_or("");
        if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let n = n.trim_start_matches('0');
        let v = if n.is_empty() {
            0
        } else {
            n.parse().unwrap_or(u64::MAX)
        };
        c = c.max(v);
    }
    dir.join(format!("{prefix}{:06}", c + 1))
}

/// The copies to remove so that the five newest of `dir` stay: the files named `xochitl.conf.*`, oldest first by
/// name, as the shell's glob sorts them.
pub fn old_copies(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut names: Vec<Vec<u8>> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().into_encoded_bytes())
        .filter(|n| n.starts_with(b"xochitl.conf."))
        .collect();
    names.sort();
    let files: Vec<std::path::PathBuf> = names
        .into_iter()
        // SAFETY: the bytes came from into_encoded_bytes of an OsString on this platform
        .map(|n| dir.join(unsafe { std::ffi::OsString::from_encoded_bytes_unchecked(n) }))
        .filter(|p| p.is_file())
        .collect();
    let extra = files.len().saturating_sub(5);
    files.into_iter().take(extra).collect()
}

/// The UTC time as `date -u +%Y%m%dT%H%M%SZ` writes it.
pub fn utc_stamp(t: i64) -> String {
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    // the civil date from days since 1970-01-01 (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// Whether the file starts as a PNG does.
pub fn is_png(head: &[u8]) -> bool {
    head.starts_with(b"\x89PNG\r\n\x1a\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONF: &[u8] = b"[General]\ndevicetoken=CHANGE_ME\nusertoken=CHANGE_ME\nSleepTimeout=600\nLanguage=en_US\n\n[wifinetworks]\nCHANGE_ME\\ssid=CHANGE_ME\n";

    #[test]
    fn records_as_awk_reads_them() {
        assert!(lines(b"").is_empty());
        assert_eq!(lines(b"\n"), [b"" as &[u8]]);
        assert_eq!(lines(b"a\nb"), [b"a" as &[u8], b"b"]);
        assert_eq!(join(&lines(b"a\nb")), b"a\nb\n");
        assert_eq!(section(b"["), Some(b"" as &[u8]));
        assert_eq!(section(b"[General"), Some(b"Genera" as &[u8]));
    }

    #[test]
    fn one_setting() {
        assert!(has(CONF, b"General", b"SleepTimeout"));
        assert!(!has(CONF, b"General", b"Sleep"));
        assert!(!has(CONF, b"Other", b"SleepTimeout"));
        assert_eq!(current(CONF, b"General", b"Language"), b"en_US");
        let new = set_one(CONF, b"General", b"SleepTimeout", b"900");
        assert_eq!(current(&new, b"General", b"SleepTimeout"), b"900");
        assert_eq!(
            others(CONF, b"General", b"SleepTimeout"),
            others(&new, b"General", b"SleepTimeout")
        );
        // the same key in another section stays
        let two = b"[General]\nA=1\n[Other]\nA=2\n";
        assert_eq!(set_one(two, b"Other", b"A", b"3"), b"[General]\nA=1\n[Other]\nA=3\n");
    }

    #[test]
    fn secrets() {
        assert!(secret(b"General", b"devicetoken") && secret(b"General", b"SSHKey"));
        assert!(secret(b"WifiNetworks", b"x") && !secret(b"General", b"SleepTimeout"));
    }

    #[test]
    fn a_copy_put_back_keeps_the_current_secrets() {
        let copy = b"[General]\ndevicetoken=OLD\nSleepTimeout=300\nLanguage=en_US\n";
        assert_eq!(
            restore(CONF, copy),
            b"[General]\nusertoken=CHANGE_ME\ndevicetoken=CHANGE_ME\nSleepTimeout=300\nLanguage=en_US\n[wifinetworks]\nCHANGE_ME\\ssid=CHANGE_ME\n"
        );
        // a secret of the copy the current file lacks goes
        let cur = b"[General]\nSleepTimeout=1\n";
        assert_eq!(restore(cur, copy), b"[General]\nSleepTimeout=300\nLanguage=en_US\n");
        // an empty current file: the copy is read as the first file, and only its secrets before any section come out
        assert_eq!(restore(b"", b"key=1\n[General]\nA=1\n"), b"[]\nkey=1\n");
    }

    #[test]
    fn the_sleep_screens_line() {
        let set = sleep_screen(CONF, b"/p.png");
        assert_eq!(
            set,
            b"[General]\ndevicetoken=CHANGE_ME\nusertoken=CHANGE_ME\nSleepTimeout=600\nLanguage=en_US\n\nSleepScreenPath=/p.png\n[wifinetworks]\nCHANGE_ME\\ssid=CHANGE_ME\n"
        );
        assert_eq!(without_sleep_screen(&set), without_sleep_screen(CONF));
        assert_eq!(sleep_screen(&set, b""), CONF);
        let twice = b"[General]\nSleepScreenPath=/a\nSleepScreenPath=/b\n";
        assert_eq!(sleep_screen(twice, b"/c"), b"[General]\nSleepScreenPath=/c\n");
        assert_eq!(sleep_screen(b"[General]", b"/c"), b"[General]\nSleepScreenPath=/c\n");
    }

    #[test]
    fn the_pairing() {
        assert!(paired(CONF));
        assert!(!paired(b"[General]\ndevicetoken=\nusertoken=\n"));
        assert_eq!(
            unpaired(CONF).unwrap(),
            b"[General]\nSleepTimeout=600\nLanguage=en_US\n\n[wifinetworks]\nCHANGE_ME\\ssid=CHANGE_ME\n"
        );
        assert_eq!(unpaired(b"devicetoken=a\nusertoken=b\n"), None);
    }

    #[test]
    fn times_and_pictures() {
        assert_eq!(utc_stamp(1_800_000_000), "20270115T080000Z");
        assert_eq!(utc_stamp(0), "19700101T000000Z");
        assert_eq!(utc_stamp(951_782_400), "20000229T000000Z");
        assert!(is_png(b"\x89PNG\r\n\x1a\nrest") && !is_png(b"GIF89a"));
    }
}
