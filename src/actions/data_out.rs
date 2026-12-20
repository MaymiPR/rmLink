//! Slice 3: data going out (`backup-size`, `backup`, `files-get`), byte for byte what `link.sh` sends. Their bytes are made by the
//! tablet's own tools, called with the same arguments as the link's script calls them: `tar` for the backup, `awk` for the
//! settings without their Wi-Fi networks, `cat` for a file, `du` and `df` for the sizes. This program decides what is sent and checks it; the tool writes it straight to the server,
//! so no file is ever held in memory here. `backup` runs under the tablet's lock, which `link.sh` takes, and
//! under which it finishes a cut-off trial or swap before it hands over: this program only checks the hand-over
//! ([`crate::safety::held`]) and stops at its safe points. The backup stops nothing; the interface keeps running.
//!
//! The script's quirks are kept on purpose, so the bytes stay the same:
//! - a settings file that is a link is followed, and a work copy left by a run that was cut off is written over in
//!   place, keeping its mode (the script's `>` redirection);
//! - a section header is read only when the line is exactly `[name]`: `[WifiNetworks] ` with a space after it, or
//!   with a carriage return, is not a Wi-Fi header (the script's awk program, run as it is);
//! - a NUL byte in the path a download asks for is left out, as the tablet's shell `read` leaves it out;
//! - what a file holds is judged twice, before and after the check that it is a file, as the script does.

use super::Action;
use crate::{facts, safety, say, sys};

mod tool;

pub const ACTIONS: &[Action] = &[
    Action {
        name: "backup-size",
        words: (0, 0),
        run: run_backup_size,
    },
    Action {
        name: "backup",
        words: (0, 0),
        run: run_backup,
    },
    Action {
        name: "files-get",
        words: (0, 0),
        run: run_files_get,
    },
];

fn run_backup_size(_: &[&str]) -> u8 {
    say(&backup_size());
    0
}

fn run_backup(_: &[&str]) -> u8 {
    match safety::held() {
        Ok(held) => backup(&held),
        Err(r) => r.report(),
    }
}

fn run_files_get(_: &[&str]) -> u8 {
    files_get(&mut std::io::stdin().lock())
}
use std::ffi::OsStr;
use std::io::BufRead;
use std::path::Path;

pub const DOCS: &str = "/home/root/.local/share/remarkable/xochitl";
pub const CONF: &str = "/home/root/.config/remarkable/xochitl.conf";
pub const SEND: &str = "/home/root/.homecloud/send";
/// The script's awk program: every line but those of a `[wifinetworks]` section, in any case.
pub const NO_WIFI: &str =
    "/^\\[/ { skip = (tolower(substr($0, 2, length($0) - 2)) == \"wifinetworks\") } !skip";

/// `backup-size`: how much a backup holds and the room left, in KiB, read only; as `du -sk` and `df -kP` say them.
pub fn backup_size() -> String {
    let docs = sys::at(DOCS);
    let (du, _) = tool::run_status("du", &["-sk".as_ref(), docs.as_os_str()]);
    let used = String::from_utf8(tool::trim_breaks(first_fields(&du))).unwrap_or_default();
    let used = if used.is_empty() { "0".into() } else { used };
    let free = facts::free_kb(&sys::at("/home/root/"));
    let free = if free.is_empty() { "0".into() } else { free };
    format!("homecloud-link backup-size used={used} free={free}")
}

/// awk's `{ print $1 }`: the first field of each line, one line each, the last one ended too.
fn first_fields(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let body = text.strip_suffix(b"\n").unwrap_or(text);
    if text.is_empty() {
        return out;
    }
    for line in body.split(|&c| c == b'\n') {
        let first = line
            .split(|c| matches!(c, b' ' | b'\t'))
            .find(|f| !f.is_empty())
            .unwrap_or(b"");
        out.extend_from_slice(first);
        out.push(b'\n');
    }
    out
}

/// `backup`: the documents and the settings as one tar on the standard output and nothing else. The interface
/// keeps running; what it wrote is flushed first. The settings go as a copy without their Wi-Fi networks, under
/// `.homecloud/send/`, removed again however the run ends. Its exit code is tar's, as in the script; a signal of the
/// trap ends the tool that runs, and at the next safe point the run ends with 1 and nothing more said, the copy
/// removed and every guard let go.
fn backup(held: &safety::Held) -> u8 {
    if !sys::at(DOCS).is_dir() {
        eprintln!("homecloud-link: the tablet has no documents folder");
        return 4;
    }
    tool::sync();
    if let Err(r) = held.go_on() {
        return r.report();
    }
    let home = sys::at("/home/root/");
    let send = sys::at(SEND);
    let part = send.join("xochitl.conf");
    let mut args: Vec<&OsStr> = vec![
        "-cf".as_ref(),
        "-".as_ref(),
        ".local/share/remarkable/xochitl".as_ref(),
    ];
    let copied = sys::at(CONF).is_file();
    if copied {
        if let Err(e) = send_folder(&send) {
            eprintln!("homecloud-link: the settings could not be copied: {e}");
            return 4;
        }
        let ok = no_wifi(&sys::at(CONF), &part);
        if !ok {
            let _ = std::fs::remove_file(&part);
            return match held.go_on() {
                Ok(()) => 4,
                Err(r) => r.report(),
            };
        }
        args.push(".homecloud/send/xochitl.conf".as_ref());
    }
    let code = match held.go_on() {
        Ok(()) => tool::stream(
            "tar",
            &args,
            tool::With {
                dir: Some(&home),
                held: true,
                ..Default::default()
            },
        ),
        Err(r) => r.report(),
    };
    if copied {
        let _ = std::fs::remove_file(&part);
    }
    // a signal while tar ran: the safe point after it, where the script's trap would have run
    match held.go_on() {
        Ok(()) => code,
        Err(r) => r.report(),
    }
}

/// `mkdir -p` and `chmod 700` of the folder the copy goes in.
fn send_folder(send: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(send)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(send, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// The settings without their Wi-Fi section into `part`, by the tablet's awk and the script's program; `part` is
/// made for its owner alone (umask 077) or, when a cut-off run left one, written over in place. A signal while awk
/// runs ends it, and the caller removes `part`.
fn no_wifi(conf: &Path, part: &Path) -> bool {
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        open.mode(0o600);
    }
    let file = match open.open(part) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("homecloud-link: the settings could not be copied: {e}");
            return false;
        }
    };
    let with = tool::With {
        out: Some(file),
        held: true,
        ..Default::default()
    };
    tool::stream("awk", &[NO_WIFI.as_ref(), conf.as_os_str()], with) == 0
}

/// One line of the standard input as the script's `IFS= read -r` reads it: up to the line break, NUL bytes left
/// out. None when the input ended before anything was read.
pub fn read_line(input: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut line = Vec::new();
    let n = input.read_until(b'\n', &mut line).unwrap_or(0);
    let ended = line.last() == Some(&b'\n');
    if ended {
        line.pop();
    }
    line.retain(|&c| c != 0);
    // `read -r one || [ -n "$one" ]`: no break at the end is enough while something was read
    (n > 0 && (ended || !line.is_empty())).then_some(line)
}

/// A path the link takes: absolute, printable ASCII only, at most 1024 bytes, without `.` or `..` parts or `//`.
pub fn plain_path(p: &[u8]) -> bool {
    let s = match std::str::from_utf8(p) {
        Ok(s) => s,
        Err(_) => return false,
    };
    s.starts_with('/')
        && !s.contains("/./")
        && !s.contains("/../")
        && !s.ends_with("/.")
        && !s.ends_with("/..")
        && !s.contains("//")
        && s.bytes().all(|c| (b' '..=b'~').contains(&c))
        && s.len() <= 1024
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Holds {
    /// keys, the link's own files, passwords and Wi-Fi: never sent
    Kept,
    /// settings that hold a cloud token: sent only when asked twice
    Token,
    Plain,
}

/// A shell `case` pattern with `*` only, which matches any run of bytes, `/` included.
fn glob(pat: &[u8], s: &[u8]) -> bool {
    let (mut p, mut i, mut star, mut mark) = (0, 0, None, 0);
    while i < s.len() {
        if p < pat.len() && pat[p] == b'*' {
            star = Some(p);
            mark = i;
            p += 1;
        } else if p < pat.len() && pat[p] == s[i] {
            p += 1;
            i += 1;
        } else if let Some(st) = star {
            p = st + 1;
            mark += 1;
            i = mark;
        } else {
            return false;
        }
    }
    pat[p..].iter().all(|&c| c == b'*')
}

/// A tablet path in a pattern, where the script names it (the harness moves `/home/root/` and `/sys/` only).
fn at(path: &str) -> String {
    sys::at(path).to_string_lossy().into_owned()
}

/// What a file holds, by where it really is (the tablet's `realpath`, else the path as asked), as the script's
/// `secret`.
pub fn holds(asked: &str) -> Holds {
    let (out, ok) = tool::run_status("realpath", &[asked.as_ref()]);
    let real = if ok {
        tool::trim_breaks(out)
    } else {
        asked.as_bytes().to_vec()
    };
    holds_at(asked.as_bytes(), &real)
}

/// The patterns of `secret`, given the path asked for and where it really is.
pub fn holds_at(asked: &[u8], real: &[u8]) -> Holds {
    // a process's open and mapped files, by the path asked for as well: what they lead to may be gone
    for p in [asked, real] {
        for pat in ["/proc/*/fd/*", "/proc/*/fdinfo/*", "/proc/*/map_files/*"] {
            if glob(pat.as_bytes(), p) {
                return Holds::Kept;
            }
        }
    }
    let kept = [
        format!("{}*", at("/home/root/.ssh/")),
        format!("{}*", at("/home/root/.homecloud/")),
        "/etc/dropbear/*".into(),
        "/etc/ssh/*".into(),
        "*.key".into(),
        "*_key".into(),
        "*/id_rsa".into(),
        "*/id_ecdsa".into(),
        "*/id_ed25519".into(),
        "*/id_dsa".into(),
        "/etc/shadow".into(),
        "/etc/gshadow".into(),
        "/etc/shadow-".into(),
        "/etc/gshadow-".into(),
        "*/system-connections/*".into(),
        "*/wpa_supplicant*.conf".into(),
        "/var/lib/tailscale/*".into(),
        "*/tailscaled.state".into(),
        "/proc/*/environ".into(),
        "/proc/*/mem".into(),
        "/proc/*/pagemap".into(),
        "/proc/kcore".into(),
        format!("{}*", at("/sys/firmware/")),
        "*.pem".into(),
        // the interface's settings hold the Wi-Fi passwords besides the cloud token
        "*/xochitl.conf".into(),
        "*/xochitl.conf.*".into(),
    ];
    if kept.iter().any(|p| glob(p.as_bytes(), real)) {
        return Holds::Kept;
    }
    let token = [
        format!("{}*", at("/home/root/.config/remarkable/")),
        format!("{}*/config.qml", at("/home/root/.config/")),
    ];
    if token.iter().any(|p| glob(p.as_bytes(), real)) {
        return Holds::Token;
    }
    Holds::Plain
}

const KEPT_BACK: &str =
    "homecloud-link: kept back: it holds a key, a password or the link's own files";

/// `files-get`: the file the input's first line names, sent as it is by the tablet's `cat`. A file that holds a key
/// or the link's own files is never sent; one that holds a cloud token only when the second line is `confirmed`.
pub fn files_get(input: &mut impl BufRead) -> u8 {
    let Some(one) = read_line(input) else {
        eprintln!("homecloud-link: no path");
        return 2;
    };
    let asked = read_line(input).unwrap_or_default();
    if !plain_path(&one) {
        eprintln!("homecloud-link: not a path the link takes");
        return 2;
    }
    // plain_path took printable ASCII only
    let one = String::from_utf8(one).unwrap_or_default();
    // what is kept back first, so whether it is there is not said either
    if holds(&one) == Holds::Kept {
        eprintln!("{KEPT_BACK}");
        return 2;
    }
    if !Path::new(&one).is_file() {
        eprintln!("homecloud-link: not a file");
        return 4;
    }
    match holds(&one) {
        Holds::Kept => {
            eprintln!("{KEPT_BACK}");
            return 2;
        }
        Holds::Token if asked != b"confirmed" => {
            eprintln!("homecloud-link: it holds a cloud token: confirm to download it");
            return 7;
        }
        _ => {}
    }
    tool::stream("cat", &["--".as_ref(), one.as_ref()], tool::With::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_as_read_reads_it() {
        let r = |b: &[u8]| {
            let mut c = std::io::Cursor::new(b.to_vec());
            (read_line(&mut c), read_line(&mut c))
        };
        assert_eq!(r(b""), (None, None));
        assert_eq!(r(b"\n"), (Some(vec![]), None));
        assert_eq!(r(b"/a"), (Some(b"/a".to_vec()), None));
        assert_eq!(
            r(b"/a b \\x\nconfirmed\n"),
            (Some(b"/a b \\x".to_vec()), Some(b"confirmed".to_vec()))
        );
        assert_eq!(r(b"/a\0b\n"), (Some(b"/ab".to_vec()), None));
        assert_eq!(r(b"\0"), (None, None));
        assert_eq!(
            r(b"/a\r\nconfirmed\r\n"),
            (Some(b"/a\r".to_vec()), Some(b"confirmed\r".to_vec()))
        );
    }

    #[test]
    fn paths_the_link_takes() {
        for ok in [
            "/",
            "/a",
            "/a/",
            "/a b/c d",
            "/a/.b",
            "/a/..b",
            "/a/b.",
            "/$x*[y]'\"\\",
        ] {
            assert!(plain_path(ok.as_bytes()), "{ok}");
        }
        let long = format!("/{}", "a".repeat(1023));
        assert!(plain_path(long.as_bytes()) && !plain_path(format!("{long}a").as_bytes()));
        for no in [
            "", "a", "./a", "/a/./b", "/a/../b", "/a/.", "/a/..", "/.", "/..", "//a", "/a//b",
            "/a\tb", "/a\x7fb", "/é",
        ] {
            assert!(!plain_path(no.as_bytes()), "{no:?}");
        }
        assert!(!plain_path(b"/a\xffb"));
    }

    #[test]
    fn a_pattern_as_case_matches_it() {
        assert!(glob(b"*", b"") && glob(b"*.key", b"/a/b.key") && !glob(b"*.key", b"/a/b.keys"));
        assert!(
            glob(b"/proc/*/fd/*", b"/proc/1/task/2/fd/3") && !glob(b"/proc/*/fd/*", b"/proc/1/fd")
        );
        assert!(glob(
            b"*/wpa_supplicant*.conf",
            b"/etc/wpa_supplicant-wlan0.conf"
        ));
        assert!(glob(b"/etc/shadow", b"/etc/shadow") && !glob(b"/etc/shadow", b"/etc/shadow-"));
    }

    #[test]
    fn what_a_file_holds() {
        let h = |p: &str| holds_at(p.as_bytes(), p.as_bytes());
        for kept in [
            "/home/root/.ssh/authorized_keys",
            "/home/root/.homecloud/link.sh",
            "/etc/dropbear/dropbear_ed25519_host_key",
            "/home/root/x.pem",
            "/home/root/id_ed25519",
            "/proc/1/environ",
            "/proc/kcore",
            "/sys/firmware/efi",
            "/home/root/.config/remarkable/xochitl.conf",
            "/home/root/xochitl.conf.20261217T165439Z.0",
            "/etc/NetworkManager/system-connections/home",
            "/var/lib/tailscale/tailscaled.state",
        ] {
            assert_eq!(h(kept), Holds::Kept, "{kept}");
        }
        for token in [
            "/home/root/.config/remarkable/other.conf",
            "/home/root/.config/x/config.qml",
        ] {
            assert_eq!(h(token), Holds::Token, "{token}");
        }
        for plain in [
            "/home/root/notes.txt",
            "/etc/os-release",
            "/home/root/.config/x/y.qml",
            "/proc/1/status",
        ] {
            assert_eq!(h(plain), Holds::Plain, "{plain}");
        }
        // by the path asked for too, where it leads nowhere a pattern names
        assert_eq!(holds_at(b"/proc/self/fd/0", b"/dev/pts/0"), Holds::Kept);
        // by where it really is: a link to a key
        assert_eq!(
            holds_at(b"/home/root/k", b"/home/root/.ssh/id"),
            Holds::Kept
        );
    }

    #[test]
    fn the_wifi_program_is_the_scripts() {
        assert_eq!(
            NO_WIFI,
            r#"/^\[/ { skip = (tolower(substr($0, 2, length($0) - 2)) == "wifinetworks") } !skip"#
        );
    }

    #[test]
    fn first_fields_as_awk_prints_them() {
        assert_eq!(first_fields(b""), b"");
        assert_eq!(first_fields(b"812\t/x\n"), b"812\n");
        assert_eq!(first_fields(b"  7 a\n\n9"), b"7\n\n9\n");
    }
}
