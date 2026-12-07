use crate::app::App;
use crate::config::Language;
use crate::ui::components::panel;
use crate::ui::layout::centered;
use crate::ui::theme::Theme;
use crate::ui::{ClickAction, HitArea};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, area: Rect, app: &App, hits: &mut Vec<HitArea>) {
    let area = centered(82, 19, area);
    let block = panel(app.i18n.text("settings.title"));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let sections = Layout::vertical([Constraint::Length(14), Constraint::Min(2)]).split(inner);
    let values = [
        app.i18n
            .text(match app.config.language {
                Language::English => "settings.english",
                Language::Russian => "settings.russian",
            })
            .to_owned(),
        app.i18n
            .text(match app.config.theme {
                crate::config::Theme::Monochrome => "settings.monochrome",
                crate::config::Theme::Light => "settings.light",
                crate::config::Theme::Adaptive => "settings.adaptive",
            })
            .to_owned(),
        app.i18n
            .text(if app.config.mouse_support {
                "settings.enabled"
            } else {
                "settings.disabled"
            })
            .to_owned(),
        format!("{} ms", app.config.search_delay_ms),
        app.config.results_per_page.to_string(),
        format!("{} GB", app.config.cache_warning_threshold_gb),
        if app.editing_helper_path {
            format!("{}█", app.helper_path_input)
        } else {
            app.config.aur_helper_path.clone()
        },
    ];
    let labels = [
        "settings.language",
        "settings.theme",
        "settings.mouse",
        "settings.delay",
        "settings.page_size",
        "settings.cache",
        "settings.aur_path",
    ];
    let rows = Layout::vertical([Constraint::Length(2); 7]).split(sections[0]);
    for (index, key) in labels.iter().enumerate() {
        let line = Line::from(vec![
            Span::styled(format!("{:<28}", app.i18n.text(key)), Theme::title()),
            Span::raw(&values[index]),
        ]);
        frame.render_widget(
            Paragraph::new(line).style(if index == app.settings_index {
                Theme::selected()
            } else {
                Theme::panel()
            }),
            rows[index],
        );
        hits.push(HitArea {
            area: rows[index],
            action: ClickAction::Setting(index),
        });
    }
    frame.render_widget(
        Paragraph::new(app.i18n.text("settings.hint"))
            .style(Theme::muted())
            .wrap(Wrap { trim: true }),
        sections[1],
    );
}
