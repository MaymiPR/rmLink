//! rmlink: the tablet side of rmfakecloud-rs's link to a reMarkable. The link's forced-command script
//! (`tablet/link.sh` in rmfakecloud-rs) checks this program by its sha256 and hands it the actions it no longer runs
//! itself. Every line it prints for the server is in docs/INTERFACE.md.

mod actions;
mod facts;
// the guards every write goes through; slices 5 to 9 call the parts `restart` does not use yet
#[allow(dead_code)]
mod safety;
mod state;
mod sys;

use sha2::{Digest, Sha256};
use std::process::ExitCode;

const USAGE: &str = "usage: rmlink <action> [words]

  self-test   rmlink ok <version> <sha256 of this program>
  facts       the battery, the clock, the room under /home/root and the interface's recent starts
  version     print the version

rmlink is run by the tablet link's script, not by hand. docs/INTERFACE.md lists its actions.";

/// The words of the link, checked again here as the script checks them, with its messages: at most three; each of
/// plain characters only, never read as an option, at most 256 bytes; a comma only in the second word of
/// `vellum-del` and `link-keys-drop`.
fn check_words(words: &[String]) -> Result<(), &'static str> {
    if words.len() > 3 {
        return Err("homecloud-link: an action takes two arguments at most");
    }
    let action = words.first().map(String::as_str).unwrap_or("");
    for (i, w) in words.iter().enumerate() {
        let plain = !w.starts_with('-')
            && w.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._/:+,-".contains(&c));
        let comma_ok =
            !w.contains(',') || (i == 1 && matches!(action, "vellum-del" | "link-keys-drop"));
        if !plain || !comma_ok || w.len() > 256 {
            return Err("homecloud-link: not a word of the link");
        }
    }
    Ok(())
}

/// The `self-test` line: this program's version and the sha256 of its own file, which the script compares with the
/// sum it was sent before it puts the program in place. A harness build says so, and is never put in place.
fn self_test() -> Result<String, String> {
    let me = std::env::current_exe().map_err(|e| format!("this program: {e}"))?;
    let bytes = std::fs::read(&me).map_err(|e| format!("{}: {e}", me.display()))?;
    let sum: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Ok(format!(
        "rmlink ok {} {sum}{}",
        env!("CARGO_PKG_VERSION"),
        if sys::HARNESS { " harness" } else { "" }
    ))
}

/// One line to the output. The server may have gone (a dropped link closes the output): then the program ends at
/// once with exit code 1, as on TERM, and writes nothing more; while a guard of [`safety`] is up it notes the cut
/// instead, and the action ends at its next safe point, its guards let go.
pub fn say(line: &str) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
        if safety::guarding() {
            sys::set_cut();
            return;
        }
        std::process::exit(1);
    }
}

/// Bytes to the output as they are (a file, an archive, a file name that is not UTF-8), with the rule of [`say`]: a
/// closed output ends the program at once with exit code 1, or, while a guard is up, is noted as a cut.
#[allow(dead_code)]
pub fn say_bytes(bytes: &[u8]) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    if out.write_all(bytes).and_then(|()| out.flush()).is_err() {
        if safety::guarding() {
            sys::set_cut();
            return;
        }
        std::process::exit(1);
    }
}

fn main() -> ExitCode {
    sys::end_with_parent();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !matches!(
        args.first().map(String::as_str),
        Some("help" | "--help" | "-h")
    ) {
        if let Err(e) = check_words(&args) {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    }
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["self-test"] => match self_test() {
            Ok(line) => {
                say(&line);
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("rmlink: {e}");
                ExitCode::FAILURE
            }
        },
        ["facts"] => {
            say(&facts::line(sys::now()));
            ExitCode::SUCCESS
        }
        ["version"] => {
            say(env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["help" | "--help" | "-h"] => {
            say(USAGE);
            ExitCode::SUCCESS
        }
        [name, words @ ..] if actions::find(name).is_some() => {
            let action = actions::find(name).unwrap();
            let (least, most) = action.words;
            if words.len() < least || words.len() > most {
                eprintln!("homecloud-link: {name} takes {least} to {most} words");
                return ExitCode::from(2);
            }
            ExitCode::from((action.run)(words))
        }
        _ => {
            eprintln!("homecloud-link: not an action of the link");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_of_the_link() {
        let w = |l: &[&str]| check_words(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(w(&["facts"]).is_ok());
        assert!(w(&["vellum-del", "a,b"]).is_ok());
        assert!(w(&["link-keys-drop", "a,b"]).is_ok());
        assert_eq!(
            w(&["files-get", "a,b"]),
            Err("homecloud-link: not a word of the link")
        );
        assert_eq!(
            w(&["vellum-del", "a", "b,c"]),
            Err("homecloud-link: not a word of the link")
        );
        assert_eq!(
            w(&["facts", "--x"]),
            Err("homecloud-link: not a word of the link")
        );
        assert_eq!(
            w(&["a", "b", "c", "d"]),
            Err("homecloud-link: an action takes two arguments at most")
        );
        assert!(w(&["fa cts"]).is_err() && w(&["$(x)"]).is_err());
        assert!(w(&[&"a".repeat(257)]).is_err() && w(&[&"a".repeat(256)]).is_ok());
    }

    #[test]
    fn the_self_test_names_this_build() {
        let line = self_test().unwrap();
        let w: Vec<&str> = line.split(' ').collect();
        assert_eq!(&w[..3], ["rmlink", "ok", env!("CARGO_PKG_VERSION")]);
        assert!(w[3].len() == 64 && w[3].bytes().all(|c| c.is_ascii_hexdigit()));
    }
}
