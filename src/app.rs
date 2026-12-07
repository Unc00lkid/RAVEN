use crate::config::Config;
use crate::events::{Action, InputEvent};
use crate::localization::Localization;
use crate::package::models::{Package, PackageSource, UpdateInfo};
use crate::system::sudo::{self, OperationKind, OperationOutput};
use crate::terminal::{self, RavenTerminal};
use crate::ui::{ClickAction, HitArea};
use anyhow::Result;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Position;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    MainMenu,
    SourceSelect,
    Search,
    Details,
    Confirmation,
    Remove,
    Update,
    Installed,
    Settings,
    LocalBrowser,
    Progress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {
    Install,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmKind {
    Install,
    Remove,
    Update,
    CleanCache,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DependencyKind {
    Yay,
    Flatpak,
    Flathub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Help,
    Logs,
    Dependency(DependencyKind),
    CacheWarning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstalledSort {
    Name,
    Source,
    Size,
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub path: PathBuf,
    pub is_directory: bool,
}

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub kind: OperationKind,
    pub success: bool,
}

#[derive(Debug, Clone)]
pub struct OperationSummary {
    pub kind: OperationKind,
    pub success: bool,
    pub finished: bool,
    pub total: usize,
    pub completed: Option<usize>,
    pub source: Option<PackageSource>,
    pub current_package: Option<String>,
}

struct SearchResponse {
    id: u64,
    result: std::result::Result<Vec<Package>, String>,
}

struct DetailsResponse {
    id: u64,
    result: std::result::Result<Package, String>,
}

pub struct App {
    pub config: Config,
    pub i18n: Localization,
    pub screen: Screen,
    pub search_mode: SearchMode,
    pub confirm_kind: ConfirmKind,
    pub confirmation_return: Screen,
    pub overlay: Option<Overlay>,
    pub dialog_index: usize,
    pub should_quit: bool,
    pub main_index: usize,
    pub source_index: usize,
    pub source: PackageSource,
    pub query: String,
    pub results: Vec<Package>,
    pub result_index: usize,
    pub result_offset: usize,
    pub selected: Vec<Package>,
    pub selected_index: usize,
    pub details: Option<Package>,
    pub details_return: Screen,
    pub details_loading: bool,
    pub details_scroll: u16,
    pub installed: Vec<Package>,
    pub installed_index: usize,
    pub installed_offset: usize,
    pub installed_sort: InstalledSort,
    pub remove_dependencies: bool,
    pub updates: Vec<UpdateInfo>,
    pub update_index: usize,
    pub updates_loading: bool,
    pub preview: String,
    pub preview_scroll: u16,
    pub settings_index: usize,
    pub editing_helper_path: bool,
    pub helper_path_input: String,
    pub file_directory: PathBuf,
    pub file_entries: Vec<FileEntry>,
    pub file_index: usize,
    pub file_offset: usize,
    pub editing_package_path: bool,
    pub package_path_input: String,
    pub operation_log: Vec<String>,
    pub log_scroll: u16,
    pub history: Vec<HistoryEntry>,
    pub operation: Option<OperationSummary>,
    pub message: Option<String>,
    pub search_loading: bool,
    pub cache_size: Option<u64>,
    pub hit_areas: Vec<HitArea>,
    last_query_edit: Option<Instant>,
    search_id: u64,
    details_id: u64,
    search_rx: Option<Receiver<SearchResponse>>,
    details_rx: Option<Receiver<DetailsResponse>>,
    update_rx: Option<Receiver<std::result::Result<Vec<UpdateInfo>, String>>>,
    cache_dismissed_for_session: bool,
    cache_remind_after: Option<Instant>,
    last_theme_refresh: Instant,
}

impl App {
    pub fn new(config: Config) -> Result<Self> {
        crate::ui::theme::Theme::apply(config.theme);
        let i18n = Localization::new(config.language)?;
        let file_directory = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let mut app = Self {
            config,
            i18n,
            screen: Screen::MainMenu,
            search_mode: SearchMode::Install,
            confirm_kind: ConfirmKind::Install,
            confirmation_return: Screen::MainMenu,
            overlay: None,
            dialog_index: 0,
            should_quit: false,
            main_index: 0,
            source_index: 0,
            source: PackageSource::Official,
            query: String::new(),
            results: Vec::new(),
            result_index: 0,
            result_offset: 0,
            selected: Vec::new(),
            selected_index: 0,
            details: None,
            details_return: Screen::Search,
            details_loading: false,
            details_scroll: 0,
            installed: Vec::new(),
            installed_index: 0,
            installed_offset: 0,
            installed_sort: InstalledSort::Name,
            remove_dependencies: false,
            updates: Vec::new(),
            update_index: 0,
            updates_loading: false,
            preview: String::new(),
            preview_scroll: 0,
            settings_index: 0,
            editing_helper_path: false,
            helper_path_input: String::new(),
            file_directory,
            file_entries: Vec::new(),
            file_index: 0,
            file_offset: 0,
            editing_package_path: false,
            package_path_input: String::new(),
            operation_log: Vec::new(),
            log_scroll: 0,
            history: Vec::new(),
            operation: None,
            message: None,
            search_loading: false,
            cache_size: None,
            hit_areas: Vec::new(),
            last_query_edit: None,
            search_id: 0,
            details_id: 0,
            search_rx: None,
            details_rx: None,
            update_rx: None,
            cache_dismissed_for_session: false,
            cache_remind_after: None,
            last_theme_refresh: Instant::now(),
        };
        app.load_file_directory()?;
        app.cache_size = crate::system::cache::cache_size().ok();
        if !app.cache_dismissed_for_session
            && app.cache_size.is_some_and(|size| {
                crate::system::cache::exceeds_threshold(size, app.config.cache_warning_threshold_gb)
            })
        {
            app.overlay = Some(Overlay::CacheWarning);
        }
        Ok(app)
    }

    pub fn run(&mut self, terminal: &mut RavenTerminal) -> Result<()> {
        while !self.should_quit {
            if self.config.theme == crate::config::Theme::Adaptive
                && self.last_theme_refresh.elapsed() >= Duration::from_secs(5)
            {
                self.last_theme_refresh = Instant::now();
                if crate::ui::theme::Theme::apply(self.config.theme) {
                    terminal.clear()?;
                }
            }
            self.process_background();
            self.maybe_start_search();
            let mut hit_areas = Vec::new();
            terminal.draw(|frame| {
                crate::ui::render(frame, self, &mut hit_areas);
            })?;
            self.hit_areas = hit_areas;
            if let Some(event) = crate::events::next(Duration::from_millis(50))? {
                match event {
                    InputEvent::Action(action) => self.handle_action(action, terminal)?,
                    InputEvent::Mouse(mouse) if self.config.mouse_support => {
                        self.handle_mouse(mouse, terminal)?
                    }
                    InputEvent::Resize => terminal.clear()?,
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn process_background(&mut self) {
        if self
            .cache_remind_after
            .is_some_and(|time| Instant::now() >= time)
        {
            self.cache_remind_after = None;
            self.cache_dismissed_for_session = false;
            if self.overlay.is_none()
                && self.cache_size.is_some_and(|size| {
                    crate::system::cache::exceeds_threshold(
                        size,
                        self.config.cache_warning_threshold_gb,
                    )
                })
            {
                self.dialog_index = 0;
                self.overlay = Some(Overlay::CacheWarning);
            }
        }
        if let Some(receiver) = &self.search_rx {
            if let Ok(response) = receiver.try_recv() {
                if response.id == self.search_id {
                    self.search_loading = false;
                    match response.result {
                        Ok(packages) => {
                            self.results = packages;
                            self.result_index = 0;
                            self.result_offset = 0;
                            self.message = None;
                        }
                        Err(error) => {
                            self.results.clear();
                            self.message =
                                Some(format!("{}: {error}", self.i18n.text("error.search")));
                        }
                    }
                }
                self.search_rx = None;
            }
        }
        if let Some(receiver) = &self.details_rx {
            if let Ok(response) = receiver.try_recv() {
                if response.id == self.details_id {
                    self.details_loading = false;
                    match response.result {
                        Ok(package) => self.details = Some(package),
                        Err(error) => {
                            self.message =
                                Some(format!("{}: {error}", self.i18n.text("error.details")));
                        }
                    }
                }
                self.details_rx = None;
            }
        }
        if let Some(receiver) = &self.update_rx {
            if let Ok(response) = receiver.try_recv() {
                self.updates_loading = false;
                match response {
                    Ok(updates) => {
                        self.updates = updates;
                        self.update_index = 0;
                    }
                    Err(error) => {
                        self.message =
                            Some(format!("{}: {error}", self.i18n.text("error.updates")));
                    }
                }
                self.update_rx = None;
            }
        }
    }

    fn maybe_start_search(&mut self) {
        if self.screen != Screen::Search || self.query.trim().is_empty() {
            return;
        }
        let due = self.last_query_edit.is_some_and(|edited| {
            edited.elapsed() >= Duration::from_millis(self.config.search_delay_ms)
        });
        if due {
            self.last_query_edit = None;
            self.start_search();
        }
    }

    fn start_search(&mut self) {
        let query = self.query.trim().to_owned();
        if query.is_empty() {
            self.results.clear();
            self.search_loading = false;
            return;
        }
        self.search_id = self.search_id.wrapping_add(1);
        let id = self.search_id;
        let source = self.source;
        let helper = self.config.aur_helper_path.clone();
        let (sender, receiver) = mpsc::channel();
        self.search_rx = Some(receiver);
        self.search_loading = true;
        thread::spawn(move || {
            let result = crate::package::search::search(source, &query, &helper)
                .map_err(|error| error.to_string());
            let _ = sender.send(SearchResponse { id, result });
        });
    }

    fn start_details(&mut self, package: Package, return_screen: Screen) {
        self.details_id = self.details_id.wrapping_add(1);
        let id = self.details_id;
        let helper = self.config.aur_helper_path.clone();
        let (sender, receiver) = mpsc::channel();
        self.details_rx = Some(receiver);
        self.details = Some(package.clone());
        self.details_return = return_screen;
        self.details_loading = true;
        self.details_scroll = 0;
        self.screen = Screen::Details;
        thread::spawn(move || {
            let result = match package.source {
                PackageSource::Official | PackageSource::Aur if package.installed => {
                    crate::package::pacman::installed_details(&package.name)
                }
                PackageSource::Official | PackageSource::Aur => {
                    crate::package::details(&package.name, package.source, &helper)
                }
                PackageSource::Flatpak => crate::package::flatpak::details(&package),
                PackageSource::Local => Ok(package.clone()),
            }
            .map_err(|error| error.to_string());
            let _ = sender.send(DetailsResponse { id, result });
        });
    }

    fn handle_action(&mut self, action: Action, terminal: &mut RavenTerminal) -> Result<()> {
        if action == Action::Quit {
            self.should_quit = true;
            return Ok(());
        }
        if action == Action::Help {
            self.overlay = if self.overlay == Some(Overlay::Help) {
                None
            } else {
                Some(Overlay::Help)
            };
            return Ok(());
        }
        if action == Action::Logs {
            self.overlay = if self.overlay == Some(Overlay::Logs) {
                None
            } else {
                Some(Overlay::Logs)
            };
            return Ok(());
        }
        if self.overlay.is_some() {
            return self.handle_overlay(action, terminal);
        }
        match self.screen {
            Screen::MainMenu => self.handle_main(action),
            Screen::SourceSelect => self.handle_source(action),
            Screen::Search => self.handle_search(action),
            Screen::Details => self.handle_details(action),
            Screen::Confirmation => self.handle_confirmation(action, terminal)?,
            Screen::Remove | Screen::Installed => self.handle_installed(action),
            Screen::Update => self.handle_update(action, terminal)?,
            Screen::Settings => self.handle_settings(action, terminal)?,
            Screen::LocalBrowser => self.handle_local(action),
            Screen::Progress => self.handle_progress(action),
        }
        Ok(())
    }

    fn handle_main(&mut self, action: Action) {
        match action {
            Action::Up => self.main_index = self.main_index.saturating_sub(1),
            Action::Down => self.main_index = (self.main_index + 1).min(6),
            Action::Enter => self.activate_main(),
            _ => {}
        }
    }

    fn activate_main(&mut self) {
        match self.main_index {
            0 => {
                self.search_mode = SearchMode::Install;
                self.selected.clear();
                self.source_index = 0;
                self.screen = Screen::SourceSelect;
            }
            1 => {
                self.selected.clear();
                self.query.clear();
                self.load_installed();
                self.screen = Screen::Remove;
            }
            2 => self.open_updates(),
            3 => {
                self.search_mode = SearchMode::Search;
                self.selected.clear();
                self.source_index = 0;
                self.screen = Screen::SourceSelect;
            }
            4 => {
                self.selected.clear();
                self.query.clear();
                self.load_installed();
                self.screen = Screen::Installed;
            }
            5 => self.screen = Screen::Settings,
            6 => self.should_quit = true,
            _ => {}
        }
    }

    fn handle_source(&mut self, action: Action) {
        match action {
            Action::Up => self.source_index = self.source_index.saturating_sub(1),
            Action::Down => self.source_index = (self.source_index + 1).min(3),
            Action::Escape => self.screen = Screen::MainMenu,
            Action::Enter => self.activate_source(),
            _ => {}
        }
    }

    fn activate_source(&mut self) {
        self.source = PackageSource::ALL[self.source_index];
        if self.source == PackageSource::Local {
            self.editing_package_path = false;
            self.screen = Screen::LocalBrowser;
            return;
        }
        if self.source == PackageSource::Aur
            && !crate::package::command_exists(&self.config.aur_helper_path)
        {
            self.open_dependency(DependencyKind::Yay);
            return;
        }
        if self.source == PackageSource::Flatpak {
            if !crate::package::command_exists("flatpak") {
                self.open_dependency(DependencyKind::Flatpak);
                return;
            }
            match crate::package::flatpak::remotes() {
                Ok(remotes) if remotes.is_empty() => {
                    self.open_dependency(DependencyKind::Flathub);
                    return;
                }
                Ok(_) => {}
                Err(error) => {
                    self.message = Some(error.to_string());
                    return;
                }
            }
        }
        self.query.clear();
        self.results.clear();
        self.result_index = 0;
        self.result_offset = 0;
        self.last_query_edit = None;
        self.search_rx = None;
        self.search_loading = false;
        self.message = None;
        self.screen = Screen::Search;
    }

    fn handle_search(&mut self, action: Action) {
        match action {
            Action::Character(character) if !character.is_control() => {
                self.query.push(character);
                self.last_query_edit = Some(Instant::now());
                self.search_id = self.search_id.wrapping_add(1);
                self.search_loading = false;
            }
            Action::Backspace => {
                self.query.pop();
                self.last_query_edit = Some(Instant::now());
                self.search_id = self.search_id.wrapping_add(1);
                if self.query.is_empty() {
                    self.results.clear();
                    self.search_rx = None;
                    self.search_loading = false;
                }
            }
            Action::Up => self.result_index = self.result_index.saturating_sub(1),
            Action::Down if !self.results.is_empty() => {
                self.result_index = (self.result_index + 1).min(self.results.len() - 1)
            }
            Action::PageUp => {
                self.result_index = self
                    .result_index
                    .saturating_sub(self.config.results_per_page)
            }
            Action::PageDown if !self.results.is_empty() => {
                self.result_index =
                    (self.result_index + self.config.results_per_page).min(self.results.len() - 1)
            }
            Action::Left if !self.selected.is_empty() => {
                self.selected_index = self.selected_index.saturating_sub(1)
            }
            Action::Right if !self.selected.is_empty() => {
                self.selected_index = (self.selected_index + 1).min(self.selected.len() - 1)
            }
            Action::Enter => {
                if let Some(package) = self.results.get(self.result_index).cloned() {
                    self.start_details(package, Screen::Search);
                }
            }
            Action::Tab => {
                if let Some(package) = self.results.get(self.result_index).cloned() {
                    self.toggle_package(package);
                }
            }
            Action::BackTab if !self.selected.is_empty() => {
                let index = self.selected_index.min(self.selected.len() - 1);
                self.selected.remove(index);
                self.selected_index = self.selected_index.saturating_sub(1);
            }
            Action::Refresh => self.start_search(),
            Action::Continue => self.prepare_confirmation(ConfirmKind::Install),
            Action::Escape => self.screen = Screen::SourceSelect,
            _ => {}
        }
        self.clamp_selection();
    }

    fn handle_details(&mut self, action: Action) {
        match action {
            Action::Escape => self.screen = self.details_return,
            Action::Up => self.details_scroll = self.details_scroll.saturating_sub(1),
            Action::Down => self.details_scroll = self.details_scroll.saturating_add(1),
            Action::PageUp => self.details_scroll = self.details_scroll.saturating_sub(10),
            Action::PageDown => self.details_scroll = self.details_scroll.saturating_add(10),
            Action::Tab => {
                if let Some(package) = self.details.clone() {
                    self.toggle_package(package);
                }
            }
            Action::Enter => self.open_details_confirmation(true),
            Action::Continue => self.open_details_confirmation(false),
            _ => {}
        }
    }

    fn open_details_confirmation(&mut self, single_package: bool) {
        let Some(package) = self.details.clone() else {
            return;
        };
        if single_package {
            self.selected.clear();
        }
        if !self
            .selected
            .iter()
            .any(|selected| selected.selection_key() == package.selection_key())
        {
            self.toggle_package(package.clone());
        }
        if !self
            .selected
            .iter()
            .any(|selected| selected.selection_key() == package.selection_key())
        {
            return;
        }
        let kind =
            if self.details_return == Screen::Remove || self.details_return == Screen::Installed {
                ConfirmKind::Remove
            } else {
                ConfirmKind::Install
            };
        self.prepare_confirmation(kind);
    }

    fn handle_installed(&mut self, action: Action) {
        let visible = self.visible_installed();
        match action {
            Action::Character(character) if !character.is_control() => {
                match character.to_ascii_lowercase() {
                    's' if self.screen == Screen::Installed => self.cycle_installed_sort(),
                    'd' if self.screen == Screen::Remove => {
                        self.remove_dependencies = !self.remove_dependencies
                    }
                    _ => {
                        self.query.push(character);
                        self.installed_index = 0;
                        self.installed_offset = 0;
                    }
                }
            }
            Action::Backspace => {
                self.query.pop();
                self.installed_index = 0;
            }
            Action::Up => self.installed_index = self.installed_index.saturating_sub(1),
            Action::Down if !visible.is_empty() => {
                self.installed_index = (self.installed_index + 1).min(visible.len() - 1)
            }
            Action::PageUp => {
                self.installed_index = self
                    .installed_index
                    .saturating_sub(self.config.results_per_page)
            }
            Action::PageDown if !visible.is_empty() => {
                self.installed_index =
                    (self.installed_index + self.config.results_per_page).min(visible.len() - 1)
            }
            Action::Enter => {
                if let Some(package) = visible.get(self.installed_index).cloned() {
                    self.start_details(package, self.screen);
                }
            }
            Action::Tab => {
                if let Some(package) = visible.get(self.installed_index).cloned() {
                    self.toggle_package(package);
                }
            }
            Action::BackTab if !self.selected.is_empty() => {
                let index = self.selected_index.min(self.selected.len() - 1);
                self.selected.remove(index);
            }
            Action::Continue => self.prepare_confirmation(ConfirmKind::Remove),
            Action::Refresh => self.load_installed(),
            Action::Escape => self.screen = Screen::MainMenu,
            _ => {}
        }
        self.installed_index = self.installed_index.min(visible.len().saturating_sub(1));
    }

    fn open_updates(&mut self) {
        if !crate::package::command_exists(&self.config.aur_helper_path) {
            self.open_dependency(DependencyKind::Yay);
            return;
        }
        self.screen = Screen::Update;
        self.refresh_updates();
    }

    fn refresh_updates(&mut self) {
        let helper = self.config.aur_helper_path.clone();
        let (sender, receiver) = mpsc::channel();
        self.update_rx = Some(receiver);
        self.updates_loading = true;
        thread::spawn(move || {
            let result = crate::system::updates::check(&helper).map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
    }

    fn handle_update(&mut self, action: Action, terminal: &mut RavenTerminal) -> Result<()> {
        match action {
            Action::Up => self.update_index = self.update_index.saturating_sub(1),
            Action::Down if !self.updates.is_empty() => {
                self.update_index = (self.update_index + 1).min(self.updates.len() - 1)
            }
            Action::Refresh => self.refresh_updates(),
            Action::Continue | Action::Enter if !self.updates.is_empty() => {
                self.confirm_kind = ConfirmKind::Update;
                self.confirmation_return = Screen::Update;
                self.preview.clear();
                self.preview_scroll = 0;
                self.message = None;
                self.screen = Screen::Confirmation;
            }
            Action::Escape => self.screen = Screen::MainMenu,
            _ => {}
        }
        let _ = terminal;
        Ok(())
    }

    fn prepare_confirmation(&mut self, kind: ConfirmKind) {
        if kind != ConfirmKind::Update && self.selected.is_empty() {
            self.message = Some(self.i18n.text("message.no_selection").to_owned());
            return;
        }
        self.confirm_kind = kind;
        self.confirmation_return = match kind {
            ConfirmKind::Install => {
                if self.screen == Screen::Details {
                    Screen::Details
                } else {
                    Screen::Search
                }
            }
            ConfirmKind::Remove => match self.screen {
                Screen::Details => Screen::Details,
                Screen::Installed => Screen::Installed,
                _ => Screen::Remove,
            },
            ConfirmKind::Update => Screen::Update,
            ConfirmKind::CleanCache => Screen::MainMenu,
        };
        self.preview_scroll = 0;
        self.preview = match kind {
            ConfirmKind::Install => self.install_preview(),
            ConfirmKind::Remove => self.remove_preview(),
            ConfirmKind::Update => String::new(),
            ConfirmKind::CleanCache => String::new(),
        };
        self.selected_index = 0;
        self.message = None;
        self.screen = Screen::Confirmation;
    }

    fn install_preview(&self) -> String {
        let mut sections = Vec::new();
        for source in PackageSource::ALL {
            let packages = self
                .selected
                .iter()
                .filter(|package| package.source == source)
                .cloned()
                .collect::<Vec<_>>();
            if packages.is_empty() {
                continue;
            }
            let result = match source {
                PackageSource::Official => crate::package::pacman::preview_install(&packages),
                PackageSource::Aur => {
                    crate::package::aur::preview_install(&packages, &self.config.aur_helper_path)
                }
                PackageSource::Flatpak => crate::package::flatpak::preview_install(&packages),
                PackageSource::Local => crate::package::local::preview_install(&packages),
            };
            sections.push(match result {
                Ok(preview) if source == PackageSource::Aur => format!(
                    "{source}\n{}\n{preview}",
                    self.i18n.text("confirm.preview_unavailable")
                ),
                Ok(preview) => format!("{source}\n{preview}"),
                Err(error) => format!(
                    "{source}\n{}\n{error}",
                    self.i18n.text("confirm.preview_unavailable")
                ),
            });
        }
        sections.join("\n\n")
    }

    fn remove_preview(&self) -> String {
        let arch = self
            .selected
            .iter()
            .filter(|package| {
                matches!(package.source, PackageSource::Official | PackageSource::Aur)
            })
            .cloned()
            .collect::<Vec<_>>();
        let flatpak = self
            .selected
            .iter()
            .filter(|package| package.source == PackageSource::Flatpak)
            .cloned()
            .collect::<Vec<_>>();
        let mut sections = Vec::new();
        if !arch.is_empty() {
            match crate::package::pacman::preview_remove(&arch, self.remove_dependencies) {
                Ok(preview) => sections.push(preview),
                Err(error) => sections.push(format!(
                    "{}\n{error}",
                    self.i18n.text("confirm.preview_unavailable")
                )),
            }
        }
        if !flatpak.is_empty() {
            match crate::package::flatpak::preview_remove(&flatpak, self.remove_dependencies) {
                Ok(preview) => sections.push(preview),
                Err(error) => sections.push(format!(
                    "{}\n{error}",
                    self.i18n.text("confirm.preview_unavailable")
                )),
            }
        }
        sections.join("\n\n")
    }

    fn handle_confirmation(&mut self, action: Action, terminal: &mut RavenTerminal) -> Result<()> {
        match action {
            Action::Escape | Action::Character('n' | 'N') => self.screen = self.confirmation_return,
            Action::Up => {
                if self.confirm_kind == ConfirmKind::Update {
                    self.preview_scroll = self.preview_scroll.saturating_sub(1);
                } else {
                    self.selected_index = self.selected_index.saturating_sub(1);
                }
            }
            Action::Down => {
                if self.confirm_kind == ConfirmKind::Update {
                    self.preview_scroll = self.preview_scroll.saturating_add(1);
                } else if !self.selected.is_empty() {
                    self.selected_index = (self.selected_index + 1).min(self.selected.len() - 1);
                }
            }
            Action::Tab if !self.selected.is_empty() => {
                let index = self.selected_index.min(self.selected.len() - 1);
                self.selected.remove(index);
                self.selected_index = self.selected_index.saturating_sub(1);
                if self.selected.is_empty() {
                    self.screen = self.confirmation_return;
                } else {
                    self.preview = match self.confirm_kind {
                        ConfirmKind::Install => self.install_preview(),
                        ConfirmKind::Remove => self.remove_preview(),
                        _ => String::new(),
                    };
                }
            }
            Action::PageUp => self.preview_scroll = self.preview_scroll.saturating_sub(10),
            Action::PageDown => self.preview_scroll = self.preview_scroll.saturating_add(10),
            Action::Enter => self.screen = self.confirmation_return,
            Action::Continue => {
                self.message = Some(self.i18n.text("message.confirmation_required").to_owned());
            }
            Action::Character('y' | 'Y') => {
                let kind = match self.confirm_kind {
                    ConfirmKind::Install => OperationKind::Install,
                    ConfirmKind::Remove => OperationKind::Remove,
                    ConfirmKind::Update => OperationKind::Update,
                    ConfirmKind::CleanCache => OperationKind::CleanCache,
                };
                self.run_operation(kind, terminal)?;
            }
            Action::Character(_) => {
                self.message = Some(self.i18n.text("message.confirmation_required").to_owned());
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_settings(&mut self, action: Action, terminal: &mut RavenTerminal) -> Result<()> {
        if self.editing_helper_path {
            match action {
                Action::Character(character) if !character.is_control() => {
                    self.helper_path_input.push(character)
                }
                Action::Backspace => {
                    self.helper_path_input.pop();
                }
                Action::Enter => {
                    if !self.helper_path_input.trim().is_empty() {
                        self.config.aur_helper_path = self.helper_path_input.trim().to_owned();
                        self.save_config();
                    }
                    self.editing_helper_path = false;
                }
                Action::Escape => self.editing_helper_path = false,
                _ => {}
            }
            return Ok(());
        }
        let increment = match action {
            Action::Left => -1,
            Action::Right => 1,
            _ => 0,
        };
        match action {
            Action::Up => self.settings_index = self.settings_index.saturating_sub(1),
            Action::Down => self.settings_index = (self.settings_index + 1).min(6),
            Action::Escape => self.screen = Screen::MainMenu,
            Action::Enter => match self.settings_index {
                0 => {
                    self.config.language = self.config.language.toggle();
                    self.i18n = Localization::new(self.config.language)?;
                    self.save_config();
                }
                1 => {
                    self.config.theme = self.config.theme.next();
                    crate::ui::theme::Theme::apply(self.config.theme);
                    terminal.clear()?;
                    self.save_config();
                }
                2 => {
                    self.config.mouse_support = !self.config.mouse_support;
                    terminal::set_mouse(terminal, self.config.mouse_support)?;
                    self.save_config();
                }
                3 => self.adjust_search_delay(1),
                4 => self.adjust_page_size(1),
                5 => self.adjust_cache_threshold(1),
                6 => {
                    self.helper_path_input = self.config.aur_helper_path.clone();
                    self.editing_helper_path = true;
                }
                _ => {}
            },
            Action::Left | Action::Right if increment != 0 => match self.settings_index {
                3 => self.adjust_search_delay(increment),
                4 => self.adjust_page_size(increment),
                5 => self.adjust_cache_threshold(increment),
                0 => {
                    self.config.language = self.config.language.toggle();
                    self.i18n = Localization::new(self.config.language)?;
                    self.save_config();
                }
                1 => {
                    self.config.theme = self.config.theme.next();
                    crate::ui::theme::Theme::apply(self.config.theme);
                    terminal.clear()?;
                    self.save_config();
                }
                2 => {
                    self.config.mouse_support = !self.config.mouse_support;
                    terminal::set_mouse(terminal, self.config.mouse_support)?;
                    self.save_config();
                }
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }

    fn adjust_search_delay(&mut self, direction: i64) {
        self.config.search_delay_ms =
            (self.config.search_delay_ms as i64 + direction * 50).clamp(100, 2_000) as u64;
        self.save_config();
    }

    fn adjust_page_size(&mut self, direction: i64) {
        self.config.results_per_page =
            (self.config.results_per_page as i64 + direction * 5).clamp(5, 100) as usize;
        self.save_config();
    }

    fn adjust_cache_threshold(&mut self, direction: i64) {
        self.config.cache_warning_threshold_gb =
            (self.config.cache_warning_threshold_gb as i64 + direction).clamp(1, 100) as u64;
        self.save_config();
    }

    fn save_config(&mut self) {
        self.message = Some(match self.config.save() {
            Ok(()) => self.i18n.text("settings.saved").to_owned(),
            Err(error) => format!("{}: {error}", self.i18n.text("settings.save_failed")),
        });
    }

    fn handle_local(&mut self, action: Action) {
        if self.editing_package_path {
            match action {
                Action::Character(character) if !character.is_control() => {
                    self.package_path_input.push(character)
                }
                Action::Backspace => {
                    self.package_path_input.pop();
                }
                Action::Escape => self.editing_package_path = false,
                Action::Enter => {
                    let path = PathBuf::from(self.package_path_input.trim());
                    self.editing_package_path = false;
                    self.select_local_package(&path);
                }
                _ => {}
            }
            return;
        }
        match action {
            Action::Character('p' | 'P') => {
                self.package_path_input = self.file_directory.to_string_lossy().into_owned();
                self.editing_package_path = true;
            }
            Action::Up => self.file_index = self.file_index.saturating_sub(1),
            Action::Down if !self.file_entries.is_empty() => {
                self.file_index = (self.file_index + 1).min(self.file_entries.len() - 1)
            }
            Action::PageUp => self.file_index = self.file_index.saturating_sub(10),
            Action::PageDown if !self.file_entries.is_empty() => {
                self.file_index = (self.file_index + 10).min(self.file_entries.len() - 1)
            }
            Action::Enter => {
                if let Some(entry) = self.file_entries.get(self.file_index).cloned() {
                    if entry.is_directory {
                        self.file_directory = entry.path;
                        self.file_index = 0;
                        self.file_offset = 0;
                        if let Err(error) = self.load_file_directory() {
                            self.message = Some(error.to_string());
                        }
                    } else {
                        self.select_local_package(&entry.path);
                    }
                }
            }
            Action::Escape => self.screen = Screen::SourceSelect,
            Action::Refresh => {
                if let Err(error) = self.load_file_directory() {
                    self.message = Some(error.to_string());
                }
            }
            _ => {}
        }
    }

    fn select_local_package(&mut self, path: &Path) {
        match crate::package::local::metadata(path) {
            Ok(package) => {
                if self.selected.iter().any(|selected| {
                    matches!(
                        selected.source,
                        PackageSource::Official | PackageSource::Aur
                    ) && selected.name.eq_ignore_ascii_case(&package.name)
                }) {
                    self.message = Some(self.i18n.text("message.source_conflict").to_owned());
                    return;
                }
                self.selected
                    .retain(|selected| selected.source != PackageSource::Local);
                self.selected.push(package);
                self.prepare_confirmation(ConfirmKind::Install);
            }
            Err(error) => {
                self.message = Some(format!(
                    "{}: {error}",
                    self.i18n.text("message.invalid_path")
                ));
            }
        }
    }

    fn load_file_directory(&mut self) -> Result<()> {
        let mut entries = Vec::new();
        if let Some(parent) = self.file_directory.parent() {
            entries.push(FileEntry {
                name: "..".to_owned(),
                path: parent.to_path_buf(),
                is_directory: true,
            });
        }
        for entry in fs::read_dir(&self.file_directory)? {
            let entry = entry?;
            let path = entry.path();
            let file_type = entry.file_type()?;
            let is_package = file_type.is_file()
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().ends_with(".pkg.tar.zst"));
            if file_type.is_dir() || is_package {
                entries.push(FileEntry {
                    name: entry.file_name().to_string_lossy().into_owned(),
                    path,
                    is_directory: file_type.is_dir(),
                });
            }
        }
        let first_regular_entry = 1.min(entries.len());
        entries[first_regular_entry..].sort_by(|left, right| {
            right
                .is_directory
                .cmp(&left.is_directory)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });
        self.file_entries = entries;
        self.file_index = self
            .file_index
            .min(self.file_entries.len().saturating_sub(1));
        Ok(())
    }

    fn load_installed(&mut self) {
        match crate::package::pacman::installed().and_then(|mut packages| {
            match crate::package::flatpak::installed() {
                Ok(flatpak) => {
                    packages.extend(flatpak);
                    Ok(packages)
                }
                Err(crate::errors::RavenError::MissingCommand(_)) => Ok(packages),
                Err(error) => Err(error),
            }
        }) {
            Ok(packages) => {
                self.installed = packages;
                self.sort_installed();
                self.installed_index = 0;
                self.installed_offset = 0;
                self.message = None;
            }
            Err(error) => {
                self.message = Some(format!("{}: {error}", self.i18n.text("error.installed")));
            }
        }
    }

    pub fn visible_installed(&self) -> Vec<Package> {
        let query = self.query.to_lowercase();
        self.installed
            .iter()
            .filter(|package| {
                query.is_empty()
                    || package.name.to_lowercase().contains(&query)
                    || package.description.to_lowercase().contains(&query)
                    || package.command_reference().to_lowercase().contains(&query)
            })
            .cloned()
            .collect()
    }

    fn cycle_installed_sort(&mut self) {
        self.installed_sort = match self.installed_sort {
            InstalledSort::Name => InstalledSort::Source,
            InstalledSort::Source => InstalledSort::Size,
            InstalledSort::Size => InstalledSort::Name,
        };
        self.sort_installed();
    }

    fn sort_installed(&mut self) {
        match self.installed_sort {
            InstalledSort::Name => self
                .installed
                .sort_by_key(|package| package.name.to_lowercase()),
            InstalledSort::Source => self.installed.sort_by(|left, right| {
                left.source
                    .to_string()
                    .cmp(&right.source.to_string())
                    .then_with(|| left.name.cmp(&right.name))
            }),
            InstalledSort::Size => self.installed.sort_by(|left, right| {
                right
                    .installed_size
                    .unwrap_or(0)
                    .cmp(&left.installed_size.unwrap_or(0))
            }),
        }
    }

    fn toggle_package(&mut self, package: Package) {
        let key = package.selection_key();
        if let Some(index) = self
            .selected
            .iter()
            .position(|selected| selected.selection_key() == key)
        {
            self.selected.remove(index);
            self.selected_index = self
                .selected_index
                .min(self.selected.len().saturating_sub(1));
        } else {
            let name_conflicts = package.source != PackageSource::Flatpak
                && self.selected.iter().any(|selected| {
                    selected.source != PackageSource::Flatpak
                        && selected.name.eq_ignore_ascii_case(&package.name)
                });
            if name_conflicts {
                self.message = Some(self.i18n.text("message.source_conflict").to_owned());
                return;
            }
            self.selected.push(package);
            self.selected_index = self.selected.len() - 1;
        }
    }

    fn clamp_selection(&mut self) {
        self.result_index = self.result_index.min(self.results.len().saturating_sub(1));
        self.selected_index = self
            .selected_index
            .min(self.selected.len().saturating_sub(1));
    }

    fn handle_progress(&mut self, action: Action) {
        if matches!(action, Action::Enter | Action::Escape) {
            self.screen = Screen::MainMenu;
        }
    }

    fn open_dependency(&mut self, kind: DependencyKind) {
        self.dialog_index = 0;
        self.overlay = Some(Overlay::Dependency(kind));
    }

    fn handle_overlay(&mut self, action: Action, terminal: &mut RavenTerminal) -> Result<()> {
        let overlay = self.overlay.expect("overlay checked");
        match overlay {
            Overlay::Help | Overlay::Logs => match action {
                Action::Escape => self.overlay = None,
                Action::Up if overlay == Overlay::Logs => {
                    self.log_scroll = self.log_scroll.saturating_sub(1)
                }
                Action::Down if overlay == Overlay::Logs => {
                    self.log_scroll = self.log_scroll.saturating_add(1)
                }
                Action::PageUp if overlay == Overlay::Logs => {
                    self.log_scroll = self.log_scroll.saturating_sub(10)
                }
                Action::PageDown if overlay == Overlay::Logs => {
                    self.log_scroll = self.log_scroll.saturating_add(10)
                }
                _ => {}
            },
            Overlay::Dependency(kind) => match action {
                Action::Escape => self.overlay = None,
                Action::Left | Action::Right | Action::Up | Action::Down | Action::Tab => {
                    self.dialog_index = 1 - self.dialog_index
                }
                Action::Enter if self.dialog_index == 0 => {
                    self.overlay = None;
                    let operation = match kind {
                        DependencyKind::Yay => OperationKind::InstallYay,
                        DependencyKind::Flatpak => OperationKind::InstallFlatpak,
                        DependencyKind::Flathub => OperationKind::AddFlathub,
                    };
                    self.run_operation(operation, terminal)?;
                }
                Action::Enter => self.overlay = None,
                _ => {}
            },
            Overlay::CacheWarning => match action {
                Action::Escape => {
                    self.cache_dismissed_for_session = true;
                    self.overlay = None;
                }
                Action::Left | Action::Up => {
                    self.dialog_index = self.dialog_index.saturating_sub(1)
                }
                Action::Right | Action::Down | Action::Tab => {
                    self.dialog_index = (self.dialog_index + 1).min(2)
                }
                Action::Enter => match self.dialog_index {
                    0 => {
                        self.overlay = None;
                        if crate::package::command_exists("paccache") {
                            self.confirm_kind = ConfirmKind::CleanCache;
                            self.confirmation_return = Screen::MainMenu;
                            self.preview.clear();
                            self.message = None;
                            self.screen = Screen::Confirmation;
                        } else {
                            self.message = Some(self.i18n.text("cache.missing").to_owned());
                        }
                    }
                    1 => {
                        self.cache_dismissed_for_session = true;
                        self.cache_remind_after = None;
                        self.overlay = None;
                    }
                    _ => {
                        self.cache_dismissed_for_session = true;
                        self.cache_remind_after =
                            Some(Instant::now() + Duration::from_secs(30 * 60));
                        self.overlay = None;
                    }
                },
                _ => {}
            },
        }
        Ok(())
    }

    fn run_operation(&mut self, kind: OperationKind, terminal: &mut RavenTerminal) -> Result<()> {
        if kind == OperationKind::InstallYay && !self.yay_prerequisites_ready() {
            self.message = Some(self.i18n.text("dependency.prerequisites").to_owned());
            return Ok(());
        }
        let total = match kind {
            OperationKind::Install | OperationKind::Remove => self.selected.len(),
            OperationKind::Update => self.updates.len(),
            _ => 0,
        };
        let source = if kind == OperationKind::Update {
            self.updates
                .first()
                .map(|update| update.source)
                .filter(|source| self.updates.iter().all(|update| update.source == *source))
        } else {
            self.selected
                .first()
                .map(|package| package.source)
                .filter(|source| {
                    self.selected
                        .iter()
                        .all(|package| package.source == *source)
                })
        };
        self.operation = Some(OperationSummary {
            kind,
            success: false,
            finished: false,
            total,
            completed: None,
            source,
            current_package: if kind == OperationKind::Update {
                self.updates.first().map(|update| update.name.clone())
            } else {
                self.selected.first().map(|package| package.name.clone())
            },
        });
        self.screen = Screen::Progress;
        terminal.draw(|frame| {
            let mut hits = Vec::new();
            crate::ui::render(frame, self, &mut hits);
        })?;
        terminal::suspend(terminal)?;
        let output = sudo::execute(kind, &self.selected, self.remove_dependencies, &self.config);
        println!("\n{}", self.i18n.text("operation.exit_notice"));
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        terminal::resume(terminal, self.config.mouse_support)?;
        self.apply_operation_output(kind, total, source, output);
        Ok(())
    }

    fn apply_operation_output(
        &mut self,
        kind: OperationKind,
        total: usize,
        source: Option<PackageSource>,
        output: OperationOutput,
    ) {
        let success = output.success;
        self.operation_log = output.log;
        self.log_scroll = 0;
        self.operation = Some(OperationSummary {
            kind,
            success,
            finished: true,
            total,
            completed: if success && kind == OperationKind::Update {
                Some(total)
            } else {
                output.completed_packages
            },
            source,
            current_package: None,
        });
        self.history.push(HistoryEntry { kind, success });
        self.message = Some(
            self.i18n
                .text(if success {
                    "status.operation_success"
                } else {
                    "status.operation_failed"
                })
                .to_owned(),
        );
        if success && matches!(kind, OperationKind::Install | OperationKind::Remove) {
            self.selected.clear();
            self.load_installed();
        }
        self.screen = Screen::Progress;
    }

    fn yay_prerequisites_ready(&mut self) -> bool {
        crate::package::command_exists("git")
            && crate::package::command_exists("makepkg")
            && crate::system::dependencies::git_installed()
            && crate::system::dependencies::base_devel_installed()
    }

    fn handle_mouse(&mut self, mouse: MouseEvent, terminal: &mut RavenTerminal) -> Result<()> {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let position = Position::new(mouse.column, mouse.row);
                if let Some(hit) = self
                    .hit_areas
                    .iter()
                    .find(|hit| hit.area.contains(position))
                    .cloned()
                {
                    self.handle_click(hit.action, terminal)?;
                }
            }
            MouseEventKind::ScrollUp => self.handle_action(Action::Up, terminal)?,
            MouseEventKind::ScrollDown => self.handle_action(Action::Down, terminal)?,
            _ => {}
        }
        Ok(())
    }

    fn handle_click(&mut self, action: ClickAction, terminal: &mut RavenTerminal) -> Result<()> {
        match action {
            ClickAction::Main(index) => {
                self.main_index = index;
                self.activate_main();
            }
            ClickAction::Source(index) => {
                self.source_index = index;
                self.activate_source();
            }
            ClickAction::Result(index) => {
                self.result_index = index;
                if let Some(package) = self.results.get(index).cloned() {
                    self.start_details(package, Screen::Search);
                }
            }
            ClickAction::Installed(index) => {
                self.installed_index = index;
                if let Some(package) = self.visible_installed().get(index).cloned() {
                    let return_screen = self.screen;
                    self.start_details(package, return_screen);
                }
            }
            ClickAction::Selected(index) => {
                self.selected_index = index;
                if index < self.selected.len() {
                    self.selected.remove(index);
                    if self.screen == Screen::Confirmation {
                        self.preview = match self.confirm_kind {
                            ConfirmKind::Install => self.install_preview(),
                            ConfirmKind::Remove => self.remove_preview(),
                            _ => String::new(),
                        };
                        if self.selected.is_empty() {
                            self.screen = self.confirmation_return;
                        }
                    }
                }
            }
            ClickAction::Setting(index) => {
                self.settings_index = index;
                self.handle_action(Action::Enter, terminal)?;
            }
            ClickAction::File(index) => {
                self.file_index = index;
                self.handle_action(Action::Enter, terminal)?;
            }
            ClickAction::Dialog(index) => {
                self.dialog_index = index;
                self.handle_action(Action::Enter, terminal)?;
            }
            ClickAction::Confirm => self.handle_action(Action::Character('y'), terminal)?,
            ClickAction::Back => self.handle_action(Action::Escape, terminal)?,
            ClickAction::Update => {
                if !self.updates.is_empty() {
                    self.confirm_kind = ConfirmKind::Update;
                    self.screen = Screen::Confirmation;
                }
            }
        }
        Ok(())
    }

    pub fn confirmation_question(&self) -> String {
        match self.confirm_kind {
            ConfirmKind::Install | ConfirmKind::Remove if self.selected.len() == 1 => {
                let key = if self.confirm_kind == ConfirmKind::Install {
                    "confirm.install_one"
                } else {
                    "confirm.remove_one"
                };
                self.i18n
                    .replace(key, &[("package", self.selected[0].name.as_str())])
            }
            ConfirmKind::Install | ConfirmKind::Remove => {
                let key = if self.confirm_kind == ConfirmKind::Install {
                    "confirm.install_many"
                } else {
                    "confirm.remove_many"
                };
                self.i18n
                    .replace(key, &[("count", &self.selected.len().to_string())])
            }
            ConfirmKind::Update => self.i18n.text("confirm.update_question").to_owned(),
            ConfirmKind::CleanCache => self.i18n.text("confirm.cache_question").to_owned(),
        }
    }

    pub fn operation_name(&self, kind: OperationKind) -> &str {
        self.i18n.text(match kind {
            OperationKind::Install => "operation.install",
            OperationKind::Remove => "operation.remove",
            OperationKind::Update => "operation.update",
            OperationKind::CleanCache => "operation.cache",
            OperationKind::InstallYay => "operation.yay",
            OperationKind::InstallFlatpak => "operation.flatpak",
            OperationKind::AddFlathub => "operation.flathub",
        })
    }

    pub fn history_name(&self, kind: OperationKind) -> &str {
        self.i18n.text(match kind {
            OperationKind::Install => "history.install",
            OperationKind::Remove => "history.remove",
            OperationKind::Update => "history.update",
            OperationKind::CleanCache => "history.cache",
            OperationKind::InstallYay => "operation.yay",
            OperationKind::InstallFlatpak => "operation.flatpak",
            OperationKind::AddFlathub => "operation.flathub",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let config = Config {
            language: crate::config::Language::English,
            ..Config::default()
        };
        App::new(config).unwrap()
    }

    #[test]
    fn multiple_selection_toggles_without_duplicates() {
        let mut app = app();
        let package = Package::new("demo", PackageSource::Official);
        app.toggle_package(package.clone());
        app.toggle_package(package.clone());
        assert!(app.selected.is_empty());
        app.toggle_package(package);
        app.toggle_package(Package::new("demo", PackageSource::Aur));
        assert_eq!(app.selected.len(), 1);
        assert!(app.message.is_some());
        app.toggle_package(Package::new("other", PackageSource::Aur));
        assert_eq!(app.selected.len(), 2);
    }

    #[test]
    fn installed_filter_checks_name_and_description() {
        let mut app = app();
        let mut package = Package::new("raven", PackageSource::Official);
        package.description = "Package manager".into();
        app.installed = vec![package, Package::new("other", PackageSource::Official)];
        app.query = "manager".into();
        assert_eq!(app.visible_installed().len(), 1);
    }

    #[test]
    fn confirmation_requires_selection() {
        let mut app = app();
        app.prepare_confirmation(ConfirmKind::Install);
        assert_ne!(app.screen, Screen::Confirmation);
        assert!(app.message.is_some());
    }

    #[test]
    fn confirmation_question_names_the_package() {
        let mut app = app();
        app.selected = vec![Package::new("Discord", PackageSource::Official)];
        app.confirm_kind = ConfirmKind::Install;
        assert_eq!(
            app.confirmation_question(),
            "Install package Discord? [y/N]"
        );
        app.confirm_kind = ConfirmKind::Remove;
        assert_eq!(app.confirmation_question(), "Remove package Discord? [y/N]");
    }

    #[test]
    fn enter_does_not_confirm_and_n_cancels_without_running_commands() {
        let mut app = app();
        app.screen = Screen::Confirmation;
        app.confirmation_return = Screen::Details;
        app.confirm_kind = ConfirmKind::Install;
        app.selected = vec![Package::new("Discord", PackageSource::Official)];
        let backend = ratatui::backend::CrosstermBackend::new(std::io::stdout());
        let mut terminal = ratatui::Terminal::new(backend).unwrap();

        app.handle_confirmation(Action::Continue, &mut terminal)
            .unwrap();
        assert_eq!(app.screen, Screen::Confirmation);
        assert!(app.message.is_some());
        app.handle_confirmation(Action::Enter, &mut terminal)
            .unwrap();
        assert_eq!(app.screen, Screen::Details);
        app.screen = Screen::Confirmation;
        app.handle_confirmation(Action::Character('n'), &mut terminal)
            .unwrap();
        assert_eq!(app.screen, Screen::Details);
    }
}
