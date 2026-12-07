use crate::config::Theme as ThemeChoice;
use ratatui::style::{Color, Modifier, Style};
use std::process::Command;
use std::sync::RwLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemTheme {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub background: Color,
    pub panel: Color,
    pub text: Color,
    pub muted: Color,
    pub border: Color,
    pub selected_background: Color,
    pub selected_text: Color,
    pub error: Color,
    pub warning: Color,
    pub shadow: Color,
}

impl Palette {
    pub const MONOCHROME: Self = Self {
        background: Color::Rgb(8, 8, 8),
        panel: Color::Rgb(15, 15, 15),
        text: Color::White,
        muted: Color::Rgb(160, 160, 160),
        border: Color::Rgb(75, 75, 75),
        selected_background: Color::Rgb(48, 48, 48),
        selected_text: Color::White,
        error: Color::Rgb(220, 110, 110),
        warning: Color::Rgb(210, 190, 130),
        shadow: Color::Rgb(70, 70, 70),
    };

    pub const LIGHT: Self = Self {
        background: Color::Rgb(245, 245, 242),
        panel: Color::Rgb(255, 255, 255),
        text: Color::Rgb(25, 25, 25),
        muted: Color::Rgb(100, 100, 100),
        border: Color::Rgb(120, 120, 120),
        selected_background: Color::Rgb(210, 210, 205),
        selected_text: Color::Rgb(15, 15, 15),
        error: Color::Rgb(150, 40, 40),
        warning: Color::Rgb(125, 90, 20),
        shadow: Color::Rgb(180, 180, 175),
    };
}

static ACTIVE_PALETTE: RwLock<Palette> = RwLock::new(Palette::MONOCHROME);

#[derive(Debug, Clone, Copy)]
pub struct Theme;

impl Theme {
    /// Applies a user-facing mode and returns whether the visible palette changed.
    pub fn apply(choice: ThemeChoice) -> bool {
        let system = if choice == ThemeChoice::Adaptive {
            detect_system_theme()
        } else {
            None
        };
        let palette = resolve_palette(choice, system);
        let mut active = ACTIVE_PALETTE
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let changed = *active != palette;
        *active = palette;
        changed
    }

    pub fn palette() -> Palette {
        *ACTIVE_PALETTE
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn base() -> Style {
        let palette = Self::palette();
        Style::default().bg(palette.background).fg(palette.text)
    }

    pub fn panel() -> Style {
        let palette = Self::palette();
        Style::default().bg(palette.panel).fg(palette.text)
    }

    pub fn muted() -> Style {
        Style::default().fg(Self::palette().muted)
    }

    pub fn shadow() -> Style {
        Style::default().fg(Self::palette().shadow)
    }

    pub fn border() -> Style {
        Style::default().fg(Self::palette().border)
    }

    pub fn selected() -> Style {
        let palette = Self::palette();
        Style::default()
            .bg(palette.selected_background)
            .fg(palette.selected_text)
            .add_modifier(Modifier::BOLD)
    }

    pub fn title() -> Style {
        Style::default()
            .fg(Self::palette().text)
            .add_modifier(Modifier::BOLD)
    }

    pub fn error() -> Style {
        Style::default().fg(Self::palette().error)
    }

    pub fn warning() -> Style {
        Style::default().fg(Self::palette().warning)
    }
}

fn resolve_palette(choice: ThemeChoice, system: Option<SystemTheme>) -> Palette {
    match choice {
        ThemeChoice::Monochrome => Palette::MONOCHROME,
        ThemeChoice::Light => Palette::LIGHT,
        ThemeChoice::Adaptive => match system {
            Some(SystemTheme::Light) => Palette::LIGHT,
            Some(SystemTheme::Dark) | None => Palette::MONOCHROME,
        },
    }
}

/// Reads the freedesktop color-scheme through XDG Desktop Portal. This works
/// across GTK, Qt and many Wayland window managers, including Hyprland setups
/// with a running portal backend. Other commands are read-only fallbacks.
pub fn detect_system_theme() -> Option<SystemTheme> {
    if let Ok(override_theme) = std::env::var("RAVEN_SYSTEM_THEME") {
        match override_theme.trim().to_ascii_lowercase().as_str() {
            "dark" => return Some(SystemTheme::Dark),
            "light" => return Some(SystemTheme::Light),
            _ => {}
        }
    }

    if let Some(theme) = command_output(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.ReadOne",
            "org.freedesktop.appearance",
            "color-scheme",
        ],
    )
    .as_deref()
    .and_then(parse_portal_theme)
    {
        return Some(theme);
    }
    if let Some(theme) = command_output(
        "busctl",
        &[
            "--user",
            "call",
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
            "ReadOne",
            "ss",
            "org.freedesktop.appearance",
            "color-scheme",
        ],
    )
    .as_deref()
    .and_then(parse_portal_theme)
    {
        return Some(theme);
    }
    if let Some(theme) = command_output(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "color-scheme"],
    )
    .as_deref()
    .and_then(parse_desktop_theme)
    {
        return Some(theme);
    }
    std::env::var("GTK_THEME")
        .ok()
        .as_deref()
        .and_then(parse_desktop_theme)
}

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn parse_portal_theme(output: &str) -> Option<SystemTheme> {
    // Portal values: 0 = no preference, 1 = dark, 2 = light.
    let value = output
        .split(|character: char| !(character.is_ascii_digit()))
        .rfind(|part| !part.is_empty())?;
    match value {
        "1" => Some(SystemTheme::Dark),
        "2" => Some(SystemTheme::Light),
        _ => None,
    }
}

fn parse_desktop_theme(output: &str) -> Option<SystemTheme> {
    let value = output.to_ascii_lowercase();
    if value.contains("prefer-light") || value.contains("light") {
        Some(SystemTheme::Light)
    } else if value.contains("dark") {
        Some(SystemTheme::Dark)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monochrome_palette_remains_the_signature_theme() {
        assert_eq!(Palette::MONOCHROME.background, Color::Rgb(8, 8, 8));
        assert_eq!(Palette::MONOCHROME.text, Color::White);
        assert_eq!(
            Palette::MONOCHROME.selected_background,
            Color::Rgb(48, 48, 48)
        );
    }

    #[test]
    fn adaptive_resolution_supports_light_dark_and_fallback() {
        assert_eq!(
            resolve_palette(ThemeChoice::Adaptive, Some(SystemTheme::Light)),
            Palette::LIGHT
        );
        assert_eq!(
            resolve_palette(ThemeChoice::Adaptive, Some(SystemTheme::Dark)),
            Palette::MONOCHROME
        );
        assert_eq!(
            resolve_palette(ThemeChoice::Adaptive, None),
            Palette::MONOCHROME
        );
        assert_eq!(resolve_palette(ThemeChoice::Light, None), Palette::LIGHT);
    }

    #[test]
    fn portal_and_desktop_values_are_parsed() {
        assert_eq!(parse_portal_theme("(uint32 1,)"), Some(SystemTheme::Dark));
        assert_eq!(parse_portal_theme("v u 2"), Some(SystemTheme::Light));
        assert_eq!(parse_portal_theme("(uint32 0,)"), None);
        assert_eq!(
            parse_desktop_theme("'prefer-dark'"),
            Some(SystemTheme::Dark)
        );
        assert_eq!(parse_desktop_theme("BreezeLight"), Some(SystemTheme::Light));
        assert_eq!(parse_desktop_theme("default"), None);
    }
}
