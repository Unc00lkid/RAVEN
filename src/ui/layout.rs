use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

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

/// Returns an area of the requested height centered vertically inside `area`.
/// If the content does not fit, the full area is preserved for scrolling.
pub fn vertical_content(area: Rect, content_height: u16) -> Rect {
    let height = content_height.min(area.height);
    Rect::new(
        area.x,
        area.y + area.height.saturating_sub(height) / 2,
        area.width,
        height,
    )
}

/// Estimates Ratatui's wrapped height using display width rather than bytes.
pub fn wrapped_height(lines: &[Line<'_>], width: u16) -> u16 {
    let width = width.max(1) as usize;
    lines
        .iter()
        .map(|line| line.width().max(1).div_ceil(width) as u16)
        .sum()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_content_centers_dynamically_and_preserves_scroll_area() {
        let area = Rect::new(2, 3, 40, 20);
        assert_eq!(vertical_content(area, 4), Rect::new(2, 11, 40, 4));
        assert_eq!(vertical_content(area, 30), area);
        assert_eq!(wrapped_height(&[Line::raw("abcd"), Line::raw("xy")], 2), 3);
    }
}
