//! The user's key bindings file, run when an interactive shell starts.
//!
//! The file is a shell script that calls `bind`, the same way fish runs
//! `fish_user_key_bindings`:
//!
//! ```text
//! bind '"\C-x": beginning-of-line'
//! ```
//!
//! It is read from `$XDG_CONFIG_HOME/reef/key_bindings`, or from
//! `$HOME/.config/reef/key_bindings` when `XDG_CONFIG_HOME` is unset or
//! empty. It runs after the default bindings, so its lines win.

use crate::shell::state::Shell;
use crate::sys;

/// The file to read for the given `XDG_CONFIG_HOME` and `HOME` values.
pub(crate) fn path_from(xdg_config_home: Option<&[u8]>, home: Option<&[u8]>) -> Option<Vec<u8>> {
    if let Some(dir) = xdg_config_home.filter(|d| !d.is_empty()) {
        return Some(join(dir, b"reef/key_bindings"));
    }
    let home = home.filter(|h| !h.is_empty())?;
    Some(join(home, b".config/reef/key_bindings"))
}

fn join(dir: &[u8], relative: &[u8]) -> Vec<u8> {
    let mut path = dir.to_vec();
    if !path.ends_with(b"/") {
        path.push(b'/');
    }
    path.extend_from_slice(relative);
    path
}

/// Run the user's key bindings file if it exists.
pub(crate) fn load_user_file(shell: &mut Shell) {
    let path = path_from(shell.get_var(b"XDG_CONFIG_HOME"), shell.get_var(b"HOME"));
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
            path_from(Some(b"/cfg"), Some(b"/home/u")),
            Some(b"/cfg/reef/key_bindings".to_vec())
        );
    }

    #[test]
    fn empty_xdg_falls_back_to_home() {
        assert_eq!(
            path_from(Some(b""), Some(b"/home/u")),
            Some(b"/home/u/.config/reef/key_bindings".to_vec())
        );
    }

    #[test]
    fn trailing_slash_is_not_doubled() {
        assert_eq!(
            path_from(Some(b"/cfg/"), None),
            Some(b"/cfg/reef/key_bindings".to_vec())
        );
    }

    #[test]
    fn no_home_and_no_xdg_means_no_file() {
        assert_eq!(path_from(None, None), None);
    }
}
