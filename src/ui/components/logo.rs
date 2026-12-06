use crate::app::App;
use crate::ui::theme::Theme;
use ratatui::layout::{Alignment, Rect};
use ratatui::text::{Line, Text};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

pub const LOGO: &str = include_str!("../../../assets/raven_logo.txt");
pub const FULL_HEIGHT: u16 = 12;

pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let compact = area.height <= 2
        || LOGO.lines().map(UnicodeWidthStr::width).max().unwrap_or(0) > area.width as usize;
    if compact {
        let text = Text::from(vec![
            Line::styled(app.i18n.text("app.compact_logo"), Theme::title()),
            Line::styled(app.i18n.text("app.subtitle"), Theme::muted()),
        ]);
        frame.render_widget(
            Paragraph::new(text)
                .alignment(Alignment::Center)
                .style(Theme::base()),
            area,
        );
    } else {
        let shadow = LOGO
            .lines()
            .map(|line| Line::styled(line.to_owned(), Theme::shadow()))
            .collect::<Vec<_>>();
        let shadow_area = Rect::new(
            area.x.saturating_add(1),
            area.y.saturating_add(1),
            area.width.saturating_sub(1),
            area.height.saturating_sub(1),
        );
        frame.render_widget(
            Paragraph::new(shadow)
                .alignment(Alignment::Center)
                .style(Theme::base()),
            shadow_area,
        );
        let mut lines = LOGO
            .lines()
            .map(|line| Line::styled(line.to_owned(), Theme::title()))
            .collect::<Vec<_>>();
        lines.push(Line::raw(""));
        lines.push(Line::styled(app.i18n.text("app.subtitle"), Theme::muted()));
        frame.render_widget(
            Paragraph::new(lines)
                .alignment(Alignment::Center)
                .style(Theme::base()),
            area,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_logo_is_rectangular_ascii_art() {
        let widths = LOGO.lines().map(UnicodeWidthStr::width).collect::<Vec<_>>();
        assert_eq!(widths.len(), 9);
        assert!(widths.iter().all(|width| *width == widths[0]));
        assert!(LOGO.is_ascii());
        assert!(LOGO.contains('#'));
    }
}
