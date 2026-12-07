mod app;
mod config;
mod errors;
mod events;
mod localization;
mod package;
mod system;
mod terminal;
mod ui;

use app::App;
use config::Config;
use std::process::Command;

fn main() {
    terminal::install_panic_hook();
    if let Err(error) = run() {
        terminal::restore_best_effort();
        eprintln!("RAVEN: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> anyhow::Result<()> {
    if running_as_root() {
        anyhow::bail!("do not run RAVEN as root; start it as a normal user and let sudo ask for privileges only when needed");
    }
    if !terminal::stdin_is_terminal() {
        anyhow::bail!("raven must be run in an interactive terminal");
    }
    let config = Config::load()?;
    ui::theme::Theme::apply(config.theme);
    let _guard = terminal::TerminalGuard;
    let mut terminal = terminal::initialize(config.mouse_support)?;
    let play_animation = std::env::args_os().len() == 1
        && std::env::var_os("RAVEN_INTERNAL").is_none()
        && std::env::var_os("RAVEN_SKIP_ANIMATION").is_none();
    if play_animation {
        ui::startup::play(&mut terminal)?;
    }
    let mut app = App::new(config)?;
    app.run(&mut terminal)?;
    terminal::suspend(&mut terminal)?;
    Ok(())
}

fn running_as_root() -> bool {
    Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .is_some_and(|output| String::from_utf8_lossy(&output.stdout).trim() == "0")
}
