//! Colors for the line being edited. The word in command position is green
//! when the command exists and red when it does not. `sudo` is always blue,
//! and the command after it is colored as usual. Other words, operators, and
//! keywords are left as they are.
//!
//! The result is one mark per byte of the line. The redraw path turns marks
//! into SGR sequences while it writes the line, so the text and the cursor
//! math are unchanged.

use crate::builtin;
use crate::hash::ShellSet;
use crate::shell::state::Shell;
use crate::sys;

/// No color.
pub(crate) const PLAIN: u8 = 0;
/// A command that exists.
pub(crate) const GREEN: u8 = 1;
/// A command that does not exist.
pub(crate) const RED: u8 = 2;
/// `sudo`.
pub(crate) const BLUE: u8 = 3;

/// Words that start a compound command or end one. They keep command position
/// for the word after them, and they are not commands themselves.
const KEYWORDS: &[&[u8]] = &[
    b"if", b"then", b"else", b"elif", b"fi", b"while", b"until", b"do", b"done", b"{", b"}", b"!",
];

/// Options of `sudo` that take a separate value, such as `sudo -u root`.
const SUDO_VALUE_OPTIONS: &[&[u8]] = &[
    b"-u", b"-g", b"-C", b"-D", b"-h", b"-p", b"-r", b"-t", b"-U",
];

/// Returns one mark per byte of `line`. `known` says whether a command name
/// can be run.
pub(crate) fn marks(line: &[u8], known: &dyn Fn(&[u8]) -> bool) -> Vec<u8> {
    let mut marks = vec![PLAIN; line.len()];
    let mut command_position = true;
    let mut after_redirect = false;
    // Set after `sudo`: its options and their values are not commands.
    let mut after_sudo = false;
    let mut sudo_value_next = false;
    let mut i = 0;
    while i < line.len() {
        let byte = line[i];
        if is_blank(byte) {
            i += 1;
            continue;
        }
        if is_operator(byte) {
            command_position = !matches!(byte, b'<' | b'>');
            after_redirect = matches!(byte, b'<' | b'>');
            after_sudo = false;
            sudo_value_next = false;
            i += 1;
            continue;
        }

        let start = i;
        i = word_end(line, i);
        let raw = &line[start..i];
        let plain = unquoted(raw);

        if after_sudo && sudo_value_next {
            sudo_value_next = false;
            continue;
        }
        if after_sudo && plain.first() == Some(&b'-') {
            sudo_value_next = SUDO_VALUE_OPTIONS.contains(&plain.as_slice());
            continue;
        }
        if !command_position || after_redirect {
            after_redirect = false;
            command_position = false;
            after_sudo = false;
            continue;
        }
        if plain == b"sudo" {
            // `sudo` is always blue. The command it runs comes next.
            marks[start..i].fill(BLUE);
            after_sudo = true;
            continue;
        }
        after_sudo = false;
        if KEYWORDS.contains(&plain.as_slice()) {
            continue;
        }
        if is_assignment(&plain) {
            // `NAME=value cmd`: the command comes after the assignments.
            continue;
        }
        if plain == b"for" || plain == b"case" {
            // The word after `for` or `case` is a name or a subject, not a command.
            command_position = false;
            continue;
        }

        let code = if known(&plain) { GREEN } else { RED };
        marks[start..i].fill(code);
        command_position = false;
    }
    marks
}

/// The names that count as known commands: builtins, functions, aliases, and
/// executables found in `PATH`. Taken once per editor entry.
pub(crate) fn command_names(shell: &Shell) -> ShellSet<Vec<u8>> {
    let mut names: ShellSet<Vec<u8>> = ShellSet::default();
    for name in builtin::all_builtin_names() {
        names.insert(name.to_vec());
    }
    for name in shell.functions().keys() {
        names.insert(name.clone());
    }
    for name in shell.aliases().keys() {
        names.insert(name.to_vec());
    }
    let path = shell
        .get_var(b"PATH")
        .map(|s| s.to_vec())
        .or_else(|| sys::env::env_var(b"PATH"))
        .unwrap_or_default();
    for dir in path.split(|&b| b == b':') {
        if dir.is_empty() {
            continue;
        }
        let Ok(c_dir) = crate::bstr::to_cstring(dir) else {
            continue;
        };
        let Ok(entries) = sys::fs::read_dir_entries_cstr(c_dir.as_c_str()) else {
            continue;
        };
        for entry in entries {
            let name = entry.to_bytes();
            if name == b"." || name == b".." {
                continue;
            }
            let mut candidate = dir.to_vec();
            candidate.push(b'/');
            candidate.extend_from_slice(name);
            if let Ok(stat) = sys::fs::stat_path(&candidate)
                && stat.is_regular_file()
                && stat.is_executable()
            {
                names.insert(name.to_vec());
            }
        }
    }
    names
}

fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn is_operator(byte: u8) -> bool {
    matches!(byte, b'|' | b'&' | b';' | b'(' | b')' | b'<' | b'>')
}

/// The index just past the word that starts at `start`. Quotes and backslash
/// escapes keep their bytes inside the word.
fn word_end(line: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < line.len() && !is_blank(line[i]) && !is_operator(line[i]) {
        match line[i] {
            quote @ (b'\'' | b'"') => {
                i += 1;
                while i < line.len() && line[i] != quote {
                    // A backslash inside double quotes keeps the next byte.
                    if quote == b'"' && line[i] == b'\\' && i + 1 < line.len() {
                        i += 1;
                    }
                    i += 1;
                }
                if i < line.len() {
                    i += 1;
                }
            }
            b'\\' => i = (i + 2).min(line.len()),
            _ => i += 1,
        }
    }
    i
}

/// The word with its quotes and backslashes removed, for the lookup.
fn unquoted(raw: &[u8]) -> Vec<u8> {
    raw.iter()
        .copied()
        .filter(|b| !matches!(b, b'\'' | b'"' | b'\\'))
        .collect()
}

/// `NAME=value`, where NAME is a valid variable name.
fn is_assignment(word: &[u8]) -> bool {
    word.iter()
        .position(|&b| b == b'=')
        .is_some_and(|eq| crate::syntax::is_name(&word[..eq]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known_set(names: &'static [&'static str]) -> impl Fn(&[u8]) -> bool {
        move |name: &[u8]| names.iter().any(|n| n.as_bytes() == name)
    }

    /// Renders each marked run as `[code:word]` so tests read easily.
    fn show(line: &[u8], known: &dyn Fn(&[u8]) -> bool) -> Vec<u8> {
        let marks = marks(line, known);
        let mut out = Vec::new();
        let mut i = 0;
        while i < line.len() {
            let mark = marks[i];
            let mut end = i;
            while end < line.len() && marks[end] == mark {
                end += 1;
            }
            let text = &line[i..end];
            match mark {
                PLAIN => out.extend_from_slice(text),
                GREEN => {
                    out.extend_from_slice(b"[g:");
                    out.extend_from_slice(text);
                    out.push(b']');
                }
                RED => {
                    out.extend_from_slice(b"[r:");
                    out.extend_from_slice(text);
                    out.push(b']');
                }
                _ => {
                    out.extend_from_slice(b"[b:");
                    out.extend_from_slice(text);
                    out.push(b']');
                }
            }
            i = end;
        }
        out
    }

    #[test]
    fn command_is_green_when_known_and_red_otherwise() {
        let known = known_set(&["ls"]);
        assert_eq!(show(b"ls -l", &known), b"[g:ls] -l");
        assert_eq!(show(b"nope -l", &known), b"[r:nope] -l");
    }

    #[test]
    fn sudo_is_blue_and_the_command_after_it_is_colored() {
        let known = known_set(&["ls"]);
        assert_eq!(show(b"sudo ls", &known), b"[b:sudo] [g:ls]");
        assert_eq!(show(b"sudo nope", &known), b"[b:sudo] [r:nope]");
    }

    #[test]
    fn sudo_options_and_their_values_are_skipped() {
        let known = known_set(&["ls"]);
        assert_eq!(show(b"sudo -u root ls", &known), b"[b:sudo] -u root [g:ls]");
        assert_eq!(show(b"sudo -E ls", &known), b"[b:sudo] -E [g:ls]");
    }

    #[test]
    fn command_position_follows_operators() {
        let known = known_set(&["ls", "echo"]);
        assert_eq!(show(b"ls | echo hi", &known), b"[g:ls] | [g:echo] hi");
        assert_eq!(show(b"ls && echo", &known), b"[g:ls] && [g:echo]");
        assert_eq!(show(b"echo > ls", &known), b"[g:echo] > ls");
    }

    #[test]
    fn keywords_and_assignments_are_not_colored() {
        let known = known_set(&["ls"]);
        assert_eq!(
            show(b"if ls; then ls; fi", &known),
            b"if [g:ls]; then [g:ls]; fi"
        );
        assert_eq!(show(b"FOO=1 ls", &known), b"FOO=1 [g:ls]");
    }

    #[test]
    fn quoted_command_name_is_looked_up_without_quotes() {
        let known = known_set(&["ls"]);
        assert_eq!(show(b"'ls' x", &known), b"[g:'ls'] x");
        assert_eq!(show(b"\"nope x\" y", &known), b"[r:\"nope x\"] y");
    }

    #[test]
    fn marks_match_the_line_length() {
        let known = known_set(&[]);
        let line = "echo 'é' | cat".as_bytes();
        assert_eq!(marks(line, &known).len(), line.len());
    }
}
