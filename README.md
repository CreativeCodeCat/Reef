# Reef

Reef is a Unix shell written in Rust. It uses only the standard library and `libc`, and it has no other dependencies.

Reef follows the POSIX shell language, and it adds an interactive line editor with configurable key bindings, Tab completion, command highlighting, and a history builtin.

## Building and installing

Reef builds with Cargo and a small Makefile:

```sh
make                              # build target/release/reef
make test                         # run the test suite
make check                        # run format check, clippy, and tests
make install                      # install to /usr/local/bin
make PREFIX=$HOME/.local install  # install for the current user
make uninstall
make clean
```

Use `make DESTDIR=/tmp/stage install` for a staged install, for example when packaging.

## Usage

```sh
reef                 # interactive shell
reef script.sh       # run a script
reef -c 'echo hi'    # run a command string
```

## Line editor

In an interactive shell, Reef reads input with its own line editor. These keys are always active:

- **Enter** runs the line.
- **Backspace** deletes the character before the cursor.
- **Ctrl-C** clears the input line silently, or interrupts the running command.
- **Ctrl-D** deletes the character under the cursor, or exits on an empty line.

The other keys are set by the default key bindings, and you can change them. Up and Down recall history, Tab completes command names, options, and file names, and the arrow keys move the cursor.

Commands are colored as you type. A command word is green when the command exists and red when it does not. `sudo` is blue, and the command after it is colored the same way.

The line editor is on by default. `set -o emacs` turns it on, and `set +o emacs` turns it off, so input is read without editing.

### Key bindings

Reef reads its key bindings from `$XDG_CONFIG_HOME/reef/key_bindings`, or from `~/.config/reef/key_bindings` when `XDG_CONFIG_HOME` is not set. The file is a shell script that calls `bind`, the same way fish uses its user key bindings file:

```sh
bind '"\C-x": beginning-of-line'
bind '"\e[1;5C": forward-word'
```

Reef runs this file at startup, after its default bindings, so its lines take precedence. `bind` with no arguments prints the current bindings in the same form, and `bind -l` lists the function names you can bind to.

The default bindings are in `src/interactive/default_bindings.bind`. Copy any line into your key bindings file to change it.

## Completion

Tab completes command names, builtins, and functions in command position. Elsewhere it completes file and directory names. A second Tab lists the candidates. Completion handles quoted and escaped names.

## History

Reef keeps command history in `$HISTFILE`, or in `~/.sh_history` when `HISTFILE` is not set. Ctrl-R and Ctrl-S search it incrementally.

The `history` builtin works on the in-memory list:

- `history` lists every entry.
- `history N` lists the last N entries.
- `history -g TEXT` lists the entries that contain TEXT, newest first.
- `history -c` clears the in-memory list. The history file is not changed.

`fc` is also available for listing, editing, and re-running entries.

## Prompt

Reef shows a built-in prompt, with the user, host, and shortened directory, then the Git branch and state. Its second line is a row of colored glyphs, and a root shell shows `❯❯` instead. The Git segment comes from `git status`, and if git takes longer than 100 ms, the prompt keeps the last answer for that directory. Colors are off when `NO_COLOR` is set.

The built-in prompt is used while `PS1` still has its startup value. Setting `PS1` replaces it with your own prompt, which Reef expands with the POSIX parameter forms, with `!` for the history number. Run `set -o bash_prompts` to also expand bash-style escapes such as `\u`, `\h`, `\w`, and `\$`. When `PS1` has several lines, Reef writes all but the last line once, and the line editor redraws only the last line.

Settings for the built-in prompt go in `$XDG_CONFIG_HOME/reef/prompt`, or `~/.config/reef/prompt` when `XDG_CONFIG_HOME` is unset. The file is a shell script that runs at startup:

```sh
# Hide the Git segment.
REEF_PROMPT_GIT=0
```

Put `PS1=...` in that file to use your own prompt instead.

## Startup files

When started interactively, Reef sources these files in order, skipping any that do not exist:

1. `/etc/profile`
2. `$HOME/.profile`
3. `$ENV`, after parameter expansion. Reef sources it only if the result is an absolute path.

Scripts and `reef -c` do not read any of these files.

Before it reads any startup file, Reef exports `REEF_VERSION` with the crate version, for example `0.3.1`. Startup files can check it to detect Reef:

```sh
if [ -n "${REEF_VERSION:-}" ]; then
    set -o bash_prompts
    PS1='\u@\h:\w \$ '
fi
```

Setuid and setgid shells do not read the startup files, but they still export `REEF_VERSION`.

## Repository layout

- `src/main.rs`, `src/lib.rs`: command-line entry point and crate root
- `src/bstr.rs`: byte-string helpers for shell data that is not valid UTF-8
- `src/shell/`: shell state, options, and top-level execution
- `src/syntax/`: tokenizer, parser, and AST
- `src/expand/`: parameter, command, arithmetic, field, and pathname expansion
- `src/exec/`: command execution, pipelines, and redirections
- `src/builtin/`: builtin commands
- `src/interactive/`: prompt loop, startup files, line editor (`line_editor/`), key bindings (`keys/`, `key_bindings.rs`, `default_bindings.bind`), redraw, completion, highlighting, and history
- `src/sys/`: Unix system-call wrappers, which hold the `libc` calls
- `tests/integration/`: integration tests, including pseudo-terminal tests of the line editor
- `tests/matrix/`: POSIX conformance suites and their drivers

## Testing

`make check` runs the format check, clippy, and the unit and integration tests. The pseudo-terminal tests start Reef in a PTY and send it keys, so they can fail when the machine is heavily loaded. Rerun them if one fails.

## License

Reef is released under the GNU General Public License, version 3. See [LICENSE](LICENSE).
