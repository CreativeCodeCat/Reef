//! The `history` builtin: list, search, and clear the command history.
//!
//! * `history` lists every entry.
//! * `history N` lists the last N entries.
//! * `history -g TEXT` lists the entries that contain TEXT, newest first.
//! * `history -c` clears the in-memory history. The history file is not
//!   changed.
//!
//! Entries are numbered the same way `fc -l` numbers them.

use super::{BuiltinOutcome, diag_status, write_stdout_line};
use crate::bstr::{ByteWriter, parse_i64};
use crate::shell::error::ShellError;
use crate::shell::state::Shell;

const USAGE: &[u8] = b"history: usage: history [N | -g TEXT | -c]";

pub(super) fn history(shell: &mut Shell, argv: &[Vec<u8>]) -> Result<BuiltinOutcome, ShellError> {
    let args = &argv[1..];
    match args {
        [] => {
            let lines = shell.history();
            list(lines, 0..lines.len());
            Ok(BuiltinOutcome::Status(0))
        }
        [flag] if flag == b"-c" => {
            shell.history_mut().clear();
            Ok(BuiltinOutcome::Status(0))
        }
        [flag, text] if flag == b"-g" => {
            let lines = shell.history();
            for index in search_newest_first(lines, text) {
                print_entry(index, &lines[index]);
            }
            Ok(BuiltinOutcome::Status(0))
        }
        [flag] if flag == b"-g" => Ok(diag_status(
            shell,
            2,
            b"history: -g requires a search string",
        )),
        [count] => match parse_i64(count) {
            Some(n) if n >= 0 => {
                let lines = shell.history();
                list(lines, last_range(lines.len(), n as usize));
                Ok(BuiltinOutcome::Status(0))
            }
            _ => Ok(diag_status(shell, 1, &numeric_error(count))),
        },
        _ => Ok(diag_status(shell, 2, USAGE)),
    }
}

fn numeric_error(arg: &[u8]) -> Vec<u8> {
    ByteWriter::new()
        .bytes(b"history: ")
        .bytes(arg)
        .bytes(b": numeric argument required")
        .finish()
}

fn list(lines: &[Box<[u8]>], range: std::ops::Range<usize>) {
    for index in range {
        print_entry(index, &lines[index]);
    }
}

fn print_entry(index: usize, line: &[u8]) {
    let out = ByteWriter::new()
        .usize_val(index + 1)
        .byte(b'\t')
        .bytes(line)
        .finish();
    write_stdout_line(&out);
}

/// Indexes of the last `count` entries, oldest first.
pub(super) fn last_range(len: usize, count: usize) -> std::ops::Range<usize> {
    len.saturating_sub(count)..len
}

/// Indexes of the entries that contain `text`, newest first.
pub(super) fn search_newest_first(lines: &[Box<[u8]>], text: &[u8]) -> Vec<usize> {
    (0..lines.len())
        .rev()
        .filter(|&i| contains(&lines[i], text))
        .collect()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    needle.is_empty() || haystack.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(items: &[&str]) -> Vec<Box<[u8]>> {
        items.iter().map(|s| s.as_bytes().into()).collect()
    }

    #[test]
    fn last_range_takes_the_tail() {
        assert_eq!(last_range(5, 2), 3..5);
        assert_eq!(last_range(2, 9), 0..2);
        assert_eq!(last_range(0, 3), 0..0);
        assert_eq!(last_range(4, 0), 4..4);
    }

    #[test]
    fn search_returns_matches_newest_first() {
        let lines = entries(&["ls", "git status", "git log", "pwd"]);
        assert_eq!(search_newest_first(&lines, b"git"), vec![2, 1]);
    }

    #[test]
    fn search_with_no_match_is_empty() {
        let lines = entries(&["ls"]);
        assert!(search_newest_first(&lines, b"zzz").is_empty());
    }

    #[test]
    fn empty_search_text_matches_everything() {
        let lines = entries(&["a", "b"]);
        assert_eq!(search_newest_first(&lines, b""), vec![1, 0]);
    }
}
