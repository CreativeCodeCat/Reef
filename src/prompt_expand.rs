//! Expansion of `PS1`, following meiksh's prompt specification (see
//! `docs/features/ps1-prompt-extensions.md` in meiksh).
//!
//! Without `set -o bash_prompts`, the value is subjected to parameter and
//! command substitution, and each `!` becomes the history number of the
//! command about to be read (`!!` gives a literal `!`). Backslashes are kept.
//!
//! With `set -o bash_prompts`, backslash escapes are decoded first (`\u`, `\h`,
//! `\w`, `\D{format}`, and so on), then the result goes through the same
//! substitutions. `\[` and `\]` mark non-printing text; Reef does not measure
//! the prompt's width, so they are dropped.

use crate::shell::Shell;
use crate::sys;

/// The values the escapes refer to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub user: String,
    pub host: String,
    pub cwd: String,
    pub home: String,
    /// The basename of `$0`.
    pub shell_name: String,
    pub root: bool,
    pub tty: String,
    /// The history number of the command about to be read.
    pub history: usize,
    /// How many prompts this session has shown, counting this one.
    pub counter: usize,
}

impl Context {
    /// The context for the shell as it is now.
    pub fn from_shell(shell: &Shell, history: usize, counter: usize) -> Self {
        let cwd = std::env::current_dir()
            .map(|dir| dir.display().to_string())
            .unwrap_or_default();
        let argv0 = shell.lookup("0").unwrap_or_default();
        Self {
            user: shell
                .lookup("USER")
                .filter(|user| !user.is_empty())
                .or_else(passwd_name)
                .unwrap_or_else(|| "?".to_string()),
            host: host_name(),
            cwd,
            home: shell.lookup("HOME").unwrap_or_default(),
            shell_name: argv0.rsplit('/').next().unwrap_or_default().to_string(),
            root: effective_uid() == 0,
            tty: tty_name(),
            history,
            counter,
        }
    }
}

/// The prompt text for `raw`, with the history number and prompt counter filled in.
pub fn expand(shell: &Shell, raw: &str, history: usize, counter: usize) -> String {
    let context = Context::from_shell(shell, history, counter);
    let quoted = if shell.bash_prompts() {
        decode(raw, &context)
    } else {
        quote_raw(raw)
    };
    let expanded = shell.capture(&format!("printf '%s' \"{quoted}\""));
    substitute_history(&expanded, history)
}

/// Makes the raw text safe inside double quotes, keeping `$` and backquotes
/// so that they still expand.
fn quote_raw(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch == '\\' || ch == '"' {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Decodes backslash escapes into text that is safe inside double quotes.
/// Raw `$` and backquotes are kept for expansion.
fn decode(raw: &str, context: &Context) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        i += 1;
        if ch == '"' {
            out.push_str("\\\"");
            continue;
        }
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        let Some(&next) = chars.get(i) else {
            out.push_str("\\\\");
            break;
        };
        i += 1;
        let text = match next {
            'a' => "\u{7}".to_string(),
            'd' => format_time("%a %b %e"),
            'D' if chars.get(i) == Some(&'{') => {
                let close = chars[i..]
                    .iter()
                    .position(|&c| c == '}')
                    .map_or(chars.len(), |offset| i + offset);
                let format: String = chars[i + 1..close.min(chars.len())].iter().collect();
                i = (close + 1).min(chars.len());
                format_time(if format.is_empty() { "%X" } else { &format })
            }
            'e' => "\u{1b}".to_string(),
            'h' => context
                .host
                .split('.')
                .next()
                .unwrap_or_default()
                .to_string(),
            'H' => context.host.clone(),
            'j' => "0".to_string(),
            'l' => context.tty.clone(),
            'n' => "\n".to_string(),
            'r' => "\r".to_string(),
            's' => context.shell_name.clone(),
            't' => format_time("%H:%M:%S"),
            'T' => format_time("%I:%M:%S"),
            '@' => format_time("%I:%M %p"),
            'A' => format_time("%H:%M"),
            'u' => context.user.clone(),
            'v' => version(false),
            'V' => version(true),
            'w' => collapse_home(&context.cwd, &context.home),
            'W' => basename_or_home(&context.cwd, &context.home),
            '!' => context.history.to_string(),
            '#' => context.counter.to_string(),
            '$' => if context.root { "#" } else { "$" }.to_string(),
            '[' | ']' => String::new(),
            '\\' => "\\".to_string(),
            '0'..='7' => {
                // Up to three octal digits, the first already read.
                let mut value = next.to_digit(8).unwrap_or(0);
                for _ in 0..2 {
                    match chars.get(i).and_then(|c| c.to_digit(8)) {
                        Some(digit) => {
                            value = value * 8 + digit;
                            i += 1;
                        }
                        None => break,
                    }
                }
                char::from_u32(value).map(String::from).unwrap_or_default()
            }
            other => format!("\\{other}"),
        };
        out.push_str(&quote_literal(&text));
    }
    out
}

/// Escapes text that must appear literally inside double quotes.
fn quote_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '\\' | '"' | '$' | '`') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Replaces each `!` with the history number; `!!` gives one `!`.
fn substitute_history(text: &str, history: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '!' {
            out.push(ch);
        } else if chars.peek() == Some(&'!') {
            chars.next();
            out.push('!');
        } else {
            out.push_str(&history.to_string());
        }
    }
    out
}

/// `%Y`-style formatting of the local time, using `strftime(3)`.
fn format_time(format: &str) -> String {
    let tm = sys::time::local_time_now();
    String::from_utf8_lossy(&sys::time::format_strftime(format.as_bytes(), &tm, 256)).into_owned()
}

fn version(full: bool) -> String {
    let mut parts = env!("CARGO_PKG_VERSION").split('.');
    let major = parts.next().unwrap_or("0");
    let minor = parts.next().unwrap_or("0");
    if full {
        env!("CARGO_PKG_VERSION").to_string()
    } else {
        format!("{major}.{minor}")
    }
}

/// `cwd` with `home` replaced by `~`.
fn collapse_home(cwd: &str, home: &str) -> String {
    match cwd.strip_prefix(home) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
            format!("~{rest}")
        }
        _ => cwd.to_string(),
    }
}

/// The last part of `cwd`, or `~` when `cwd` is `home`.
fn basename_or_home(cwd: &str, home: &str) -> String {
    if !home.is_empty() && cwd == home {
        "~".to_string()
    } else {
        cwd.rsplit('/')
            .find(|part| !part.is_empty())
            .unwrap_or("/")
            .to_string()
    }
}

fn effective_uid() -> u32 {
    sys::process::effective_uid_raw()
}

fn passwd_name() -> Option<String> {
    sys::process::getpwuid_name(effective_uid()).map(|name| String::from_utf8_lossy(&name).into_owned())
}

fn host_name() -> String {
    sys::process::hostname_bytes()
        .map(|name| String::from_utf8_lossy(&name).into_owned())
        .unwrap_or_else(|| "?".to_string())
}

/// The basename of the terminal on standard input, or `tty`.
fn tty_name() -> String {
    sys::tty::tty_basename(0)
        .map(|name| String::from_utf8_lossy(&name).into_owned())
        .unwrap_or_else(|| "tty".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> Context {
        Context {
            user: "wayne".to_string(),
            host: "box.local".to_string(),
            cwd: "/home/wayne/src".to_string(),
            home: "/home/wayne".to_string(),
            shell_name: "reef".to_string(),
            root: false,
            tty: "pts/3".to_string(),
            history: 42,
            counter: 7,
        }
    }

    #[test]
    fn posix_mode_keeps_backslashes_and_counts_bangs() {
        let mut shell = Shell::empty();
        shell.set_var("NAME", "x");
        assert_eq!(expand(&shell, "$NAME \\u!", 5, 1), "x \\u5");
        assert_eq!(expand(&shell, "a!!b", 5, 1), "a!b");
    }

    #[test]
    fn bash_escapes_are_decoded() {
        let ctx = context();
        assert_eq!(decode("\\u@\\h", &ctx), "wayne@box");
        assert_eq!(decode("\\H", &ctx), "box.local");
        assert_eq!(decode("\\w", &ctx), "~/src");
        assert_eq!(decode("\\W", &ctx), "src");
        assert_eq!(decode("\\s \\l \\j", &ctx), "reef pts/3 0");
        assert_eq!(decode("\\# \\!", &ctx), "7 42");
        assert_eq!(decode("\\$", &ctx), "\\$");
        assert_eq!(decode("\\101\\\\", &ctx), "A\\\\");
    }

    #[test]
    fn escaped_text_is_literal_inside_quotes() {
        let ctx = Context {
            user: "$HOME".to_string(),
            ..context()
        };
        assert_eq!(decode("\\u", &ctx), "\\$HOME");
        assert_eq!(decode("\\[x\\]", &ctx), "x");
        assert_eq!(decode("\\q", &ctx), "\\\\q");
    }

    #[test]
    fn working_directory_escapes() {
        assert_eq!(collapse_home("/home/wayne", "/home/wayne"), "~");
        assert_eq!(collapse_home("/home/waynex", "/home/wayne"), "/home/waynex");
        assert_eq!(basename_or_home("/", "/home/wayne"), "/");
        assert_eq!(basename_or_home("/home/wayne", "/home/wayne"), "~");
    }

    #[test]
    fn the_time_escape_formats_something() {
        assert!(!format_time("%H").is_empty());
        assert_eq!(format_time("%%"), "%");
    }
}
