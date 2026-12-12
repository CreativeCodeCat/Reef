//! Repository state for the built-in prompt, read from `git status`.
//!
//! git runs with a short time limit. When it does not answer in time, the
//! prompt keeps the last answer for the same directory, so a slow
//! repository does not hold up every prompt.

use std::cell::RefCell;

use crate::sys;

/// How long the prompt waits for `git status`.
const GIT_WAIT_MS: i32 = 100;

/// Length of the commit id shown for a detached HEAD.
const SHORT_SHA: usize = 8;

/// Where HEAD points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Head {
    Branch(Vec<u8>),
    /// The short commit id, shown in place of a branch name.
    Detached(Vec<u8>),
}

/// What the prompt shows about a repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GitStatus {
    pub(crate) head: Head,
    /// Files with staged changes.
    pub(crate) staged: u32,
    /// Files with unstaged changes. Untracked files are not counted.
    pub(crate) unstaged: u32,
    /// Commits this branch has that its upstream lacks.
    pub(crate) ahead: u32,
    /// Commits the upstream has that this branch lacks.
    pub(crate) behind: u32,
}

thread_local! {
    /// The last answer, with the directory it was read in.
    static LAST: RefCell<Option<(Vec<u8>, Option<GitStatus>)>> = const { RefCell::new(None) };
}

/// Git status for `cwd`: a fresh answer when git replies in time, otherwise
/// the last answer for the same directory.
pub(crate) fn status_for(cwd: &[u8]) -> Option<GitStatus> {
    match fetch(cwd) {
        Some(fresh) => {
            LAST.with(|last| *last.borrow_mut() = Some((cwd.to_vec(), fresh.clone())));
            fresh
        }
        None => LAST.with(|last| match &*last.borrow() {
            Some((dir, cached)) if dir == cwd => cached.clone(),
            _ => None,
        }),
    }
}

/// Runs `git status` in `cwd`. The outer `None` means the wait timed out or
/// git could not be run. Inside, `None` means `cwd` is not a repository.
fn fetch(cwd: &[u8]) -> Option<Option<GitStatus>> {
    let argv: [&[u8]; 7] = [
        b"git",
        b"-C",
        cwd,
        b"status",
        b"--porcelain=v2",
        b"--branch",
        b"--untracked-files=no",
    ];
    // A prompt should not take the index lock, which other git commands need.
    let env: [(&[u8], &[u8]); 1] = [(b"GIT_OPTIONAL_LOCKS", b"0")];
    let out = sys::process::run_captured(b"git", &argv, &env, GIT_WAIT_MS)
        .ok()
        .flatten()?;
    if out.code != 0 {
        return Some(None);
    }
    Some(parse(&out.stdout))
}

/// Reads `git status --porcelain=v2 --branch` output. Returns `None` when the
/// output has no branch line, so it did not come from a repository.
pub(crate) fn parse(output: &[u8]) -> Option<GitStatus> {
    let mut head = None;
    let mut oid = None;
    let mut ahead = 0;
    let mut behind = 0;
    let mut staged = 0;
    let mut unstaged = 0;
    for line in output.split(|&b| b == b'\n') {
        if let Some(name) = line.strip_prefix(b"# branch.head ") {
            head = Some(name);
        } else if let Some(sha) = line.strip_prefix(b"# branch.oid ") {
            oid = Some(sha);
        } else if let Some(counts) = line.strip_prefix(b"# branch.ab ") {
            let mut parts = counts.split(|&b| b == b' ');
            ahead = count(parts.next(), b'+');
            behind = count(parts.next(), b'-');
        } else if let Some(entry) = line
            .strip_prefix(b"1 ")
            .or_else(|| line.strip_prefix(b"2 "))
        {
            // Changed entries: the first two characters are the staged and
            // unstaged states, where `.` means unchanged.
            let mut states = entry.iter().copied();
            if states.next().is_some_and(|c| c != b'.') {
                staged += 1;
            }
            if states.next().is_some_and(|c| c != b'.') {
                unstaged += 1;
            }
        }
    }
    let head = head?;
    let head = if head == b"(detached)" {
        let sha = oid?;
        Head::Detached(sha[..sha.len().min(SHORT_SHA)].to_vec())
    } else {
        Head::Branch(head.to_vec())
    };
    Some(GitStatus {
        head,
        staged,
        unstaged,
        ahead,
        behind,
    })
}

/// Parses a `+N` or `-N` count from porcelain output. Anything else is zero.
fn count(part: Option<&[u8]>, sign: u8) -> u32 {
    part.and_then(|p| p.strip_prefix(&[sign][..]))
        .and_then(|n| std::str::from_utf8(n).ok())
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn branch(name: &[u8]) -> Head {
        Head::Branch(name.to_vec())
    }

    #[test]
    fn clean_branch_with_upstream() {
        let out = b"# branch.oid 1234567890abcdef\n# branch.head main\n# branch.upstream origin/main\n# branch.ab +0 -0\n";
        assert_eq!(
            parse(out),
            Some(GitStatus {
                head: branch(b"main"),
                staged: 0,
                unstaged: 0,
                ahead: 0,
                behind: 0,
            })
        );
    }

    #[test]
    fn counts_staged_and_unstaged_files() {
        let out = b"# branch.oid abc\n# branch.head feature\n# branch.ab +2 -1\n\
                   1 MM N... 100644 100644 100644 a b both.rs\n\
                   1 .M N... 100644 100644 100644 a b work.rs\n\
                   1 M. N... 100644 100644 100644 a b index.rs\n\
                   ? new.txt\n";
        let status = parse(out).unwrap();
        assert_eq!((status.staged, status.unstaged), (2, 2));
        assert_eq!((status.ahead, status.behind), (2, 1));
    }

    #[test]
    fn renamed_entries_count_too() {
        let out = b"# branch.oid abc\n# branch.head main\n2 R. N... 100644 100644 100644 a b R100 new old\n";
        assert_eq!(parse(out).unwrap().staged, 1);
    }

    #[test]
    fn detached_head_shows_eight_character_commit() {
        let out = b"# branch.oid 1234567890abcdef\n# branch.head (detached)\n";
        assert_eq!(
            parse(out).unwrap().head,
            Head::Detached(b"12345678".to_vec())
        );
    }

    #[test]
    fn no_branch_line_is_not_a_repository() {
        assert_eq!(parse(b""), None);
    }
}
