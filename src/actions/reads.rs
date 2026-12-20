//! Slice 2: the read-only actions (`system`, `pieces`, `configs`, `clients`, `guard`, `steady`, `vellum-state`,
//! `vellum-log`, `os-state`, `files-list`, `replaced-list`, `conf-read`, `templates`, `program`, `installed`, `token`,
//! `tripletap-version` and the `state` forms of Keep awake, Tailscale and Tailnet SSH). They write nothing.
//!
//! Only this slice edits this file. Its actions go in `ACTIONS`; helpers it alone needs go here too (or in a
//! submodule `src/actions/reads/`). Anything that touches the lock, the start notes, the crash guard's masks or the
//! stopped marker goes through [`crate::safety`], never code of its own.
//!
//! Each prints what the arm of the same name in `tablet/link.sh` prints, byte for byte, with its exit code, and each
//! is proven against that arm by the harness (`tests/cases/2-*.sh`). Where the script's way of reading something has
//! a quirk, it is kept here and said where it is.

use super::Action;
use crate::{facts, sys};
use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};

const CONF: &str = "/home/root/.config/remarkable/xochitl.conf";
const XOVI: &str = "/home/root/xovi/exthome/qt-resource-rebuilder";
const APPLOAD: &str = "/home/root/xovi/exthome/appload";
const PROXY: &str = "/home/root/rmfakecloud/install.sh";
const PROXY_RS: &str = "/home/root/rmfakecloud/rmfakecloud-proxy";
const PROXY_YML: &str = "/home/root/rmfakecloud/proxy.yml";
const TRIPLETAP: &str = "/home/root/xovi-tripletap";
const TRIPLETAP_RS: &str = "/home/root/xovi-tripletap/xovi-tripletap";
const KEEPAWAKE: &str = "/home/root/rmkeepawake/rmkeepawake";
const VELLUM: &str = "/home/root/.vellum";
const VSTATE: &str = "/home/root/.homecloud/vellum";
const TS: &str = "/home/root/.homecloud/tailscale";
const TSHOOK: &str = "/home/root/xovi/scripts/post-start/homecloud-tailscale.sh";
const ETC_UNITS: &str = "/etc/systemd/system";
const TSUNIT: &str = "homecloud-tailscaled.service";
const JOURNAL: &str = "/home/root/.homecloud/swap.journal";
const OWNER: &str = "/run/homecloud-link.guard";
const SSH_HOOK: &str = "/home/root/xovi/scripts/post-start/homecloud-ssh.sh";

pub const ACTIONS: &[Action] = &[
    Action {
        name: "token",
        words: (0, 0),
        run: |_| token(),
    },
    Action {
        name: "installed",
        words: (0, 0),
        run: |_| installed(),
    },
    Action {
        name: "templates",
        words: (0, 0),
        run: |_| templates(),
    },
    Action {
        name: "program",
        words: (0, 0),
        run: |_| program(),
    },
    Action {
        name: "tripletap-version",
        words: (0, 0),
        run: |_| tripletap_version(),
    },
    Action {
        name: "system",
        words: (0, 0),
        run: |_| system(),
    },
    Action {
        name: "pieces",
        words: (0, 0),
        run: |_| pieces(),
    },
    Action {
        name: "configs",
        words: (0, 0),
        run: |_| configs(),
    },
    Action {
        name: "clients",
        words: (0, 0),
        run: |_| clients(),
    },
    Action {
        name: "guard",
        words: (0, 0),
        run: |_| guard(),
    },
    Action {
        name: "steady",
        words: (0, 0),
        run: |_| steady(),
    },
    Action {
        name: "vellum-state",
        words: (0, 0),
        run: |_| vellum_state(),
    },
    Action {
        name: "vellum-log",
        words: (0, 0),
        run: |_| vellum_log(),
    },
    Action {
        name: "os-state",
        words: (0, 0),
        run: |_| os_state(),
    },
    Action {
        name: "files-list",
        words: (0, 0),
        run: |_| files_list_input(),
    },
    Action {
        name: "replaced-list",
        words: (0, 0),
        run: |_| replaced_list(),
    },
    Action {
        name: "conf-read",
        words: (0, 0),
        run: |_| conf_read(),
    },
    // Slice 7 takes this name over with its writing verbs: it moves the row into its own table in the same pull
    // request and calls this function for the read-only word.
    Action {
        name: "tailscale-setup",
        words: (1, 1),
        run: |w| one(w, "tailscale-setup", "state", tailscale_state),
    },
    // Slice 7 takes this name over with its writing verbs: it moves the row into its own table in the same pull
    // request and calls this function for the read-only word.
    Action {
        name: "tailnet-ssh",
        words: (1, 1),
        run: |w| one(w, "tailnet-ssh", "state", tailnet_ssh_state),
    },
    // Slice 7 takes this name over with its writing verbs: it moves the row into its own table in the same pull
    // request and calls this function for the read-only word.
    Action {
        name: "keepawake",
        words: (1, 1),
        run: |w| one(w, "keepawake", "status", keepawake_status),
    },
];

/// `files-list`, its folder read from the input.
fn files_list_input() -> u8 {
    files_list(&mut std::io::stdin().lock())
}

/// An action of one word whose read-only form is this slice's (`state`, `status`); its other words write, and are
/// the slices' that port them (the script runs them until then and never hands them here).
fn one(words: &[&str], name: &str, read: &str, run: fn() -> u8) -> u8 {
    if words == [read] {
        run()
    } else {
        fail(
            &format!(
                "rmlink: {name} {} is not this program's yet",
                words.join(" ")
            ),
            2,
        )
    }
}

// ---- reading, as the shell's tools read ----

/// The output's one line: the bytes and a line break.
fn say(line: &[u8]) {
    crate::say_bytes(&[line, b"\n"].concat());
}

fn fail(message: &str, code: u8) -> u8 {
    eprintln!("{message}");
    code
}

/// A file on the tablet, whole; None when it cannot be read.
fn read(path: &str) -> Option<Vec<u8>> {
    std::fs::read(sys::at(path)).ok()
}

/// `tr -dc SET <file`: the bytes of the set; nothing when the file cannot be read.
fn keep(bytes: &[u8], set: impl Fn(u8) -> bool) -> Vec<u8> {
    bytes.iter().copied().filter(|&c| set(c)).collect()
}

/// `$(...)`: without its trailing line breaks.
fn chomp(mut bytes: Vec<u8>) -> Vec<u8> {
    while bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    bytes
}

/// The script's `clean`: `tr -dc 'A-Za-z0-9./_-' | cut -c1-64`.
fn clean(bytes: &[u8]) -> Vec<u8> {
    let mut k = keep(bytes, |c| c.is_ascii_alphanumeric() || b"./_-".contains(&c));
    k.truncate(64);
    k
}

/// The lines as sed, awk and grep read them: a last line without its line break is a line too.
fn lines(bytes: &[u8]) -> Vec<&[u8]> {
    if bytes.is_empty() {
        return Vec::new();
    }
    let b = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    b.split(|&c| c == b'\n').collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// `sha256sum FILE | cut -d' ' -f1`: empty when it cannot be read.
fn sum_of(path: &Path) -> String {
    std::fs::read(path).map(|b| sha256(&b)).unwrap_or_default()
}

/// The script's `sum`: a regular file's sha256, else none.
fn sum_or_none(path: &str) -> String {
    let p = sys::at(path);
    if p.is_file() {
        sum_of(&p)
    } else {
        "none".into()
    }
}

/// A program's output, its trailing line breaks gone (`$(...)`): empty when it cannot be run.
fn said(tool: impl AsRef<OsStr>, args: &[&str]) -> Vec<u8> {
    let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
    chomp(sys::output(tool.as_ref(), &args).0)
}

/// Whether a program ends with exit code 0.
fn ok(tool: &str, args: &[&str]) -> bool {
    let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
    sys::output(tool.as_ref(), &args).1 == 0
}

fn uname() -> Vec<u8> {
    said("uname", &["-m"])
}

/// `[ -e PATH ]`, through links.
fn exists(path: &Path) -> bool {
    std::fs::metadata(path).is_ok()
}

fn yes_no(b: bool) -> &'static [u8] {
    if b {
        b"yes"
    } else {
        b"no"
    }
}

/// A line of `name=value` words, as the script's `echo` joins them.
struct Line(Vec<u8>);

impl Line {
    fn new(head: &str) -> Line {
        Line(head.as_bytes().to_vec())
    }
    fn word(mut self, name: &str, value: impl AsRef<[u8]>) -> Line {
        self.0.push(b' ');
        self.0.extend_from_slice(name.as_bytes());
        self.0.push(b'=');
        self.0.extend_from_slice(value.as_ref());
        self
    }
    fn plain(mut self, word: impl AsRef<[u8]>) -> Line {
        self.0.push(b' ');
        self.0.extend_from_slice(word.as_ref());
        self
    }
}

/// `${v:-word}`.
fn or(v: Vec<u8>, word: &str) -> Vec<u8> {
    if v.is_empty() {
        word.as_bytes().to_vec()
    } else {
        v
    }
}

/// `sed -n 's/^PREFIX//p' FILE`: the rest of each line that starts with it, the lines joined by line breaks.
fn after_each(bytes: &[u8], prefix: &[u8]) -> Vec<u8> {
    lines(bytes)
        .into_iter()
        .filter_map(|l| l.strip_prefix(prefix))
        .collect::<Vec<_>>()
        .join(&b'\n')
}

/// The paths in the folder `dir` that the shell's glob `prefix*suffix` gives (no hidden names), in the glob's
/// order.
fn glob(dir: &Path, prefix: &[u8], suffix: &[u8]) -> Vec<PathBuf> {
    let mut names: Vec<Vec<u8>> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().into_encoded_bytes())
                .filter(|n| {
                    !n.starts_with(b".")
                        && n.len() >= prefix.len() + suffix.len()
                        && n.starts_with(prefix)
                        && n.ends_with(suffix)
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
        .into_iter()
        .map(|n| dir.join(sys::path_of(&n)))
        .collect()
}

fn name_of(path: &Path) -> Vec<u8> {
    path.file_name()
        .map(|n| n.as_encoded_bytes().to_vec())
        .unwrap_or_default()
}

// ---- the actions ----

/// `token`: whether the interface still holds a device token, never the token itself.
fn token() -> u8 {
    let yes = read(CONF).is_some_and(|b| {
        lines(&b)
            .iter()
            .any(|l| l.starts_with(b"devicetoken=") && l.len() > 12)
    });
    say(if yes {
        b"homecloud-link token yes"
    } else {
        b"homecloud-link token no"
    });
    0
}

/// `installed`: the sha256 of the Go proxy's installer, or none.
fn installed() -> u8 {
    let p = sys::at(PROXY);
    if p.is_file() {
        say(format!("homecloud-link installed {}", sum_of(&p)).as_bytes());
    } else {
        say(b"homecloud-link installed none");
    }
    0
}

/// `templates`: the page templates as the tablet's own `tar` streams them, with the same words in the same folder.
/// Without the folder the script's `cd` fails in the shell's own words; here the words are rmlink's, with the same
/// exit code 1.
fn templates() -> u8 {
    let dir = sys::at("/usr/share/remarkable/templates");
    if !dir.is_dir() {
        return fail("rmlink: no templates folder", 1);
    }
    let names: Vec<Vec<u8>> = glob(&dir, b"", b".template")
        .iter()
        .map(|p| name_of(p))
        .collect();
    let mut args: Vec<PathBuf> = ["-cf", "-", "--"].iter().map(PathBuf::from).collect();
    if names.is_empty() {
        // an unmatched glob stays as it is written, as the shell leaves it
        args.push("*.template".into());
    } else {
        args.extend(names.iter().map(|n| sys::path_of(n)));
    }
    let args: Vec<&OsStr> = args.iter().map(|a| a.as_os_str()).collect();
    sys::call("tar".as_ref(), &args, sys::To::Both, Some(&dir)) as u8
}

/// `program`: the interface's program, as `cat` gives it.
fn program() -> u8 {
    let p = sys::at("/usr/bin/xochitl");
    let mut f = match std::fs::File::open(&p) {
        Ok(f) => f,
        Err(e) => {
            return fail(
                &format!("cat: can't open '{}': {}", p.display(), os_error(&e)),
                1,
            )
        }
    };
    let mut out = std::io::stdout().lock();
    match std::io::copy(&mut f, &mut out).and_then(|_| out.flush()) {
        Ok(()) => 0,
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => std::process::exit(1),
        Err(e) => fail(&format!("cat: read error: {}", os_error(&e)), 1),
    }
}

/// The system's words for an error, as a C program says them.
fn os_error(e: &std::io::Error) -> String {
    let s = e.to_string();
    match s.find(" (os error ") {
        Some(i) => s[..i].to_string(),
        None => s,
    }
}

/// Triple-tap's version while its service is enabled, or empty.
fn tripletap_running() -> Vec<u8> {
    keep(
        &read(&format!("{TRIPLETAP}/version.txt")).unwrap_or_default(),
        |c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-',
    )
}

/// `tripletap-version`: triple-tap's version when its service is enabled, or none.
fn tripletap_version() -> u8 {
    let v = tripletap_running();
    if !v.is_empty()
        && ok(
            "systemctl",
            &["is-enabled", "--quiet", "xovi-tripletap.service"],
        )
    {
        say(&Line::new("homecloud-link tripletap").plain(v).0);
    } else {
        say(b"homecloud-link tripletap none");
    }
    0
}

/// The script's `ts_up`: Tailscale up while its daemon answers as running, down where a tailscale program is there
/// but not up, none without one.
fn ts_up() -> &'static str {
    let own = sys::at(&format!("{TS}/bin/tailscale"));
    let cli = if sys::executable(&own) {
        Some(own)
    } else {
        sys::which("tailscale")
    }
    .or_else(|| {
        let v = sys::at("/home/root/.vellum/bin/tailscale");
        sys::executable(&v).then_some(v)
    });
    let Some(cli) = cli else { return "none" };
    let out = sys::output_within(10, cli.as_os_str(), &["status", "--json"]).0;
    if lines(&out).iter().any(|l| backend_running(l)) {
        "up"
    } else {
        "down"
    }
}

/// grep's `"BackendState"[[:space:]]*:[[:space:]]*"Running"` in one line.
fn backend_running(line: &[u8]) -> bool {
    let key = b"\"BackendState\"";
    let space = |c: &u8| matches!(c, b' ' | b'\t' | b'\r' | b'\x0b' | b'\x0c');
    (0..line.len()).any(|i| {
        let Some(rest) = line[i..].strip_prefix(key.as_slice()) else {
            return false;
        };
        let rest = &rest[rest.iter().take_while(|c| space(c)).count()..];
        let Some(rest) = rest.strip_prefix(b":") else {
            return false;
        };
        let rest = &rest[rest.iter().take_while(|c| space(c)).count()..];
        rest.starts_with(b"\"Running\"")
    })
}

/// `system`: what the tablet's system is doing, one line of name=value. Starts and stops nothing.
fn system() -> u8 {
    let os = clean(&keep(
        &after_each(
            &read("/etc/os-release").unwrap_or_default(),
            b"IMG_VERSION=",
        ),
        |c| c != b'"',
    ));
    let rootdev = sys::at("/usr/sbin/rootdev");
    let (mut active, mut next) = (b"none".to_vec(), b"none".to_vec());
    if sys::executable(&rootdev) {
        active = clean(&said(&rootdev, &["--active"]));
        next = clean(&said(&rootdev, &["--next-boot"]));
    }
    let pending = clean(&read("/sys/devices/platform/lpgpr/swu_status").unwrap_or_default());
    let conf = read(CONF).unwrap_or_default();
    let conf_lines = lines(&conf);
    let auto = if conf_lines
        .iter()
        .any(|l| l.len() >= 16 && l[..16].eq_ignore_ascii_case(b"AutoUpdate=false"))
    {
        "off"
    } else {
        "on"
    };
    let engine = clean(&said("systemctl", &["is-active", "update-engine.service"]));
    let enabled = clean(&said("systemctl", &["is-enabled", "update-engine.service"]));
    let hashtab = sys::at(&format!("{XOVI}/hashtab"));
    let head = if hashtab.is_file() {
        let mut b = std::fs::read(&hashtab).unwrap_or_default();
        b.truncate(128);
        hex(&b)
    } else {
        String::new()
    };
    let running: &[u8] = match sys::output("pidof".as_ref(), &["xochitl"]) {
        (p, 0) => {
            let p = String::from_utf8_lossy(&chomp(p)).into_owned();
            let maps = std::fs::read(sys::at(&format!("/proc/{p}/maps"))).unwrap_or_default();
            if maps.windows(4).any(|w| w == b"xovi") {
                b"yes"
            } else {
                b"no"
            }
        }
        _ => b"none",
    };
    let has = |p: &str| yes_no(exists(&sys::at(p)));
    let db = sys::at(&format!("{VELLUM}/lib/apk/db/installed"));
    let dbb = if db.is_file() {
        Some(std::fs::read(&db).unwrap_or_default())
    } else {
        None
    };
    let ver = |n: &[u8]| {
        dbb.as_deref()
            .map(|b| apk_version(b, n))
            .unwrap_or_default()
    };
    let vellumos = clean(&read(&format!("{VELLUM}/state/osver")).unwrap_or_default());
    let converter = said("systemctl", &["is-active", "rm-convert"]);
    let webui = lines(&conf)
        .into_iter()
        .find_map(|l| l.strip_prefix(b"WebInterfaceEnabled="))
        .unwrap_or_default()
        .to_vec();
    let sleep = if conf_lines
        .iter()
        .any(|l| l.starts_with(b"SleepScreenPath=") && l.len() > 16)
    {
        "custom"
    } else {
        "default"
    };
    let l = Line::new("homecloud-link system")
        .word("os", or(os, "none"))
        .word("active", or(active, "none"))
        .word("next", or(next, "none"))
        .word("pending", or(pending, "none"))
        .word("autoupdate", auto)
        .word("engine", or(engine, "none"))
        .word("engineboot", or(enabled, "none"))
        .word("mods", running)
        .word("xovi", has("/home/root/xovi/xovi.so"))
        .word("xoviversion", ver(b"xovi"))
        .word(
            "qrr",
            has("/home/root/xovi/extensions.d/qt-resource-rebuilder.so"),
        )
        .word("qrrversion", ver(b"qt-resource-rebuilder"))
        .word("appload", has("/home/root/xovi/extensions.d/appload.so"))
        .word("apploadversion", ver(b"appload"))
        .word("hashtab", yes_no(exists(&hashtab)))
        .word("vellum", has("/home/root/.vellum/bin/vellum"))
        .word("vellumversion", ver(b"vellum"))
        .word("vellumos", vellumos)
        .word("hashtabhead", head)
        .word("converter", converter)
        .word("webui", webui)
        .word("sleepscreen", sleep)
        .word("tailscale", ts_up());
    say(&l.0);
    0
}

/// The version apk's database gives the package `name` (its first `V:` after a `P:` that names it), cleaned.
fn apk_version(db: &[u8], name: &[u8]) -> Vec<u8> {
    let mut p: &[u8] = b"";
    for l in lines(db) {
        if let Some(x) = l.strip_prefix(b"P:") {
            p = x;
        }
        if let Some(v) = l.strip_prefix(b"V:") {
            if p == name {
                return clean(v);
            }
        }
    }
    Vec::new()
}

/// The script's `rs_said`: a Rust tool's version from its status line (which only reads), "+repair" when the line
/// says repair=needed, unknown when it says no version.
fn rs_said(program: &Path, name: &str) -> Vec<u8> {
    let out = sys::output_within(10, program.as_os_str(), &["status"]).0;
    let head = format!("{name} status ");
    let line = lines(&out)
        .into_iter()
        .rfind(|l| l.starts_with(head.as_bytes()))
        .unwrap_or_default();
    // sed's greedy `.* version=`: the last of them
    let mut v = Vec::new();
    if let Some(i) = line.windows(9).rposition(|w| w == b" version=") {
        v = line[i + 9..]
            .iter()
            .copied()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == b'.' || *c == b'-')
            .collect();
    }
    if line.split(|&c| c == b' ').any(|w| w == b"repair=needed") {
        v = [or(v, "unknown"), b"+repair".to_vec()].concat();
    }
    or(v, "unknown")
}

/// The script's `ts_said`: the link's own Tailscale by its version (+repair where the hook that starts it at boot is
/// gone), Vellum's by its unit, or none (nobuild on a board without a pinned archive).
fn ts_said() -> Vec<u8> {
    if sys::executable(&sys::at(&format!("{TS}/bin/tailscaled"))) {
        let mut v = keep(&read(&format!("{TS}/version")).unwrap_or_default(), |c| {
            c.is_ascii_digit() || c == b'.'
        });
        let hooked =
            sys::at(TSHOOK).is_file() && sys::at(&format!("{ETC_UNITS}/{TSUNIT}")).is_file();
        if !hooked {
            v = [or(v, "unknown"), b"+repair".to_vec()].concat();
        }
        return or(v, "unknown");
    }
    // the unit's line names Vellum's daemon by its path on the tablet
    let want = [
        b"ExecStart=".as_slice(),
        sys::at("/home/root/.vellum/bin/tailscaled")
            .as_os_str()
            .as_encoded_bytes(),
        b" ",
    ]
    .concat();
    let unit = read("/etc/systemd/system/tailscaled.service").unwrap_or_default();
    if lines(&unit).iter().any(|l| l.starts_with(&want)) {
        return b"vellum".to_vec();
    }
    match uname().as_slice() {
        b"aarch64" | b"armv7l" => b"none".to_vec(),
        _ => b"nobuild".to_vec(),
    }
}

/// `pieces`: what is installed of each piece the link puts on the tablet.
fn pieces() -> u8 {
    let mut v = tripletap_running();
    if !ok(
        "systemctl",
        &["is-enabled", "--quiet", "xovi-tripletap.service"],
    ) {
        v.clear();
    }
    let proxyrs = if sys::executable(&sys::at(PROXY_RS)) && sys::at(PROXY_YML).is_file() {
        rs_said(&sys::at(PROXY_RS), "rmfakecloud-proxy")
    } else {
        b"none".to_vec()
    };
    let tripletaprs = if sys::executable(&sys::at(TRIPLETAP_RS)) {
        rs_said(&sys::at(TRIPLETAP_RS), "xovi-tripletap")
    } else {
        b"none".to_vec()
    };
    let keepawake = if sys::executable(&sys::at(KEEPAWAKE)) {
        rs_said(&sys::at(KEEPAWAKE), "rmkeepawake")
    } else if uname() != b"aarch64" {
        b"nobuild".to_vec()
    } else {
        b"none".to_vec()
    };
    let l = Line::new("homecloud-link pieces")
        .word(
            "homecloud",
            sum_or_none(&format!("{XOVI}/homecloud-3.29.qmd")),
        )
        .word("pairing", sum_or_none(&format!("{XOVI}/pairing-3.29.qmd")))
        .word(
            "rmobsidian",
            sum_or_none(&format!("{XOVI}/rmobsidian-3.29.qmd")),
        )
        .word(
            "rmpaprika",
            sum_or_none(&format!("{APPLOAD}/rmpaprika/manifest.json")),
        )
        .word(
            "sidebar",
            sum_or_none(&format!("{XOVI}/rmpaprika-sidebar-3.29.qmd")),
        )
        .word("installer", sum_or_none(PROXY))
        .word("tripletap", or(v, "none"))
        .word("converter", sum_or_none("/home/root/rm-convert/rm-convert"))
        .word("proxyrs", proxyrs)
        .word("tripletaprs", tripletaprs)
        .word("keepawake", keepawake)
        .word("tailscale", ts_said());
    say(&l.0);
    0
}

/// sed's `s/^[[:space:]]*property string NAME:[[:space:]]*"\([^"]*\)".*/\1/p`: the quoted value of a property line.
fn property<'a>(line: &'a [u8], name: &str) -> Option<&'a [u8]> {
    let space = |c: &u8| matches!(c, b' ' | b'\t' | b'\r' | b'\x0b' | b'\x0c');
    let l = &line[line.iter().take_while(|c| space(c)).count()..];
    let l = l.strip_prefix(format!("property string {name}:").as_bytes())?;
    let l = &l[l.iter().take_while(|c| space(c)).count()..];
    let l = l.strip_prefix(b"\"")?;
    let end = l.iter().position(|&c| c == b'"')?;
    Some(&l[..end])
}

/// `configs`: each client's config.qml as the tablet has it: the address and the sha256 of the token, never the
/// token itself.
fn configs() -> u8 {
    let mut l = Line::new("homecloud-link configs");
    for c in ["homecloud", "rmobsidian", "rmpaprika"] {
        let f = sys::at(&format!("/home/root/.config/{c}/config.qml"));
        if !f.is_file() {
            l = l.plain(format!("{c}=none"));
            continue;
        }
        let b = std::fs::read(&f).unwrap_or_default();
        let ls = lines(&b);
        let mut url = keep(
            ls.iter()
                .find_map(|x| property(x, "url"))
                .unwrap_or_default(),
            |c| c.is_ascii_alphanumeric() || b".:/_~%-".contains(&c),
        );
        url.truncate(200);
        let tok = ls
            .iter()
            .find_map(|x| property(x, "token"))
            .unwrap_or_default();
        let sum = if tok.is_empty() {
            "none".to_string()
        } else {
            sha256(tok)
        };
        l = l.plain(
            [
                format!("{c}=").into_bytes(),
                or(url, "none"),
                b",".to_vec(),
                sum.into_bytes(),
            ]
            .concat(),
        );
    }
    say(&l.0);
    0
}

/// `clients`: the sha256 of each integration's main file, or none.
fn clients() -> u8 {
    let mut l = Line::new("homecloud-link clients");
    for f in [
        format!("{XOVI}/rmobsidian-3.29.qmd"),
        format!("{APPLOAD}/rmpaprika/manifest.json"),
        format!("{XOVI}/rmpaprika-sidebar-3.29.qmd"),
    ] {
        l = l.plain(sum_or_none(&f));
    }
    say(&l.0);
    0
}

/// `guard`: whether masks of the units that reboot the tablet were left behind: cleared just now (the marker the
/// clean-up of a dead run leaves, removed once said, as the script's arm removes it), held by a run still going
/// (the safety core's read-only `alive`), or none. The script clears a dead run's masks itself before any action
/// runs, so a dead run's file never reaches this program.
fn guard() -> u8 {
    let owner = sys::at(OWNER);
    let cleared = sys::at(&format!("{OWNER}.cleared"));
    let left = if cleared.is_file() {
        let _ = std::fs::remove_file(&cleared);
        "cleared"
    } else if owner.is_file() && crate::safety::Id::alive(&sys::read_value(&owner)) {
        "held"
    } else {
        "none"
    };
    say(format!("homecloud-link guard {left}").as_bytes());
    0
}

/// `steady`: whether the interface runs without failing by itself.
fn steady() -> u8 {
    let failing = || fail("homecloud-link: the interface is failing by itself", 3);
    if ok("systemctl", &["is-failed", "--quiet", "xochitl.service"]) {
        return failing();
    }
    let n = said(
        "systemctl",
        &["show", "-p", "NRestarts", "--value", "xochitl.service"],
    );
    if !n.is_empty() && n != b"0" {
        return failing();
    }
    say(b"homecloud-link steady");
    0
}

/// `tail -n N`: the last N lines, a last line without its line break counted as one.
fn tail(bytes: &[u8], n: usize) -> &[u8] {
    let end = bytes.len() - usize::from(bytes.last() == Some(&b'\n'));
    let mut seen = 0;
    for i in (0..end).rev() {
        if bytes[i] == b'\n' {
            seen += 1;
            if seen == n {
                return &bytes[i + 1..];
            }
        }
    }
    bytes
}

/// `vellum-log`: the last Vellum run's output and whether it still goes. Unlike the script, it moves no file of a
/// dispatcher older than 78 (`vmoved`): the floor is above it.
fn vellum_log() -> u8 {
    let running = ok(
        "systemctl",
        &["is-active", "--quiet", "homecloud-vellum.service"],
    );
    if let Some(b) = read(&format!("{VSTATE}/homecloud-vellum.log")) {
        crate::say_bytes(tail(&b, 200));
    }
    let code = keep(
        &read(&format!("{VSTATE}/homecloud-vellum.code")).unwrap_or_default(),
        |c| c.is_ascii_digit(),
    );
    say(&Line::new("homecloud-link vellum-log")
        .word("running", yes_no(running))
        .word("code", or(code, "none"))
        .0);
    0
}

/// sed's `s/^IMG_VERSION="\{0,1\}\([^"]*\)"\{0,1\}$/\1/p` of one line.
fn img_version(line: &[u8]) -> Option<&[u8]> {
    let r = line.strip_prefix(b"IMG_VERSION=")?;
    let r = r.strip_prefix(b"\"").unwrap_or(r);
    let r = r.strip_suffix(b"\"").unwrap_or(r);
    (!r.contains(&b'"')).then_some(r)
}

/// `vellum-state`: what Vellum has installed, read from its files without running it. Unlike the script, it moves
/// no file of a dispatcher older than 78 (`vmoved`): the floor is above it.
fn vellum_state() -> u8 {
    if !sys::executable(&sys::at(&format!("{VELLUM}/bin/vellum"))) {
        say(b"homecloud-link vellum-state present=no");
        return 0;
    }
    let osr = read("/etc/os-release").unwrap_or_default();
    let os = lines(&osr)
        .into_iter()
        .filter_map(img_version)
        .collect::<Vec<_>>()
        .join(&b'\n');
    let osver = keep(
        &read(&format!("{VELLUM}/state/osver")).unwrap_or_default(),
        |c| c.is_ascii_alphanumeric() || b".+-".contains(&c),
    );
    let machine: Vec<u8> = read("/sys/devices/soc0/machine")
        .unwrap_or_default()
        .into_iter()
        .filter(|&c| c != 0)
        .map(|c| if c == b' ' { b'_' } else { c })
        .filter(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        .collect();
    let hooks = sys::at(&format!("{VELLUM}/hooks/post-os-upgrade"));
    // `ls -A` says something of a folder with entries, and of anything else that is there
    let listed = match std::fs::read_dir(&hooks) {
        Ok(mut rd) => rd.next().is_some(),
        Err(_) => std::fs::symlink_metadata(&hooks).is_ok_and(|m| !m.is_dir()),
    };
    let reenable = if !listed {
        "unneeded"
    } else if exists(&sys::at("/etc/vellum/reenabled")) {
        "ok"
    } else {
        "needed"
    };
    let stale = yes_no(!os.is_empty() && !osver.is_empty() && os != osver);
    say(&Line::new("homecloud-link vellum-state present=yes")
        .word("os", &os)
        .word("osver", &osver)
        .word("arch", uname())
        .word("machine", machine)
        .word("reenable", reenable)
        .word("stale", stale)
        .0);
    // where Vellum fetches from, in order
    let space = |c: u8| matches!(c, b' ' | b'\t' | b'\r' | b'\x0b' | b'\x0c');
    for l in lines(&read(&format!("{VELLUM}/etc/apk/repositories")).unwrap_or_default()) {
        let l = &l[l.iter().take_while(|&&c| space(c)).count()..];
        if l.first().is_some_and(|&c| c != b'#') {
            let w: Vec<u8> = l.iter().copied().take_while(|&c| !space(c)).collect();
            say(&[b"repo ".as_slice(), &w].concat());
        }
    }
    // its keys: of each, the sha256 of the key's body alone, so the bytes of a private key never leave the tablet
    let keys = sys::at(&format!("{VELLUM}/etc/apk/keys"));
    let mut found: Vec<Vec<u8>> = std::fs::read_dir(&keys)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                .map(|e| {
                    keys.join(e.file_name())
                        .into_os_string()
                        .into_encoded_bytes()
                })
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    for k in found {
        let p = sys::path_of(&k);
        let name = keep(&name_of(&p), |c| {
            c.is_ascii_alphanumeric() || b"._-".contains(&c)
        });
        let body: Vec<u8> = lines(&std::fs::read(&p).unwrap_or_default())
            .into_iter()
            .filter(|l| !l.starts_with(b"-----"))
            .flat_map(|l| l.iter().copied())
            .filter(|c| !matches!(c, b'\r' | b'\n' | b' '))
            .collect();
        say(&[b"key ".as_slice(), &name, b" ", sha256(&body).as_bytes()].concat());
    }
    let snap = match read(&format!("{VSTATE}/homecloud-before.state")) {
        Some(b) => keep(&b, |c| c.is_ascii_lowercase()),
        None => b"none".to_vec(),
    };
    say(&[b"snapshot ".as_slice(), &snap].concat());
    let (n, c) = facts::starts(sys::now(), false);
    say(format!("homecloud-link starts count={n} clear-in={c}").as_bytes());
    let db = read(&format!("{VELLUM}/lib/apk/db/installed")).unwrap_or_default();
    let mut p: &[u8] = b"";
    for l in lines(&db) {
        if let Some(x) = l.strip_prefix(b"P:") {
            p = x;
        }
        if let Some(v) = l.strip_prefix(b"V:") {
            say(&[b"installed ".as_slice(), p, b" ", v].concat());
        }
    }
    for l in lines(&read(&format!("{VELLUM}/etc/apk/world")).unwrap_or_default()) {
        if !l.is_empty() {
            say(&[b"world ".as_slice(), l].concat());
        }
    }
    // each file a package owns with the sha1 it has now: apk keeps its folder (F:), name (R:) and checksum (Z:)
    let (mut p, mut d, mut r): (&[u8], &[u8], &[u8]) = (b"", b"", b"");
    for l in lines(&db) {
        if let Some(x) = l.strip_prefix(b"P:") {
            p = x;
        }
        if let Some(x) = l.strip_prefix(b"F:") {
            d = x;
        }
        if let Some(x) = l.strip_prefix(b"R:") {
            r = x;
        }
        if let Some(z) = l.strip_prefix(b"Z:") {
            if !r.is_empty() {
                let line = [p, b" ", z, b" /", d, b"/", r].concat();
                file_line(&line);
                r = b"";
            }
        }
    }
    0
}

/// One `name z path` line as the script's `while read -r name z path` splits it, said with the file's sha1 now.
fn file_line(line: &[u8]) {
    let ifs = |c: &u8| matches!(c, b' ' | b'\t');
    let mut rest = line;
    let mut field = || {
        rest = &rest[rest.iter().take_while(|c| ifs(c)).count()..];
        let n = rest.iter().take_while(|c| !ifs(c)).count();
        let w = &rest[..n];
        rest = &rest[n..];
        w
    };
    let (name, z) = (field(), field());
    let mut path = &rest[rest.iter().take_while(|c| ifs(c)).count()..];
    while path.last().is_some_and(ifs) {
        path = &path[..path.len() - 1];
    }
    let p = sys::path_of(path);
    if std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
        return;
    }
    let sum = if p.is_file() {
        use sha1::Digest as _;
        std::fs::read(&p)
            .map(|b| hex(&sha1::Sha1::digest(&b)))
            .unwrap_or_default()
    } else {
        "missing".into()
    };
    say(&[
        b"file ".as_slice(),
        name,
        b" ",
        z,
        b" ",
        sum.as_bytes(),
        b" ",
        path,
    ]
    .concat());
}

/// `os-state`: the tablet's two system slots, read only.
fn os_state() -> u8 {
    let rootdev = sys::at("/usr/sbin/rootdev");
    if !sys::executable(&rootdev)
        || !sys::executable(&sys::at("/usr/sbin/swupdate-from-image-file"))
    {
        return fail("homecloud-link: this tablet has no slots the link knows", 6);
    }
    let os = clean(&keep(
        &after_each(
            &read("/etc/os-release").unwrap_or_default(),
            b"IMG_VERSION=",
        ),
        |c| c != b'"',
    ));
    let active = clean(&said(&rootdev, &["--active"]));
    let next = clean(&said(&rootdev, &["--next-boot"]));
    let pending = clean(&read("/sys/devices/platform/lpgpr/swu_status").unwrap_or_default());
    let hw: Vec<u8> = clean(
        &lines(&read("/etc/hwrevision").unwrap_or_default())
            .first()
            .map(|l| {
                l.iter()
                    .map(|&c| if c == b' ' { b'/' } else { c })
                    .collect::<Vec<u8>>()
            })
            .unwrap_or_default(),
    );
    let other = match active.as_slice() {
        b"/dev/mmcblk0p2" => 3,
        b"/dev/mmcblk0p3" => 2,
        _ => {
            return fail(
                "homecloud-link: the running slot is not one the link knows",
                6,
            )
        }
    };
    let unit = "homecloud-swupdate";
    let install =
        match said("systemctl", &["show", "-p", "ActiveState", "--value", unit]).as_slice() {
            b"activating" | b"active" | b"reloading" | b"deactivating" => {
                if said("systemctl", &["show", "-p", "SubState", "--value", unit]) == b"exited" {
                    "done"
                } else {
                    "running"
                }
            }
            b"failed" => "failed",
            _ => "none",
        };
    let running = if other == 2 { 3 } else { 2 };
    let battery = facts::power(&sys::at("/sys/class/power_supply"))
        .map(|(pct, on)| format!("{pct}/{}", u8::from(on)))
        .unwrap_or_default();
    say(&Line::new("homecloud-link os-state")
        .word("os", or(os, "none"))
        .word("active", &active)
        .word("next", or(next, "none"))
        .word("pending", or(pending, "none"))
        .word("other", other.to_string())
        .word("install", install)
        .word("hw", or(hw, "none"))
        .word("boot", boot_sum(running))
        .word("battery", battery)
        .0);
    0
}

/// The sha256 of the first MiB of the boot partition that goes with slot `n`. A partition that cannot be read gives
/// the sum of nothing, as `dd ... | sha256sum` does.
fn boot_sum(n: u8) -> String {
    use std::io::Read;
    let dev = if n == 3 {
        "/dev/mmcblk0boot1"
    } else {
        "/dev/mmcblk0boot0"
    };
    let mut b = Vec::new();
    if let Ok(f) = std::fs::File::open(sys::at(dev)) {
        let _ = f.take(1 << 20).read_to_end(&mut b);
    }
    sha256(&b)
}

/// The shell's `case` pattern of literal bytes and `*`.
fn matches(pattern: &[u8], s: &[u8]) -> bool {
    match pattern.iter().position(|&c| c == b'*') {
        None => pattern == s,
        Some(i) => {
            let (head, tail) = (&pattern[..i], &pattern[i + 1..]);
            s.starts_with(head) && (head.len()..=s.len()).any(|j| matches(tail, &s[j..]))
        }
    }
}

fn any_match(patterns: &[&str], s: &[u8]) -> bool {
    patterns.iter().any(|p| matches(p.as_bytes(), s))
}

/// The script's `secret`: what a file holds by where it really is: "kept" for keys, the link's own files, passwords
/// and Wi-Fi; "token" for settings that hold a cloud token; else "plain".
fn secret(path: &Path) -> &'static str {
    let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let (p, real) = (sys::on_tablet(path), sys::on_tablet(&real));
    let open = ["/proc/*/fd/*", "/proc/*/fdinfo/*", "/proc/*/map_files/*"];
    for x in [&p, &real] {
        if any_match(&open, x.as_os_str().as_encoded_bytes()) {
            return "kept";
        }
    }
    let r = real.as_os_str().as_encoded_bytes();
    let kept = [
        "/home/root/.ssh/*",
        "/home/root/.homecloud/*",
        "/etc/dropbear/*",
        "/etc/ssh/*",
        "*.key",
        "*_key",
        "*/id_rsa",
        "*/id_ecdsa",
        "*/id_ed25519",
        "*/id_dsa",
        "/etc/shadow",
        "/etc/gshadow",
        "/etc/shadow-",
        "/etc/gshadow-",
        "*/system-connections/*",
        "*/wpa_supplicant*.conf",
        "/var/lib/tailscale/*",
        "*/tailscaled.state",
        "/proc/*/environ",
        "/proc/*/mem",
        "/proc/*/pagemap",
        "/proc/kcore",
        "/sys/firmware/*",
        "*.pem",
        "*/xochitl.conf",
        "*/xochitl.conf.*",
    ];
    if any_match(&kept, r) {
        "kept"
    } else if any_match(
        &[
            "/home/root/.config/remarkable/*",
            "/home/root/.config/*/config.qml",
        ],
        r,
    ) {
        "token"
    } else {
        "plain"
    }
}

/// The script's `plainpath`: absolute, without "." or ".." parts or "//", printable, at most 1024 bytes.
fn plain_path(p: &[u8]) -> bool {
    p.starts_with(b"/")
        && ![&b"/./"[..], b"/../", b"//"]
            .iter()
            .any(|w| p.windows(w.len()).any(|x| x == *w))
        && !p.ends_with(b"/.")
        && !p.ends_with(b"/..")
        && p.iter().all(|&c| (b' '..=b'~').contains(&c))
        && p.len() <= 1024
}

/// `files-list`: a folder's entries, the path on the first line of the input: kind (f, d, l, o; k for a file the
/// browser does not get, t for one asked for twice), size, time, name.
fn files_list(input: &mut impl std::io::BufRead) -> u8 {
    let mut one = Vec::new();
    let got = input.read_until(b'\n', &mut one).unwrap_or(0);
    if one.last() == Some(&b'\n') {
        one.pop();
    } else if got == 0 || one.is_empty() {
        return fail("homecloud-link: no path", 2);
    }
    if !plain_path(&one) {
        return fail("homecloud-link: not a path the link takes", 2);
    }
    let dir = sys::path_of(&one);
    if !dir.is_dir() {
        return fail("homecloud-link: no such folder", 4);
    }
    say(b"homecloud-link files");
    // the shell's globs `*`, `.[!.]*` and `..?*`, each in its own order
    let base = match one.strip_suffix(b"/").unwrap_or(&one) {
        b"" => PathBuf::from("/"),
        b => sys::path_of(b),
    };
    let mut names: Vec<Vec<u8>> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.file_name().into_encoded_bytes())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    let group = |n: &[u8]| {
        if !n.starts_with(b".") {
            0
        } else if !n.starts_with(b"..") {
            1
        } else {
            2
        }
    };
    names.sort_by_key(|n| group(n));
    for n in names {
        if !n.iter().all(|&c| (b' '..=b'~').contains(&c)) {
            continue;
        }
        let f = base.join(sys::path_of(&n));
        let Ok(lm) = std::fs::symlink_metadata(&f) else {
            continue;
        };
        let k = if lm.file_type().is_symlink() {
            "l"
        } else if f.is_dir() {
            "d"
        } else if f.is_file() {
            match secret(&f) {
                "kept" => "k",
                "token" => "t",
                _ => "f",
            }
        } else {
            "o"
        };
        say(&[k.as_bytes(), b" ", size_time(&lm).as_bytes(), b" ", &n].concat());
    }
    0
}

/// `stat -c '%s %Y'` of the entry itself (a link is not followed).
fn size_time(m: &std::fs::Metadata) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        format!("{} {}", m.size(), m.mtime())
    }
    #[cfg(not(unix))]
    {
        format!("{} 0", m.len())
    }
}

/// `replaced-list`: the folders of documents put backs replaced, newest first, and "swap pending" when a put back
/// was cut off.
fn replaced_list() -> u8 {
    say(b"homecloud-link replaced");
    if sys::at(JOURNAL).is_file() {
        say(b"swap pending");
    }
    let mut out: Vec<Vec<u8>> = Vec::new();
    for d in glob(&sys::at("/home/root/.homecloud/replaced"), b"", b"") {
        if !d.is_dir() {
            continue;
        }
        let n = glob(&d, b"", b".metadata")
            .iter()
            .filter(|m| m.is_file())
            .count();
        let du = said("du", &["-sk", &d.to_string_lossy()]);
        let kb: Vec<u8> = lines(&du)
            .into_iter()
            .map(|l| l.split(|&c| c == b'\t').next().unwrap_or_default().to_vec())
            .collect::<Vec<_>>()
            .join(&b'\n');
        out.push(
            [
                b"r ".as_slice(),
                &name_of(&d),
                b" ",
                n.to_string().as_bytes(),
                b" ",
                &kb,
            ]
            .concat(),
        );
    }
    out.sort();
    for l in out.iter().rev() {
        say(l);
    }
    0
}

/// `conf-read`: the tablet's settings for the Config tool: "set SECTION KEY=VALUE" for each plain setting, "hidden
/// SECTION KEY" for one that holds a secret (never its value), and "copy NAME" for each copy kept before a change.
fn conf_read() -> u8 {
    let Some(conf) = sys::at(CONF)
        .is_file()
        .then(|| read(CONF).unwrap_or_default())
    else {
        return fail("homecloud-link: the tablet has no xochitl.conf", 4);
    };
    say(b"homecloud-link conf");
    let word =
        |s: &[u8]| !s.is_empty() && s.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_');
    let mut section: Vec<u8> = Vec::new();
    for l in lines(&conf) {
        if l.len() >= 3 && l.starts_with(b"[") && l.ends_with(b"]") && word(&l[1..l.len() - 1]) {
            section = l[1..l.len() - 1].to_vec();
            continue;
        }
        if l.starts_with(b"[") {
            section.clear();
            continue;
        }
        let Some(eq) = l.iter().position(|&c| c == b'=') else {
            continue;
        };
        if section.is_empty() || !word(&l[..eq]) {
            continue;
        }
        let (k, v) = (&l[..eq], &l[eq + 1..]);
        let lower = k.to_ascii_lowercase();
        let secret = ["token", "password", "passphrase", "secret", "email", "key"]
            .iter()
            .any(|w| lower.windows(w.len()).any(|x| x == w.as_bytes()))
            || section.eq_ignore_ascii_case(b"wifinetworks")
            || v.starts_with(b"@Variant(")
            || v.starts_with(b"@ByteArray(");
        if secret {
            say(&[b"hidden ".as_slice(), &section, b" ", k].concat());
        } else {
            let mut v = keep(v, |c| (b' '..=b'~').contains(&c));
            v.truncate(300);
            say(&[b"set ".as_slice(), &section, b" ", k, b"=", &v].concat());
        }
    }
    for f in glob(
        &sys::at("/home/root/.homecloud/backup"),
        b"xochitl.conf.",
        b"",
    ) {
        if f.is_file() {
            say(&[b"copy ".as_slice(), &name_of(&f)].concat());
        }
    }
    0
}

/// `tailscale-setup state`: how the link's own Tailscale stands and how its last setup went.
pub fn tailscale_state() -> u8 {
    let v = keep(&read(&format!("{TS}/version")).unwrap_or_default(), |c| {
        c.is_ascii_digit() || c == b'.'
    });
    say(&Line::new("homecloud-link tailscale-setup state")
        .word("version", or(v, "none"))
        .word(
            "active",
            said("systemctl", &["is-active", "homecloud-tailscaled"]),
        )
        .word(
            "boot",
            yes_no(sys::at(&format!("{ETC_UNITS}/{TSUNIT}")).is_file()),
        )
        .word(
            "last",
            keep(&read(&format!("{TS}/result")).unwrap_or_default(), |c| {
                c.is_ascii_lowercase()
            }),
        )
        .word(
            "left",
            keep(&read(&format!("{TS}/left")).unwrap_or_default(), |c| {
                c.is_ascii_lowercase() || c == b','
            }),
        )
        .0);
    0
}

/// `tailnet-ssh state`: the link's own dropbear on the tailnet address, and whether Tailscale SSH answers there.
pub fn tailnet_ssh_state() -> u8 {
    let hooked = yes_no(sys::at(SSH_HOOK).is_file());
    // `ip -4 -o addr show tailscale0 | awk '{ print $4 }' | cut -d/ -f1 | tr -dc '0-9.'`
    let ip = said("ip", &["-4", "-o", "addr", "show", "tailscale0"]);
    let address: Vec<u8> = lines(&ip)
        .into_iter()
        .flat_map(|l| {
            l.split(|c| matches!(c, b' ' | b'\t'))
                .filter(|w| !w.is_empty())
                .nth(3)
                .unwrap_or_default()
                .split(|&c| c == b'/')
                .next()
                .unwrap_or_default()
                .to_vec()
        })
        .filter(|&c| c.is_ascii_digit() || c == b'.')
        .collect();
    let mut tssh = "unknown";
    if let Some(cli) = sys::which("tailscale") {
        if let (prefs, 0) = sys::output_within(10, cli.as_os_str(), &["debug", "prefs"]) {
            tssh = if lines(&prefs).iter().any(|l| run_ssh(l)) {
                "yes"
            } else {
                "no"
            };
        }
    }
    let unit = keep(&said("systemctl", &["is-active", "homecloud-ssh"]), |c| {
        c.is_ascii_lowercase()
    });
    let address = if address.is_empty() {
        address
    } else {
        [address, b":2222".to_vec()].concat()
    };
    say(&Line::new("homecloud-link tailnet-ssh")
        .word("hook", hooked)
        .word("unit", unit)
        .word("address", address)
        .word("tssh", tssh)
        .0);
    0
}

/// grep's `"RunSSH": *true` in one line.
fn run_ssh(line: &[u8]) -> bool {
    (0..line.len()).any(|i| {
        line[i..]
            .strip_prefix(b"\"RunSSH\":")
            .is_some_and(|r| r[r.iter().take_while(|&&c| c == b' ').count()..].starts_with(b"true"))
    })
}

/// `keepawake status`: rmKeepAwake's own status line, or the line it says when it is not there, with its exit code.
pub fn keepawake_status() -> u8 {
    let bin = sys::at(KEEPAWAKE);
    if !sys::executable(&bin) {
        say(b"rmkeepawake status installed=no switch=off holding=no reasons=none until=0 poked=0");
        return 3;
    }
    let args: [&OsStr; 3] = ["20".as_ref(), bin.as_os_str(), "status".as_ref()];
    if sys::which("timeout").is_some() {
        sys::call("timeout".as_ref(), &args, sys::To::Both, None) as u8
    } else {
        sys::call(bin.as_os_str(), &args[2..], sys::To::Both, None) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_as_the_tools_read_them() {
        assert!(lines(b"").is_empty());
        assert_eq!(lines(b"a\nb"), [b"a".as_slice(), b"b"]);
        assert_eq!(lines(b"a\nb\n"), [b"a".as_slice(), b"b"]);
        assert_eq!(lines(b"\n"), [b"".as_slice()]);
        assert_eq!(clean(b"3.29.1-x y\"z\n"), b"3.29.1-xyz");
        assert_eq!(clean(&[b'a'; 70]).len(), 64);
    }

    #[test]
    fn tail_counts_a_last_line_without_its_break() {
        assert_eq!(tail(b"a\nb\nc\n", 2), b"b\nc\n");
        assert_eq!(tail(b"a\nb\nc", 2), b"b\nc");
        assert_eq!(tail(b"a\n", 5), b"a\n");
        assert_eq!(tail(b"", 5), b"");
    }

    #[test]
    fn the_versions_and_the_properties() {
        assert_eq!(
            img_version(b"IMG_VERSION=\"3.29.0.1\""),
            Some(b"3.29.0.1".as_slice())
        );
        assert_eq!(img_version(b"IMG_VERSION=3.29"), Some(b"3.29".as_slice()));
        assert_eq!(img_version(b"IMG_VERSION=\"3\"2\""), None);
        assert_eq!(img_version(b"X=1"), None);
        assert_eq!(
            property(
                b"  property string url: \"https://example.com\" // x",
                "url"
            ),
            Some(b"https://example.com".as_slice())
        );
        assert_eq!(
            property(b"property string url:\"\"", "url"),
            Some(b"".as_slice())
        );
        assert_eq!(property(b"property string url: example", "url"), None);
        let db = b"P:xovi\nV:1.2\nP:vellum\nV:0.9-r1\n";
        assert_eq!(apk_version(db, b"vellum"), b"0.9-r1");
        assert_eq!(apk_version(db, b"appload"), b"");
    }

    #[test]
    fn the_case_patterns_and_the_paths() {
        assert!(matches(b"/home/root/.ssh/*", b"/home/root/.ssh/id"));
        assert!(matches(
            b"*/wpa_supplicant*.conf",
            b"/etc/wpa_supplicant-x.conf"
        ));
        assert!(!matches(b"*.pem", b"/a/b.pem.txt"));
        assert!(matches(b"/proc/*/fd/*", b"/proc/1/task/2/fd/3"));
        assert!(plain_path(b"/home/root/a b"));
        assert!(!plain_path(b"home"));
        assert!(!plain_path(b"/a/../b") && !plain_path(b"/a//b") && !plain_path(b"/a/."));
        assert!(!plain_path(b"/a\tb"));
    }

    #[test]
    fn the_status_lines_of_the_programs() {
        assert!(backend_running(br#"{"BackendState" : "Running","x":1}"#));
        assert!(!backend_running(br#"{"BackendState":"Stopped"}"#));
        assert!(run_ssh(br#"  "RunSSH":   true,"#) && !run_ssh(br#""RunSSH": false"#));
    }

    #[test]
    fn a_path_line_without_a_path() {
        let mut empty: &[u8] = b"";
        assert_eq!(files_list(&mut empty), 2);
        let mut blank: &[u8] = b"\n";
        assert_eq!(files_list(&mut blank), 2);
        let mut relative: &[u8] = b"home\n";
        assert_eq!(files_list(&mut relative), 2);
    }
}
