//! The `history` builtin: list, search, and clear the command history.
//!
//! * `history` lists every entry.
//! * `history N` lists the last N entries.
//! * `history -g TEXT` lists the entries that contain TEXT, newest first.
//! * `history -c` clears the in-memory history. The history file is not
//!   changed.
//! * `history -r` lists the command records in `$XDG_STATE_HOME/reef/history.tsv`,
//!   oldest first, with their time, duration, status, and directory.
//!   `history -r N` lists the last N records, and `history -r -g TEXT`
//!   lists the records whose command contains TEXT, newest first.
//!
//! Entries are numbered the same way `fc -l` numbers them. Records are
//! numbered by their line in the file.

use super::{BuiltinOutcome, diag_status, write_stdout_line};
use crate::bstr::{ByteWriter, parse_i64};
use crate::interactive::record::{self, Stored};
use crate::shell::error::ShellError;
use crate::shell::state::Shell;
use crate::sys;

const USAGE: &[u8] = b"history: usage: history [N | -g TEXT | -c | -r [N | -g TEXT]]";

pub(super) fn history(shell: &mut Shell, argv: &[Vec<u8>]) -> Result<BuiltinOutcome, ShellError> {
    let args = &argv[1..];
    if let Some((flag, rest)) = args.split_first()
        && flag == b"-r"
    {
        return records_view(shell, rest);
    }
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

/// The `-r` view of the record file. Its arguments are the same as the
/// in-memory list's, except that `-c` is not accepted.
fn records_view(shell: &mut Shell, args: &[Vec<u8>]) -> Result<BuiltinOutcome, ShellError> {
    let records = record::load(shell);
    match args {
        [] => {
            list_records(&records, 0..records.len());
            Ok(BuiltinOutcome::Status(0))
        }
        [flag, text] if flag == b"-g" => {
            for index in records_newest_first(&records, text) {
                print_record(index, &records[index]);
            }
            Ok(BuiltinOutcome::Status(0))
        }
        [flag] if flag == b"-g" => Ok(diag_status(
            shell,
            2,
            b"history: -g requires a search string",
        )),
        [flag] if flag == b"-c" => Ok(diag_status(shell, 2, USAGE)),
        [count] => match parse_i64(count) {
            Some(n) if n >= 0 => {
                list_records(&records, last_range(records.len(), n as usize));
                Ok(BuiltinOutcome::Status(0))
            }
            _ => Ok(diag_status(shell, 1, &numeric_error(count))),
        },
        _ => Ok(diag_status(shell, 2, USAGE)),
    }
}

fn list_records(records: &[Stored], range: std::ops::Range<usize>) {
    for index in range {
        print_record(index, &records[index]);
    }
}

fn print_record(index: usize, record: &Stored) {
    let line = record_line(index, record, &format_time(record.timestamp));
    write_stdout_line(&line);
}

/// `NUMBER<TAB>TIME<TAB>DURATIONms<TAB>STATUS<TAB>DIRECTORY<TAB>COMMAND`.
fn record_line(index: usize, record: &Stored, time: &[u8]) -> Vec<u8> {
    ByteWriter::new()
        .usize_val(index + 1)
        .byte(b'\t')
        .bytes(time)
        .byte(b'\t')
        .u64_val(record.duration_ms)
        .bytes(b"ms\t")
        .i32_val(record.status)
        .byte(b'\t')
        .bytes(&record.cwd)
        .byte(b'\t')
        .bytes(&record.command)
        .finish()
}

/// Local `YYYY-MM-DD HH:MM` for a time in seconds since the epoch.
fn format_time(epoch_secs: u64) -> Vec<u8> {
    let tm = sys::time::local_time_at(epoch_secs);
    sys::time::format_strftime(b"%Y-%m-%d %H:%M", &tm, 64)
}

/// Indexes of the records whose command contains `text`, newest first.
fn records_newest_first(records: &[Stored], text: &[u8]) -> Vec<usize> {
    (0..records.len())
        .rev()
        .filter(|&i| contains(&records[i].command, text))
        .collect()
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
    fn record_lines_put_each_field_in_order() {
        let stored = Stored {
            timestamp: 0,
            duration_ms: 12,
            status: 1,
            cwd: b"/tmp".to_vec(),
            command: b"false".to_vec(),
        };
        assert_eq!(
            record_line(2, &stored, b"1970-01-01 00:00"),
            b"3\t1970-01-01 00:00\t12ms\t1\t/tmp\tfalse".to_vec()
        );
    }

    #[test]
    fn record_search_returns_matches_newest_first() {
        let stored = |command: &str| Stored {
            timestamp: 0,
            duration_ms: 0,
            status: 0,
            cwd: Vec::new(),
            command: command.as_bytes().to_vec(),
        };
        let records = vec![stored("git status"), stored("ls"), stored("git log")];
        assert_eq!(records_newest_first(&records, b"git"), vec![2, 0]);
        assert!(records_newest_first(&records, b"zzz").is_empty());
    }

    #[test]
    fn empty_search_text_matches_everything() {
        let lines = entries(&["a", "b"]);
        assert_eq!(search_newest_first(&lines, b""), vec![1, 0]);
    }
}
