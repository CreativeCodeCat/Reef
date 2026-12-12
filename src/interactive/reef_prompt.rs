//! The built-in prompt. It replaces `PS1` while `PS1` still has the value
//! startup gave it, so a user who sets `PS1` keeps the POSIX prompt.
//!
//! ```text
//! [user@host ~/Pro/Reef] (main|✚2)
//! 󰃛󰃛󰃛󰃛󰃛󰃛
//! ```
//!
//! The first line has the user, host, and a shortened directory, then the Git
//! segment. The second line is a row of colored glyphs, where a root shell
//! shows `❯❯` instead. Colors are left out when `NO_COLOR` is set. The Git
//! segment is hidden when the config file sets `REEF_PROMPT_GIT=0`.

use crate::bstr::ByteWriter;
use crate::shell::state::Shell;
use crate::sys;

use super::prompt_git::{self, GitStatus, Head};

/// Each path component except the last is cut to this many characters.
const DIR_LENGTH: usize = 3;

/// The glyph repeated along the second line, and the colors it cycles through.
const GLYPH: char = '\u{F00DB}';
const GLYPH_COLORS: [&str; 6] = ["92;1", "95;1", "91;1", "93;1", "94;1", "96;1"];

const RED: &str = "31";
const GREEN: &str = "32";
const BRIGHT_RED: &str = "91;1";
const BRIGHT_YELLOW: &str = "93;1";
const BRIGHT_GREEN: &str = "92;1";
const BRIGHT_BLUE: &str = "94;1";
/// Normal weight, set after the host name.
const BOLD_NORMAL: &str = ";1";
const RESET: &[u8] = b"\x1b[m";

/// The prompt for the next line: the built-in one when it applies, otherwise
/// `PS1` as the POSIX expansion gives it.
pub(crate) fn ps1(shell: &mut Shell) -> Vec<u8> {
    if shell.reef_prompt && shell.ps1_seeded {
        build(shell)
    } else {
        super::prompt::expand_prompt(shell, b"PS1", b"$ ")
    }
}

/// Gathers what the prompt shows from the shell and the system, then renders it.
fn build(shell: &Shell) -> Vec<u8> {
    let cwd = shell
        .get_var(b"PWD")
        .filter(|v| !v.is_empty())
        .map(|v| v.to_vec())
        .or_else(|| sys::fs::get_cwd().ok())
        .unwrap_or_default();
    let home = shell
        .get_var(b"HOME")
        .filter(|v| !v.is_empty())
        .map(|v| v.to_vec());
    let user = shell
        .get_var(b"USER")
        .filter(|v| !v.is_empty())
        .map(|v| v.to_vec())
        .or_else(|| sys::process::getpwuid_name(sys::process::effective_uid_raw()))
        .unwrap_or_default();
    let full_host = sys::process::hostname_bytes().unwrap_or_default();
    let host = full_host
        .split(|&b| b == b'.')
        .next()
        .unwrap_or_default()
        .to_vec();
    let git_enabled = shell.get_var(b"REEF_PROMPT_GIT") != Some(&b"0"[..]);
    let git = if git_enabled {
        prompt_git::status_for(&cwd)
    } else {
        None
    };
    render(&Context {
        cwd: &cwd,
        home: home.as_deref(),
        user: &user,
        host: &host,
        root: sys::process::effective_uid_is_root(),
        color: shell.get_var(b"NO_COLOR").is_none(),
        git: git.as_ref(),
    })
}

/// Everything the prompt shows.
pub(crate) struct Context<'a> {
    pub(crate) cwd: &'a [u8],
    pub(crate) home: Option<&'a [u8]>,
    pub(crate) user: &'a [u8],
    pub(crate) host: &'a [u8],
    pub(crate) root: bool,
    pub(crate) color: bool,
    pub(crate) git: Option<&'a GitStatus>,
}

/// Lays out the two prompt lines. The text ends after the glyph row, where the
/// input goes.
pub(crate) fn render(ctx: &Context) -> Vec<u8> {
    let color = ctx.color;
    let dir = short_dir(&display_dir(ctx.cwd, ctx.home));

    // The sequences match the reference prompt byte for byte, so the two can
    // be compared directly. Colors switch without a reset in between, as they
    // do there.
    let mut out = Vec::new();
    sgr(&mut out, BRIGHT_RED, color);
    out.push(b'[');
    sgr(&mut out, BRIGHT_YELLOW, color);
    out.extend_from_slice(ctx.user);
    sgr(&mut out, BRIGHT_GREEN, color);
    out.push(b'@');
    sgr(&mut out, BRIGHT_BLUE, color);
    out.extend_from_slice(ctx.host);
    sgr(&mut out, BOLD_NORMAL, color);
    out.push(b' ');
    sgr(&mut out, BRIGHT_RED, color);
    out.extend_from_slice(&dir);
    out.push(b']');
    // The space and reset appear only when the Git segment exists.
    if let Some(git) = ctx.git {
        out.push(b' ');
        sgr_reset(&mut out, color);
        git_segment(&mut out, git, color);
    }

    out.push(b'\n');
    if ctx.root {
        out.extend_from_slice("\u{276F}\u{276F}".as_bytes());
    } else {
        let mut glyph = [0u8; 4];
        let glyph = GLYPH.encode_utf8(&mut glyph).as_bytes();
        for code in GLYPH_COLORS {
            sgr(&mut out, code, color);
            out.extend_from_slice(glyph);
        }
    }
    out.push(b' ');
    sgr_reset(&mut out, color);
    out
}

/// Appends the escape sequence that starts an SGR style, when colors are on.
fn sgr(out: &mut Vec<u8>, code: &str, color: bool) {
    if color {
        out.extend_from_slice(b"\x1b[");
        out.extend_from_slice(code.as_bytes());
        out.push(b'm');
    }
}

/// Appends the escape sequence that clears the style, when colors are on.
fn sgr_reset(out: &mut Vec<u8>, color: bool) {
    if color {
        out.extend_from_slice(RESET);
    }
}

/// Appends `text` in a style, resetting it afterwards, when colors are on.
fn paint(out: &mut Vec<u8>, text: &[u8], code: &str, color: bool) {
    sgr(out, code, color);
    out.extend_from_slice(text);
    sgr_reset(out, color);
}

/// Appends the branch and state in parentheses, such as ` (main|↑1|✚2)`.
fn git_segment(out: &mut Vec<u8>, git: &GitStatus, color: bool) {
    out.extend_from_slice(b" (");
    match &git.head {
        Head::Branch(name) => paint(out, name, GREEN, color),
        Head::Detached(sha) => {
            let mut text = Vec::with_capacity(sha.len() + 2);
            text.push(b'(');
            text.extend_from_slice(sha);
            text.push(b')');
            paint(out, &text, RED, color);
        }
    }
    if git.ahead > 0 || git.behind > 0 {
        out.push(b'|');
        if git.ahead > 0 {
            out.extend_from_slice("\u{2191}".as_bytes());
            out.extend_from_slice(&number(git.ahead));
        }
        if git.behind > 0 {
            out.extend_from_slice("\u{2193}".as_bytes());
            out.extend_from_slice(&number(git.behind));
        }
    }
    out.push(b'|');
    if git.staged == 0 && git.unstaged == 0 {
        out.extend_from_slice("\u{2714}".as_bytes());
    } else {
        if git.staged > 0 {
            let mut text = "\u{25CF}".as_bytes().to_vec();
            text.extend_from_slice(&number(git.staged));
            paint(out, &text, GREEN, color);
        }
        if git.unstaged > 0 {
            let mut text = "\u{271A}".as_bytes().to_vec();
            text.extend_from_slice(&number(git.unstaged));
            paint(out, &text, RED, color);
        }
    }
    out.push(b')');
}

fn number(value: u32) -> Vec<u8> {
    ByteWriter::new().usize_val(value as usize).finish()
}

/// Replaces a leading `home` directory with `~`. The match must end at a `/`
/// or at the end of the path, so `/home/user` does not match `/home/us`.
fn display_dir(cwd: &[u8], home: Option<&[u8]>) -> Vec<u8> {
    match home.filter(|h| !h.is_empty() && *h != &b"/"[..]) {
        Some(home) if cwd == home => b"~".to_vec(),
        Some(home) => match cwd.strip_prefix(home) {
            Some(rest) if rest.starts_with(b"/") => {
                let mut out = b"~".to_vec();
                out.extend_from_slice(rest);
                out
            }
            _ => cwd.to_vec(),
        },
        None => cwd.to_vec(),
    }
}

/// Shortens every component but the last to `DIR_LENGTH` characters:
/// `~/Projects/Reef` becomes `~/Pro/Reef`.
fn short_dir(path: &[u8]) -> Vec<u8> {
    let parts: Vec<&[u8]> = path.split(|&b| b == b'/').collect();
    let last = parts.len().saturating_sub(1);
    let mut out = Vec::with_capacity(path.len());
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            out.push(b'/');
        }
        if index == last || part.is_empty() || *part == &b"~"[..] {
            out.extend_from_slice(part);
        } else {
            out.extend_from_slice(first_chars(part, DIR_LENGTH));
        }
    }
    out
}

/// The first `count` characters of `bytes`, as UTF-8.
fn first_chars(bytes: &[u8], count: usize) -> &[u8] {
    let mut end = 0;
    for _ in 0..count {
        if end >= bytes.len() {
            break;
        }
        let (_, len) = sys::locale::decode_char(&bytes[end..]);
        end += len.max(1);
    }
    &bytes[..end.min(bytes.len())]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(cwd: &[u8], git: Option<&GitStatus>) -> Vec<u8> {
        render(&Context {
            cwd,
            home: Some(b"/home/wayne"),
            user: b"wayne",
            host: b"cachyos",
            root: false,
            color: false,
            git,
        })
    }

    fn status(head: Head, staged: u32, unstaged: u32, ahead: u32, behind: u32) -> GitStatus {
        GitStatus {
            head,
            staged,
            unstaged,
            ahead,
            behind,
        }
    }

    fn branch(name: &[u8]) -> Head {
        Head::Branch(name.to_vec())
    }

    fn contains(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn assigning_ps1_turns_the_built_in_prompt_off() {
        let mut shell = crate::interactive::test_support::test_shell();
        shell.ps1_seeded = true;
        shell.set_var(b"PS1", b"> ").unwrap();
        assert!(!shell.ps1_seeded);
    }

    #[test]
    fn home_is_shown_as_tilde() {
        assert_eq!(display_dir(b"/home/wayne", Some(b"/home/wayne")), b"~");
        assert_eq!(
            display_dir(b"/home/wayne/Projects/Reef", Some(b"/home/wayne")),
            b"~/Projects/Reef"
        );
        assert_eq!(
            display_dir(b"/home/wayne2", Some(b"/home/wayne")),
            b"/home/wayne2"
        );
        assert_eq!(display_dir(b"/", Some(b"/")), b"/");
    }

    #[test]
    fn directories_are_shortened() {
        assert_eq!(short_dir(b"~/Projects/Reef"), b"~/Pro/Reef");
        assert_eq!(short_dir(b"/usr/share/doc"), b"/usr/sha/doc");
        assert_eq!(short_dir(b"~"), b"~");
        assert_eq!(short_dir(b"/"), b"/");
    }

    #[test]
    fn first_line_has_user_host_and_directory() {
        let mut expected = b"[wayne@cachyos ~/Pro/Reef]\n".to_vec();
        for _ in 0..6 {
            expected.extend_from_slice("\u{F00DB}".as_bytes());
        }
        expected.push(b' ');
        assert_eq!(plain(b"/home/wayne/Projects/Reef", None), expected);
    }

    #[test]
    fn clean_repository_shows_check_mark() {
        let git = status(branch(b"main"), 0, 0, 0, 0);
        // A space follows the directory, and the segment starts with one too.
        assert!(
            plain(b"/r", Some(&git))
                .starts_with("[wayne@cachyos /r]  (main|\u{2714})\n".as_bytes())
        );
    }

    #[test]
    fn staged_and_unstaged_counts() {
        let git = status(branch(b"main"), 1, 3, 0, 0);
        assert!(contains(
            &plain(b"/r", Some(&git)),
            " (main|\u{25CF}1\u{271A}3)".as_bytes()
        ));
    }

    #[test]
    fn ahead_and_behind_come_before_the_state() {
        let ahead = status(branch(b"main"), 0, 0, 1, 0);
        assert!(contains(
            &plain(b"/r", Some(&ahead)),
            "(main|\u{2191}1|\u{2714})".as_bytes()
        ));
        let diverged = status(branch(b"main"), 0, 0, 1, 2);
        assert!(contains(
            &plain(b"/r", Some(&diverged)),
            "(main|\u{2191}1\u{2193}2|\u{2714})".as_bytes()
        ));
    }

    #[test]
    fn detached_head_shows_commit_in_parentheses() {
        let git = status(Head::Detached(b"a6fce3e5".to_vec()), 0, 0, 0, 0);
        assert!(contains(
            &plain(b"/r", Some(&git)),
            b" ((a6fce3e5)|\xe2\x9c\x94)"
        ));
    }

    #[test]
    fn root_gets_double_chevron() {
        let root = render(&Context {
            cwd: b"/",
            home: None,
            user: b"root",
            host: b"box",
            root: true,
            color: false,
            git: None,
        });
        assert!(root.ends_with("\n\u{276F}\u{276F} ".as_bytes()));
    }

    #[test]
    fn colors_match_the_reference_prompt() {
        let colored = render(&Context {
            cwd: b"/home/wayne",
            home: Some(b"/home/wayne"),
            user: b"wayne",
            host: b"cachyos",
            root: false,
            color: true,
            git: None,
        });
        assert!(colored.starts_with(b"\x1b[91;1m[\x1b[93;1mwayne\x1b[92;1m@"));
        assert!(contains(&colored, "\x1b[92;1m\u{F00DB}".as_bytes()));
    }
}
