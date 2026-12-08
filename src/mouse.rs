//! mouse wheel and click support.
//!
//! on by default (turn off with `mouse: false` in `config.ron`). gitui asks the terminal for mouse
//! events, so the wheel moves the view instead of the terminal sending
//! arrow keys, and a left click can select an item. the down side: normal text select in the terminal then
//! needs shift+drag.

use crate::{components::Direction, config::Config};
use anyhow::Result;
use crossterm::{
	event::{
		DisableMouseCapture, EnableMouseCapture, Event, MouseButton,
		MouseEventKind,
	},
	ExecutableCommand,
};
use ratatui::layout::{Position, Rect};
use std::{
	io,
	sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

static ENABLED: AtomicBool = AtomicBool::new(true);
static SCROLL_LINES: AtomicUsize = AtomicUsize::new(3);

/// store the mouse settings. call once at start.
pub fn init(config: &Config) {
	ENABLED.store(config.mouse, Ordering::Relaxed);
	SCROLL_LINES.store(config.mouse_scroll_lines, Ordering::Relaxed);
}

/// lines to move per wheel step
pub fn scroll_lines() -> usize {
	SCROLL_LINES.load(Ordering::Relaxed)
}

/// ask the terminal for mouse events, if mouse is turned on
pub fn start_capture() -> Result<()> {
	if ENABLED.load(Ordering::Relaxed) {
		io::stdout().execute(EnableMouseCapture)?;
	}
	Ok(())
}

/// give the mouse back to the terminal, if mouse is turned on
pub fn stop_capture() -> Result<()> {
	if ENABLED.load(Ordering::Relaxed) {
		io::stdout().execute(DisableMouseCapture)?;
	}
	Ok(())
}

/// true for events we want to keep: all non-mouse events, and
/// wheel up/down and left press when mouse is turned on.
/// all other mouse events (move, release, drag, other buttons)
/// are dropped.
pub fn is_wanted(ev: &Event) -> bool {
	match ev {
		Event::Mouse(_) => {
			ENABLED.load(Ordering::Relaxed)
				&& (is_wheel(ev) || is_left_click(ev))
		}
		_ => true,
	}
}

/// if `ev` is a wheel step with the pointer inside `area`,
/// return the scroll direction
pub fn wheel_in(ev: &Event, area: Rect) -> Option<Direction> {
	let Event::Mouse(m) = ev else {
		return None;
	};

	let dir = match m.kind {
		MouseEventKind::ScrollUp => Direction::Up,
		MouseEventKind::ScrollDown => Direction::Down,
		_ => return None,
	};

	area.contains(Position::new(m.column, m.row)).then_some(dir)
}

/// if `ev` is a left press with the pointer inside `area`,
/// return where the pointer is (screen position)
pub fn left_click_in(ev: &Event, area: Rect) -> Option<Position> {
	let Event::Mouse(m) = ev else {
		return None;
	};

	let pos = Position::new(m.column, m.row);
	(is_left_click(ev) && area.contains(pos)).then_some(pos)
}

/// true if `ev` is a left press (anywhere on screen)
const fn is_left_click(ev: &Event) -> bool {
	matches!(
		ev,
		Event::Mouse(m)
			if matches!(m.kind, MouseEventKind::Down(MouseButton::Left))
	)
}

/// true if `ev` is any mouse event
pub const fn is_mouse(ev: &Event) -> bool {
	matches!(ev, Event::Mouse(_))
}

/// true if `ev` is a wheel step (anywhere on screen)
pub const fn is_wheel(ev: &Event) -> bool {
	matches!(
		ev,
		Event::Mouse(m) if matches!(
			m.kind,
			MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
		)
	)
}

/// new top line after scrolling `lines` in `dir`, kept in `0..=max_top`
pub fn scroll_top(
	top: usize,
	dir: Direction,
	lines: usize,
	max_top: usize,
) -> usize {
	match dir {
		Direction::Up => top.saturating_sub(lines),
		Direction::Down => top.saturating_add(lines).min(max_top),
	}
}

/// move `selection` by `lines` in `dir`, kept in `0..=max`.
/// used with `scroll_top` so the cursor keeps its row on screen.
pub fn shift_selection(
	selection: usize,
	dir: Direction,
	lines: usize,
	max: usize,
) -> usize {
	match dir {
		Direction::Up => selection.saturating_sub(lines),
		Direction::Down => selection.saturating_add(lines).min(max),
	}
}

/// keep `selection` inside the view `top..top + height`
pub fn clamp_selection(
	selection: usize,
	top: usize,
	height: usize,
) -> usize {
	let bottom = top.saturating_add(height.saturating_sub(1));
	selection.clamp(top, bottom.max(top))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crossterm::event::{KeyModifiers, MouseEvent};

	fn mouse(kind: MouseEventKind, column: u16, row: u16) -> Event {
		Event::Mouse(MouseEvent {
			kind,
			column,
			row,
			modifiers: KeyModifiers::NONE,
		})
	}

	#[test]
	fn test_wheel_in_area() {
		let area = Rect::new(10, 10, 5, 5);
		let ev = mouse(MouseEventKind::ScrollDown, 12, 12);
		assert_eq!(wheel_in(&ev, area), Some(Direction::Down));

		let ev = mouse(MouseEventKind::ScrollUp, 10, 14);
		assert_eq!(wheel_in(&ev, area), Some(Direction::Up));
	}

	#[test]
	fn test_wheel_outside_area() {
		let area = Rect::new(10, 10, 5, 5);
		let ev = mouse(MouseEventKind::ScrollDown, 15, 12);
		assert_eq!(wheel_in(&ev, area), None);
	}

	#[test]
	fn test_not_wheel() {
		let area = Rect::new(0, 0, 50, 50);
		let ev = mouse(MouseEventKind::Moved, 1, 1);
		assert_eq!(wheel_in(&ev, area), None);
		assert!(!is_wanted(&ev));
		assert!(!is_wheel(&ev));
	}

	#[test]
	fn test_left_click_in_area() {
		let area = Rect::new(10, 10, 5, 5);
		let ev =
			mouse(MouseEventKind::Down(MouseButton::Left), 12, 13);
		assert_eq!(
			left_click_in(&ev, area),
			Some(Position::new(12, 13))
		);
		assert!(is_mouse(&ev));

		// outside the area
		let ev =
			mouse(MouseEventKind::Down(MouseButton::Left), 15, 13);
		assert_eq!(left_click_in(&ev, area), None);
	}

	#[test]
	fn test_other_clicks_ignored() {
		let area = Rect::new(0, 0, 50, 50);
		for kind in [
			MouseEventKind::Down(MouseButton::Right),
			MouseEventKind::Down(MouseButton::Middle),
			MouseEventKind::Up(MouseButton::Left),
			MouseEventKind::Drag(MouseButton::Left),
		] {
			let ev = mouse(kind, 1, 1);
			assert_eq!(left_click_in(&ev, area), None);
			assert!(!is_left_click(&ev));
		}
	}

	#[test]
	fn test_scroll_top() {
		assert_eq!(scroll_top(5, Direction::Down, 3, 100), 8);
		assert_eq!(scroll_top(99, Direction::Down, 3, 100), 100);
		assert_eq!(scroll_top(2, Direction::Up, 3, 100), 0);
	}

	#[test]
	fn test_shift_selection() {
		assert_eq!(shift_selection(5, Direction::Down, 3, 100), 8);
		assert_eq!(shift_selection(5, Direction::Up, 3, 100), 2);
		// stop at the first and last item
		assert_eq!(shift_selection(1, Direction::Up, 3, 100), 0);
		assert_eq!(shift_selection(99, Direction::Down, 3, 100), 100);
	}

	#[test]
	fn test_clamp_selection() {
		// view shows lines 10..20
		assert_eq!(clamp_selection(5, 10, 10), 10);
		assert_eq!(clamp_selection(15, 10, 10), 15);
		assert_eq!(clamp_selection(25, 10, 10), 19);
		// zero height must not panic
		assert_eq!(clamp_selection(25, 10, 0), 10);
	}
}
