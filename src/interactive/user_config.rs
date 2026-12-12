//! User configuration files under `$XDG_CONFIG_HOME/reef/`, or under
//! `$HOME/.config/reef/` when `XDG_CONFIG_HOME` is unset or empty.
//!
//! Each file is a shell script, run once at startup in the interactive
//! shell. `key_bindings` holds line-editor bindings, and `prompt` holds
//! settings for the built-in prompt.

use crate::shell::state::Shell;
use crate::sys;

/// The file called `name` under the configuration directory, or `None`
/// when neither `XDG_CONFIG_HOME` nor `HOME` gives a directory.
pub(crate) fn path_from(
    name: &[u8],
    xdg_config_home: Option<&[u8]>,
    home: Option<&[u8]>,
) -> Option<Vec<u8>> {
    if let Some(dir) = xdg_config_home.filter(|d| !d.is_empty()) {
        return Some(join(dir, &[&b"reef/"[..], name].concat()));
    }
    let home = home.filter(|h| !h.is_empty())?;
    Some(join(home, &[&b".config/reef/"[..], name].concat()))
}

fn join(dir: &[u8], relative: &[u8]) -> Vec<u8> {
    let mut path = dir.to_vec();
    if !path.ends_with(b"/") {
        path.push(b'/');
    }
    path.extend_from_slice(relative);
    path
}

/// Runs the user's file called `name`, if it exists.
pub(crate) fn load(shell: &mut Shell, name: &[u8]) {
    let path = path_from(
        name,
        shell.get_var(b"XDG_CONFIG_HOME"),
        shell.get_var(b"HOME"),
    );
    let Some(path) = path else {
        return;
    };
    if !sys::fs::file_exists(&path) {
        return;
    }
    let Ok(source) = sys::fs::read_file(&path) else {
        return;
    };
    let _ = shell.run_source(&path, &source);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xdg_config_home_wins_when_set() {
        assert_eq!(
            path_from(b"prompt", Some(b"/cfg"), Some(b"/home/u")),
            Some(b"/cfg/reef/prompt".to_vec())
        );
    }

    #[test]
    fn empty_xdg_falls_back_to_home() {
        assert_eq!(
            path_from(b"prompt", Some(b""), Some(b"/home/u")),
            Some(b"/home/u/.config/reef/prompt".to_vec())
        );
    }

    #[test]
    fn no_home_and_no_xdg_means_no_file() {
        assert_eq!(path_from(b"prompt", None, None), None);
    }
}
