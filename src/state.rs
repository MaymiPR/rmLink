//! Files on disk that the link's shell script reads and writes too, in exactly its format, so that either of them
//! can read what the other wrote. So far the start notes; the lock and the other files come with the actions that use them. The script reads the notes with awk;
//! the comparisons here follow awk's rules for numbers and strings.

/// The starts of the interface the link caused, one time in seconds a line.
pub const STARTS: &str = "/run/homecloud-link.starts";

/// The value awk gives a string as a number: its longest numeric beginning after blanks, else 0.
pub fn awk_number(s: &str) -> f64 {
    let t = s.trim_start_matches([' ', '\t']);
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let digits = |i: &mut usize| {
        let s = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - s
    };
    let mut n = digits(&mut i);
    if i < b.len() && b[i] == b'.' {
        i += 1;
        n += digits(&mut i);
    }
    if n == 0 {
        return 0.0;
    }
    let mut end = i;
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        if digits(&mut j) > 0 {
            end = j;
        }
    }
    t[..end].parse().unwrap_or(0.0)
}

/// Whether a field from input looks like a number to awk (a "strnum"): the whole of it, blanks around it aside.
fn strnum(s: &str) -> Option<f64> {
    let t = s.trim_matches([' ', '\t']);
    let first = *t.as_bytes().first()?;
    if !(first.is_ascii_digit() || matches!(first, b'+' | b'-' | b'.')) {
        return None;
    }
    if t.contains(|c: char| c.is_ascii_alphabetic() && c != 'e' && c != 'E') {
        return None;
    }
    t.parse().ok()
}

/// awk's `$1 > t` for the first field of a line and a whole number: numbers compare as numbers, anything else as
/// strings.
pub fn field_after(line: &str, t: i64) -> bool {
    let f = line
        .split([' ', '\t'])
        .find(|w| !w.is_empty())
        .unwrap_or("");
    match strnum(f) {
        Some(v) => v > t as f64,
        None => f > t.to_string().as_str(),
    }
}

/// awk's `int($1)`.
pub fn awk_int(line: &str) -> i64 {
    let f = line
        .split([' ', '\t'])
        .find(|w| !w.is_empty())
        .unwrap_or("");
    awk_number(f).trunc() as i64
}

/// The start notes.
#[derive(Debug, Default)]
pub struct Starts {
    lines: Vec<String>,
}

impl Starts {
    pub fn read(path: &std::path::Path) -> Starts {
        let text = std::fs::read(path).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        Starts {
            lines: text.lines().map(str::to_string).collect(),
        }
    }
    /// How many notes are later than `t`.
    pub fn since(&self, t: i64) -> usize {
        self.lines.iter().filter(|l| field_after(l, t)).count()
    }
    /// The whole seconds of those notes.
    pub fn times_since(&self, t: i64) -> Vec<i64> {
        self.lines
            .iter()
            .filter(|l| field_after(l, t))
            .map(|l| awk_int(l))
            .collect()
    }
}

/// The seconds of the journal's `-o short-unix` lines.
pub fn journal_times(text: &str) -> Vec<i64> {
    text.lines().map(awk_int).collect()
}

/// The seconds until the second newest of `times` is 10 minutes old (0 when there are fewer than two, or it is
/// already).
pub fn second_leaves(times: &[i64], now: i64) -> i64 {
    let mut t = times.to_vec();
    t.sort();
    if t.len() < 2 {
        return 0;
    }
    (t[t.len() - 2] + 600 - now).max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_strings_as_awk_reads_them() {
        assert_eq!(awk_number("1734567890.123 x"), 1734567890.123);
        assert_eq!(awk_number("12abc"), 12.0);
        assert_eq!(awk_number("abc"), 0.0);
        assert_eq!(awk_number("  -3"), -3.0);
        assert_eq!(
            awk_int("1734567890.999999 tablet systemd[1]: Started"),
            1734567890
        );
        assert!(field_after("1000", 999) && !field_after("999", 999));
        // a word that is not a number compares as a string, as awk does: "a" sorts after "1"
        assert!(field_after("abc", 999) && !field_after("", 999));
    }

    #[test]
    fn the_start_notes() {
        let s = Starts {
            lines: vec!["1000".into(), "1500".into(), "1700".into(), "".into()],
        };
        assert_eq!(s.since(1200), 2);
        assert_eq!(s.times_since(1200), [1500, 1700]);
        assert_eq!(second_leaves(&[1700, 1500], 1800), 300);
        assert_eq!(second_leaves(&[1700], 1800), 0);
        assert_eq!(second_leaves(&[1000, 1100], 1800), 0);
    }
}
