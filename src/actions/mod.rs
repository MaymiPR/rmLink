//! The actions `link.sh` hands this program, one file per slice of the plan, so two slices never edit the same lines.
//!
//! Each slice's file has its own `ACTIONS` table; [`ALL`] lists the tables, one line per slice, fixed here once. An
//! action is added by adding a row to its slice's table, nowhere else: `main` finds it by name. `self-test`, `facts`,
//! `version` and `help` are `main`'s own.
//!
//! | File | Slice | Owner |
//! |---|---|---|
//! | `reads.rs` | 2, read-only actions | rust-tools-switch |
//! | `data_out.rs` | 3, backups and files going out | backups-putback |
//! | `restart.rs` | 4, `restart` on the safety core | track E (with `crate::safety`) |
//! | `writes.rs` | 5, writes that do not stop the interface | tablet-page |
//! | `stops.rs` | 6, actions that stop the interface | link-options |
//! | `tools.rs` | 7, tool installs | package-manager |
//! | `vellum.rs` | 8, Vellum | package-manager |
//! | `os.rs` | 9, the OS actions | release-channels |

pub mod data_out;
pub mod os;
pub mod reads;
pub mod restart;
pub mod stops;
pub mod tools;
pub mod vellum;
pub mod writes;

/// One action: its name (the first word of the link), how many words follow it, and what runs it.
pub struct Action {
    pub name: &'static str,
    /// The fewest and the most words after the name, as `link.sh`'s table of words says (`least`, `most`); `main`
    /// refuses any other count with its message before the action runs.
    pub words: (usize, usize),
    /// Runs the action with the words after its name (already checked as words of the link, and counted) and gives
    /// its exit code. It prints with [`crate::say`] exactly the lines and code `link.sh` gives for the same words and
    /// tablet.
    pub run: fn(&[&str]) -> u8,
}

/// Every slice's table, in slice order.
pub const ALL: &[&[Action]] = &[
    reads::ACTIONS,
    data_out::ACTIONS,
    restart::ACTIONS,
    writes::ACTIONS,
    stops::ACTIONS,
    tools::ACTIONS,
    vellum::ACTIONS,
    os::ACTIONS,
];

/// The action of this name, if one of the tables has it.
pub fn find(name: &str) -> Option<&'static Action> {
    ALL.iter().flat_map(|t| t.iter()).find(|a| a.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_is_in_one_table_only_and_none_is_mains() {
        let mut names: Vec<&str> = ALL.iter().flat_map(|t| t.iter()).map(|a| a.name).collect();
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n, "an action is in two tables");
        for own in ["self-test", "facts", "version", "help"] {
            assert!(find(own).is_none(), "{own} is main's own");
        }
        for a in ALL.iter().flat_map(|t| t.iter()) {
            assert!(a.words.0 <= a.words.1 && a.words.1 <= 2, "{}", a.name);
        }
    }
}
