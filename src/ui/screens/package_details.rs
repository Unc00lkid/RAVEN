use crate::app::App;
use crate::package::models::format_size;
use crate::ui::components::panel;
use crate::ui::layout::{vertical_content, wrapped_height};
use crate::ui::theme::Theme;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, area: Rect, app: &App) {
    let block = panel(app.i18n.text("details.title"));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(package) = &app.details else {
        return;
    };
    let na = app.i18n.text("details.na");
    let size_download = format_size(package.download_size).unwrap_or_else(|| na.to_owned());
    let size_installed = format_size(package.installed_size).unwrap_or_else(|| na.to_owned());
    let dependencies = if package.dependencies.is_empty() {
        app.i18n.text("details.none").to_owned()
    } else {
        package.dependencies.join(", ")
    };
    let optional = if package.optional_dependencies.is_empty() {
        app.i18n.text("details.none").to_owned()
    } else {
        package.optional_dependencies.join(", ")
    };
    let repository = if package.repository.is_empty() {
        app.i18n.text(package.source.localization_key()).to_owned()
    } else {
        package.repository.clone()
    };
    let fields = [
        ("details.name", package.name.clone()),
        ("details.version", nonempty(&package.version, na)),
        ("details.repository", repository),
        (
            "details.architecture",
            package
                .architecture
                .clone()
                .unwrap_or_else(|| na.to_owned()),
        ),
        ("details.download", size_download),
        ("details.installed_size", size_installed),
        (
            "details.installed",
            app.i18n
                .text(if package.installed {
                    "details.yes"
                } else {
                    "details.no"
                })
                .to_owned(),
        ),
    ];
    let mut lines = fields
        .iter()
        .map(|(key, value)| {
            Line::from(vec![
                Span::styled(format!("{}: ", app.i18n.text(key)), Theme::title()),
                Span::raw(value),
            ])
        })
        .collect::<Vec<_>>();
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        app.i18n.text("details.description"),
        Theme::title(),
    ));
    lines.push(Line::raw(nonempty(&package.description, na)));
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        app.i18n.text("details.dependencies"),
        Theme::title(),
    ));
    lines.push(Line::raw(dependencies));
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        app.i18n.text("details.optional"),
        Theme::title(),
    ));
    lines.push(Line::raw(optional));
    if package.source == crate::package::models::PackageSource::Aur {
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            app.i18n.text("confirm.aur_warning"),
            Theme::warning(),
        ));
    }
    if app.details_loading {
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            app.i18n.text("details.loading"),
            Theme::muted(),
        ));
    }
    let content_height = wrapped_height(&lines, inner.width);
    let content_area = if app.details_scroll == 0 && content_height < inner.height {
        vertical_content(inner, content_height)
    } else {
        inner
    };
    frame.render_widget(
        Paragraph::new(lines)
            .scroll((app.details_scroll, 0))
            .wrap(Wrap { trim: false }),
        content_area,
    );
}

fn nonempty(value: &str, fallback: &str) -> String {
    if value.is_empty() {
        fallback.to_owned()
    } else {
        value.to_owned()
    }
}
