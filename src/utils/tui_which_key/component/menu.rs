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

pub struct WhichKeyMenu<M>
where
    M: BitFlag,
{
    which_key: ThinCell<WhichKey<M>>,
    area: Rect,
}

impl<M> std::fmt::Debug for WhichKeyMenu<M>
where
    M: BitFlag,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WhichKeyMenu")
            .field("which_key", &self.which_key)
            .field("area", &self.area)
            .finish()
    }
}

impl<M> WhichKeyMenu<M>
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

impl<M> WhichKeyMenu<M>
where
    M: BitFlag + PartialEq + Display,
{
    pub fn candidates(&self) -> Vec<Line<'static>> {
        let state = self.which_key.borrow();
        let current = state.current();

        state
            .candidates()
            .iter()
            .map(|(_, m)| {
                Line::from(vec![
                    Span::raw(format!("   {}", key_seq(&m.on[current.len()..])))
                        .style(Style::new().fg(Color::Cyan)),
                    Span::raw(" → ").style(Style::new().fg(Color::DarkGray)),
                    Span::raw(m.desc.clone()).style(Style::new().fg(Color::Gray)),
                ])
            })
            .collect()
    }

    pub fn has_candidates(&self) -> bool {
        !self.which_key.borrow().candidates().is_empty()
    }
}

impl<Message, M> Component<Message> for WhichKeyMenu<M>
where
    M: BitFlag + PartialEq + Display,
{
    fn activity(&self) -> bool {
        false
    }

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
        let area = self.area;
        if area.is_empty() {
            return;
        }

        let lines = self.candidates();
        if lines.is_empty() {
            return;
        }

        Clear.render(area, buf);

        let spacing = 1;
        let (n_col, col_width) = {
            let col_right_padding = 1;
            let col_widest = lines.iter().map(|v| v.width()).max().unwrap_or_default();
            let col_width = col_widest + col_right_padding;
            (
                /*
                 * ## n_col
                 *
                 * `k` columns cost, in cells:
                 *
                 * $ k * col_width + (k - 1) * spacing = k * (col_width + 1) - 1 $
                 *
                 * They all fit when that cost stays within `area.width`, which rearranges to:
                 *
                 * $ k <= (area.width + 1) / (col_width + 1) $
                 *
                 * Why the `+1` on `area.width`:
                 * the last column has no spacing cell after it,
                 * so the true cost is `k * (col_width + 1) - 1`.
                 * Adding one back before dividing means a width
                 * that fits the columns exactly still counts.
                 * Without it, `area.width = 7` with `col_width = 3` would
                 * report 1 column instead of the 2 that really fit `(3 + 1 + 3 = 7)`.
                 *
                 * `1.max` keeps one clipped column alive on areas narrower than `col_width`.
                 * */
                1.max((area.width as usize + 1) / (col_width + spacing)),
                col_width.try_into().unwrap_or(u16::MAX),
            )
        };
        let areas = Layout::horizontal(vec![Constraint::Length(col_width); n_col])
            .flex(Flex::Start)
            .spacing(spacing as u16)
            .split(area);
        let viewport_height = area.height.into();

        /*
         * lines (len=26):
         * [a b c d e , f g h i j , k l m n o , p q r s t , u v w x y , z]
         *   |
         *   | viewport_height=3
         *   ↓
         * render (cols=5, rows=3):
         * [ a b c d e ]
         * [ f g h i j ]
         * [ k l m n o ]
         *
         * */
        for (viewport_row, col) in lines.chunks(n_col).take(viewport_height).enumerate() {
            for (area, line) in areas.iter().zip(col) {
                line.render(
                    Rect {
                        x: area.x,
                        y: area.y + viewport_row as u16,
                        width: area.width,
                        height: 1,
                    },
                    buf,
                );
            }
        }
    }
}
