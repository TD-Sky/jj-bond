use std::{cell::Cell, rc::Rc};

use ratatui::{
    crossterm::event::{MouseButton, MouseEventKind},
    layout::{Constraint, Rect},
    widgets::Padding,
};
use ratzgo::{
    component::{BorderType, ScrollbarParams, block, scrollbar},
    core::*,
    scroll::ScrollAction,
};

use crate::{
    ui::{
        BookmarksMsg,
        components::{LogHistory, LogHistoryState},
    },
    utils::tui::LogText,
};

#[derive(Debug)]
pub struct VState<'a> {
    pub state: &'a mut LogHistoryState,
    pub area: &'a Rc<Cell<Rect>>,
    pub view: &'a LogText,
}

pub fn view<'a>(VState { state, area, view }: VState<'a>) -> impl Component<BookmarksMsg> + 'a {
    let offset = state.offset();
    let height = view.text().height();

    block(
        LogHistory::new(view, state)
            .bind_area(area)
            .on_mouse(|mouse, _, mut attrs| {
                let pos = mouse.position();
                match mouse.kind {
                    MouseEventKind::Down(MouseButton::Left) => {
                        let (index, _) = attrs.find(|(_, v)| v.area.contains(pos))?;

                        Some(BookmarksMsg::SelectHistory(index))
                    }
                    MouseEventKind::ScrollUp => {
                        Some(BookmarksMsg::ScrollHistory(ScrollAction::Fixed(-3)))
                    }
                    MouseEventKind::ScrollDown => {
                        Some(BookmarksMsg::ScrollHistory(ScrollAction::Fixed(3)))
                    }
                    _ => None,
                }
            }),
    )
    .bordered()
    .border_type(BorderType::Rounded)
    .decorate(|v| v.padding(Padding::horizontal(1)))
    .right_component_opt(
        scrollbar(ScrollbarParams {
            content_length: height,
            viewport: area.into(),
            position: offset.into(),
        })
        .on_mouse(|mouse| match mouse.kind {
            MouseEventKind::ScrollUp => Some(BookmarksMsg::ScrollHistory(ScrollAction::Fixed(-3))),
            MouseEventKind::ScrollDown => Some(BookmarksMsg::ScrollHistory(ScrollAction::Fixed(3))),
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
