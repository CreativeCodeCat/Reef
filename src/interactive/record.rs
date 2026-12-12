//! Structured command records, kept beside the plain `$HISTFILE`.
//!
//! `$HISTFILE` stays one command per line so `fc` and POSIX tools keep
//! working. The records live in `$XDG_STATE_HOME/reef/history.tsv`, or
//! `~/.local/state/reef/history.tsv` when that is unset. Each command
//! becomes one line of seven tab-separated fields:
//!
//! timestamp (seconds since the epoch, when the command started),
//! duration (milliseconds), exit status, host, session, directory, and
//! command. Backslash, tab, and newline are escaped in the text fields,
//! so every record stays on one line.

use crate::bstr::{parse_i64, push_i64, push_u64};
use crate::shell::state::Shell;
use crate::sys;

/// Tab-separated file name under the `reef` state directory.
const RECORD_FILE: &[u8] = b"/reef/history.tsv";

/// One finished command, ready to be written.
pub(crate) struct Record<'a> {
    pub(crate) timestamp: u64,
    pub(crate) duration_ms: u64,
    pub(crate) status: i32,
    pub(crate) host: &'a [u8],
    pub(crate) session: &'a [u8],
    pub(crate) cwd: &'a [u8],
    pub(crate) command: &'a [u8],
}

impl Record<'_> {
    fn to_line(&self) -> Vec<u8> {
        let mut line = Vec::new();
        push_u64(&mut line, self.timestamp);
        line.push(b'\t');
        push_u64(&mut line, self.duration_ms);
        line.push(b'\t');
        push_i64(&mut line, i64::from(self.status));
        for field in [self.host, self.session, self.cwd, self.command] {
            line.push(b'\t');
            escape_into(&mut line, field);
        }
        line.push(b'\n');
        line
    }
}

/// Identifies this shell process: its pid and the wall-clock second it
/// started, so a reused pid in a later session is still distinct.
pub(crate) fn session_id(started_at: u64) -> Vec<u8> {
    let mut id = Vec::new();
    push_i64(&mut id, i64::from(sys::process::current_pid()));
    id.push(b'-');
    push_u64(&mut id, started_at);
    id
}

/// Path of the record file, from `XDG_STATE_HOME` or `HOME`. `None`
/// when neither is set.
pub(crate) fn record_path(shell: &Shell) -> Option<Vec<u8>> {
    record_path_from(shell.get_var(b"XDG_STATE_HOME"), shell.get_var(b"HOME"))
}

fn record_path_from(xdg_state: Option<&[u8]>, home: Option<&[u8]>) -> Option<Vec<u8>> {
    let mut path = match xdg_state.filter(|dir| !dir.is_empty()) {
        Some(dir) => dir.to_vec(),
        None => {
            let home = home.filter(|dir| !dir.is_empty())?;
            let mut path = home.to_vec();
            path.extend_from_slice(b"/.local/state");
            path
        }
    };
    path.extend_from_slice(RECORD_FILE);
    Some(path)
}

/// Appends `record` to the record file, creating its directory when
/// needed. Failures are ignored, as they are for `$HISTFILE`, so a
/// read-only home directory never blocks the prompt.
pub(crate) fn append(shell: &Shell, record: &Record<'_>) {
    let Some(path) = record_path(shell) else {
        return;
    };
    if let Some(slash) = path.iter().rposition(|&b| b == b'/') {
        let _ = sys::fs::create_dir_all(&path[..slash], 0o755);
    }
    let Ok(fd) = sys::fs::open_file(
        &path,
        sys::constants::O_WRONLY | sys::constants::O_CREAT | sys::constants::O_APPEND,
        0o644,
    ) else {
        return;
    };
    let _ = sys::fd_io::write_all_fd(fd, &record.to_line());
    let _ = sys::fd_io::close_fd(fd);
}

/// Hostname as recorded, or empty when it cannot be read.
pub(crate) fn host_name() -> Vec<u8> {
    sys::process::hostname_bytes().unwrap_or_default()
}

/// One record read back from the file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Stored {
    pub(crate) timestamp: u64,
    pub(crate) duration_ms: u64,
    pub(crate) status: i32,
    pub(crate) cwd: Vec<u8>,
    pub(crate) command: Vec<u8>,
}

/// Every record in the file, oldest first. A missing file is an empty
/// history, and lines that do not parse are skipped.
pub(crate) fn load(shell: &Shell) -> Vec<Stored> {
    let Some(path) = record_path(shell) else {
        return Vec::new();
    };
    match sys::fs::read_file(&path) {
        Ok(bytes) => bytes
            .split(|&b| b == b'\n')
            .filter_map(parse_line)
            .collect(),
        Err(_) => Vec::new(),
    }
}

fn parse_line(line: &[u8]) -> Option<Stored> {
    let fields: Vec<&[u8]> = line.split(|&b| b == b'\t').collect();
    let [timestamp, duration, status, _host, _session, cwd, command] = fields.as_slice() else {
        return None;
    };
    Some(Stored {
        timestamp: u64::try_from(parse_i64(timestamp)?).ok()?,
        duration_ms: u64::try_from(parse_i64(duration)?).ok()?,
        status: i32::try_from(parse_i64(status)?).ok()?,
        cwd: unescape(cwd),
        command: unescape(command),
    })
}

fn unescape(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.iter().copied();
    while let Some(byte) = bytes.next() {
        if byte != b'\\' {
            out.push(byte);
            continue;
        }
        match bytes.next() {
            Some(b't') => out.push(b'\t'),
            Some(b'n') => out.push(b'\n'),
            Some(other) => out.push(other),
            None => out.push(b'\\'),
        }
    }
    out
}

fn escape_into(out: &mut Vec<u8>, text: &[u8]) {
    for &byte in text {
        match byte {
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'\t' => out.extend_from_slice(b"\\t"),
            b'\n' => out.extend_from_slice(b"\\n"),
            other => out.push(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(command: &[u8]) -> Record<'_> {
        Record {
            timestamp: 1_700_000_000,
            duration_ms: 12,
            status: 3,
            host: b"box",
            session: b"1-2",
            cwd: b"/tmp",
            command,
        }
    }

    #[test]
    fn line_has_seven_fields_and_newline() {
        assert_eq!(
            record(b"ls -l").to_line(),
            b"1700000000\t12\t3\tbox\t1-2\t/tmp\tls -l\n".to_vec()
        );
    }

    #[test]
    fn special_characters_are_escaped_onto_one_line() {
        let line = record(b"echo a\tb\nc \\ d").to_line();
        assert_eq!(line.iter().filter(|&&b| b == b'\n').count(), 1);
        assert!(line.ends_with(b"\techo a\\tb\\nc \\\\ d\n"));
    }

    #[test]
    fn negative_status_is_written_with_sign() {
        let mut rec = record(b"false");
        rec.status = -1;
        assert!(rec.to_line().windows(2).any(|w| w == b"\t-"));
    }

    #[test]
    fn stored_lines_round_trip_through_escapes() {
        let command = b"echo a\tb\nc \\ d";
        let line = record(command).to_line();
        let body = &line[..line.len() - 1];
        let stored = parse_line(body).expect("parses");
        assert_eq!(stored.timestamp, 1_700_000_000);
        assert_eq!(stored.duration_ms, 12);
        assert_eq!(stored.status, 3);
        assert_eq!(stored.cwd, b"/tmp".to_vec());
        assert_eq!(stored.command, command.to_vec());
    }

    #[test]
    fn malformed_stored_lines_are_skipped() {
        assert_eq!(parse_line(b""), None);
        assert_eq!(parse_line(b"x\t0\t0\th\ts\tc\tcmd"), None);
        assert_eq!(parse_line(b"1\t2\t3\th\ts\tc"), None);
    }

    #[test]
    fn path_prefers_xdg_state_home() {
        assert_eq!(
            record_path_from(Some(b"/state"), Some(b"/home/u")),
            Some(b"/state/reef/history.tsv".to_vec())
        );
    }

    #[test]
    fn path_falls_back_to_home_local_state() {
        assert_eq!(
            record_path_from(Some(b""), Some(b"/home/u")),
            Some(b"/home/u/.local/state/reef/history.tsv".to_vec())
        );
        assert_eq!(record_path_from(None, None), None);
    }
}
