pub mod emblem;
pub mod logo;

use crate::app::App;
use crate::ui::theme::Theme;
use crate::ui::ClickAction;
use ratatui::layout::{Alignment, Rect};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

pub fn footer(frame: &mut Frame, area: Rect, app: &App) {
    let key = match app.screen {
        crate::app::Screen::Search => "footer.search",
        crate::app::Screen::Confirmation => "footer.confirm",
        crate::app::Screen::Settings => "footer.settings",
        crate::app::Screen::Progress => "footer.progress",
        _ => "footer.main",
    };
    let status = app
        .message
        .as_deref()
        .unwrap_or(app.i18n.text("status.ready"));
    let lines = vec![
        ratatui::text::Line::styled(app.i18n.text(key), Theme::muted()),
        ratatui::text::Line::styled(
            status,
            if app.message.as_deref().is_some_and(|message| {
                message.contains(app.i18n.text("status.error"))
                    || message.contains(app.i18n.text("error.operation"))
            }) {
                Theme::error()
            } else {
                Theme::muted()
            },
        ),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .style(Theme::base()),
        area,
    );
}

pub fn button(
    frame: &mut Frame,
    area: Rect,
    label: &str,
    selected: bool,
    action: ClickAction,
    hits: &mut Vec<crate::ui::HitArea>,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(if selected {
            Theme::title()
        } else {
            Theme::border()
        })
        .style(if selected {
            Theme::selected()
        } else {
            Theme::panel()
        });
    frame.render_widget(
        Paragraph::new(label)
            .alignment(Alignment::Center)
            .block(block),
        area,
    );
    hits.push(crate::ui::HitArea { area, action });
}

pub fn panel(title: &str) -> Block<'_> {
    Block::default()
        .title(title)
        .title_style(Theme::title())
        .borders(Borders::ALL)
        .border_style(Theme::border())
        .style(Theme::panel())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::config::{Config, Language};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    use unicode_width::UnicodeWidthStr;

    #[test]
    fn footer_lines_are_centered_and_long_text_does_not_hide_status() {
        for language in [Language::English, Language::Russian] {
            let app = App::new(Config {
                language,
                ..Config::default()
            })
            .unwrap();
            let navigation = app.i18n.text("footer.main");
            let status = app.i18n.text("status.ready");
            let backend = TestBackend::new(100, 2);
            let mut terminal = Terminal::new(backend).unwrap();
            terminal
                .draw(|frame| footer(frame, frame.area(), &app))
                .unwrap();
            let buffer = terminal.backend().buffer();
            for (y, text) in [navigation, status].iter().enumerate() {
                let expected_start = (100 - UnicodeWidthStr::width(*text) as u16) / 2;
                let row = (0..100)
                    .map(|x| buffer.cell((x, y as u16)).unwrap().symbol())
                    .collect::<String>();
                let byte_start = row.find(text).unwrap();
                let actual_start = UnicodeWidthStr::width(&row[..byte_start]) as u16;
                // Odd terminal/text widths have two equally valid central cells.
                assert!(actual_start.abs_diff(expected_start) <= 1);
            }

            let backend = TestBackend::new(24, 2);
            let mut terminal = Terminal::new(backend).unwrap();
            terminal
                .draw(|frame| footer(frame, frame.area(), &app))
                .unwrap();
            let buffer = terminal.backend().buffer();
            let expected_start = (24 - UnicodeWidthStr::width(status) as u16) / 2;
            let row = (0..24)
                .map(|x| buffer.cell((x, 1)).unwrap().symbol())
                .collect::<String>();
            let byte_start = row.find(status).unwrap();
            let actual_start = UnicodeWidthStr::width(&row[..byte_start]) as u16;
            assert!(actual_start.abs_diff(expected_start) <= 1);
        }
    }
}
