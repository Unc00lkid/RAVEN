use ratatui::layout::{Constraint, Layout, Rect};

pub fn application(area: Rect, compact_logo: bool) -> (Rect, Rect, Rect) {
    let vertical = Layout::vertical([
        Constraint::Length(if compact_logo {
            2
        } else {
            crate::ui::components::logo::FULL_HEIGHT
        }),
        Constraint::Min(1),
        Constraint::Length(2),
    ])
    .split(area);
    (vertical[0], vertical[1], vertical[2])
}

pub fn centered(width: u16, height: u16, area: Rect) -> Rect {
    let vertical = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(height.min(area.height)),
        Constraint::Fill(1),
    ])
    .split(area);
    Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(width.min(area.width)),
        Constraint::Fill(1),
    ])
    .split(vertical[1])[1]
}
