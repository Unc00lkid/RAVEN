use crate::app::{App, SearchMode};
use crate::package::models::PackageSource;
use crate::ui::components::panel;
use crate::ui::layout::vertical_content;
use crate::ui::theme::Theme;
use crate::ui::{ClickAction, HitArea};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, area: Rect, app: &App, hits: &mut Vec<HitArea>) {
    let title = match app.search_mode {
        SearchMode::Install => "search.title.install",
        SearchMode::Search => "search.title.search",
    };
    let sections = Layout::vertical([Constraint::Length(3), Constraint::Min(4)]).split(area);
    let prompt = Paragraph::new(Line::from(vec![
        Span::styled(
            format!("{} › ", app.i18n.text("search.prompt")),
            Theme::title(),
        ),
        Span::raw(&app.query),
        Span::styled("█", Theme::muted()),
    ]))
    .block(panel(app.i18n.text(title)));
    frame.render_widget(prompt, sections[0]);
    let columns = if app.search_mode == SearchMode::Install {
        Layout::horizontal([Constraint::Percentage(72), Constraint::Percentage(28)])
            .split(sections[1])
    } else {
        Layout::horizontal([Constraint::Percentage(100)]).split(sections[1])
    };
    let result_title = if app.search_loading {
        app.i18n.text("search.loading").to_owned()
    } else {
        format!(
            "{} · {}",
            app.i18n.text("search.results"),
            app.i18n.text(app.source.localization_key())
        )
    };
    let block = panel(&result_title);
    let inner = block.inner(columns[0]);
    frame.render_widget(block, columns[0]);
    if app.query.trim().is_empty() {
        frame.render_widget(
            Paragraph::new(app.i18n.text("search.no_query"))
                .style(Theme::muted())
                .wrap(Wrap { trim: true }),
            vertical_content(inner, 2),
        );
    } else if app.results.is_empty() && !app.search_loading {
        frame.render_widget(
            Paragraph::new(app.i18n.text("search.empty"))
                .style(Theme::muted())
                .wrap(Wrap { trim: true }),
            vertical_content(inner, 2),
        );
    } else {
        let page_size = app.config.results_per_page.max(1);
        let page = app.result_index / page_size;
        let start = page * page_size;
        let visible_height = (inner.height as usize / 2).max(1);
        let items = app
            .results
            .iter()
            .enumerate()
            .skip(start)
            .take(page_size.min(visible_height.max(page_size)))
            .map(|(index, package)| {
                let selected = app
                    .selected
                    .iter()
                    .any(|selected| selected.selection_key() == package.selection_key());
                let marker = if selected { "◆" } else { " " };
                let description = if package.description.is_empty() {
                    app.i18n.text("details.na")
                } else {
                    &package.description
                };
                let heading = Line::from(vec![
                    Span::raw(format!("{marker} {} ", package.name)),
                    Span::styled(&package.version, Theme::muted()),
                    Span::raw("  "),
                    Span::styled(
                        app.i18n.text(package.source.localization_key()),
                        Theme::muted(),
                    ),
                ]);
                ListItem::new(vec![heading, Line::styled(description, Theme::muted())]).style(
                    if index == app.result_index {
                        Theme::selected()
                    } else {
                        Theme::panel()
                    },
                )
            })
            .collect::<Vec<_>>();
        frame.render_widget(List::new(items), inner);
        for (row, (index, _)) in app
            .results
            .iter()
            .enumerate()
            .skip(start)
            .take(page_size)
            .enumerate()
        {
            let y = inner.y + (row * 2) as u16;
            if y + 1 < inner.y + inner.height {
                hits.push(HitArea {
                    area: Rect::new(inner.x, y, inner.width, 2),
                    action: ClickAction::Result(index),
                });
            }
        }
    }
    if app.search_mode == SearchMode::Install {
        let selected_block = panel(app.i18n.text("search.selected"));
        let selected_inner = selected_block.inner(columns[1]);
        frame.render_widget(selected_block, columns[1]);
        if app.selected.is_empty() {
            frame.render_widget(
                Paragraph::new(app.i18n.text("search.none_selected")).style(Theme::muted()),
                vertical_content(selected_inner, 1),
            );
        } else {
            let selected_start = app
                .selected_index
                .saturating_sub(selected_inner.height.saturating_sub(1) as usize);
            let items = app
                .selected
                .iter()
                .enumerate()
                .skip(selected_start)
                .take(selected_inner.height as usize)
                .map(|(index, package)| {
                    ListItem::new(format!(
                        "{} [{}]",
                        package.name,
                        source_short(package.source)
                    ))
                    .style(if index == app.selected_index {
                        Theme::selected()
                    } else {
                        Theme::panel()
                    })
                })
                .collect::<Vec<_>>();
            frame.render_widget(List::new(items), selected_inner);
            for (row, (index, _)) in app
                .selected
                .iter()
                .enumerate()
                .skip(selected_start)
                .take(selected_inner.height as usize)
                .enumerate()
            {
                hits.push(HitArea {
                    area: Rect::new(
                        selected_inner.x,
                        selected_inner.y + row as u16,
                        selected_inner.width,
                        1,
                    ),
                    action: ClickAction::Selected(index),
                });
            }
        }
    }
}

fn source_short(source: PackageSource) -> &'static str {
    match source {
        PackageSource::Official => "pacman",
        PackageSource::Aur => "aur",
        PackageSource::Flatpak => "flatpak",
        PackageSource::Local => "local",
    }
}
