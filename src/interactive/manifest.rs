//! Completion manifests: one `NAME.json` per command, describing its
//! options, subcommands, and arguments. The manifests shipped with Reef
//! are compiled in. A file of the same name in the user's
//! `$XDG_CONFIG_HOME/reef/completions/` (or `~/.config/reef/completions/`)
//! replaces the shipped one. A manifest is read only when its command is
//! completed.
//!
//! A manifest is an object with optional `options`, `subcommands`, and
//! `args`:
//!
//! - `options`: a list of `{"names": ["-m", "--message"]}`. An option with
//!   a `"value"` takes one value, and `"value"` says what completes there.
//! - `subcommands`: an object from subcommand name to a manifest of the
//!   same form.
//! - `args`: what completes for a positional argument. It is `"files"`,
//!   `"directories"`, `"none"`, or a list of values.

use super::json::{self, Json};
use crate::shell::state::Shell;
use crate::sys;

/// Shipped manifests, by command name.
const SHIPPED: &[(&[u8], &[u8])] = &[
    (b"b2sum", include_bytes!("../../completions/b2sum.json")),
    (b"base32", include_bytes!("../../completions/base32.json")),
    (b"base64", include_bytes!("../../completions/base64.json")),
    (
        b"basename",
        include_bytes!("../../completions/basename.json"),
    ),
    (b"basenc", include_bytes!("../../completions/basenc.json")),
    (b"cat", include_bytes!("../../completions/cat.json")),
    (b"cd", include_bytes!("../../completions/cd.json")),
    (b"chgrp", include_bytes!("../../completions/chgrp.json")),
    (b"chmod", include_bytes!("../../completions/chmod.json")),
    (b"chown", include_bytes!("../../completions/chown.json")),
    (b"chroot", include_bytes!("../../completions/chroot.json")),
    (b"cksum", include_bytes!("../../completions/cksum.json")),
    (b"comm", include_bytes!("../../completions/comm.json")),
    (b"cp", include_bytes!("../../completions/cp.json")),
    (b"csplit", include_bytes!("../../completions/csplit.json")),
    (b"cut", include_bytes!("../../completions/cut.json")),
    (b"date", include_bytes!("../../completions/date.json")),
    (b"dd", include_bytes!("../../completions/dd.json")),
    (b"df", include_bytes!("../../completions/df.json")),
    (b"dir", include_bytes!("../../completions/dir.json")),
    (
        b"dircolors",
        include_bytes!("../../completions/dircolors.json"),
    ),
    (b"dirname", include_bytes!("../../completions/dirname.json")),
    (b"du", include_bytes!("../../completions/du.json")),
    (b"echo", include_bytes!("../../completions/echo.json")),
    (b"env", include_bytes!("../../completions/env.json")),
    (b"exa", include_bytes!("../../completions/exa.json")),
    (b"expand", include_bytes!("../../completions/expand.json")),
    (b"expr", include_bytes!("../../completions/expr.json")),
    (b"factor", include_bytes!("../../completions/factor.json")),
    (b"false", include_bytes!("../../completions/false.json")),
    (b"fmt", include_bytes!("../../completions/fmt.json")),
    (b"fold", include_bytes!("../../completions/fold.json")),
    (b"git", include_bytes!("../../completions/git.json")),
    (b"grep", include_bytes!("../../completions/grep.json")),
    (b"groups", include_bytes!("../../completions/groups.json")),
    (b"head", include_bytes!("../../completions/head.json")),
    (b"hostid", include_bytes!("../../completions/hostid.json")),
    (b"id", include_bytes!("../../completions/id.json")),
    (b"install", include_bytes!("../../completions/install.json")),
    (b"join", include_bytes!("../../completions/join.json")),
    (b"link", include_bytes!("../../completions/link.json")),
    (b"ln", include_bytes!("../../completions/ln.json")),
    (b"logname", include_bytes!("../../completions/logname.json")),
    (b"ls", include_bytes!("../../completions/ls.json")),
    (b"md5sum", include_bytes!("../../completions/md5sum.json")),
    (b"mkdir", include_bytes!("../../completions/mkdir.json")),
    (b"mkfifo", include_bytes!("../../completions/mkfifo.json")),
    (b"mknod", include_bytes!("../../completions/mknod.json")),
    (b"mktemp", include_bytes!("../../completions/mktemp.json")),
    (b"mv", include_bytes!("../../completions/mv.json")),
    (b"nice", include_bytes!("../../completions/nice.json")),
    (b"nl", include_bytes!("../../completions/nl.json")),
    (b"nohup", include_bytes!("../../completions/nohup.json")),
    (b"nproc", include_bytes!("../../completions/nproc.json")),
    (b"numfmt", include_bytes!("../../completions/numfmt.json")),
    (b"od", include_bytes!("../../completions/od.json")),
    (b"paste", include_bytes!("../../completions/paste.json")),
    (b"pathchk", include_bytes!("../../completions/pathchk.json")),
    (b"pinky", include_bytes!("../../completions/pinky.json")),
    (b"pr", include_bytes!("../../completions/pr.json")),
    (
        b"printenv",
        include_bytes!("../../completions/printenv.json"),
    ),
    (b"printf", include_bytes!("../../completions/printf.json")),
    (b"ptx", include_bytes!("../../completions/ptx.json")),
    (b"pwd", include_bytes!("../../completions/pwd.json")),
    (
        b"readlink",
        include_bytes!("../../completions/readlink.json"),
    ),
    (
        b"realpath",
        include_bytes!("../../completions/realpath.json"),
    ),
    (b"rm", include_bytes!("../../completions/rm.json")),
    (b"rmdir", include_bytes!("../../completions/rmdir.json")),
    (b"seq", include_bytes!("../../completions/seq.json")),
    (b"sha1sum", include_bytes!("../../completions/sha1sum.json")),
    (
        b"sha224sum",
        include_bytes!("../../completions/sha224sum.json"),
    ),
    (
        b"sha256sum",
        include_bytes!("../../completions/sha256sum.json"),
    ),
    (
        b"sha384sum",
        include_bytes!("../../completions/sha384sum.json"),
    ),
    (
        b"sha512sum",
        include_bytes!("../../completions/sha512sum.json"),
    ),
    (b"shred", include_bytes!("../../completions/shred.json")),
    (b"shuf", include_bytes!("../../completions/shuf.json")),
    (b"sleep", include_bytes!("../../completions/sleep.json")),
    (b"sort", include_bytes!("../../completions/sort.json")),
    (b"split", include_bytes!("../../completions/split.json")),
    (b"stat", include_bytes!("../../completions/stat.json")),
    (b"stdbuf", include_bytes!("../../completions/stdbuf.json")),
    (b"stty", include_bytes!("../../completions/stty.json")),
    (b"sum", include_bytes!("../../completions/sum.json")),
    (b"sync", include_bytes!("../../completions/sync.json")),
    (b"tac", include_bytes!("../../completions/tac.json")),
    (b"tail", include_bytes!("../../completions/tail.json")),
    (b"tee", include_bytes!("../../completions/tee.json")),
    (b"timeout", include_bytes!("../../completions/timeout.json")),
    (b"touch", include_bytes!("../../completions/touch.json")),
    (b"tr", include_bytes!("../../completions/tr.json")),
    (b"true", include_bytes!("../../completions/true.json")),
    (
        b"truncate",
        include_bytes!("../../completions/truncate.json"),
    ),
    (b"tsort", include_bytes!("../../completions/tsort.json")),
    (b"tty", include_bytes!("../../completions/tty.json")),
    (b"uname", include_bytes!("../../completions/uname.json")),
    (
        b"unexpand",
        include_bytes!("../../completions/unexpand.json"),
    ),
    (b"uniq", include_bytes!("../../completions/uniq.json")),
    (b"unlink", include_bytes!("../../completions/unlink.json")),
    (b"users", include_bytes!("../../completions/users.json")),
    (b"vdir", include_bytes!("../../completions/vdir.json")),
    (b"wc", include_bytes!("../../completions/wc.json")),
    (b"who", include_bytes!("../../completions/who.json")),
    (b"whoami", include_bytes!("../../completions/whoami.json")),
    (b"yes", include_bytes!("../../completions/yes.json")),
];

/// Manifests that packages install system-wide, read after the user's own
/// and before the shipped ones.
pub(crate) const VENDOR_DIR: &[u8] = b"/usr/share/reef/vendor_completions.d";

/// Operators that end one simple command and start the next.
const OPERATORS: &[u8] = b"|&;()<>\n";

/// Words that may come before a command name without ending command
/// position.
const COMMAND_PREFIXES: &[&[u8]] = &[
    b"sudo", b"!", b"{", b"if", b"then", b"else", b"elif", b"do", b"while", b"until", b"time",
];

/// What a position completes to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Args {
    /// Nothing is offered.
    #[default]
    None,
    /// File and directory names.
    Files,
    /// Directory names.
    Directories,
    /// A fixed list.
    Values(Vec<Vec<u8>>),
    /// The output of a program, run with these words as its argv. Each line
    /// that starts at column 0 offers its first word.
    Run(Vec<Vec<u8>>),
}

/// How long a `run` argument may take before it offers nothing.
const RUN_WAIT_MS: i32 = 2000;

/// An option, and the value it takes when it takes one.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct OptionSpec {
    pub(crate) names: Vec<Vec<u8>>,
    /// `Some` when the option takes a value, and what that value completes to.
    pub(crate) value: Option<Args>,
}

/// The options, subcommands, and arguments of one command or subcommand.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Node {
    pub(crate) options: Vec<OptionSpec>,
    pub(crate) subcommands: Vec<(Vec<u8>, Node)>,
    pub(crate) args: Args,
}

/// Where the words of a command line lead in its manifest.
#[derive(Debug)]
pub(crate) struct Position<'a> {
    /// The subcommand or command the words lead to.
    pub(crate) node: &'a Node,
    /// True once a positional argument has been given at this node, so no
    /// subcommand can follow it.
    pub(crate) positional: bool,
    /// Set when the word being completed is the value of an option.
    pub(crate) value: Option<Args>,
}

/// The kind of path a position completes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PathKind {
    Files,
    Directories,
}

/// What one word position offers: names from the manifest, whether
/// file or directory names are offered as well, and a program whose output
/// offers more (see [`Args::Run`]).
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Offer {
    pub(crate) words: Vec<Vec<u8>>,
    pub(crate) paths: Option<PathKind>,
    pub(crate) run: Option<Vec<Vec<u8>>>,
}

/// The directory that holds user manifests: `$XDG_CONFIG_HOME/reef/completions`
/// or `~/.config/reef/completions`.
pub(crate) fn user_dir(shell: &Shell) -> Option<Vec<u8>> {
    super::user_config::path_from(
        b"completions",
        shell.get_var(b"XDG_CONFIG_HOME"),
        shell.get_var(b"HOME"),
    )
}

/// The manifest for `name`: the user's file when there is one, else the
/// shipped one. Names with a slash or a leading dot are never looked up.
pub(crate) fn load(
    name: &[u8],
    user_dir: Option<&[u8]>,
    vendor_dir: Option<&[u8]>,
) -> Option<Node> {
    load_with(name, user_dir, vendor_dir, |path| {
        sys::fs::read_file(path).ok()
    })
}

fn load_with(
    name: &[u8],
    user_dir: Option<&[u8]>,
    vendor_dir: Option<&[u8]>,
    read: impl Fn(&[u8]) -> Option<Vec<u8>>,
) -> Option<Node> {
    if name.is_empty() || name.contains(&b'/') || name.starts_with(b".") {
        return None;
    }
    let from_dir = |dir: Option<&[u8]>| {
        dir.and_then(|dir| {
            let mut path = dir.to_vec();
            path.push(b'/');
            path.extend_from_slice(name);
            path.extend_from_slice(b".json");
            read(&path)
        })
    };
    let text = match from_dir(user_dir).or_else(|| from_dir(vendor_dir)) {
        Some(text) => text,
        None => SHIPPED
            .iter()
            .find(|(shipped, _)| *shipped == name)?
            .1
            .to_vec(),
    };
    parse(&text).ok()
}

/// The names of the `.json` files in `dir`.
fn manifest_names_in(dir: &[u8]) -> Vec<Vec<u8>> {
    let mut names = Vec::new();
    if let Ok(c_dir) = crate::bstr::to_cstring(dir)
        && let Ok(entries) = sys::fs::read_dir_entries_cstr(c_dir.as_c_str())
    {
        for entry in entries {
            if let Some(stem) = entry.to_bytes().strip_suffix(b".json")
                && !stem.is_empty()
                && !stem.starts_with(b".")
            {
                names.push(stem.to_vec());
            }
        }
    }
    names
}

/// The names that have a manifest: the shipped ones and the `.json` files in
/// the user's directory and the vendor directory. Sorted, without repeats.
pub(crate) fn names(user_dir: Option<&[u8]>, vendor_dir: Option<&[u8]>) -> Vec<Vec<u8>> {
    let mut names: Vec<Vec<u8>> = SHIPPED.iter().map(|(name, _)| name.to_vec()).collect();
    for dir in [user_dir, vendor_dir].into_iter().flatten() {
        names.extend(manifest_names_in(dir));
    }
    names.sort();
    names.dedup();
    names
}

/// Reads a manifest. The error says what is wrong with the text.
pub(crate) fn parse(text: &[u8]) -> Result<Node, &'static str> {
    node_from(&json::parse(text)?)
}

fn node_from(json: &Json) -> Result<Node, &'static str> {
    let mut node = Node {
        args: args_from(json.get(b"args"))?,
        ..Node::default()
    };
    if let Some(options) = json.get(b"options") {
        for option in options.as_array().ok_or("options must be a list")? {
            node.options.push(option_from(option)?);
        }
    }
    if let Some(subcommands) = json.get(b"subcommands") {
        let Json::Object(fields) = subcommands else {
            return Err("subcommands must be an object");
        };
        for (name, sub) in fields {
            node.subcommands.push((name.clone(), node_from(sub)?));
        }
    }
    Ok(node)
}

fn option_from(json: &Json) -> Result<OptionSpec, &'static str> {
    let names = json
        .get(b"names")
        .and_then(Json::as_array)
        .ok_or("an option needs a list of names")?
        .iter()
        .map(|name| {
            name.as_str()
                .map(<[u8]>::to_vec)
                .ok_or("option names are strings")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let value = json
        .get(b"value")
        .map(|value| args_from(Some(value)))
        .transpose()?;
    Ok(OptionSpec { names, value })
}

/// The words offered by a program's output, for completing `prefix`, with
/// their repositories (empty when the listing has none). The program is run
/// without a shell, and a failure offers nothing.
pub(crate) fn run_candidates(argv: &[Vec<u8>], prefix: &[u8]) -> Vec<Listed> {
    let Some(program) = argv.first() else {
        return Vec::new();
    };
    let refs: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    match sys::process::run_captured(program, &refs, &[], RUN_WAIT_MS) {
        Ok(Some(out)) if out.code == 0 => listing_candidates(&out.stdout, prefix),
        _ => Vec::new(),
    }
}

/// One entry of a listing: the word to insert and the repository it came from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Listed {
    pub(crate) word: Vec<u8>,
    pub(crate) repo: Vec<u8>,
}

/// Parses a listing into words. A line at column 0 starts an entry, and its
/// first word is the candidate. A repository prefix such as `repo/` is
/// kept as the repository, and the word drops it unless `prefix` has a
/// slash. Indented lines are descriptions and are skipped. Words that do not
/// start with `prefix` are left out, and each word appears once.
pub(crate) fn listing_candidates(text: &[u8], prefix: &[u8]) -> Vec<Listed> {
    let mut tokens: Vec<Vec<u8>> = Vec::new();
    for line in text.split(|&b| b == b'\n') {
        match line.first() {
            Some(&first) if first != b' ' && first != b'\t' => {
                let token = line
                    .split(|b| b.is_ascii_whitespace())
                    .next()
                    .unwrap_or_default();
                tokens.push(token.to_vec());
            }
            _ => {}
        }
    }
    let mut out: Vec<Listed> = Vec::new();
    for token in tokens {
        let (repo, name) = match token.iter().rposition(|&b| b == b'/') {
            Some(slash) => (token[..slash].to_vec(), token[slash + 1..].to_vec()),
            None => (Vec::new(), token.clone()),
        };
        let word = if prefix.contains(&b'/') { token } else { name };
        if word.is_empty() || !word.starts_with(prefix) || out.iter().any(|e| e.word == word) {
            continue;
        }
        out.push(Listed { word, repo });
    }
    out.sort();
    out
}

fn args_from(json: Option<&Json>) -> Result<Args, &'static str> {
    match json {
        None => Ok(Args::None),
        Some(object @ Json::Object(_)) => {
            let argv = object
                .get(b"run")
                .and_then(Json::as_array)
                .ok_or("an args object needs a run list")?;
            if argv.is_empty() {
                return Err("run needs a program");
            }
            argv.iter()
                .map(|item| {
                    item.as_str()
                        .map(<[u8]>::to_vec)
                        .ok_or("run items are strings")
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Args::Run)
        }
        Some(Json::Str(kind)) => match kind.as_slice() {
            b"none" => Ok(Args::None),
            b"files" => Ok(Args::Files),
            b"directories" => Ok(Args::Directories),
            _ => Err("unknown argument kind"),
        },
        Some(Json::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(<[u8]>::to_vec)
                    .ok_or("values are strings")
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Args::Values),
        Some(_) => Err("args must be a string or a list"),
    }
}

/// Follows `words` (the arguments before the word being completed) through
/// the manifest.
pub(crate) fn resolve<'a>(root: &'a Node, words: &[Vec<u8>]) -> Position<'a> {
    let mut node = root;
    let mut positional = false;
    let mut awaiting: Option<Args> = None;
    for word in words {
        // This word is the value of the option before it.
        if awaiting.take().is_some() {
            continue;
        }
        if word.len() > 1 && word.starts_with(b"-") {
            if let Some(option) = node
                .options
                .iter()
                .find(|option| option.names.contains(word))
            {
                awaiting = option.value.clone();
            }
            continue;
        }
        if !positional
            && let Some((_, sub)) = node.subcommands.iter().find(|(name, _)| name == word)
        {
            node = sub;
            continue;
        }
        positional = true;
    }
    Position {
        node,
        positional,
        value: awaiting,
    }
}

/// What the word `prefix` can complete to, as an argument of a command
/// whose manifest is `node`. `args` are the words between the command name
/// and `prefix`.
pub(crate) fn offer(node: &Node, args: &[Vec<u8>], prefix: &[u8]) -> Offer {
    let position = resolve(node, args);
    if let Some(kind) = &position.value {
        return args_offer(kind, prefix);
    }
    if prefix.starts_with(b"-") {
        let mut words: Vec<Vec<u8>> = position
            .node
            .options
            .iter()
            .flat_map(|option| option.names.iter())
            .filter(|name| name.starts_with(prefix))
            .cloned()
            .collect();
        sort_dedup(&mut words);
        return Offer {
            words,
            ..Offer::default()
        };
    }
    let mut words = Vec::new();
    if !position.positional {
        words.extend(
            position
                .node
                .subcommands
                .iter()
                .map(|(name, _)| name)
                .filter(|name| name.starts_with(prefix))
                .cloned(),
        );
    }
    let mut paths = None;
    let mut run = None;
    match &position.node.args {
        Args::None => {}
        Args::Values(values) => words.extend(
            values
                .iter()
                .filter(|value| value.starts_with(prefix))
                .cloned(),
        ),
        Args::Files => paths = Some(PathKind::Files),
        Args::Directories => paths = Some(PathKind::Directories),
        Args::Run(argv) => run = Some(argv.clone()),
    }
    sort_dedup(&mut words);
    Offer { words, paths, run }
}

fn args_offer(args: &Args, prefix: &[u8]) -> Offer {
    match args {
        Args::None => Offer::default(),
        Args::Files => Offer {
            paths: Some(PathKind::Files),
            ..Offer::default()
        },
        Args::Directories => Offer {
            paths: Some(PathKind::Directories),
            ..Offer::default()
        },
        Args::Run(argv) => Offer {
            run: Some(argv.clone()),
            ..Offer::default()
        },
        Args::Values(values) => {
            let mut words: Vec<Vec<u8>> = values
                .iter()
                .filter(|value| value.starts_with(prefix))
                .cloned()
                .collect();
            sort_dedup(&mut words);
            Offer {
                words,
                ..Offer::default()
            }
        }
    }
}

fn sort_dedup(words: &mut Vec<Vec<u8>>) {
    words.sort();
    words.dedup();
}

/// The command name and its arguments for the simple command that `before`
/// ends in. `before` is the line up to the word being completed. The result
/// is `None` when that word is a command name, or is a redirection target,
/// since neither is an argument that a manifest describes.
///
/// Quotes are removed from the words, but operators are found without
/// looking at quotes, so a `;` inside quotes ends the command early.
pub(crate) fn command_words(before: &[u8]) -> Option<(Vec<u8>, Vec<Vec<u8>>)> {
    let (op, segment) = match before.iter().rposition(|b| OPERATORS.contains(b)) {
        Some(index) => (Some(before[index]), &before[index + 1..]),
        None => (None, before),
    };
    if matches!(op, Some(b'<' | b'>')) {
        return None;
    }
    let mut words = words_after_prefixes(segment).into_iter();
    let name = words.next()?;
    Some((name, words.collect()))
}

/// The words of a simple command, with assignments and command prefixes
/// such as `sudo` removed from the front.
fn words_after_prefixes(text: &[u8]) -> Vec<Vec<u8>> {
    split_words(text)
        .into_iter()
        .skip_while(|word| is_assignment(word) || COMMAND_PREFIXES.contains(&word.as_slice()))
        .collect()
}

/// The part of an alias value up to its first operator, which is the
/// command the alias runs. `ls -a | grep -E` gives `ls -a `.
fn first_simple_command(value: &[u8]) -> &[u8] {
    match value.iter().position(|b| OPERATORS.contains(b)) {
        Some(index) => &value[..index],
        None => value,
    }
}

/// Follows aliases to the command they run. `name` and `args` are the
/// command and its arguments as typed. An alias such as `g` for `git` gives
/// `git`, with the alias's own words in front of `args`. `alias` looks up
/// an alias value. Expansion stops after a few steps, so an alias that
/// names itself cannot loop.
pub(crate) fn expand_aliases<'a>(
    name: &[u8],
    args: Vec<Vec<u8>>,
    alias: impl Fn(&[u8]) -> Option<&'a [u8]>,
) -> (Vec<u8>, Vec<Vec<u8>>) {
    let mut name = name.to_vec();
    let mut args = args;
    for _ in 0..8 {
        let Some(value) = alias(&name) else {
            break;
        };
        let mut words = words_after_prefixes(first_simple_command(value));
        if words.is_empty() {
            break;
        }
        let new_name = words.remove(0);
        words.append(&mut args);
        name = new_name;
        args = words;
    }
    (name, args)
}

/// Splits text into words the way the shell does for completion:
/// unescaped whitespace separates words, and quotes and backslashes are
/// removed.
fn split_words(text: &[u8]) -> Vec<Vec<u8>> {
    let mut words = Vec::new();
    let mut current = Vec::new();
    let mut has_word = false;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    for &byte in text {
        if escaped {
            current.push(byte);
            escaped = false;
        } else if let Some(open) = quote {
            if byte == open {
                quote = None;
            } else {
                current.push(byte);
            }
        } else if byte == b'\\' {
            escaped = true;
            has_word = true;
        } else if byte == b'\'' || byte == b'"' {
            quote = Some(byte);
            has_word = true;
        } else if byte.is_ascii_whitespace() {
            if has_word {
                words.push(std::mem::take(&mut current));
                has_word = false;
            }
        } else {
            current.push(byte);
            has_word = true;
        }
    }
    if has_word {
        words.push(current);
    }
    words
}

/// `NAME=value`, where NAME is a shell variable name.
fn is_assignment(word: &[u8]) -> bool {
    let Some(eq) = word.iter().position(|&b| b == b'=') else {
        return false;
    };
    let name = &word[..eq];
    !name.is_empty()
        && !name[0].is_ascii_digit()
        && name.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(items: &[&str]) -> Vec<Vec<u8>> {
        items.iter().map(|item| item.as_bytes().to_vec()).collect()
    }

    #[test]
    fn shipped_manifests_parse() {
        for (name, _) in SHIPPED {
            assert!(
                load(name, None, None).is_some(),
                "shipped manifest does not parse"
            );
        }
    }

    #[test]
    fn a_subcommand_leads_to_its_own_options() {
        let git = load(b"git", None, None).unwrap();
        let position = resolve(&git, &words(&["commit"]));
        assert!(!position.positional);
        assert!(
            position
                .node
                .options
                .iter()
                .any(|o| o.names.iter().any(|name| name == b"--amend"))
        );
        assert_eq!(position.value, None);
    }

    #[test]
    fn an_option_value_is_the_word_after_it() {
        let git = load(b"git", None, None).unwrap();
        let position = resolve(&git, &words(&["commit", "-m"]));
        assert_eq!(position.value, Some(Args::None));
        let position = resolve(&git, &words(&["-C"]));
        assert_eq!(position.value, Some(Args::Directories));
        let position = resolve(&git, &words(&["-C", "dir"]));
        assert_eq!(position.value, None);
    }

    #[test]
    fn a_positional_word_ends_subcommand_matching() {
        let git = load(b"git", None, None).unwrap();
        let position = resolve(&git, &words(&["add", "file", "status"]));
        assert!(position.positional);
        assert!(position.node.subcommands.is_empty());
    }

    #[test]
    fn offers_subcommands_and_files_for_a_first_argument() {
        let git = load(b"git", None, None).unwrap();
        let got = offer(&git, &[], b"ch");
        assert_eq!(got.words, words(&["checkout"]));
        assert_eq!(got.paths, None);
    }

    #[test]
    fn offers_options_when_the_word_starts_with_a_dash() {
        let git = load(b"git", None, None).unwrap();
        let offer = offer(&git, &words(&["commit"]), b"--a");
        assert_eq!(offer.words, words(&["--all", "--amend"]));
        assert_eq!(offer.paths, None);
    }

    #[test]
    fn option_value_completes_to_its_own_kind() {
        let git = load(b"git", None, None).unwrap();
        let offer = offer(&git, &words(&["-C"]), b"sr");
        assert_eq!(offer.words, Vec::<Vec<u8>>::new());
        assert_eq!(offer.paths, Some(PathKind::Directories));
    }

    #[test]
    fn unsafe_names_are_not_loaded() {
        assert!(load(b"../etc", None, None).is_none());
        assert!(load(b".hidden", None, None).is_none());
        assert!(load(b"nope-not-shipped", None, None).is_none());
    }

    #[test]
    fn a_user_file_replaces_the_shipped_one() {
        let read = |path: &[u8]| {
            (path == b"/cfg/cd.json").then(|| br#"{"args": ["one", "two"]}"#.to_vec())
        };
        let node = load_with(b"cd", Some(b"/cfg"), None, read).unwrap();
        assert_eq!(node.args, Args::Values(words(&["one", "two"])));
    }

    #[test]
    fn bad_manifests_are_rejected() {
        assert!(parse(br#"{"options": [{"names": 3}]}"#).is_err());
        assert!(parse(br#"{"args": "folders"}"#).is_err());
        assert!(parse(br#"{"subcommands": []}"#).is_err());
    }

    #[test]
    fn command_words_splits_the_current_simple_command() {
        assert_eq!(
            command_words(b"git commit -m 'a b' "),
            Some((b"git".to_vec(), words(&["commit", "-m", "a b"])))
        );
        assert_eq!(
            command_words(b"ls -l && cd "),
            Some((b"cd".to_vec(), Vec::new()))
        );
    }

    #[test]
    fn command_words_skips_prefixes_and_assignments() {
        assert_eq!(
            command_words(b"FOO=1 sudo git "),
            Some((b"git".to_vec(), Vec::new()))
        );
    }

    #[test]
    fn aliases_expand_to_the_command_they_run() {
        let aliases: &[(&[u8], &[u8])] = &[
            (b"g", b"git"),
            (b"gcommit", b"git commit -S -v"),
            (b"lg", b"ls -a | grep -E"),
            (b"loop", b"loop"),
        ];
        let lookup = |name: &[u8]| aliases.iter().find(|(n, _)| *n == name).map(|(_, v)| *v);
        assert_eq!(
            expand_aliases(b"g", words(&["commit"]), lookup),
            (b"git".to_vec(), words(&["commit"]))
        );
        assert_eq!(
            expand_aliases(b"gcommit", words(&["-m"]), lookup),
            (b"git".to_vec(), words(&["commit", "-S", "-v", "-m"]))
        );
        assert_eq!(
            expand_aliases(b"lg", words(&["x"]), lookup),
            (b"ls".to_vec(), words(&["-a", "x"]))
        );
        assert_eq!(
            expand_aliases(b"loop", Vec::new(), lookup).0,
            b"loop".to_vec()
        );
        assert_eq!(expand_aliases(b"ls", Vec::new(), lookup).0, b"ls".to_vec());
    }

    #[test]
    fn command_name_and_redirection_targets_have_no_words() {
        assert_eq!(command_words(b""), None);
        assert_eq!(command_words(b"ls | "), None);
        assert_eq!(command_words(b"cat > "), None);
        assert_eq!(command_words(b"cat < "), None);
    }

    fn listed(word: &str, repo: &str) -> Listed {
        Listed {
            word: word.as_bytes().to_vec(),
            repo: repo.as_bytes().to_vec(),
        }
    }

    #[test]
    fn listing_pairs_each_name_with_its_repo_and_skips_descriptions() {
        let text = b"sprite/acl 2.4.0\n    Access control\nsprite/bash 5.3\n    The shell\n";
        assert_eq!(
            listing_candidates(text, b""),
            vec![listed("acl", "sprite"), listed("bash", "sprite")]
        );
    }

    #[test]
    fn listing_filters_by_prefix_and_keeps_the_repo_when_asked() {
        let text = b"sprite/acl 2.4.0\n    Access control\nsprite/bash 5.3\n    The shell\n";
        assert_eq!(
            listing_candidates(text, b"ba"),
            vec![listed("bash", "sprite")]
        );
        assert_eq!(
            listing_candidates(text, b"sprite/a"),
            vec![listed("sprite/acl", "sprite")]
        );
    }

    #[test]
    fn run_argument_parses_from_an_object() {
        let manifest =
            parse(br#"{"subcommands":{"install":{"args":{"run":["paxel","search"]}}}}"#).unwrap();
        let install = &manifest.subcommands[0].1;
        assert_eq!(
            install.args,
            Args::Run(vec![b"paxel".to_vec(), b"search".to_vec()])
        );
    }

    #[test]
    fn vendor_manifest_is_used_and_the_user_file_wins_over_it() {
        let vendor_only = |path: &[u8]| {
            (path == &b"/vendor/tool.json"[..]).then(|| br#"{"args":"directories"}"#.to_vec())
        };
        let node = load_with(b"tool", Some(b"/cfg"), Some(b"/vendor"), vendor_only).unwrap();
        assert_eq!(node.args, Args::Directories);

        let both = |path: &[u8]| {
            if path == &b"/cfg/tool.json"[..] {
                Some(br#"{"args":"files"}"#.to_vec())
            } else {
                vendor_only(path)
            }
        };
        let node = load_with(b"tool", Some(b"/cfg"), Some(b"/vendor"), both).unwrap();
        assert_eq!(node.args, Args::Files);
    }
}
