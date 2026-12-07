use crate::app::App;
use crate::ui::components::{button, panel};
use crate::ui::layout::vertical_content;
use crate::ui::theme::Theme;
use crate::ui::{ClickAction, HitArea};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::{List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, area: Rect, app: &App, hits: &mut Vec<HitArea>) {
    let title = if app.updates_loading {
        app.i18n.text("update.checking").to_owned()
    } else {
        app.i18n.replace(
            "update.available",
            &[("count", &app.updates.len().to_string())],
        )
    };
    let sections = Layout::vertical([Constraint::Min(4), Constraint::Length(3)]).split(area);
    let block = panel(&title);
    let inner = block.inner(sections[0]);
    frame.render_widget(block, sections[0]);
    if app.updates_loading {
        frame.render_widget(
            Paragraph::new(app.i18n.text("update.checking")).style(Theme::muted()),
            vertical_content(inner, 1),
        );
    } else if app.updates.is_empty() {
        frame.render_widget(
            Paragraph::new(app.i18n.text("update.none")).style(Theme::muted()),
            vertical_content(inner, 1),
        );
    } else {
        let rows = (inner.height as usize / 2).max(1);
        let start = app.update_index.saturating_sub(rows - 1);
        let items = app
            .updates
            .iter()
            .enumerate()
            .skip(start)
            .take(rows)
            .map(|(index, update)| {
                ListItem::new(vec![
                    Line::raw(format!(
                        "{}  {} → {}",
                        update.name, update.current_version, update.new_version
                    )),
                    Line::styled(
                        app.i18n.text(update.source.localization_key()),
                        Theme::muted(),
                    ),
                ])
                .style(if index == app.update_index {
                    Theme::selected()
                } else {
                    Theme::panel()
                })
            })
            .collect::<Vec<_>>();
        frame.render_widget(List::new(items), inner);
    }
    frame.render_widget(
        Paragraph::new(app.i18n.text("confirm.update_warning"))
            .style(Theme::warning())
            .wrap(Wrap { trim: true }),
        Rect::new(
            sections[1].x,
            sections[1].y,
            sections[1].width.saturating_mul(2).min(area.width),
            3,
        ),
    );
    let button_area = Rect::new(
        sections[1].x + sections[1].width.saturating_sub(22),
        sections[1].y,
        22.min(sections[1].width),
        3,
    );
    button(
        frame,
        button_area,
        app.i18n.text("action.confirm"),
        !app.updates.is_empty(),
        ClickAction::Update,
        hits,
    );
}
