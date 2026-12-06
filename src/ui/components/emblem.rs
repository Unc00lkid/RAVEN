use crate::ui::theme::Theme;
use ratatui::layout::{Alignment, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
#[cfg(test)]
use unicode_width::UnicodeWidthStr;

pub const EMBLEM: &str = include_str!("../../../assets/raven_emblem.txt");
pub const EMBLEM_HEIGHT: u16 = 18;
pub const EMBLEM_WIDTH: u16 = 40;

/// Draws the user's dagger-and-snake emblem as monochrome terminal pixels.
/// `##` is the primary silhouette and `++` is the lighter anti-aliased edge.
pub fn draw(frame: &mut Frame, area: Rect) {
    let lines = EMBLEM.lines().map(styled_line).collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .style(Theme::base()),
        area,
    );
}

fn styled_line(line: &str) -> Line<'static> {
    line.chars()
        .map(|character| {
            let style = match character {
                '#' => Theme::title(),
                '+' => Theme::muted(),
                _ => Theme::base(),
            };
            Span::styled(character.to_string(), style)
        })
        .collect::<Vec<_>>()
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emblem_is_compact_ascii_art() {
        assert_eq!(EMBLEM.lines().count(), EMBLEM_HEIGHT as usize);
        assert!(EMBLEM.is_ascii());
        assert!(EMBLEM.contains("##"));
        assert!(EMBLEM
            .lines()
            .all(|line| UnicodeWidthStr::width(line) <= EMBLEM_WIDTH as usize));
    }
}
