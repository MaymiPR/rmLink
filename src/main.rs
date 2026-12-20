//! rmlink: the tablet side of rmfakecloud-rs's link to a reMarkable. The link's forced-command script
//! (`tablet/link.sh` in rmfakecloud-rs) checks this program by its sha256 and hands it the actions it no longer runs
//! itself. Every line it prints for the server is in docs/INTERFACE.md.

use std::process::ExitCode;

const USAGE: &str = "usage: rmlink <action> [words]

  version     print the version

rmlink is run by the tablet link's script, not by hand. docs/INTERFACE.md lists its actions.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["version"] => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["help" | "--help" | "-h"] => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
