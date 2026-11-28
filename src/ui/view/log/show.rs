use std::{cell::Cell, rc::Rc};

use ratatui::{
    crossterm::event::{MouseButton, MouseEventKind},
    layout::{Constraint, Rect},
    text::Text,
};
use ratzgo::{
    component::{BorderType, ParagraphState, ScrollbarParams, block, paragraph, scrollbar},
    core::*,
    scroll::ScrollAction,
};

use crate::ui::{LogMsg, view::log::LogLayout};

#[derive(Debug)]
pub struct VState<'a> {
    pub state: &'a mut ParagraphState,
    pub area: &'a Rc<Cell<Rect>>,
    pub view: Text<'a>,
}

pub fn view<'a>(VState { state, area, view }: VState<'a>) -> impl Component<LogMsg> + 'a {
    let height = view.height();
    let position = state.scroll.0 as usize;

    let inner = paragraph(view, state)
        .bind_area(area)
        .on_mouse(|mouse, _| match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => Some(LogMsg::Layout(LogLayout::FILES_DIFF)),
            MouseEventKind::ScrollUp => Some(LogMsg::ScrollShow(ScrollAction::Fixed(-10))),
            MouseEventKind::ScrollDown => Some(LogMsg::ScrollShow(ScrollAction::Fixed(10))),
            _ => None,
        });

    block(inner)
        .bordered()
        .border_type(BorderType::Rounded)
        .right_component_opt(
            scrollbar(ScrollbarParams {
                content_length: height,
                viewport: area.into(),
                position: position.into(),
            })
            .on_mouse(|mouse| match mouse.kind {
                MouseEventKind::ScrollUp => Some(LogMsg::ScrollShow(ScrollAction::Fixed(-10))),
                MouseEventKind::ScrollDown => Some(LogMsg::ScrollShow(ScrollAction::Fixed(10))),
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
