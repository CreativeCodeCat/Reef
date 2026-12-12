use crate::shell::error::ShellError;
use crate::shell::state::Shell;
use crate::sys;

pub(crate) mod bash_completion;
mod editor;
pub(crate) mod highlight;
mod history;
mod json;
mod key_bindings;
pub(crate) mod keys;
pub(crate) mod line_editor;
mod mail;
pub(crate) mod manifest;
pub(crate) mod notify;
pub(crate) mod prompt;
mod prompt_expand;
mod prompt_git;
pub(crate) mod record;
mod reef_prompt;
mod repl;
mod startup;
mod style;
mod user_config;

fn remove_file_bytes(path: &[u8]) {
    let _ = sys::fs::unlink(path);
}

/// The password prompt sudo shows. `%p` is the user name.
const SUDO_PROMPT: &str = "\x1b[91;1m[sudo]\x1b[m \x1b[97;1m%p\x1b[m \x1b[94;1m\u{276F}\x1b[92;1m\u{276F}\x1b[95;1m\u{276F}\x1b[93;1m\u{276F}\x1b[96;1m\u{276F}\x1b[m ";

/// Exports `SUDO_PROMPT` for the commands the shell runs, unless the shell
/// already has a value for it from the environment or a startup file.
fn set_sudo_prompt(shell: &mut Shell) {
    if shell.get_var(b"SUDO_PROMPT").is_none() {
        let _ = shell.set_var(b"SUDO_PROMPT", SUDO_PROMPT.as_bytes());
        shell.mark_exported(b"SUDO_PROMPT");
    }
}

pub(crate) fn run(shell: &mut Shell) -> Result<i32, ShellError> {
    sys::fd_io::ensure_blocking_read_fd(sys::constants::STDIN_FILENO)
        .map_err(|e| shell.diagnostic_syserr(1, &e))?;
    // Seed the in-memory ring from `$HISTFILE` (or `$HOME/.sh_history`)
    // so history survives across interactive sessions. Runs here —
    // after `load_startup_files` — so a profile-set `HISTFILE` /
    // `HISTSIZE` is already in effect.
    history::load_history(shell);
    key_bindings::load_user_file(shell);
    // Extra files under `conf.d` run before the prompt and style files, so
    // those two still win over any setting in `conf.d`.
    user_config::load_conf_d(shell);
    // The prompt file can turn the built-in prompt on with `REEF_PROMPT=reef`.
    // Without it, and with `PS1` left at its POSIX default, the prompt is `$ `.
    user_config::load(shell, b"prompt");
    shell.reef_prompt = shell.get_var(b"REEF_PROMPT") == Some(b"reef".as_slice());
    shell.record_commands = true;
    set_sudo_prompt(shell);
    style::load(shell);
    shell.highlight_commands = true;
    repl::run_loop(shell)
}

pub(crate) fn load_startup_files(shell: &mut Shell) -> Result<(), ShellError> {
    startup::load_startup_files(shell)
}
#[cfg(test)]
#[allow(
    clippy::disallowed_types,
    clippy::disallowed_macros,
    clippy::disallowed_methods
)]
pub(super) mod test_support {
    use crate::shell::state::Shell;
    use crate::sys;
    use crate::sys::test_support::{ArgMatcher, TraceEntry, TraceResult, t};

    pub(crate) fn read_line_trace(input: &[u8]) -> Vec<TraceEntry> {
        input
            .iter()
            .map(|&b| {
                t(
                    "read",
                    vec![
                        ArgMatcher::Fd(sys::constants::STDIN_FILENO),
                        ArgMatcher::Any,
                    ],
                    TraceResult::Bytes(vec![b]),
                )
            })
            .collect()
    }

    pub(crate) fn test_shell() -> Shell {
        crate::shell::test_support::test_shell()
    }
}
