use crate::app::{App, InstalledSort, Screen};
use crate::package::models::format_size;
use crate::ui::components::panel;
use crate::ui::layout::vertical_content;
use crate::ui::theme::Theme;
use crate::ui::{ClickAction, HitArea};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, Paragraph};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, area: Rect, app: &App, hits: &mut Vec<HitArea>) {
    let title = if app.screen == Screen::Remove {
        "search.remove_mode"
    } else {
        "installed.title"
    };
    let sections = Layout::vertical([Constraint::Length(3), Constraint::Min(3)]).split(area);
    let sort_key = match app.installed_sort {
        InstalledSort::Name => "installed.sort_name",
        InstalledSort::Source => "installed.sort_source",
        InstalledSort::Size => "installed.sort_size",
    };
    let mode = if app.screen == Screen::Remove {
        app.i18n.text(if app.remove_dependencies {
            "confirm.with_dependencies"
        } else {
            "confirm.normal_removal"
        })
    } else {
        app.i18n.text(sort_key)
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                format!("{} › ", app.i18n.text("search.prompt")),
                Theme::title(),
            ),
            Span::raw(&app.query),
            Span::styled("█", Theme::muted()),
        ]))
        .block(panel(&format!("{} · {}", app.i18n.text(title), mode))),
        sections[0],
    );
    let visible = app.visible_installed();
    let block = panel(app.i18n.text("search.results"));
    let inner = block.inner(sections[1]);
    frame.render_widget(block, sections[1]);
    if visible.is_empty() {
        frame.render_widget(
            Paragraph::new(app.i18n.text("installed.empty")).style(Theme::muted()),
            vertical_content(inner, 1),
        );
        return;
    }
    let rows = (inner.height as usize / 2).max(1);
    let start = app.installed_index.saturating_sub(rows - 1);
    let items = visible
        .iter()
        .enumerate()
        .skip(start)
        .take(rows)
        .map(|(index, package)| {
            let selected = app
                .selected
                .iter()
                .any(|selected| selected.selection_key() == package.selection_key());
            let size = format_size(package.installed_size)
                .unwrap_or_else(|| app.i18n.text("details.na").to_owned());
            let heading = Line::from(vec![
                Span::raw(format!(
                    "{} {} ",
                    if selected { "◆" } else { " " },
                    package.name
                )),
                Span::styled(&package.version, Theme::muted()),
                Span::raw(format!("  [{size}]")),
            ]);
            let source = app.i18n.text(package.source.localization_key());
            ListItem::new(vec![heading, Line::styled(source, Theme::muted())]).style(
                if index == app.installed_index {
                    Theme::selected()
                } else {
                    Theme::panel()
                },
            )
        })
        .collect::<Vec<_>>();
    frame.render_widget(List::new(items), inner);
    for (row, (index, _)) in visible
        .iter()
        .enumerate()
        .skip(start)
        .take(rows)
        .enumerate()
    {
        hits.push(HitArea {
            area: Rect::new(inner.x, inner.y + (row * 2) as u16, inner.width, 2),
            action: ClickAction::Installed(index),
        });
    }
}
