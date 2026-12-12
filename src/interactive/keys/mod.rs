//! Key binding parser: one `"KEYSEQ": FUNCTION` (or `KEYSEQ: COMMAND`
//! style) line at a time, as taken by the `bind` builtin and by the
//! default key bindings script.
//!
//! * [`apply_line`] parses one line and applies it to an
//!   [`KeyContext`]. Non-fatal diagnostics are returned in the report.
//! * [`escape`] decodes key names and quoted key sequences, and
//!   [`keybind`] splits a line into its key sequence and target.

#![allow(dead_code)]

pub(crate) mod escape;
pub(crate) mod keybind;

use std::sync::{Mutex, OnceLock};

use super::line_editor::keymap::{Keymap, KeymapEntry};
use crate::sys;

/// Global line-editor state: the key bindings. Modified by `bind` and
/// by the key bindings script, and read by the line editor.
pub(crate) fn global() -> &'static Mutex<KeyContext> {
    static CTX: OnceLock<Mutex<KeyContext>> = OnceLock::new();
    CTX.get_or_init(|| Mutex::new(KeyContext::new()))
}

/// The key bindings the line editor uses.
#[derive(Debug)]
pub(crate) struct KeyContext {
    pub keymap: Keymap,
}

/// The default key bindings, in the same form `bind` takes. Applied on
/// top of the hardwired keys every time an [`KeyContext`] is created.
pub(crate) const DEFAULT_BINDINGS_SCRIPT: &str = include_str!("../default_bindings.bind");

impl KeyContext {
    pub(crate) fn new() -> Self {
        let mut ctx = Self {
            keymap: Keymap::hardwired(),
        };
        for line in DEFAULT_BINDINGS_SCRIPT.split('\n') {
            let report = apply_line(line.as_bytes(), &mut ctx);
            debug_assert!(report.diagnostics.is_empty());
        }
        ctx
    }
}

impl Default for KeyContext {
    fn default() -> Self {
        Self::new()
    }
}

/// A single diagnostic (non-fatal) emitted while applying a line.
#[derive(Clone, Debug)]
pub(crate) struct Diagnostic {
    pub line: usize,
    pub message: Vec<u8>,
}

/// The outcome of applying one line.
#[derive(Clone, Debug, Default)]
pub(crate) struct Report {
    pub applied_lines: usize,
    pub diagnostics: Vec<Diagnostic>,
}

/// Parse and apply a single key binding line. Blank lines and lines
/// that start with `#` are ignored.
pub(crate) fn apply_line(line: &[u8], ctx: &mut KeyContext) -> Report {
    let mut report = Report::default();
    let trimmed = trim_whitespace(line);
    if trimmed.is_empty() || trimmed.first() == Some(&b'#') {
        return report;
    }
    match keybind::parse(trimmed) {
        Ok((seq, entry)) => {
            ctx.keymap.bind(&seq, entry);
            report.applied_lines += 1;
        }
        Err(msg) => report.diagnostics.push(Diagnostic {
            line: 1,
            message: msg,
        }),
    }
    report
}

/// Emit every diagnostic in `report` to stderr using the spec § 7
/// format.
pub(crate) fn report_diagnostics(file: &[u8], report: &Report) {
    for diag in &report.diagnostics {
        emit_diagnostic(file, diag);
    }
}

pub(crate) fn emit_diagnostic(file: &[u8], diag: &Diagnostic) {
    let mut msg = b"reef: ".to_vec();
    msg.extend_from_slice(file);
    if diag.line > 0 {
        msg.extend_from_slice(b": line ");
        msg.extend_from_slice(diag.line.to_string().as_bytes());
    }
    msg.extend_from_slice(b": ");
    msg.extend_from_slice(&diag.message);
    msg.push(b'\n');
    let _ = sys::fd_io::write_all_fd(sys::constants::STDERR_FILENO, &msg);
}

fn trim_whitespace(bytes: &[u8]) -> &[u8] {
    let mut s = 0;
    let mut e = bytes.len();
    while s < e && matches!(bytes[s], b' ' | b'\t' | b'\r') {
        s += 1;
    }
    while e > s && matches!(bytes[e - 1], b' ' | b'\t' | b'\r') {
        e -= 1;
    }
    &bytes[s..e]
}

/// Helper used by [`keybind`] to re-interpret a key-sequence macro RHS
/// as a bindable [`KeymapEntry::Macro`]; exposed here so both parsers
/// and the builtin can share it.
pub(crate) fn macro_entry(bytes: Vec<u8>) -> KeymapEntry {
    KeymapEntry::Macro(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keymap_dump(ctx: &KeyContext) -> Vec<u8> {
        let mut out = Vec::new();
        ctx.keymap.dump_inputrc(&mut out);
        out
    }

    fn has(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn trim_whitespace_strips_both_sides() {
        assert_eq!(trim_whitespace(b"  x \t"), b"x");
        assert_eq!(trim_whitespace(b""), b"");
    }

    #[test]
    fn blank_and_comment_lines_are_ignored() {
        let mut ctx = KeyContext::new();
        let before = keymap_dump(&ctx);
        assert_eq!(apply_line(b"", &mut ctx).applied_lines, 0);
        assert_eq!(apply_line(b"   ", &mut ctx).applied_lines, 0);
        assert_eq!(
            apply_line(b"# \"x\": beginning-of-line", &mut ctx).applied_lines,
            0
        );
        assert_eq!(keymap_dump(&ctx), before);
    }

    #[test]
    fn function_line_binds_the_key() {
        let mut ctx = KeyContext::new();
        let report = apply_line(b"\"\\C-x\": beginning-of-line", &mut ctx);
        assert_eq!(report.applied_lines, 1);
        assert!(report.diagnostics.is_empty());
        assert!(has(&keymap_dump(&ctx), b"\"\\C-x\": beginning-of-line"));
    }

    #[test]
    fn rebind_overrides_previous_binding() {
        let mut ctx = KeyContext::new();
        apply_line(b"\"\\C-a\": end-of-line", &mut ctx);
        let text = keymap_dump(&ctx);
        assert!(has(&text, b"\"\\C-a\": end-of-line"));
        assert!(!has(&text, b"\"\\C-a\": beginning-of-line"));
    }

    #[test]
    fn unknown_function_is_diagnosed() {
        let mut ctx = KeyContext::new();
        let report = apply_line(b"\"\\C-x\": no-such-function", &mut ctx);
        assert_eq!(report.applied_lines, 0);
        assert_eq!(report.diagnostics.len(), 1);
    }

    /// `examples/key_bindings` lists every default binding in `bind` form.
    /// Applying it to a bare keymap must give the same keymap as the
    /// built-in defaults, so the two cannot drift apart.
    #[test]
    fn example_key_bindings_match_the_defaults() {
        let example = include_str!("../../../examples/key_bindings");
        let mut from_example = KeyContext {
            keymap: Keymap::hardwired(),
        };
        let mut lines = 0;
        for line in example.split('\n') {
            let Some(inner) = line
                .strip_prefix("bind '")
                .and_then(|rest| rest.strip_suffix('\''))
            else {
                continue;
            };
            lines += 1;
            let report = apply_line(inner.as_bytes(), &mut from_example);
            assert!(
                report.diagnostics.is_empty(),
                "{line:?}: {:?}",
                report.diagnostics
            );
        }
        assert_eq!(
            lines,
            DEFAULT_BINDINGS_SCRIPT
                .lines()
                .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
                .count()
        );
        assert_eq!(keymap_dump(&from_example), keymap_dump(&KeyContext::new()));
    }

    #[test]
    fn default_script_applies_without_diagnostics() {
        for line in DEFAULT_BINDINGS_SCRIPT.split('\n') {
            let report = apply_line(line.as_bytes(), &mut KeyContext::new());
            assert!(
                report.diagnostics.is_empty(),
                "{line:?}: {:?}",
                report.diagnostics
            );
        }
    }

    #[test]
    fn default_context_has_emacs_defaults_and_hardwired_keys() {
        let ctx = KeyContext::new();
        let text = keymap_dump(&ctx);
        assert!(has(&text, b"\"\\C-a\": beginning-of-line"));
        let mut hardwired = Vec::new();
        Keymap::hardwired().dump_inputrc(&mut hardwired);
        for line in hardwired.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            assert!(has(&text, line), "missing hardwired binding: {line:?}");
        }
    }
}

/// Helpers for tests that change the global key bindings.
pub(crate) mod test_helpers {
    use super::{KeyContext, global};

    /// Run `f` with the global key bindings reset to the defaults, then
    /// put the previous bindings back, so sibling tests don't see the
    /// changes.
    pub(crate) fn with_fresh_global<F: FnOnce()>(f: F) {
        use std::sync::Mutex;
        static SERIAL: Mutex<()> = Mutex::new(());
        let _lock = match SERIAL.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        let saved = {
            let guard = match global().lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            guard.keymap.clone()
        };
        {
            let mut guard = match global().lock() {
                Ok(g) => g,
                Err(p) => p.into_inner(),
            };
            *guard = KeyContext::new();
        }
        f();
        let mut guard = match global().lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        guard.keymap = saved;
    }
}
