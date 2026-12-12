//! Emacs keymap: a byte-level prefix trie mapping key sequences to
//! bindable entries.
//!
//! Each node holds an optional [`KeymapEntry`] plus a child-node map
//! keyed by raw input byte. Resolution over an in-flight sequence
//! returns [`Resolved`]::`NeedsMore` whenever the prefix matches an
//! internal node and [`Resolved`]::`Unbound` when no child matches.
//!
//! The default table encodes the bindings specified in
//! [`docs/features/emacs-editing-mode.md`] § 5. Tests exercise a
//! small cross-section; the integration tests in Stage B exercise
//! the full table end-to-end over a real PTY.

use std::collections::HashMap;

/// The finite set of bindable emacs functions. Names match the
/// spec / GNU Readline conventions (kebab-case rendered by
/// [`Command::name`]).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum Command {
    SelfInsert,
    BeginningOfLine,
    EndOfLine,
    ForwardChar,
    BackwardChar,
    ForwardWord,
    BackwardWord,
    ClearScreen,
    PreviousHistory,
    NextHistory,
    ReverseSearchHistory,
    ForwardSearchHistory,
    YankLastArg,
    HistorySearchBackward,
    HistorySearchForward,
    BeginningOfHistory,
    EndOfHistory,
    BackwardDeleteChar,
    DeleteChar,
    KillLine,
    UnixLineDiscard,
    UnixWordRubout,
    KillWord,
    BackwardKillWord,
    Yank,
    TransposeChars,
    TransposeWords,
    UpcaseWord,
    DowncaseWord,
    CapitalizeWord,
    QuotedInsert,
    Complete,
    AcceptLine,
    /// Reef extension: insert a literal `\n` at the cursor,
    /// regardless of whether the buffer parses to a complete command.
    /// Bound to Alt-Enter (`\e\r`) and Shift-Enter (`\e[13;2u`) by
    /// default. See `docs/features/emacs-editing-mode.md` § 5.11.
    InsertNewline,
    /// Reef extension: move the cursor up one logical line within
    /// the buffer, preserving the goal column when possible. Pure
    /// no-op on the first logical line — callers wire arrow keys to
    /// [`UpLineOrHistory`] instead so that the editor falls through
    /// to history recall when there is no row above.
    PreviousLine,
    /// Reef extension: move the cursor down one logical line; see
    /// [`PreviousLine`].
    NextLine,
    /// Reef extension: line-aware Up arrow. Moves to the previous
    /// logical row inside the buffer, but if the cursor is already
    /// on the first logical row, behaves as [`PreviousHistory`].
    UpLineOrHistory,
    /// Reef extension: line-aware Down arrow. Mirror of
    /// [`UpLineOrHistory`].
    DownLineOrHistory,
    Undo,
    Abort,
    SendSigint,
    EditAndExecute,
    ToggleSudo,
}

impl Command {
    /// Kebab-case string used in inputrc and by `bind -l` output.
    pub(crate) fn name(self) -> &'static [u8] {
        match self {
            Self::SelfInsert => b"self-insert",
            Self::BeginningOfLine => b"beginning-of-line",
            Self::EndOfLine => b"end-of-line",
            Self::ForwardChar => b"forward-char",
            Self::BackwardChar => b"backward-char",
            Self::ForwardWord => b"forward-word",
            Self::BackwardWord => b"backward-word",
            Self::ClearScreen => b"clear-screen",
            Self::PreviousHistory => b"previous-history",
            Self::NextHistory => b"next-history",
            Self::ReverseSearchHistory => b"reverse-search-history",
            Self::ForwardSearchHistory => b"forward-search-history",
            Self::YankLastArg => b"yank-last-arg",
            Self::HistorySearchBackward => b"history-search-backward",
            Self::HistorySearchForward => b"history-search-forward",
            Self::BeginningOfHistory => b"beginning-of-history",
            Self::EndOfHistory => b"end-of-history",
            Self::BackwardDeleteChar => b"backward-delete-char",
            Self::DeleteChar => b"delete-char",
            Self::KillLine => b"kill-line",
            Self::UnixLineDiscard => b"unix-line-discard",
            Self::UnixWordRubout => b"unix-word-rubout",
            Self::KillWord => b"kill-word",
            Self::BackwardKillWord => b"backward-kill-word",
            Self::Yank => b"yank",
            Self::TransposeChars => b"transpose-chars",
            Self::TransposeWords => b"transpose-words",
            Self::UpcaseWord => b"upcase-word",
            Self::DowncaseWord => b"downcase-word",
            Self::CapitalizeWord => b"capitalize-word",
            Self::QuotedInsert => b"quoted-insert",
            Self::Complete => b"complete",
            Self::AcceptLine => b"accept-line",
            Self::InsertNewline => b"insert-newline",
            Self::PreviousLine => b"previous-line",
            Self::NextLine => b"next-line",
            Self::UpLineOrHistory => b"up-line-or-history",
            Self::DownLineOrHistory => b"down-line-or-history",
            Self::Undo => b"undo",
            Self::Abort => b"abort",
            Self::SendSigint => b"send-sigint",
            Self::EditAndExecute => b"edit-and-execute-command",
            Self::ToggleSudo => b"toggle-sudo",
        }
    }

    /// Reverse lookup: resolve a kebab-case function name, rejecting
    /// unknown names (inputrc / `bind` emit a diagnostic instead of
    /// installing the binding).
    pub(crate) fn from_name(name: &[u8]) -> Option<Self> {
        ALL_FUNCTIONS.iter().copied().find(|f| f.name() == name)
    }
}

/// Canonical ordering of every bindable function. Used by `bind -l`
/// and by `Command::from_name`.
pub(crate) const ALL_FUNCTIONS: &[Command] = &[
    Command::AcceptLine,
    Command::BackwardChar,
    Command::BackwardDeleteChar,
    Command::BackwardKillWord,
    Command::BackwardWord,
    Command::BeginningOfHistory,
    Command::BeginningOfLine,
    Command::CapitalizeWord,
    Command::ClearScreen,
    Command::Complete,
    Command::DeleteChar,
    Command::DowncaseWord,
    Command::DownLineOrHistory,
    Command::EditAndExecute,
    Command::EndOfHistory,
    Command::EndOfLine,
    Command::ForwardChar,
    Command::ForwardSearchHistory,
    Command::ForwardWord,
    Command::HistorySearchBackward,
    Command::HistorySearchForward,
    Command::InsertNewline,
    Command::KillLine,
    Command::KillWord,
    Command::NextHistory,
    Command::NextLine,
    Command::PreviousHistory,
    Command::PreviousLine,
    Command::QuotedInsert,
    Command::ReverseSearchHistory,
    Command::Abort,
    Command::SelfInsert,
    Command::SendSigint,
    Command::TransposeChars,
    Command::ToggleSudo,
    Command::TransposeWords,
    Command::Undo,
    Command::UnixLineDiscard,
    Command::UnixWordRubout,
    Command::UpcaseWord,
    Command::UpLineOrHistory,
    Command::Yank,
    Command::YankLastArg,
];

/// A leaf value in the keymap trie.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum KeymapEntry {
    Func(Command),
    Macro(Vec<u8>),
    ExecShell(Vec<u8>),
}

/// Result of a sequence-lookup in the trie.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Resolved {
    /// The bytes matched a terminal leaf.
    Function(Command),
    /// The bytes matched a leaf whose entry is a macro expansion.
    Macro(Vec<u8>),
    /// The bytes matched a leaf bound to an external shell command.
    ExecShell(Vec<u8>),
    /// The bytes are a proper prefix of a longer binding; the caller
    /// should read more input (subject to `keyseq-timeout`).
    NeedsMore,
    /// No binding matches.
    Unbound,
}

#[derive(Clone, Debug, Default)]
struct Node {
    entry: Option<KeymapEntry>,
    children: HashMap<u8, Node>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Keymap {
    root: Node,
}

impl Keymap {
    /// The keys that are always bound, whatever the key bindings file
    /// says: Enter runs the line, Backspace deletes, Ctrl-C interrupts,
    /// and Ctrl-D deletes or exits on an empty line.
    pub(crate) fn hardwired() -> Self {
        let mut km = Self::default();
        km.bind(b"\r", KeymapEntry::Func(Command::AcceptLine));
        km.bind(b"\n", KeymapEntry::Func(Command::AcceptLine));
        km.bind(b"\x7f", KeymapEntry::Func(Command::BackwardDeleteChar));
        km.bind(b"\x08", KeymapEntry::Func(Command::BackwardDeleteChar));
        km.bind(b"\x03", KeymapEntry::Func(Command::SendSigint));
        km.bind(b"\x04", KeymapEntry::Func(Command::DeleteChar));
        km
    }

    /// Bind `keyseq` to `entry`, replacing any prior binding.
    pub(crate) fn bind(&mut self, keyseq: &[u8], entry: KeymapEntry) {
        if keyseq.is_empty() {
            return;
        }
        let mut node = &mut self.root;
        for b in keyseq {
            node = node.children.entry(*b).or_default();
        }
        node.entry = Some(entry);
    }

    /// Remove the binding at `keyseq`. Returns `true` if a binding was
    /// removed, `false` if the sequence was never bound.
    pub(crate) fn unbind(&mut self, keyseq: &[u8]) -> bool {
        fn walk(node: &mut Node, keyseq: &[u8]) -> bool {
            if keyseq.is_empty() {
                if node.entry.is_some() {
                    node.entry = None;
                    return true;
                }
                return false;
            }
            let Some(child) = node.children.get_mut(&keyseq[0]) else {
                return false;
            };
            let removed = walk(child, &keyseq[1..]);
            if child.entry.is_none() && child.children.is_empty() {
                node.children.remove(&keyseq[0]);
            }
            removed
        }
        walk(&mut self.root, keyseq)
    }

    /// Resolve a complete (or partial) key sequence.
    pub(crate) fn resolve(&self, bytes: &[u8]) -> Resolved {
        let mut node = &self.root;
        for b in bytes {
            match node.children.get(b) {
                Some(child) => node = child,
                None => return Resolved::Unbound,
            }
        }
        match &node.entry {
            Some(KeymapEntry::Func(f)) => Resolved::Function(*f),
            Some(KeymapEntry::Macro(b)) => Resolved::Macro(b.clone()),
            Some(KeymapEntry::ExecShell(b)) => Resolved::ExecShell(b.clone()),
            None => {
                if node.children.is_empty() {
                    Resolved::Unbound
                } else {
                    Resolved::NeedsMore
                }
            }
        }
    }

    /// Borrow every installed binding in `(keyseq, entry)` form. Used
    /// by `bind -p` and `Keymap::dump_inputrc`.
    pub(crate) fn bindings(&self) -> Vec<(Vec<u8>, KeymapEntry)> {
        let mut out = Vec::new();
        collect(&self.root, &mut Vec::new(), &mut out);
        out.sort_by(|(a, _), (b, _)| a.cmp(b));
        out
    }

    /// Serialize the current keymap in inputrc-compatible format
    /// (`"keyseq": function-name` / `"keyseq": "macro"`).
    pub(crate) fn dump_inputrc(&self, out: &mut Vec<u8>) {
        for (seq, entry) in self.bindings() {
            out.push(b'"');
            write_escaped(&seq, out);
            out.extend_from_slice(b"\": ");
            match entry {
                KeymapEntry::Func(f) => out.extend_from_slice(f.name()),
                KeymapEntry::Macro(bytes) => {
                    out.push(b'"');
                    write_escaped(&bytes, out);
                    out.push(b'"');
                }
                KeymapEntry::ExecShell(bytes) => {
                    out.extend_from_slice(b"bind-exec \"");
                    write_escaped(&bytes, out);
                    out.push(b'"');
                }
            }
            out.push(b'\n');
        }
    }
}

fn collect(node: &Node, prefix: &mut Vec<u8>, out: &mut Vec<(Vec<u8>, KeymapEntry)>) {
    if let Some(entry) = &node.entry {
        out.push((prefix.clone(), entry.clone()));
    }
    for (byte, child) in &node.children {
        prefix.push(*byte);
        collect(child, prefix, out);
        prefix.pop();
    }
}

fn write_escaped(bytes: &[u8], out: &mut Vec<u8>) {
    for &b in bytes {
        match b {
            0x1b => out.extend_from_slice(b"\\e"),
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            b if b < 0x20 => {
                out.push(b'\\');
                out.push(b'C');
                out.push(b'-');
                out.push(b + b'a' - 1);
            }
            b if b < 0x7f => out.push(b),
            b => {
                out.push(b'\\');
                out.push(b'x');
                out.push(hex_digit((b >> 4) & 0x0f));
                out.push(hex_digit(b & 0x0f));
            }
        }
    }
}

fn hex_digit(nibble: u8) -> u8 {
    match nibble {
        0..=9 => b'0' + nibble,
        _ => b'a' + nibble - 10,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::disallowed_types, clippy::disallowed_macros)]
    use super::*;
    use crate::sys::test_support::assert_no_syscalls;

    #[test]
    fn default_binds_c_a_to_beginning_of_line() {
        assert_no_syscalls(|| {
            let k = crate::interactive::keys::KeyContext::new().keymap;
            assert_eq!(
                k.resolve(b"\x01"),
                Resolved::Function(Command::BeginningOfLine)
            );
            assert_eq!(k.resolve(b"\x05"), Resolved::Function(Command::EndOfLine));
        });
    }

    #[test]
    fn arrow_sequence_needs_more_then_function() {
        // The Up arrow now resolves to the line-aware wrapper that
        // tries in-buffer navigation first and falls through to
        // `previous-history` only when the cursor is on the first
        // logical row. See `docs/features/emacs-editing-mode.md` §
        // 5.12 for the rationale.
        assert_no_syscalls(|| {
            let k = crate::interactive::keys::KeyContext::new().keymap;
            assert_eq!(k.resolve(b"\x1b"), Resolved::NeedsMore);
            assert_eq!(k.resolve(b"\x1b["), Resolved::NeedsMore);
            assert_eq!(
                k.resolve(b"\x1b[A"),
                Resolved::Function(Command::UpLineOrHistory)
            );
        });
    }

    #[test]
    fn bind_overrides_default() {
        assert_no_syscalls(|| {
            let mut k = crate::interactive::keys::KeyContext::new().keymap;
            k.bind(b"\x01", KeymapEntry::Func(Command::EndOfLine));
            assert_eq!(k.resolve(b"\x01"), Resolved::Function(Command::EndOfLine));
        });
    }

    #[test]
    fn bind_macro_and_exec_shell() {
        assert_no_syscalls(|| {
            let mut k = crate::interactive::keys::KeyContext::new().keymap;
            k.bind(b"\x18g", KeymapEntry::Macro(b"git status\n".to_vec()));
            k.bind(b"\x18s", KeymapEntry::ExecShell(b"echo hi".to_vec()));
            match k.resolve(b"\x18g") {
                Resolved::Macro(v) => assert_eq!(v, b"git status\n"),
                other => panic!("unexpected: {other:?}"),
            }
            match k.resolve(b"\x18s") {
                Resolved::ExecShell(v) => assert_eq!(v, b"echo hi"),
                other => panic!("unexpected: {other:?}"),
            }
        });
    }

    #[test]
    fn unbind_reports_missing() {
        assert_no_syscalls(|| {
            let mut k = crate::interactive::keys::KeyContext::new().keymap;
            assert!(k.unbind(b"\x01"));
            assert_eq!(k.resolve(b"\x01"), Resolved::Unbound);
            assert!(!k.unbind(b"\xff"));
        });
    }

    #[test]
    fn needs_more_for_proper_prefix() {
        assert_no_syscalls(|| {
            let k = crate::interactive::keys::KeyContext::new().keymap;
            assert_eq!(k.resolve(b"\x18"), Resolved::NeedsMore);
        });
    }

    #[test]
    fn unbound_for_leaf_without_entry() {
        assert_no_syscalls(|| {
            let k = crate::interactive::keys::KeyContext::new().keymap;
            assert_eq!(k.resolve(b"z"), Resolved::Unbound);
            assert_eq!(k.resolve(b""), Resolved::NeedsMore);
        });
    }

    #[test]
    fn dump_inputrc_round_trips_every_binding() {
        assert_no_syscalls(|| {
            let k = crate::interactive::keys::KeyContext::new().keymap;
            let mut out = Vec::new();
            k.dump_inputrc(&mut out);
            // Every function name should appear at least once.
            for f in ALL_FUNCTIONS {
                // Skip self-insert — it's not assigned a dedicated
                // keyseq in the default table (self-insert is the
                // fallback for unbound printable bytes).
                //
                // `previous-line` / `next-line` are also unbound in
                // the default table: the smart wrappers
                // `up-line-or-history` / `down-line-or-history` own
                // the arrow keys, and the bare line-step functions
                // are exposed only for users who want to bind them
                // explicitly via inputrc (e.g. to a non-fallback
                // key sequence). See § 5.12.
                // `toggle-sudo` has no default key: users bind it in their
                // key_bindings file.
                if matches!(
                    *f,
                    Command::SelfInsert
                        | Command::PreviousLine
                        | Command::NextLine
                        | Command::ToggleSudo
                ) {
                    continue;
                }
                assert!(
                    out.windows(f.name().len()).any(|w| w == f.name()),
                    "dump missing function name: {}",
                    std::str::from_utf8(f.name()).unwrap(),
                );
            }
        });
    }

    #[test]
    fn bind_ignores_empty_keyseq() {
        // Binding the empty sequence is a no-op: nothing is ever
        // typed as "no bytes", so the trie rejects it silently.
        assert_no_syscalls(|| {
            let mut k = Keymap::default();
            k.bind(b"", KeymapEntry::Func(Command::AcceptLine));
            // The root is still empty: no entry and no children. The
            // resolver walks zero bytes, lands on the root, and
            // reports `Unbound` because both the entry is `None` and
            // the children map is empty.
            assert_eq!(k.resolve(b""), Resolved::Unbound);
        });
    }

    #[test]
    fn unbind_empty_keyseq_without_entry_returns_false() {
        // Walking with an empty keyseq into a node whose `entry` is
        // `None` hits the `return false` arm: nothing was bound at
        // the target, so the caller observes `false`.
        assert_no_syscalls(|| {
            let mut k = Keymap::default();
            assert!(!k.unbind(b""));
        });
    }

    #[test]
    fn dump_inputrc_round_trips_macro_binding() {
        // The macro branch of `dump_inputrc` writes `"seq": "macro"`
        // with escape handling for embedded quotes and backslashes.
        assert_no_syscalls(|| {
            let mut k = Keymap::default();
            k.bind(b"\x18m", KeymapEntry::Macro(b"a\"b\\c".to_vec()));
            let mut out = Vec::new();
            k.dump_inputrc(&mut out);
            // Expect the macro value to be quoted with the embedded
            // `"` and `\` escaped per `write_escaped`.
            assert!(
                out.windows(b"\"a\\\"b\\\\c\"".len())
                    .any(|w| w == b"\"a\\\"b\\\\c\""),
                "macro dump missing escape-preserving form: {:?}",
                String::from_utf8_lossy(&out),
            );
        });
    }

    #[test]
    fn emacs_fn_name_round_trip() {
        assert_no_syscalls(|| {
            for f in ALL_FUNCTIONS {
                assert_eq!(Command::from_name(f.name()), Some(*f));
            }
            assert_eq!(Command::from_name(b"no-such-function"), None);
        });
    }
}
