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

use super::user_config;
use crate::shell::state::Shell;

/// The file to read for the given `XDG_CONFIG_HOME` and `HOME` values.
#[cfg(test)]
pub(crate) fn path_from(xdg_config_home: Option<&[u8]>, home: Option<&[u8]>) -> Option<Vec<u8>> {
    user_config::path_from(b"key_bindings", xdg_config_home, home)
}

/// Run the user's key bindings file if it exists.
pub(crate) fn load_user_file(shell: &mut Shell) {
    user_config::load(shell, b"key_bindings");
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
