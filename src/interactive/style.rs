//! Colors for the command word that the line editor highlights. They are set
//! by `~/.config/reef/style`, read once at startup.
//!
//! The names follow Reef's `style.reef`. `reef_style_command` colors a command
//! that exists, `reef_style_error` one that does not, `reef_style_sudo` the
//! `sudo` word, `reef_style_option` an option argument, `reef_style_file` an
//! argument that names an existing path, `reef_style_quote` a quoted
//! argument, and `reef_style_subcommand` a subcommand. Each holds a style string such as `fg=#59fff9` or
//! `ul=curly,ul_color=#ff5959`. If the file defines a `reef_style` function,
//! as `style.reef` does, Reef calls it after reading the file.
//!
//! The other roles in `style.reef` (`reserved`, `operator`, and so on) are not
//! used yet. This build does not highlight those parts of a line.

use std::sync::OnceLock;

use crate::bstr::ByteWriter;
use crate::shell::state::Shell;

use super::highlight::{BLUE, FILE, GREEN, OPTION, QUOTE, RED, SUBCOMMAND};
use super::user_config;

/// The escape sequence that starts the color of each highlighted word.
pub(crate) struct Palette {
    command: Vec<u8>,
    error: Vec<u8>,
    sudo: Vec<u8>,
    option: Vec<u8>,
    file: Vec<u8>,
    quote: Vec<u8>,
    subcommand: Vec<u8>,
}

static PALETTE: OnceLock<Palette> = OnceLock::new();

impl Palette {
    fn defaults() -> Palette {
        Palette {
            command: b"\x1b[32m".to_vec(),
            error: b"\x1b[31m".to_vec(),
            sudo: b"\x1b[34m".to_vec(),
            option: b"\x1b[36m".to_vec(),
            file: b"\x1b[35m".to_vec(),
            quote: b"\x1b[33m".to_vec(),
            subcommand: b"\x1b[1m".to_vec(),
        }
    }

    /// The escape sequence that starts the color for `mark`. Empty for a plain word.
    pub(crate) fn for_mark(&self, mark: u8) -> &[u8] {
        match mark {
            GREEN => &self.command,
            RED => &self.error,
            BLUE => &self.sudo,
            OPTION => &self.option,
            FILE => &self.file,
            QUOTE => &self.quote,
            SUBCOMMAND => &self.subcommand,
            _ => &[],
        }
    }
}

/// The palette in use. Defaults apply until `load` runs.
pub(crate) fn palette() -> &'static Palette {
    PALETTE.get_or_init(Palette::defaults)
}

/// Reads the user's style file and sets the palette. Roles that are missing
/// or unparseable keep their default color.
pub(crate) fn load(shell: &mut Shell) {
    user_config::load(shell, b"style");
    if shell.functions().get(b"reef_style".as_slice()).is_some() {
        let _ = shell.run_source(b"style", b"reef_style\n");
    }
    let defaults = Palette::defaults();
    let palette = Palette {
        command: role(shell, b"reef_style_command").unwrap_or(defaults.command),
        error: role(shell, b"reef_style_error").unwrap_or(defaults.error),
        sudo: role(shell, b"reef_style_sudo").unwrap_or(defaults.sudo),
        option: role(shell, b"reef_style_option").unwrap_or(defaults.option),
        file: role(shell, b"reef_style_file").unwrap_or(defaults.file),
        quote: role(shell, b"reef_style_quote").unwrap_or(defaults.quote),
        subcommand: role(shell, b"reef_style_subcommand").unwrap_or(defaults.subcommand),
    };
    let _ = PALETTE.set(palette);
}

fn role(shell: &Shell, name: &[u8]) -> Option<Vec<u8>> {
    let spec = shell.get_var(name)?;
    let sequence = sgr(spec);
    if sequence.is_empty() {
        None
    } else {
        Some(sequence)
    }
}

/// Which color a value sets: the text, its background, or its underline.
#[derive(Clone, Copy)]
enum Layer {
    Foreground,
    Background,
    Underline,
}

/// Turns a style string such as `fg=#59fff9,bold` into the SGR sequence for it.
/// Parts that are not recognized are skipped. Returns an empty vector when no
/// part is recognized.
pub(crate) fn sgr(spec: &[u8]) -> Vec<u8> {
    let mut codes: Vec<Vec<u8>> = Vec::new();
    for part in spec.split(|&b| b == b',') {
        let part = trim(part);
        let code = if let Some(value) = part.strip_prefix(b"fg=") {
            color(value, Layer::Foreground)
        } else if let Some(value) = part.strip_prefix(b"bg=") {
            color(value, Layer::Background)
        } else if let Some(value) = part.strip_prefix(b"ul_color=") {
            color(value, Layer::Underline)
        } else if let Some(value) = part.strip_prefix(b"ul=") {
            underline(value)
        } else {
            flag(part)
        };
        if let Some(code) = code {
            codes.push(code);
        }
    }
    if codes.is_empty() {
        return Vec::new();
    }
    let mut out = b"\x1b[".to_vec();
    for (index, code) in codes.iter().enumerate() {
        if index > 0 {
            out.push(b';');
        }
        out.extend_from_slice(code);
    }
    out.push(b'm');
    out
}

fn trim(part: &[u8]) -> &[u8] {
    let start = part
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(part.len());
    let end = part
        .iter()
        .rposition(|b| !b.is_ascii_whitespace())
        .map_or(start, |i| i + 1);
    &part[start..end]
}

fn flag(part: &[u8]) -> Option<Vec<u8>> {
    let code: &[u8] = match part {
        b"bold" => b"1",
        b"dim" => b"2",
        b"italic" => b"3",
        b"reverse" => b"7",
        b"strike" => b"9",
        _ => return None,
    };
    Some(code.to_vec())
}

/// Underline shapes, written as the `4:N` subparameter form terminals use.
fn underline(value: &[u8]) -> Option<Vec<u8>> {
    let code: &[u8] = match value {
        b"none" => b"4:0",
        b"single" => b"4",
        b"double" => b"4:2",
        b"curly" => b"4:3",
        b"dotted" => b"4:4",
        b"dashed" => b"4:5",
        _ => return None,
    };
    Some(code.to_vec())
}

/// A color as an SGR parameter: a name (`red`, `bright-blue`), `index:N`, or `#rrggbb`.
fn color(value: &[u8], layer: Layer) -> Option<Vec<u8>> {
    if let Some(hex) = value.strip_prefix(b"#") {
        let (r, g, b) = hex_rgb(hex)?;
        return Some(extended(layer, &[2, r, g, b]));
    }
    if let Some(index) = value.strip_prefix(b"index:") {
        let n = decimal(index)?;
        return (n <= 255).then(|| extended(layer, &[5, n as u8]));
    }
    let (bright, name) = match value.strip_prefix(b"bright-") {
        Some(rest) => (true, rest),
        None => (false, value),
    };
    let offset: u16 = match name {
        b"black" => 0,
        b"red" => 1,
        b"green" => 2,
        b"yellow" => 3,
        b"blue" => 4,
        b"magenta" => 5,
        b"cyan" => 6,
        b"white" => 7,
        _ => return None,
    };
    let base = match (layer, bright) {
        (Layer::Foreground, false) => 30,
        (Layer::Foreground, true) => 90,
        (Layer::Background, false) => 40,
        (Layer::Background, true) => 100,
        // An underline color has no named form, so only the forms below apply.
        (Layer::Underline, _) => return None,
    };
    Some(number(base + offset))
}

/// `38;5;N` / `38;2;R;G;B` for the foreground, `48;...` for the background,
/// and `58;...` for the underline.
fn extended(layer: Layer, params: &[u8]) -> Vec<u8> {
    let head = match layer {
        Layer::Foreground => 38,
        Layer::Background => 48,
        Layer::Underline => 58,
    };
    let mut out = number(head);
    for &p in params {
        out.push(b';');
        out.extend_from_slice(&number(u16::from(p)));
    }
    out
}

fn hex_rgb(hex: &[u8]) -> Option<(u8, u8, u8)> {
    if hex.len() != 6 {
        return None;
    }
    let text = std::str::from_utf8(hex).ok()?;
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(&text[range], 16).ok();
    Some((channel(0..2)?, channel(2..4)?, channel(4..6)?))
}

fn decimal(text: &[u8]) -> Option<u16> {
    std::str::from_utf8(text).ok()?.parse().ok()
}

fn number(value: u16) -> Vec<u8> {
    ByteWriter::new().usize_val(usize::from(value)).finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_foreground_is_truecolor() {
        assert_eq!(sgr(b"fg=#59fff9"), b"\x1b[38;2;89;255;249m");
    }

    #[test]
    fn named_colors_and_flags_combine() {
        assert_eq!(sgr(b"fg=green,bold"), b"\x1b[32;1m");
        assert_eq!(sgr(b"fg=bright-red"), b"\x1b[91m");
        assert_eq!(sgr(b"bg=bright-blue"), b"\x1b[104m");
    }

    #[test]
    fn underline_shape_and_color() {
        assert_eq!(
            sgr(b"ul=curly,ul_color=#ff5959"),
            b"\x1b[4:3;58;2;255;89;89m"
        );
    }

    #[test]
    fn index_colors() {
        assert_eq!(sgr(b"fg=index:208"), b"\x1b[38;5;208m");
        assert_eq!(sgr(b"fg=index:300"), b"");
    }

    #[test]
    fn unknown_parts_are_skipped() {
        assert_eq!(sgr(b"fg=purple,bogus,bold"), b"\x1b[1m");
        assert_eq!(sgr(b"fg=#zzzzzz"), b"");
        assert_eq!(sgr(b""), b"");
    }

    #[test]
    fn defaults_match_the_built_in_colors() {
        let defaults = Palette::defaults();
        assert_eq!(defaults.for_mark(GREEN), b"\x1b[32m");
        assert_eq!(defaults.for_mark(RED), b"\x1b[31m");
        assert_eq!(defaults.for_mark(BLUE), b"\x1b[34m");
        assert_eq!(defaults.for_mark(OPTION), b"\x1b[36m");
        assert_eq!(defaults.for_mark(FILE), b"\x1b[35m");
        assert_eq!(defaults.for_mark(QUOTE), b"\x1b[33m");
        assert_eq!(defaults.for_mark(SUBCOMMAND), b"\x1b[1m");
        assert_eq!(defaults.for_mark(super::super::highlight::PLAIN), b"");
    }
}
