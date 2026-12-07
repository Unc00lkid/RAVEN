use crate::app::{App, DependencyKind};
use crate::ui::components::{button, emblem, panel};
use crate::ui::layout::{centered, vertical_content, wrapped_height};
use crate::ui::theme::Theme;
use crate::ui::{ClickAction, HitArea};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::text::{Line, Text};
use ratatui::widgets::{Clear, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;

const MENU_KEYS: [&str; 7] = [
    "menu.install",
    "menu.remove",
    "menu.update",
    "menu.search",
    "menu.installed",
    "menu.settings",
    "menu.exit",
];

pub fn draw(frame: &mut Frame, area: Rect, app: &App, hits: &mut Vec<HitArea>) {
    let columns =
        Layout::horizontal([Constraint::Percentage(52), Constraint::Percentage(48)]).split(area);
    let menu_area = centered(columns[0].width.saturating_sub(4).min(54), 18, columns[0]);
    let block = panel(app.i18n.text("menu.choose"));
    let inner = block.inner(menu_area);
    frame.render_widget(block, menu_area);
    let menu_content = vertical_content(inner, 14);
    let rows = Layout::vertical([Constraint::Length(2); 7]).split(menu_content);
    for (index, key) in MENU_KEYS.iter().enumerate() {
        let marker = if index == app.main_index { "›" } else { " " };
        let item = ListItem::new(Line::from(format!(
            "{marker} {}. {}",
            index + 1,
            app.i18n.text(key)
        )))
        .style(if index == app.main_index {
            Theme::selected()
        } else {
            Theme::panel()
        });
        frame.render_widget(List::new([item]), rows[index]);
        hits.push(HitArea {
            area: rows[index],
            action: ClickAction::Main(index),
        });
    }
    let show_emblem = columns[1].width >= emblem::EMBLEM_WIDTH + 2
        && columns[1].height >= emblem::EMBLEM_HEIGHT + 3;
    let history_area = if show_emblem {
        let sections = Layout::vertical([
            Constraint::Length(emblem::EMBLEM_HEIGHT),
            Constraint::Min(3),
        ])
        .split(columns[1]);
        emblem::draw(frame, sections[0]);
        sections[1]
    } else {
        columns[1]
    };
    let history_block = panel(app.i18n.text("history.title"));
    let history_inner = history_block.inner(history_area);
    frame.render_widget(history_block, history_area);
    let history = if app.history.is_empty() {
        vec![Line::styled(app.i18n.text("history.empty"), Theme::muted())]
    } else {
        app.history
            .iter()
            .rev()
            .take(history_inner.height as usize)
            .map(|entry| {
                Line::from(vec![
                    ratatui::text::Span::raw(app.history_name(entry.kind)),
                    ratatui::text::Span::raw(" — "),
                    ratatui::text::Span::styled(
                        app.i18n.text(if entry.success {
                            "history.success"
                        } else {
                            "history.failure"
                        }),
                        if entry.success {
                            Theme::muted()
                        } else {
                            Theme::error()
                        },
                    ),
                ])
            })
            .collect()
    };
    let history_height = wrapped_height(&history, history_inner.width);
    let history_area = if history_height < history_inner.height {
        vertical_content(history_inner, history_height)
    } else {
        history_inner
    };
    frame.render_widget(Paragraph::new(history), history_area);
}

pub fn draw_help(frame: &mut Frame, area: Rect, app: &App) {
    let area = centered(86, 13, area);
    frame.render_widget(Clear, area);
    let text = Text::from(vec![
        Line::raw(""),
        Line::raw(app.i18n.text("help.navigation")),
        Line::raw(""),
        Line::raw(app.i18n.text("help.selection")),
        Line::raw(app.i18n.text("help.global")),
        Line::raw(app.i18n.text("help.search")),
        Line::raw(app.i18n.text("help.local")),
        Line::raw(""),
        Line::styled(app.i18n.text("help.close"), Theme::muted()),
    ]);
    frame.render_widget(
        Paragraph::new(text)
            .block(panel(app.i18n.text("help.title")))
            .alignment(Alignment::Left)
            .wrap(Wrap { trim: true }),
        area,
    );
}

pub fn draw_dependency(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    kind: DependencyKind,
    hits: &mut Vec<HitArea>,
) {
    let area = centered(88, 15, area);
    frame.render_widget(Clear, area);
    let block = panel(app.i18n.text("dependency.title"));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let sections = Layout::vertical([Constraint::Min(5), Constraint::Length(3)]).split(inner);
    let (question, explanation) = match kind {
        DependencyKind::Yay => ("dependency.yay", "dependency.yay_explanation"),
        DependencyKind::Flatpak => ("dependency.flatpak", "confirm.warning"),
        DependencyKind::Flathub => ("dependency.flathub", "confirm.warning"),
    };
    frame.render_widget(
        Paragraph::new(format!(
            "{}\n\n{}",
            app.i18n.text(question),
            app.i18n.text(explanation)
        ))
        .wrap(Wrap { trim: true })
        .style(Theme::panel()),
        sections[0],
    );
    let buttons = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(sections[1]);
    let install_key = match kind {
        DependencyKind::Yay => "action.install_yay",
        DependencyKind::Flatpak => "action.install_flatpak",
        DependencyKind::Flathub => "action.add_flathub",
    };
    button(
        frame,
        buttons[0],
        app.i18n.text(install_key),
        app.dialog_index == 0,
        ClickAction::Dialog(0),
        hits,
    );
    button(
        frame,
        buttons[1],
        app.i18n.text("action.back"),
        app.dialog_index == 1,
        ClickAction::Dialog(1),
        hits,
    );
}

pub fn draw_cache_warning(frame: &mut Frame, area: Rect, app: &App, hits: &mut Vec<HitArea>) {
    let area = centered(90, 14, area);
    frame.render_widget(Clear, area);
    let block = panel(app.i18n.text("cache.title"));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let sections = Layout::vertical([Constraint::Min(5), Constraint::Length(3)]).split(inner);
    let size = crate::package::models::format_size(app.cache_size)
        .unwrap_or_else(|| app.i18n.text("details.na").to_owned());
    let threshold = app.config.cache_warning_threshold_gb.to_string();
    let warning = app.i18n.replace(
        "cache.warning",
        &[("threshold", &threshold), ("size", &size)],
    );
    frame.render_widget(
        Paragraph::new(format!(
            "{warning}\n\n{}",
            app.i18n.text("cache.explanation")
        ))
        .style(Theme::warning())
        .wrap(Wrap { trim: true }),
        sections[0],
    );
    let buttons = Layout::horizontal([
        Constraint::Percentage(34),
        Constraint::Percentage(33),
        Constraint::Percentage(33),
    ])
    .split(sections[1]);
    for (index, key) in ["action.clean", "action.ignore", "action.later"]
        .iter()
        .enumerate()
    {
        button(
            frame,
            buttons[index],
            app.i18n.text(key),
            app.dialog_index == index,
            ClickAction::Dialog(index),
            hits,
        );
    }
}
