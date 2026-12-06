use crate::app::App;
use crate::ui::components::{button, panel};
use crate::ui::layout::centered;
use crate::ui::theme::Theme;
use crate::ui::{ClickAction, HitArea};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph, Wrap};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, area: Rect, app: &App, hits: &mut Vec<HitArea>) {
    let area = centered(80, 17, area);
    let operation = app.operation.as_ref();
    let title = match operation {
        Some(operation) if !operation.finished => "progress.preparing",
        Some(operation) if operation.success => "progress.finished",
        Some(_) => "progress.failed",
        None => "progress.preparing",
    };
    let block = panel(app.i18n.text(title));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let sections = Layout::vertical([Constraint::Min(8), Constraint::Length(3)]).split(inner);
    let mut lines = Vec::new();
    if let Some(operation) = operation {
        lines.push(Line::styled(
            app.operation_name(operation.kind),
            Theme::title(),
        ));
        lines.push(Line::raw(""));
        lines.push(field(
            app,
            "progress.stage",
            app.i18n.text(if operation.finished {
                "operation.done"
            } else {
                "progress.preparing"
            }),
        ));
        if let Some(package) = &operation.current_package {
            lines.push(field(app, "progress.current_package", package));
        }
        lines.push(field(app, "progress.total", operation.total.to_string()));
        lines.push(field(
            app,
            "progress.completed",
            operation.completed.map_or_else(
                || app.i18n.text("details.na").to_owned(),
                |value| value.to_string(),
            ),
        ));
        if let Some(source) = operation.source {
            lines.push(field(
                app,
                "progress.source",
                app.i18n.text(source.localization_key()),
            ));
        }
        if operation.success && operation.source == Some(crate::package::models::PackageSource::Aur)
        {
            lines.push(Line::raw(""));
            lines.push(Line::styled(
                app.i18n.text("progress.aur_stages"),
                Theme::muted(),
            ));
        }
        lines.push(Line::raw(""));
        let status_key = if !operation.finished {
            "progress.running"
        } else if operation.success {
            "progress.success"
        } else {
            "progress.failure"
        };
        lines.push(Line::styled(
            app.i18n.text(status_key),
            if operation.finished && !operation.success {
                Theme::error()
            } else {
                Theme::muted()
            },
        ));
    } else {
        lines.push(Line::raw(app.i18n.text("progress.running")));
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), sections[0]);
    button(
        frame,
        sections[1],
        app.i18n.text("progress.return"),
        true,
        ClickAction::Back,
        hits,
    );
}

fn field(app: &App, key: &str, value: impl Into<String>) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{}: ", app.i18n.text(key)), Theme::title()),
        Span::raw(value.into()),
    ])
}

pub fn draw_logs(frame: &mut Frame, area: Rect, app: &App) {
    let area = centered(
        area.width.saturating_sub(6).min(110),
        area.height.saturating_sub(4),
        area,
    );
    frame.render_widget(Clear, area);
    let block = panel(app.i18n.text("logs.title"));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let content = if app.operation_log.is_empty() {
        app.i18n.text("logs.empty").to_owned()
    } else {
        app.operation_log.join("\n")
    };
    frame.render_widget(
        Paragraph::new(content)
            .scroll((app.log_scroll, 0))
            .wrap(Wrap { trim: false })
            .style(Theme::panel()),
        inner,
    );
}
