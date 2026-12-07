use crate::app::{App, ConfirmKind};
use crate::package::models::{format_size, PackageSource};
use crate::ui::components::{button, panel};
use crate::ui::layout::{centered, vertical_content, wrapped_height};
use crate::ui::theme::Theme;
use crate::ui::{ClickAction, HitArea};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

pub fn draw_sources(frame: &mut Frame, area: Rect, app: &App, hits: &mut Vec<HitArea>) {
    let area = centered(68, 14, area);
    let block = panel(app.i18n.text("source.choose"));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let rows = Layout::vertical([Constraint::Length(3); 4]).split(inner);
    let hints = [
        "source.official_hint",
        "source.aur_hint",
        "source.flatpak_hint",
        "source.local_hint",
    ];
    for (index, source) in PackageSource::ALL.iter().enumerate() {
        let text = vec![
            Line::styled(
                format!("› {}", app.i18n.text(source.localization_key())),
                if index == app.source_index {
                    Theme::title()
                } else {
                    Theme::muted()
                },
            ),
            Line::styled(app.i18n.text(hints[index]), Theme::muted()),
        ];
        frame.render_widget(
            Paragraph::new(text).style(if index == app.source_index {
                Theme::selected()
            } else {
                Theme::panel()
            }),
            rows[index],
        );
        hits.push(HitArea {
            area: rows[index],
            action: ClickAction::Source(index),
        });
    }
}

pub fn draw_confirmation(frame: &mut Frame, area: Rect, app: &App, hits: &mut Vec<HitArea>) {
    let title = match app.confirm_kind {
        ConfirmKind::Install => "confirm.install_title",
        ConfirmKind::Remove => "confirm.remove_title",
        ConfirmKind::Update => "confirm.update_title",
        ConfirmKind::CleanCache => "cache.clean_confirm",
    };
    let sections = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(6),
        Constraint::Length(3),
    ])
    .split(area);
    let question = Paragraph::new(vec![
        Line::styled(app.confirmation_question(), Theme::title()),
        Line::styled(app.i18n.text("confirm.answer_hint"), Theme::muted()),
    ])
    .alignment(ratatui::layout::Alignment::Center);
    frame.render_widget(question, vertical_content(sections[0], 2));
    let columns = Layout::horizontal([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(sections[1]);
    let left_title = format!(
        "{} · {}",
        app.i18n.text(title),
        app.i18n.text("confirm.packages")
    );
    let left_block = panel(&left_title);
    let left_inner = left_block.inner(columns[0]);
    frame.render_widget(left_block, columns[0]);
    let mut lines = Vec::new();
    let mut package_rows = Vec::new();
    match app.confirm_kind {
        ConfirmKind::Update => {
            for (index, update) in app.updates.iter().enumerate() {
                lines.push(
                    Line::from(format!(
                        "{} {} → {} [{}]",
                        update.name,
                        update.current_version,
                        update.new_version,
                        app.i18n.text(update.source.localization_key())
                    ))
                    .style(if index == app.update_index {
                        Theme::selected()
                    } else {
                        Theme::panel()
                    }),
                );
            }
            lines.push(Line::raw(""));
            lines.push(Line::styled(
                app.i18n.text("confirm.update_warning"),
                Theme::warning(),
            ));
        }
        ConfirmKind::CleanCache => {
            lines.push(Line::styled(
                app.i18n.text("cache.explanation"),
                Theme::warning(),
            ));
        }
        ConfirmKind::Install | ConfirmKind::Remove => {
            for (index, package) in app.selected.iter().enumerate() {
                let size = format_size(package.download_size)
                    .unwrap_or_else(|| app.i18n.text("details.na").to_owned());
                let package_row = lines.len();
                lines.push(
                    Line::from(vec![
                        Span::raw(format!("{} ", package.name)),
                        Span::styled(&package.version, Theme::muted()),
                    ])
                    .style(if index == app.selected_index {
                        Theme::selected()
                    } else {
                        Theme::panel()
                    }),
                );
                package_rows.push((index, package_row));
                lines.push(Line::styled(
                    format!(
                        "{} · {} · {}",
                        app.i18n.text(package.source.localization_key()),
                        app.i18n.text("details.download"),
                        size
                    ),
                    Theme::muted(),
                ));
                if !package.dependencies.is_empty() {
                    lines.push(Line::styled(
                        format!(
                            "{}: {}",
                            app.i18n.text("details.dependencies"),
                            package.dependencies.join(", ")
                        ),
                        Theme::muted(),
                    ));
                }
            }
            let warning = match app.confirm_kind {
                ConfirmKind::Install
                    if app
                        .selected
                        .iter()
                        .any(|package| package.source == PackageSource::Aur) =>
                {
                    "confirm.aur_warning"
                }
                ConfirmKind::Remove => "confirm.remove_warning",
                _ => "confirm.warning",
            };
            lines.push(Line::raw(""));
            lines.push(Line::styled(app.i18n.text(warning), Theme::warning()));
            if app.confirm_kind == ConfirmKind::Remove {
                lines.push(Line::styled(
                    app.i18n.text(if app.remove_dependencies {
                        "confirm.with_dependencies"
                    } else {
                        "confirm.normal_removal"
                    }),
                    Theme::muted(),
                ));
            }
        }
    }
    let selection_scroll = match app.confirm_kind {
        ConfirmKind::Update => app.update_index.saturating_sub(2) as u16,
        ConfirmKind::Install | ConfirmKind::Remove => {
            app.selected_index.saturating_sub(2) as u16 * 2
        }
        ConfirmKind::CleanCache => 0,
    };
    let selection_height = wrapped_height(&lines, left_inner.width);
    let selection_area = if selection_scroll == 0 && selection_height < left_inner.height {
        vertical_content(left_inner, selection_height)
    } else {
        left_inner
    };
    for (index, row) in package_rows {
        if row >= selection_scroll as usize
            && row < selection_scroll as usize + selection_area.height as usize
        {
            hits.push(HitArea {
                area: Rect::new(
                    selection_area.x,
                    selection_area.y + (row - selection_scroll as usize) as u16,
                    selection_area.width,
                    1,
                ),
                action: ClickAction::Selected(index),
            });
        }
    }
    frame.render_widget(
        Paragraph::new(lines)
            .scroll((selection_scroll, 0))
            .wrap(Wrap { trim: false }),
        selection_area,
    );
    let preview_block = panel(app.i18n.text("confirm.preview"));
    let preview_inner = preview_block.inner(columns[1]);
    frame.render_widget(preview_block, columns[1]);
    let preview = if app.preview.is_empty() {
        match app.confirm_kind {
            ConfirmKind::Update => app.i18n.text("confirm.update_warning"),
            ConfirmKind::CleanCache => app.i18n.text("cache.clean_confirm"),
            _ => app.i18n.text("confirm.preview_unavailable"),
        }
    } else {
        &app.preview
    };
    let preview_lines = preview
        .lines()
        .map(|line| Line::styled(line.to_owned(), Theme::muted()))
        .collect::<Vec<_>>();
    let preview_height = wrapped_height(&preview_lines, preview_inner.width);
    let preview_area = if app.preview_scroll == 0 && preview_height < preview_inner.height {
        vertical_content(preview_inner, preview_height)
    } else {
        preview_inner
    };
    frame.render_widget(
        Paragraph::new(preview_lines)
            .scroll((app.preview_scroll, 0))
            .wrap(Wrap { trim: false })
            .style(Theme::muted()),
        preview_area,
    );
    let buttons = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(sections[2]);
    button(
        frame,
        buttons[0],
        app.i18n.text("action.confirm"),
        true,
        ClickAction::Confirm,
        hits,
    );
    button(
        frame,
        buttons[1],
        app.i18n.text("action.back"),
        false,
        ClickAction::Back,
        hits,
    );
}

pub fn draw_local(frame: &mut Frame, area: Rect, app: &App, hits: &mut Vec<HitArea>) {
    let sections = Layout::vertical([Constraint::Length(3), Constraint::Min(4)]).split(area);
    let path = if app.editing_package_path {
        std::borrow::Cow::Borrowed(app.package_path_input.as_str())
    } else {
        app.file_directory.to_string_lossy()
    };
    let input_title = if app.editing_package_path {
        "file.manual"
    } else {
        "file.path"
    };
    frame.render_widget(
        Paragraph::new(format!(
            "{path}{}",
            if app.editing_package_path { "█" } else { "" }
        ))
        .block(panel(app.i18n.text(input_title))),
        sections[0],
    );
    let block = panel(app.i18n.text("file.title"));
    let inner = block.inner(sections[1]);
    frame.render_widget(block, sections[1]);
    if app.file_entries.is_empty() {
        frame.render_widget(
            Paragraph::new(app.i18n.text("file.empty")).style(Theme::muted()),
            vertical_content(inner, 1),
        );
        return;
    }
    let start = app
        .file_index
        .saturating_sub(inner.height.saturating_sub(1) as usize);
    let items = app
        .file_entries
        .iter()
        .enumerate()
        .skip(start)
        .take(inner.height as usize)
        .map(|(index, entry)| {
            let name = if entry.is_directory {
                format!("▸ {}/", entry.name)
            } else {
                format!("  {}", entry.name)
            };
            ListItem::new(name).style(if index == app.file_index {
                Theme::selected()
            } else {
                Theme::panel()
            })
        })
        .collect::<Vec<_>>();
    frame.render_widget(List::new(items), inner);
    for (row, (index, _)) in app
        .file_entries
        .iter()
        .enumerate()
        .skip(start)
        .take(inner.height as usize)
        .enumerate()
    {
        hits.push(HitArea {
            area: Rect::new(inner.x, inner.y + row as u16, inner.width, 1),
            action: ClickAction::File(index),
        });
    }
}
