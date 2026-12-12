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

Reef reads its key bindings from `$XDG_CONFIG_HOME/reef/key_bindings`, or from `~/.config/reef/key_bindings` when `XDG_CONFIG_HOME` is not set. The file is a shell script that calls `bind`:

```sh
bind '"\C-x": beginning-of-line'
bind '"\e[1;5C": forward-word'
```

Reef runs this file at startup, after its default bindings, so its lines take precedence. `bind` with no arguments prints the current bindings in the same form, and `bind -l` lists the function names you can bind to.

The default bindings are in `src/interactive/default_bindings.bind`. `examples/key_bindings` lists all of them in `bind` form, ready to copy into your key bindings file and edit.

The `toggle-sudo` function adds `sudo ` to the start of the command line, or removes it if it is there. On an empty line it first takes the last command from history, as fish's `__sudope` does. It has no default key. To bind it to Esc twice, add this to your key bindings file:

```sh
bind '"\e\e": toggle-sudo'
```

## Completion

Tab completes command names, builtins, and functions in command position. Elsewhere it completes file and directory names. A second Tab lists the candidates. Completion handles quoted and escaped names.

For commands with a completion manifest, Tab also completes subcommands, options, and argument values. Tab on a complete command name that has subcommands adds a space and lists the subcommands at once. Manifests are JSON files named `COMMAND.json`. Reef ships them for `cat`, `cd`, `git`, `grep`, and `ls`. A file of the same name in `$XDG_CONFIG_HOME/reef/completions/` (or `~/.config/reef/completions/`) replaces the shipped one. A manifest is an object with three optional keys:

- `options`: a list of `{"names": ["-m", "--message"]}`. An option with `"value"` takes one value, and `"value"` says what completes there.
- `subcommands`: an object from subcommand name to a manifest of the same form.
- `args`: `"files"`, `"directories"`, `"none"`, or a list of values, for a positional argument.

Quotes are removed from the words on the command line, but operators such as `;` are found without looking at quotes.

## History

Reef keeps command history in `$HISTFILE`, or in `~/.sh_history` when `HISTFILE` is not set. Ctrl-R and Ctrl-S search it incrementally.

The `history` builtin works on the in-memory list:

- `history` lists every entry.
- `history N` lists the last N entries.
- `history -g TEXT` lists the entries that contain TEXT, newest first.
- `history -c` clears the in-memory list. The history file is not changed.
- `history -r` lists the command records (see below), oldest first. `history -r N` lists the last N, and `history -r -g TEXT` lists those whose command contains TEXT, newest first.

`fc` is also available for listing, editing, and re-running entries.

Reef also writes a structured record of each command to `$XDG_STATE_HOME/reef/history.tsv`, or `~/.local/state/reef/history.tsv` when `XDG_STATE_HOME` is unset. `$HISTFILE` keeps only the command lines. Each record is one line of seven tab-separated fields: start time (seconds since the epoch), duration (milliseconds), exit status, host, session (`pid-start`), directory, and command. Backslash, tab, and newline in the text fields are escaped as `\\`, `\t`, and `\n`.

## Prompt

Reef uses the POSIX prompt by default: `PS1`, which is `$ ` for a normal user and `# ` for root. `PS1` expands the POSIX parameter forms, and `!` gives the history number. Run `set -o bash_prompts` to also expand bash-style escapes such as `\u`, `\h`, `\w`, and `\$`. When `PS1` has several lines, Reef writes all but the last line once, and the line editor redraws only the last line.

Reef also has a built-in prompt. It shows the user, host, and shortened directory, then the Git branch and state, and a row of colored glyphs on the second line. A root shell shows `❯❯` instead. The Git segment comes from `git status`. If git takes longer than 100 ms, the prompt keeps the last answer for that directory. Colors are off when `NO_COLOR` is set.

To turn the built-in prompt on, set `REEF_PROMPT=reef` in `$XDG_CONFIG_HOME/reef/prompt`, or in `~/.config/reef/prompt` when `XDG_CONFIG_HOME` is unset. That file is a shell script that runs at startup:

```sh
REEF_PROMPT=reef
# Hide the Git segment.
REEF_PROMPT_GIT=0
```

Every part of the built-in prompt can be set in that file. Unset variables keep their defaults.

| Variable | Default | Sets |
| --- | --- | --- |
| `REEF_PROMPT_USER` | `1` | `0` hides the user name |
| `REEF_PROMPT_HOST` | `1` | `0` hides the host name |
| `REEF_PROMPT_GIT` | `1` | `0` hides the Git segment |
| `REEF_PROMPT_GIT_COUNTS` | `1` | `0` shows `✚` and `●` without the file counts |
| `REEF_PROMPT_DIR_LENGTH` | `3` | characters kept for each directory name but the last; `0` keeps them whole |
| `REEF_PROMPT_GLYPH` | `󰃛` | the character repeated on the second line |
| `REEF_PROMPT_GLYPH_COLORS` | six bright colors | style strings, separated by spaces, cycled along the glyph row |
| `REEF_PROMPT_ROOT` | `❯❯` | the marker a root shell shows on the second line |
| `REEF_PROMPT_COLOR_BRACKET` | `fg=bright-red,bold` | the `[` and `]` |
| `REEF_PROMPT_COLOR_USER` | `fg=bright-yellow,bold` | the user name |
| `REEF_PROMPT_COLOR_AT` | `fg=bright-green,bold` | the `@` between user and host |
| `REEF_PROMPT_COLOR_HOST` | `fg=bright-blue,bold` | the host name |
| `REEF_PROMPT_COLOR_DIR` | `fg=bright-red,bold` | the directory |
| `REEF_PROMPT_COLOR_ROOT` | none | the root marker |
| `REEF_PROMPT_COLOR_BRANCH` | `fg=green` | the branch name |
| `REEF_PROMPT_COLOR_DETACHED` | `fg=red` | a detached commit id |
| `REEF_PROMPT_COLOR_STAGED` | `fg=green` | the staged marker |
| `REEF_PROMPT_COLOR_UNSTAGED` | `fg=red` | the unstaged marker |

A color is a style string as in the style file, and an empty value means no color. A value that is not understood keeps the default.

A `PS1` set by your startup files or the prompt file replaces the built-in prompt.

## Style

Reef colors the command word as you type it: green when the command exists, red when it does not, and blue for `sudo`. Set these colors in `$XDG_CONFIG_HOME/reef/style`, or `~/.config/reef/style` when `XDG_CONFIG_HOME` is unset. The file is a shell script that runs at startup. It uses the names from Reef's `style.reef`:

```sh
reef_style_command='fg=#59fff9'
reef_style_error='ul=curly,ul_color=#ff5959'
reef_style_sudo='fg=#9059ff'
```

A style string is a comma-separated list of `fg=`, `bg=`, `ul=`, `ul_color=`, `bold`, `dim`, `italic`, `reverse`, and `strike`. Colors are names such as `red` or `bright-red`, `index:N`, or `#rrggbb`. Underlines are `single`, `double`, `curly`, `dotted`, `dashed`, or `none`. A `reef_style` function in the file is called after it is read, so a copy of Reef's `style.reef` works. The other roles in that file (`reserved`, `quote`, `option`, and so on) are not used yet, because this build does not color those parts of a line. Changes take effect on the next start.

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

Reef's own user files are under `$XDG_CONFIG_HOME/reef/` (or `~/.config/reef/`). After the `key_bindings` file, Reef sources every `*.reef` file in its `conf.d/` directory, in name order. Files whose names start with a dot are skipped. Use `conf.d` for environment variables, aliases, and functions:

```sh
# ~/.config/reef/conf.d/10-env.reef
export EDITOR=vim
alias ll='ls -l'
```

`conf.d` runs before the `prompt` and `style` files, so those still win over it. It runs in interactive shells only.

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
