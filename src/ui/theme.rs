use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy)]
pub struct Theme;

impl Theme {
    pub const BACKGROUND: Color = Color::Rgb(8, 8, 8);
    pub const PANEL: Color = Color::Rgb(15, 15, 15);
    pub const TEXT: Color = Color::White;
    pub const MUTED: Color = Color::Rgb(160, 160, 160);
    pub const BORDER: Color = Color::Rgb(75, 75, 75);
    pub const ERROR: Color = Color::Rgb(220, 110, 110);
    pub const WARNING: Color = Color::Rgb(210, 190, 130);

    pub fn base() -> Style {
        Style::default().bg(Self::BACKGROUND).fg(Self::TEXT)
    }

    pub fn panel() -> Style {
        Style::default().bg(Self::PANEL).fg(Self::TEXT)
    }

    pub fn muted() -> Style {
        Style::default().fg(Self::MUTED)
    }

    pub fn shadow() -> Style {
        Style::default().fg(Color::Rgb(70, 70, 70))
    }

    pub fn border() -> Style {
        Style::default().fg(Self::BORDER)
    }

    pub fn selected() -> Style {
        Style::default()
            .bg(Color::Rgb(48, 48, 48))
            .fg(Color::White)
            .add_modifier(Modifier::BOLD)
    }

    pub fn title() -> Style {
        Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD)
    }

    pub fn error() -> Style {
        Style::default().fg(Self::ERROR)
    }

    pub fn warning() -> Style {
        Style::default().fg(Self::WARNING)
    }
}
