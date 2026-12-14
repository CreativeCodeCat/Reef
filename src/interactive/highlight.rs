//! Colors for the line being edited. The word in command position is green
//! when the command exists and red when it does not. `sudo` is always blue,
//! and the command after it is colored as usual. Arguments are colored too:
//! options (`-l`, `--all`) and quoted strings get their own colors, and an
//! argument that names an existing path is a file. Operators and keywords are
//! left as they are.
//!
//! The result is one mark per byte of the line. The redraw path turns marks
//! into SGR sequences while it writes the line, so the text and the cursor
//! math are unchanged.

use crate::builtin;
use crate::hash::{ShellMap, ShellSet};
use crate::interactive::manifest;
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
/// An option argument, such as `-l` or `--all`.
pub(crate) const OPTION: u8 = 4;
/// An argument that names an existing path.
pub(crate) const FILE: u8 = 5;
/// A quoted argument.
pub(crate) const QUOTE: u8 = 6;
/// A subcommand, such as `install` in `paxel install`.
pub(crate) const SUBCOMMAND: u8 = 7;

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
/// can be run, `is_path` says whether a word names an existing path, and
/// `is_subcommand(command, word)` says whether `word` is a subcommand of
/// `command`.
pub(crate) fn marks(
    line: &[u8],
    known: &dyn Fn(&[u8]) -> bool,
    is_path: &dyn Fn(&[u8]) -> bool,
    is_subcommand: &dyn Fn(&[u8], &[u8]) -> bool,
) -> Vec<u8> {
    // The command the line is running, and whether its next argument is
    // a subcommand candidate.
    let mut command: Option<Vec<u8>> = None;
    let mut subcommand_next = false;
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
            command = None;
            subcommand_next = false;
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
            marks[start..i].fill(OPTION);
            sudo_value_next = SUDO_VALUE_OPTIONS.contains(&plain.as_slice());
            continue;
        }
        if !command_position || after_redirect {
            // Options (`-v`) leave the subcommand slot open for the next word.
            let mut subcommand = false;
            if subcommand_next && plain.first() != Some(&b'-') {
                subcommand_next = false;
                subcommand = command
                    .as_deref()
                    .is_some_and(|cmd| is_subcommand(cmd, &plain));
            }
            if subcommand {
                marks[start..i].fill(SUBCOMMAND);
            } else if let Some(mark) = argument_mark(raw, &plain, is_path) {
                marks[start..i].fill(mark);
            }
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
        command = Some(plain.clone());
        subcommand_next = true;
    }
    marks
}

/// The color of an argument. Quotes come first, so a quoted path is quoted.
/// Then options, then existing paths. Anything else stays plain.
fn argument_mark(raw: &[u8], plain: &[u8], is_path: &dyn Fn(&[u8]) -> bool) -> Option<u8> {
    if matches!(raw.first(), Some(b'\'' | b'"')) {
        Some(QUOTE)
    } else if plain.len() > 1 && plain[0] == b'-' {
        Some(OPTION)
    } else if !plain.is_empty() && is_path(plain) {
        Some(FILE)
    } else {
        None
    }
}

/// What the highlighter knows about the shell, taken once per editor entry.
#[derive(Clone, Debug, Default)]
pub(crate) struct Known {
    /// Commands that can be run.
    pub(crate) names: ShellSet<Vec<u8>>,
    /// For each command with a manifest that has subcommands, its subcommands.
    /// An alias maps to the subcommands of the command it runs.
    pub(crate) subcommands: ShellMap<Vec<u8>, ShellSet<Vec<u8>>>,
}

/// Takes the command names and subcommands once per editor entry.
pub(crate) fn known(shell: &Shell) -> Known {
    Known {
        names: command_names(shell),
        subcommands: subcommand_names(shell),
    }
}

/// Whether a command word can be run. A word with a slash names a file
/// directly (`./build.sh`, `/usr/bin/env`), so it can be run when that file
/// is executable. Any other word is looked up in `known`.
pub(crate) fn runnable(known: &Known, word: &[u8]) -> bool {
    if word.contains(&b'/') {
        sys::fs::stat_path(word).is_ok_and(|s| s.is_regular_file() && s.is_executable())
    } else {
        known.names.contains(word)
    }
}

fn subcommand_names(shell: &Shell) -> ShellMap<Vec<u8>, ShellSet<Vec<u8>>> {
    let user = manifest::user_dir(shell);
    let mut map: ShellMap<Vec<u8>, ShellSet<Vec<u8>>> = ShellMap::default();
    for name in manifest::names(user.as_deref(), Some(manifest::VENDOR_DIR)) {
        let Some(node) = manifest::load(&name, user.as_deref(), Some(manifest::VENDOR_DIR)) else {
            continue;
        };
        if node.subcommands.is_empty() {
            continue;
        }
        let set: ShellSet<Vec<u8>> = node.subcommands.iter().map(|(n, _)| n.clone()).collect();
        map.insert(name, set);
    }
    let aliases: Vec<Vec<u8>> = shell.aliases().keys().map(|k| k.to_vec()).collect();
    for alias in aliases {
        let (target, _) = manifest::expand_aliases(&alias, Vec::new(), |name| {
            shell.aliases().get(name).map(|value| &value[..])
        });
        if let Some(set) = map.get(&target).cloned() {
            map.insert(alias, set);
        }
    }
    map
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

    /// Renders each marked run as `[code:word]` so tests read easily. No word
    /// names a path.
    fn show(line: &[u8], known: &dyn Fn(&[u8]) -> bool) -> Vec<u8> {
        show_with(line, known, &|_| false, &|_, _| false)
    }

    fn show_with(
        line: &[u8],
        known: &dyn Fn(&[u8]) -> bool,
        is_path: &dyn Fn(&[u8]) -> bool,
        is_subcommand: &dyn Fn(&[u8], &[u8]) -> bool,
    ) -> Vec<u8> {
        let marks = marks(line, known, is_path, is_subcommand);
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
                SUBCOMMAND => {
                    out.extend_from_slice(b"[s:");
                    out.extend_from_slice(text);
                    out.push(b']');
                }
                BLUE => {
                    out.extend_from_slice(b"[b:");
                    out.extend_from_slice(text);
                    out.push(b']');
                }
                OPTION => {
                    out.extend_from_slice(b"[o:");
                    out.extend_from_slice(text);
                    out.push(b']');
                }
                FILE => {
                    out.extend_from_slice(b"[f:");
                    out.extend_from_slice(text);
                    out.push(b']');
                }
                _ => {
                    out.extend_from_slice(b"[q:");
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
        assert_eq!(show(b"ls -l", &known), b"[g:ls] [o:-l]");
        assert_eq!(show(b"nope -l", &known), b"[r:nope] [o:-l]");
    }

    #[test]
    fn command_given_as_a_path_is_green_when_it_is_executable() {
        use crate::sys::test_support::run_trace;
        use crate::trace_entries;

        let known = Known::default();
        run_trace(
            trace_entries![
                stat(str(b"./build.sh"), any) -> stat_file(0o755),
                stat(str(b"./notes.txt"), any) -> stat_file(0o644),
                stat(str(b"./missing"), any) -> err(sys::constants::ENOENT),
            ],
            || {
                assert!(runnable(&known, b"./build.sh"));
                assert!(!runnable(&known, b"./notes.txt"));
                assert!(!runnable(&known, b"./missing"));
            },
        );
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
        assert_eq!(
            show(b"sudo -u root ls", &known),
            b"[b:sudo] [o:-u] root [g:ls]"
        );
        assert_eq!(show(b"sudo -E ls", &known), b"[b:sudo] [o:-E] [g:ls]");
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
        assert_eq!(
            marks(line, &known, &|_| false, &|_, _| false).len(),
            line.len()
        );
    }

    #[test]
    fn options_are_colored_as_options() {
        let known = known_set(&["ls"]);
        assert_eq!(show(b"ls -l --all", &known), b"[g:ls] [o:-l] [o:--all]");
        assert_eq!(show(b"ls - x", &known), b"[g:ls] - x");
    }

    #[test]
    fn quoted_arguments_are_colored_as_quotes() {
        let known = known_set(&["echo"]);
        assert_eq!(
            show(b"echo 'a b' \"c\"", &known),
            b"[g:echo] [q:'a b'] [q:\"c\"]"
        );
    }

    #[test]
    fn arguments_that_name_a_path_are_files() {
        let known = known_set(&["cat"]);
        let paths = |word: &[u8]| word == b"Cargo.toml";
        assert_eq!(
            show_with(b"cat Cargo.toml nope", &known, &paths, &|_, _| false),
            b"[g:cat] [f:Cargo.toml] nope"
        );
    }

    #[test]
    fn sudo_options_are_colored_as_options() {
        let known = known_set(&["ls"]);
        assert_eq!(
            show(b"sudo -E ls -l", &known),
            b"[b:sudo] [o:-E] [g:ls] [o:-l]"
        );
    }

    #[test]
    fn subcommands_are_colored_after_their_command() {
        let known = known_set(&["paxel"]);
        let subs = |cmd: &[u8], word: &[u8]| cmd == b"paxel" && word == b"install";
        assert_eq!(
            show_with(b"paxel install -v", &known, &|_| false, &subs),
            b"[g:paxel] [s:install] [o:-v]"
        );
        // An option before the subcommand does not use up the subcommand slot.
        assert_eq!(
            show_with(b"paxel -v install", &known, &|_| false, &subs),
            b"[g:paxel] [o:-v] [s:install]"
        );
        // Only the first argument can be a subcommand.
        assert_eq!(
            show_with(b"paxel nope install", &known, &|_| false, &subs),
            b"[g:paxel] nope install"
        );
    }
}
