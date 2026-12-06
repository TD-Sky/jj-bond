use std::fmt::Display;

use enumflags2::BitFlag;
use ratatui::{
    buffer::Buffer,
    crossterm::event::{MouseButton, MouseEvent, MouseEventKind},
    layout::{Constraint, Flex, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Clear, Widget},
};
use ratzgo::core::Component;
use thin_cell::unsync::ThinCell;

use crate::utils::tui_which_key::{WhichKey, key_seq};

/// The yazi-style list of what the current prefix can still become.
///
/// It places nothing itself and draws no border: the area it renders into is whatever the
/// caller gives it (a `block()` wrapper hands it the inner area, already stripped of the
/// border ring; all border accounting lives with the caller). Rows are dealt row-major
/// (left to right then down) into as many fixed-width columns as fit the area's width. A
/// left click inside it cancels the sequence; it never takes keys, which the
/// `WithWhichKey` layer above the tree already owns while a prefix is in progress.
pub struct WhichKeyPopup<M>
where
    M: BitFlag,
{
    which_key: ThinCell<WhichKey<M>>,
    area: Rect,
}

impl<M> std::fmt::Debug for WhichKeyPopup<M>
where
    M: BitFlag,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WhichKeyPopup")
            .field("which_key", &self.which_key)
            .field("area", &self.area)
            .finish()
    }
}

impl<M> WhichKeyPopup<M>
where
    M: BitFlag,
{
    pub fn new(which_key: ThinCell<WhichKey<M>>) -> Self {
        Self {
            which_key,
            area: Rect::ZERO,
        }
    }
}

impl<M> WhichKeyPopup<M>
where
    M: BitFlag + PartialEq + Display,
{
    /// The rows: each candidate's remaining keys, an arrow, then its description. Empty
    /// when no prefix is in progress.
    pub fn lines(&self) -> Vec<Line<'static>> {
        let state = self.which_key.borrow();
        let current = state.current();
        let mut lines = Vec::new();

        for (_mode, map) in state.candidates() {
            lines.push(Line::from(vec![
                Span::raw(format!("   {}", key_seq(&map.on[current.len()..])))
                    .style(Style::new().fg(Color::Cyan)),
                Span::raw(" → ").style(Style::new().fg(Color::DarkGray)),
                Span::raw(map.desc.clone()).style(Style::new().fg(Color::Gray)),
            ]));
        }

        lines
    }

    /// The column width and row count: the widest row plus one padding column, and the
    /// number of rows. `(0, 0)` while there is no prefix.
    pub fn metrics(&self) -> (u16, usize) {
        let lines = self.lines();

        if lines.is_empty() {
            return (0, 0);
        }

        let widest = lines.iter().map(|v| v.width()).max().unwrap_or_default();
        (
            u16::try_from(widest.saturating_add(1)).unwrap_or(u16::MAX),
            lines.len(),
        )
    }
}

impl<Message, M> Component<Message> for WhichKeyPopup<M>
where
    M: BitFlag + PartialEq + Display,
{
    fn activity(&self) -> bool {
        false
    }

    /// The box that was given to [`Component::render`], not a rect worked out here.
    fn area(&self) -> Rect {
        self.area
    }

    fn set_area(&mut self, area: Rect) {
        self.area = area;
    }

    fn handle_mouse(&mut self, mouse: &MouseEvent) -> Option<Message> {
        if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
            self.which_key.borrow().clear();
        }

        None
    }

    fn adapt(&mut self, buf: &mut Buffer) {
        let rect = self.area;
        if rect.is_empty() {
            return;
        }

        let lines = self.lines();
        if lines.is_empty() {
            return;
        }

        // the popup floats over whatever is under it: wipe the area before drawing its
        // own cells. the border is the caller's business - the ratzgo `block()` wrapper
        // hands us the inner area, already stripped of the border ring
        Clear.render(rect, buf);

        let widest = lines.iter().map(|v| v.width()).max().unwrap_or_default();
        let w = widest.saturating_add(1);
        let g = 1;
        let n = ((usize::from(rect.width) + g) / (w + g)).max(1);
        let col_width = u16::try_from(w).unwrap_or(u16::MAX);
        let areas = Layout::horizontal(vec![Constraint::Length(col_width); n])
            .flex(Flex::Start)
            .spacing(g as u16)
            .split(rect);
        let h = usize::from(rect.height);
        for (i, area) in areas.iter().enumerate() {
            for (row, line) in lines.iter().skip(i).step_by(n).take(h).enumerate() {
                line.render(
                    Rect {
                        x: area.x,
                        y: area.y + row as u16,
                        width: area.width,
                        height: 1,
                    },
                    buf,
                );
            }
        }
    }
}
