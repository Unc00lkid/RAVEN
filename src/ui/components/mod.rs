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
    frame.render_widget(Paragraph::new(lines).style(Theme::base()), area);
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
