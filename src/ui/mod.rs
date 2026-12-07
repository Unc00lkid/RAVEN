pub mod components;
pub mod layout;
pub mod screens;
pub mod startup;
pub mod theme;

use crate::app::{App, Overlay, Screen};
use components::logo;
use ratatui::layout::Rect;
use ratatui::Frame;

#[derive(Debug, Clone, Copy)]
pub enum ClickAction {
    Main(usize),
    Source(usize),
    Result(usize),
    Installed(usize),
    Selected(usize),
    Setting(usize),
    File(usize),
    Dialog(usize),
    Confirm,
    Back,
    Update,
}

#[derive(Debug, Clone, Copy)]
pub struct HitArea {
    pub area: Rect,
    pub action: ClickAction,
}

pub fn render(frame: &mut Frame, app: &App, hits: &mut Vec<HitArea>) {
    let area = frame.area();
    frame.render_widget(
        ratatui::widgets::Block::default().style(theme::Theme::base()),
        area,
    );
    if area.width < 40 || area.height < 10 {
        frame.render_widget(
            ratatui::widgets::Paragraph::new(app.i18n.text("message.terminal_small"))
                .alignment(ratatui::layout::Alignment::Center)
                .style(theme::Theme::warning()),
            layout::centered(area.width.saturating_sub(2), 3, area),
        );
        return;
    }
    let compact = area.width < 82 || area.height < 28;
    let (logo_area, body, footer) = layout::application(area, compact);
    logo::draw(frame, logo_area, app);
    match app.screen {
        Screen::MainMenu => screens::main_menu::draw(frame, body, app, hits),
        Screen::SourceSelect => screens::install::draw_sources(frame, body, app, hits),
        Screen::Search => screens::search::draw(frame, body, app, hits),
        Screen::Details => screens::package_details::draw(frame, body, app),
        Screen::Confirmation => screens::install::draw_confirmation(frame, body, app, hits),
        Screen::Remove | Screen::Installed => screens::installed::draw(frame, body, app, hits),
        Screen::Update => screens::update::draw(frame, body, app, hits),
        Screen::Settings => screens::settings::draw(frame, body, app, hits),
        Screen::LocalBrowser => screens::install::draw_local(frame, body, app, hits),
        Screen::Progress => screens::progress::draw(frame, body, app, hits),
    }
    components::footer(frame, footer, app);
    match app.overlay {
        Some(Overlay::Help) => screens::main_menu::draw_help(frame, area, app),
        Some(Overlay::Logs) => screens::progress::draw_logs(frame, area, app),
        Some(Overlay::Dependency(kind)) => {
            screens::main_menu::draw_dependency(frame, area, app, kind, hits)
        }
        Some(Overlay::CacheWarning) => {
            screens::main_menu::draw_cache_warning(frame, area, app, hits)
        }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::SearchMode;
    use crate::config::{Config, Language};
    use crate::package::models::{Package, UpdateInfo};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn every_screen_renders_in_normal_and_small_terminals() {
        let config = Config {
            language: Language::English,
            ..Config::default()
        };
        let mut app = App::new(config).unwrap();
        app.results = vec![Package::new(
            "demo",
            crate::package::models::PackageSource::Official,
        )];
        app.selected = app.results.clone();
        app.details = app.results.first().cloned();
        app.installed = app.results.clone();
        app.updates = vec![UpdateInfo {
            name: "demo".into(),
            current_version: "1".into(),
            new_version: "2".into(),
            source: crate::package::models::PackageSource::Official,
        }];
        app.preview = "transaction fixture".into();
        let screens = [
            Screen::MainMenu,
            Screen::SourceSelect,
            Screen::Search,
            Screen::Details,
            Screen::Confirmation,
            Screen::Remove,
            Screen::Update,
            Screen::Installed,
            Screen::Settings,
            Screen::LocalBrowser,
            Screen::Progress,
        ];
        for choice in [
            crate::config::Theme::Monochrome,
            crate::config::Theme::Light,
            crate::config::Theme::Adaptive,
        ] {
            app.config.theme = choice;
            theme::Theme::apply(choice);
            for (width, height) in [(100, 35), (39, 9)] {
                for screen in screens {
                    app.screen = screen;
                    app.search_mode = SearchMode::Install;
                    let backend = TestBackend::new(width, height);
                    let mut terminal = Terminal::new(backend).unwrap();
                    terminal
                        .draw(|frame| {
                            let mut hits = Vec::new();
                            render(frame, &app, &mut hits);
                        })
                        .unwrap();
                    assert_eq!(
                        terminal.backend().buffer().cell((0, 0)).unwrap().style().bg,
                        Some(theme::Theme::palette().background)
                    );
                }
            }
        }
        theme::Theme::apply(crate::config::Theme::Monochrome);
    }
}
