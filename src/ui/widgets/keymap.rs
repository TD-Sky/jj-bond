use std::{cell::Cell, collections::HashMap, rc::Rc, sync::LazyLock};

use ratatui::{
    crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEventKind},
    layout::{Constraint, Rect},
    style::{Color, Modifier, Style},
    widgets::Cell as TableCell,
};
use ratzgo::{
    component::{BorderType, Row, ScrollbarParams, TableState, block, scrollbar, table},
    core::{BindArea, Component, OnKeyBuilder, RatPosition},
    scroll::ScrollAction,
};
use serde::Deserialize;

use crate::ui::HelpMsg;

static KEYMAP: LazyLock<HashMap<&'static str, Vec<KeyMapItem>>> = LazyLock::new(|| {
    toml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/templates/keymap.toml"
    )))
    .unwrap_or_default()
});

pub fn keymap_at(page: &str) -> &[KeyMapItem] {
    &KEYMAP[page]
}

pub fn keymap<'a>(
    state: &'a mut TableState,
    page: &str,
    area: &'a Rc<Cell<Rect>>,
) -> impl Component<HelpMsg> + 'a {
    /// Header row plus its `bottom_margin(1)`
    const HEADER_HEIGHT: usize = 2;

    let rows = keymap_at(page).len();
    let height = rows + HEADER_HEIGHT;
    let position = state.pos_vertical.clone();

    let inner = table(state)
        .header(
            Row::new(vec!["Key", "Description"])
                .style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )
                .bottom_margin(1),
        )
        .widths([Constraint::Length(16), Constraint::Min(10)])
        .rows(KEYMAP[page].iter().map(|KeyMapItem { key, desc }| {
            Row::new(vec![
                TableCell::from(*key).style(
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                TableCell::from(*desc).style(Style::default().fg(Color::Gray)),
            ])
        }))
        .decorate(|v| {
            v.row_highlight_style(
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("▶ ")
        })
        .on_key_with(|k| {
            let msg = match k.code {
                KeyCode::Char('j') | KeyCode::Down => HelpMsg::Scroll(ScrollAction::Fixed(1)),
                KeyCode::Char('k') | KeyCode::Up => HelpMsg::Scroll(ScrollAction::Fixed(-1)),
                KeyCode::Char('d') if k.modifiers == KeyModifiers::CONTROL => {
                    HelpMsg::Scroll(ScrollAction::Viewport(50))
                }
                KeyCode::Char('u') if k.modifiers == KeyModifiers::CONTROL => {
                    HelpMsg::Scroll(ScrollAction::Viewport(-50))
                }
                KeyCode::Char('f') if k.modifiers == KeyModifiers::CONTROL => {
                    HelpMsg::Scroll(ScrollAction::Viewport(100))
                }
                KeyCode::Char('b') if k.modifiers == KeyModifiers::CONTROL => {
                    HelpMsg::Scroll(ScrollAction::Viewport(-100))
                }
                KeyCode::Esc => HelpMsg::Close,
                _ => return None,
            };
            Some(msg)
        })
        .on_mouse(move |mouse, state| match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let position = mouse.position();
                // NOTE: the header and its margin come before the rows,
                //       and every row is one line
                let row = usize::from(position.y - state.area.get().y)
                    .checked_sub(HEADER_HEIGHT)?
                    + state.pos_vertical.get();

                (row < rows).then_some(HelpMsg::Select(row))
            }
            MouseEventKind::ScrollUp => Some(HelpMsg::Scroll(ScrollAction::Fixed(-3))),
            MouseEventKind::ScrollDown => Some(HelpMsg::Scroll(ScrollAction::Fixed(3))),
            _ => None,
        });

    block(inner.bind_area(area))
        .bordered()
        .border_type(BorderType::Rounded)
        .right_component_opt(
            scrollbar(ScrollbarParams {
                content_length: height,
                viewport: area.into(),
                position,
            })
            .on_mouse(|mouse| match mouse.kind {
                MouseEventKind::ScrollUp => Some(HelpMsg::Scroll(ScrollAction::Fixed(-10))),
                MouseEventKind::ScrollDown => Some(HelpMsg::Scroll(ScrollAction::Fixed(10))),
                _ => None,
            }),
            {
                let viewport = area.clone();
                move |area| {
                    (height > viewport.get().height as usize)
                        .then(|| area.centered_vertically(Constraint::Percentage(90)))
                }
            },
        )
}

#[derive(Debug, Deserialize)]
pub struct KeyMapItem {
    key: &'static str,
    desc: &'static str,
}
