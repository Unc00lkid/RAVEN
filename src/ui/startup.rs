use crate::terminal::RavenTerminal;
use crate::ui::layout::centered;
use crate::ui::theme::Theme;
use anyhow::Result;
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;
use std::thread;
use std::time::Duration;

const STARTUP_ART: &str = include_str!("../../assets/the_jason.txt");
const FRAME_COUNT: usize = 90;

pub fn play(terminal: &mut RavenTerminal) -> Result<()> {
    terminal.clear()?;
    let total_cells = STARTUP_ART
        .lines()
        .map(|line| line.chars().count())
        .sum::<usize>();
    for frame_index in 0..=FRAME_COUNT {
        let visible_cells = frame_index * total_cells / FRAME_COUNT;
        terminal.draw(|frame| render(frame, visible_cells))?;
        thread::sleep(Duration::from_millis(15));
    }
    thread::sleep(Duration::from_millis(250));
    Ok(())
}

fn render(frame: &mut Frame, mut visible_cells: usize) {
    let area = frame.area();
    frame.render_widget(Block::default().style(Theme::base()), area);
    let art_height = STARTUP_ART.lines().count() as u16;
    let art_width = STARTUP_ART
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let art_area = centered(area.width, art_height, area);
    let lines = STARTUP_ART
        .lines()
        .map(|line| {
            let visible = visible_cells.min(line.chars().count());
            visible_cells = visible_cells.saturating_sub(line.chars().count());
            let partial = line.chars().take(visible).collect::<String>();
            Line::styled(format!("{partial:<art_width$}"), Theme::title())
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(ratatui::layout::Alignment::Center)
            .style(Theme::base()),
        art_area,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn startup_reveals_ascii_art_progressively() {
        let total_cells = STARTUP_ART
            .lines()
            .map(|line| line.chars().count())
            .sum::<usize>();
        let expected_hashes = STARTUP_ART.matches('#').count();
        let mut counts = Vec::new();
        for visible in [total_cells / 2, total_cells] {
            let backend = TestBackend::new(80, 20);
            let mut terminal = Terminal::new(backend).unwrap();
            terminal.draw(|frame| render(frame, visible)).unwrap();
            counts.push(
                terminal
                    .backend()
                    .buffer()
                    .content()
                    .iter()
                    .filter(|cell| cell.symbol() == "#")
                    .count(),
            );
        }
        assert!(counts[0] > 0 && counts[0] < expected_hashes);
        assert_eq!(counts[1], expected_hashes);
    }

    #[test]
    fn startup_keeps_art_position_stable() {
        let mut first_positions = Vec::new();
        for visible in [1, usize::MAX] {
            let backend = TestBackend::new(80, 20);
            let mut terminal = Terminal::new(backend).unwrap();
            terminal.draw(|frame| render(frame, visible)).unwrap();
            let buffer = terminal.backend().buffer();
            let position = buffer
                .content()
                .iter()
                .position(|cell| cell.symbol() == "#")
                .unwrap();
            first_positions.push((position as u16 % 80, position as u16 / 80));
        }
        assert_eq!(first_positions[0], first_positions[1]);
    }

    #[test]
    fn startup_fits_a_small_terminal() {
        let backend = TestBackend::new(30, 8);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| render(frame, usize::MAX)).unwrap();
    }
}
