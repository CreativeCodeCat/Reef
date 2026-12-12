//! Completions from bash-completion scripts. A command with no Reef manifest
//! gets its words from the `bash_completion` function that bash registers for
//! it. Bash runs the function, and the words it leaves in `COMPREPLY` become
//! the candidates. Commands whose completion asks for file names are left to
//! Reef's own file completion.

use crate::sys;

/// The bash-completion framework, from the first place it is installed.
const LIBRARIES: &[&[u8]] = &[
    b"/usr/share/bash-completion/bash_completion",
    b"/etc/bash_completion",
];

/// How long bash may take to produce candidates before Reef offers none.
const BASH_WAIT_MS: i32 = 2000;

/// The script bash runs. Its arguments are the framework path, the command
/// name, and the words after the command, the last of which is the word being
/// completed. It prints `words` or `files`, then one candidate per line.
const SCRIPT: &[u8] = br#"lib=$1; cmd=$2; shift 2
[ -r "$lib" ] && . "$lib" 2>/dev/null || exit 0
declare -F _completion_loader >/dev/null && _completion_loader "$cmd" 2>/dev/null
spec=$(complete -p -- "$cmd" 2>/dev/null) || exit 0
[[ $spec == *" -F "* ]] || exit 0
func=${spec#*" -F "}; func=${func%% *}
kind=words
case $spec in *" -o filenames"*) kind=files ;; esac
COMP_WORDS=("$cmd" "$@")
COMP_CWORD=$#
COMP_LINE="${COMP_WORDS[*]}"
COMP_POINT=${#COMP_LINE}
COMPREPLY=()
"$func" "$cmd" "${COMP_WORDS[COMP_CWORD]}" "${COMP_WORDS[COMP_CWORD-1]}" 2>/dev/null
printf '%s\n' "$kind"
printf '%s\n' "${COMPREPLY[@]}"
"#;

/// The words that the bash-completion function for `name` offers for `prefix`,
/// where `args` are the words between the command and `prefix`. `None` when
/// there is no framework, no function, a file-name completion, or no words.
pub(crate) fn candidates(name: &[u8], args: &[Vec<u8>], prefix: &[u8]) -> Option<Vec<Vec<u8>>> {
    let library = LIBRARIES
        .iter()
        .find(|path| sys::fs::stat_path(path).is_ok())?;
    let mut argv: Vec<Vec<u8>> = vec![
        b"bash".to_vec(),
        b"-c".to_vec(),
        SCRIPT.to_vec(),
        b"reef".to_vec(),
        library.to_vec(),
        name.to_vec(),
    ];
    argv.extend(args.iter().cloned());
    argv.push(prefix.to_vec());
    let refs: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let out = sys::process::run_captured(b"bash", &refs, &[], BASH_WAIT_MS)
        .ok()
        .flatten()?;
    parse_output(&out.stdout)
}

/// Reads the script's output. `None` when it asks for file names or offers
/// no words.
fn parse_output(stdout: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut lines = stdout.split(|&b| b == b'\n');
    if lines.next()? != b"words" {
        return None;
    }
    let mut words: Vec<Vec<u8>> = lines
        .filter(|line| !line.is_empty())
        .map(<[u8]>::to_vec)
        .collect();
    words.sort();
    words.dedup();
    (!words.is_empty()).then_some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_output_is_sorted_and_without_repeats() {
        assert_eq!(
            parse_output(b"words\nstop\nstart\nstop\n"),
            Some(vec![b"start".to_vec(), b"stop".to_vec()])
        );
    }

    #[test]
    fn file_completion_and_empty_output_offer_nothing() {
        assert_eq!(parse_output(b"files\nfoo\n"), None);
        assert_eq!(parse_output(b"words\n"), None);
        assert_eq!(parse_output(b""), None);
    }
}
