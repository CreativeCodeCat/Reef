//! The built-in prompt. It is used only when `REEF_PROMPT=reef` is set in
//! `~/.config/reef/prompt`, and it replaces `PS1` only while `PS1` still has
//! the value startup gave it.
//!
//! ```text
//! [user@host ~/Pro/Reef] (main|✚2)
//! 󰃛󰃛󰃛󰃛󰃛󰃛
//! ```
//!
//! The first line has the user, host, and a shortened directory, then the Git
//! segment. The second line is a row of colored glyphs, where a root shell
//! shows `❯❯` instead.
//!
//! Every part can be set in the prompt file. The variables are listed in the
//! README. Colors are style strings, as in the style file, and an empty
//! value means no color. Colors are off when `NO_COLOR` is set.

use crate::bstr::ByteWriter;
use crate::shell::state::Shell;
use crate::sys;

use super::prompt_git::{self, GitStatus, Head};
use super::style;

const RESET: &[u8] = b"\x1b[m";
/// How many glyphs make up the second line.
const GLYPH_COUNT: usize = 6;
const DEFAULT_GLYPH: &str = "\u{F00DB}";
const DEFAULT_ROOT: &str = "\u{276F}\u{276F}";
const DEFAULT_DIR_LENGTH: usize = 3;
const DEFAULT_GLYPH_COLORS: [&str; 6] = [
    "fg=bright-green,bold",
    "fg=bright-magenta,bold",
    "fg=bright-red,bold",
    "fg=bright-yellow,bold",
    "fg=bright-blue,bold",
    "fg=bright-cyan,bold",
];

/// The settings of the built-in prompt, read from the prompt file.
pub(crate) struct Settings {
    pub(crate) show_user: bool,
    pub(crate) show_host: bool,
    pub(crate) show_git: bool,
    /// Whether the Git segment shows the number of staged and unstaged files.
    pub(crate) git_counts: bool,
    /// Each directory name but the last is cut to this many characters. Zero
    /// keeps every name whole.
    pub(crate) dir_length: usize,
    pub(crate) glyph: Vec<u8>,
    pub(crate) glyph_colors: Vec<Vec<u8>>,
    pub(crate) root: Vec<u8>,
    pub(crate) bracket: Vec<u8>,
    pub(crate) user: Vec<u8>,
    pub(crate) at: Vec<u8>,
    pub(crate) host: Vec<u8>,
    pub(crate) dir: Vec<u8>,
    pub(crate) root_color: Vec<u8>,
    pub(crate) branch: Vec<u8>,
    pub(crate) detached: Vec<u8>,
    pub(crate) staged: Vec<u8>,
    pub(crate) unstaged: Vec<u8>,
}

impl Settings {
    /// The settings a prompt file that sets nothing gives.
    pub(crate) fn defaults() -> Settings {
        Settings {
            show_user: true,
            show_host: true,
            show_git: true,
            git_counts: true,
            dir_length: DEFAULT_DIR_LENGTH,
            glyph: DEFAULT_GLYPH.as_bytes().to_vec(),
            glyph_colors: DEFAULT_GLYPH_COLORS
                .iter()
                .map(|spec| style::sgr(spec.as_bytes()))
                .collect(),
            root: DEFAULT_ROOT.as_bytes().to_vec(),
            bracket: style::sgr(b"fg=bright-red,bold"),
            user: style::sgr(b"fg=bright-yellow,bold"),
            at: style::sgr(b"fg=bright-green,bold"),
            host: style::sgr(b"fg=bright-blue,bold"),
            dir: style::sgr(b"fg=bright-red,bold"),
            root_color: Vec::new(),
            branch: style::sgr(b"fg=green"),
            detached: style::sgr(b"fg=red"),
            staged: style::sgr(b"fg=green"),
            unstaged: style::sgr(b"fg=red"),
        }
    }

    /// The settings from the shell's variables, with the defaults for any
    /// that are unset or not understood.
    pub(crate) fn from_shell(shell: &Shell) -> Settings {
        let d = Settings::defaults();
        Settings {
            show_user: flag(shell, b"REEF_PROMPT_USER", d.show_user),
            show_host: flag(shell, b"REEF_PROMPT_HOST", d.show_host),
            show_git: flag(shell, b"REEF_PROMPT_GIT", d.show_git),
            git_counts: flag(shell, b"REEF_PROMPT_GIT_COUNTS", d.git_counts),
            dir_length: number(shell, b"REEF_PROMPT_DIR_LENGTH").unwrap_or(d.dir_length),
            glyph: text(shell, b"REEF_PROMPT_GLYPH").unwrap_or(d.glyph),
            glyph_colors: glyph_colors(shell, d.glyph_colors),
            root: text(shell, b"REEF_PROMPT_ROOT").unwrap_or(d.root),
            bracket: color(shell, b"REEF_PROMPT_COLOR_BRACKET", &d.bracket),
            user: color(shell, b"REEF_PROMPT_COLOR_USER", &d.user),
            at: color(shell, b"REEF_PROMPT_COLOR_AT", &d.at),
            host: color(shell, b"REEF_PROMPT_COLOR_HOST", &d.host),
            dir: color(shell, b"REEF_PROMPT_COLOR_DIR", &d.dir),
            root_color: color(shell, b"REEF_PROMPT_COLOR_ROOT", &d.root_color),
            branch: color(shell, b"REEF_PROMPT_COLOR_BRANCH", &d.branch),
            detached: color(shell, b"REEF_PROMPT_COLOR_DETACHED", &d.detached),
            staged: color(shell, b"REEF_PROMPT_COLOR_STAGED", &d.staged),
            unstaged: color(shell, b"REEF_PROMPT_COLOR_UNSTAGED", &d.unstaged),
        }
    }
}

/// `1` and `0` set a flag. Any other value keeps the default.
fn flag(shell: &Shell, name: &[u8], default: bool) -> bool {
    match shell.get_var(name) {
        Some(b"1") => true,
        Some(b"0") => false,
        _ => default,
    }
}

fn number(shell: &Shell, name: &[u8]) -> Option<usize> {
    let value = shell.get_var(name)?;
    std::str::from_utf8(value).ok()?.parse().ok()
}

/// A non-empty text value, or `None` when the variable is unset or empty.
fn text(shell: &Shell, name: &[u8]) -> Option<Vec<u8>> {
    shell
        .get_var(name)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_vec())
}

/// A color from a style string. An empty value means no color. A value that
/// is not understood keeps the default.
fn color(shell: &Shell, name: &[u8], default: &[u8]) -> Vec<u8> {
    match shell.get_var(name) {
        None => default.to_vec(),
        Some(b"") => Vec::new(),
        Some(value) => {
            let sequence = style::sgr(value);
            if sequence.is_empty() {
                default.to_vec()
            } else {
                sequence
            }
        }
    }
}

/// The glyph colors, as style strings separated by spaces. The default list
/// applies when none of them is understood.
fn glyph_colors(shell: &Shell, default: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    let Some(value) = shell.get_var(b"REEF_PROMPT_GLYPH_COLORS") else {
        return default;
    };
    let parsed: Vec<Vec<u8>> = value
        .split(|b| b.is_ascii_whitespace())
        .filter(|part| !part.is_empty())
        .map(style::sgr)
        .filter(|sequence| !sequence.is_empty())
        .collect();
    if parsed.is_empty() { default } else { parsed }
}

/// The prompt for the next line. A `reef_prompt` function, if defined,
/// supplies it. Otherwise the built-in prompt applies when it is turned on,
/// and `PS1` applies in every other case.
pub(crate) fn ps1(shell: &mut Shell) -> Vec<u8> {
    if shell.functions().get(b"reef_prompt".as_slice()).is_some() {
        let program = std::rc::Rc::new(crate::syntax::parse(b"reef_prompt").unwrap_or_default());
        if let Ok(output) = shell.capture_output_program(&program) {
            return output;
        }
    }
    if shell.reef_prompt && shell.ps1_seeded {
        build(shell)
    } else {
        super::prompt::expand_prompt(shell, b"PS1", b"$ ")
    }
}

/// Gathers what the prompt shows from the shell and the system, then renders it.
fn build(shell: &Shell) -> Vec<u8> {
    let settings = Settings::from_shell(shell);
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
    let git = if settings.show_git {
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
        settings: &settings,
    })
}

/// Everything the prompt shows.
pub(crate) struct Context<'a> {
    pub(crate) cwd: &'a [u8],
    pub(crate) home: Option<&'a [u8]>,
    pub(crate) user: &'a [u8],
    pub(crate) host: &'a [u8],
    pub(crate) root: bool,
    /// `false` leaves every part uncolored, as `NO_COLOR` asks.
    pub(crate) color: bool,
    pub(crate) git: Option<&'a GitStatus>,
    pub(crate) settings: &'a Settings,
}

/// Lays out the two prompt lines. The text ends after the glyph row, where the
/// input goes.
pub(crate) fn render(ctx: &Context) -> Vec<u8> {
    let s = ctx.settings;
    let color = ctx.color;
    let dir = dir_text(ctx.cwd, ctx.home, s.dir_length);

    let mut out = Vec::new();
    paint(&mut out, b"[", &s.bracket, color);
    let mut identity = false;
    if s.show_user {
        paint(&mut out, ctx.user, &s.user, color);
        identity = true;
    }
    if s.show_host {
        if s.show_user {
            paint(&mut out, b"@", &s.at, color);
        }
        paint(&mut out, ctx.host, &s.host, color);
        identity = true;
    }
    if identity {
        out.push(b' ');
    }
    paint(&mut out, &dir, &s.dir, color);
    paint(&mut out, b"]", &s.bracket, color);

    if let Some(git) = ctx.git {
        out.push(b' ');
        git_segment(&mut out, git, s, color);
    }

    out.push(b'\n');
    if ctx.root {
        paint(&mut out, &s.root, &s.root_color, color);
    } else if !s.glyph_colors.is_empty() {
        for index in 0..GLYPH_COUNT {
            let seq = &s.glyph_colors[index % s.glyph_colors.len()];
            paint(&mut out, &s.glyph, seq, color);
        }
    } else {
        for _ in 0..GLYPH_COUNT {
            out.extend_from_slice(&s.glyph);
        }
    }
    out.push(b' ');
    out
}

/// Appends `text` in `seq`, and resets the style afterwards. Plain text when
/// colors are off or `seq` is empty.
fn paint(out: &mut Vec<u8>, text: &[u8], seq: &[u8], color: bool) {
    if color && !seq.is_empty() {
        out.extend_from_slice(seq);
        out.extend_from_slice(text);
        out.extend_from_slice(RESET);
    } else {
        out.extend_from_slice(text);
    }
}

/// Appends the branch and state in parentheses, such as ` (main|↑1|✚2)`.
fn git_segment(out: &mut Vec<u8>, git: &GitStatus, s: &Settings, color: bool) {
    out.extend_from_slice(b" (");
    match &git.head {
        Head::Branch(name) => paint(out, name, &s.branch, color),
        Head::Detached(sha) => {
            let mut text = Vec::with_capacity(sha.len() + 2);
            text.push(b'(');
            text.extend_from_slice(sha);
            text.push(b')');
            paint(out, &text, &s.detached, color);
        }
    }
    if git.ahead > 0 || git.behind > 0 {
        out.push(b'|');
        if git.ahead > 0 {
            out.extend_from_slice("\u{2191}".as_bytes());
            out.extend_from_slice(&number_bytes(git.ahead));
        }
        if git.behind > 0 {
            out.extend_from_slice("\u{2193}".as_bytes());
            out.extend_from_slice(&number_bytes(git.behind));
        }
    }
    out.push(b'|');
    if git.staged == 0 && git.unstaged == 0 {
        out.extend_from_slice("\u{2714}".as_bytes());
    } else {
        if git.staged > 0 {
            let text = counted("\u{25CF}", git.staged, s.git_counts);
            paint(out, &text, &s.staged, color);
        }
        if git.unstaged > 0 {
            let text = counted("\u{271A}", git.unstaged, s.git_counts);
            paint(out, &text, &s.unstaged, color);
        }
    }
    out.push(b')');
}

/// `symbol` followed by `count`, or only `symbol` when counts are off.
fn counted(symbol: &str, count: u32, show_count: bool) -> Vec<u8> {
    let mut text = symbol.as_bytes().to_vec();
    if show_count {
        text.extend_from_slice(&number_bytes(count));
    }
    text
}

fn number_bytes(value: u32) -> Vec<u8> {
    ByteWriter::new().usize_val(value as usize).finish()
}

/// The directory as the prompt shows it: `~` for home, shortened when
/// `dir_length` is not zero.
fn dir_text(cwd: &[u8], home: Option<&[u8]>, dir_length: usize) -> Vec<u8> {
    let shown = display_dir(cwd, home);
    if dir_length == 0 {
        shown
    } else {
        short_dir(&shown, dir_length)
    }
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

/// Shortens every component but the last to `length` characters:
/// `~/Projects/Reef` becomes `~/Pro/Reef`.
fn short_dir(path: &[u8], length: usize) -> Vec<u8> {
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
            out.extend_from_slice(first_chars(part, length));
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
        let settings = Settings::defaults();
        render(&Context {
            cwd,
            home: Some(b"/home/wayne"),
            user: b"wayne",
            host: b"cachyos",
            root: false,
            color: false,
            git,
            settings: &settings,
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
        assert_eq!(short_dir(b"~/Projects/Reef", 3), b"~/Pro/Reef");
        assert_eq!(short_dir(b"/usr/share/doc", 3), b"/usr/sha/doc");
        assert_eq!(short_dir(b"~/Projects/Reef", 5), b"~/Proje/Reef");
        assert_eq!(short_dir(b"~", 3), b"~");
        assert_eq!(short_dir(b"/", 3), b"/");
        assert_eq!(dir_text(b"/usr/share/doc", None, 0), b"/usr/share/doc");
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
    fn user_and_host_can_be_hidden() {
        let mut settings = Settings::defaults();
        settings.show_user = false;
        let text = render(&Context {
            cwd: b"/home/wayne/Projects/Reef",
            home: Some(b"/home/wayne"),
            user: b"wayne",
            host: b"cachyos",
            root: false,
            color: false,
            git: None,
            settings: &settings,
        });
        assert!(text.starts_with(b"[cachyos ~/Pro/Reef]\n"));
        settings.show_host = false;
        let text = render(&Context {
            cwd: b"/home/wayne",
            home: Some(b"/home/wayne"),
            user: b"wayne",
            host: b"cachyos",
            root: false,
            color: false,
            git: None,
            settings: &settings,
        });
        assert!(text.starts_with(b"[~]\n"));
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
    fn counts_can_be_hidden() {
        let git = status(branch(b"main"), 1, 3, 0, 0);
        let mut settings = Settings::defaults();
        settings.git_counts = false;
        let text = render(&Context {
            cwd: b"/r",
            home: None,
            user: b"wayne",
            host: b"cachyos",
            root: false,
            color: false,
            git: Some(&git),
            settings: &settings,
        });
        assert!(contains(&text, " (main|\u{25CF}\u{271A})".as_bytes()));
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
        let settings = Settings::defaults();
        let root = render(&Context {
            cwd: b"/",
            home: None,
            user: b"root",
            host: b"box",
            root: true,
            color: false,
            git: None,
            settings: &settings,
        });
        assert!(root.ends_with("\n\u{276F}\u{276F} ".as_bytes()));
    }

    #[test]
    fn colors_match_the_defaults() {
        let settings = Settings::defaults();
        let colored = render(&Context {
            cwd: b"/home/wayne",
            home: Some(b"/home/wayne"),
            user: b"wayne",
            host: b"cachyos",
            root: false,
            color: true,
            git: None,
            settings: &settings,
        });
        assert!(colored.starts_with(b"\x1b[91;1m[\x1b[m\x1b[93;1mwayne\x1b[m\x1b[92;1m@"));
        assert!(contains(&colored, "\x1b[92;1m\u{F00DB}".as_bytes()));
    }

    #[test]
    fn no_color_removes_every_style() {
        let settings = Settings::defaults();
        let text = render(&Context {
            cwd: b"/home/wayne",
            home: Some(b"/home/wayne"),
            user: b"wayne",
            host: b"cachyos",
            root: false,
            color: false,
            git: None,
            settings: &settings,
        });
        assert!(!contains(&text, b"\x1b["));
    }

    #[test]
    fn colors_come_from_settings() {
        let mut settings = Settings::defaults();
        settings.user = style::sgr(b"fg=#59fff9");
        let text = render(&Context {
            cwd: b"/home/wayne",
            home: Some(b"/home/wayne"),
            user: b"wayne",
            host: b"cachyos",
            root: false,
            color: true,
            git: None,
            settings: &settings,
        });
        assert!(contains(&text, b"\x1b[38;2;89;255;249mwayne\x1b[m"));
    }
}
