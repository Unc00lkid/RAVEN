use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, MouseEvent};
use std::io;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Enter,
    Escape,
    Tab,
    BackTab,
    Backspace,
    Character(char),
    Help,
    Logs,
    Refresh,
    Continue,
    Quit,
    Other,
}

#[derive(Debug)]
pub enum InputEvent {
    Action(Action),
    Mouse(MouseEvent),
    Resize,
}

pub fn next(timeout: Duration) -> io::Result<Option<InputEvent>> {
    if !event::poll(timeout)? {
        return Ok(None);
    }
    Ok(match event::read()? {
        Event::Key(key) => Some(InputEvent::Action(map_key(key))),
        Event::Mouse(mouse) => Some(InputEvent::Mouse(mouse)),
        Event::Resize(_, _) => Some(InputEvent::Resize),
        _ => None,
    })
}

pub fn map_key(key: KeyEvent) -> Action {
    if key.kind == KeyEventKind::Release {
        return Action::Other;
    }
    match key.code {
        KeyCode::Up => Action::Up,
        KeyCode::Down => Action::Down,
        KeyCode::Left => Action::Left,
        KeyCode::Right => Action::Right,
        KeyCode::PageUp => Action::PageUp,
        KeyCode::PageDown => Action::PageDown,
        KeyCode::Enter => Action::Enter,
        KeyCode::Esc => Action::Escape,
        KeyCode::Tab => Action::Tab,
        KeyCode::BackTab => Action::BackTab,
        KeyCode::Backspace => Action::Backspace,
        KeyCode::Char(character) => Action::Character(character),
        KeyCode::F(1) => Action::Help,
        KeyCode::F(2) => Action::Logs,
        KeyCode::F(5) => Action::Refresh,
        KeyCode::F(6) => Action::Continue,
        KeyCode::F(10) => Action::Quit,
        _ => Action::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;

    #[test]
    fn global_keys_are_consistent() {
        assert_eq!(
            map_key(KeyEvent::new(KeyCode::F(10), KeyModifiers::NONE)),
            Action::Quit
        );
        assert_eq!(
            map_key(KeyEvent::new(KeyCode::F(5), KeyModifiers::NONE)),
            Action::Refresh
        );
        assert_eq!(
            map_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
            Action::Escape
        );
    }
}
