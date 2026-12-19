//! The Omarchy desktop's current theme and language, read the way Omarchy's
//! own apps read them (`~/.local/state/omarchy/current/theme/colors.toml`,
//! `~/.config/omarchy/language`). Read once at start.

use std::path::PathBuf;

use iced::theme::Palette;
use iced::{Color, Theme};

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// Omarchy's palette as an iced theme; iced's dark theme outside Omarchy.
pub fn theme() -> Theme {
    let path = home().join(".local/state/omarchy/current/theme/colors.toml");
    let Ok(text) = std::fs::read_to_string(path) else {
        return Theme::Dark;
    };
    let color = |name: &str| color(&text, name);
    let (Some(background), Some(foreground), Some(accent)) = (color("background"), color("foreground"), color("accent"))
    else {
        return Theme::Dark;
    };
    Theme::custom(
        "Omarchy",
        Palette {
            background,
            text: foreground,
            primary: accent,
            success: color("green").unwrap_or(accent),
            warning: color("yellow").unwrap_or(accent),
            danger: color("red").unwrap_or(accent),
        },
    )
}

/// `name = "#rrggbb"` from a colors.toml.
fn color(toml: &str, name: &str) -> Option<Color> {
    let value = toml.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == name).then(|| value.trim().trim_matches('"').to_owned())
    })?;
    let hex = value.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some(Color::from_rgb8(channel(0)?, channel(2)?, channel(4)?))
}

/// Whether Omarchy's language is Chinese (Setup › Region › Language).
pub fn chinese() -> bool {
    std::fs::read_to_string(home().join(".config/omarchy/language")).is_ok_and(|language| language.trim().starts_with("zh"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_colors_toml() {
        let toml = "# palette\nmode = \"dark\"\naccent = \"#8bcbb1\"\nbackground=#142620\n";
        assert_eq!(color(toml, "accent"), Some(Color::from_rgb8(0x8b, 0xcb, 0xb1)));
        assert_eq!(color(toml, "background"), Some(Color::from_rgb8(0x14, 0x26, 0x20)));
        assert_eq!(color(toml, "mode"), None);
        assert_eq!(color(toml, "red"), None);
    }
}
