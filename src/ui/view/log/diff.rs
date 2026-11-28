use std::{cell::Cell, rc::Rc};

use ratatui::{
    crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEventKind},
    layout::{Constraint, Rect},
    style::{Color, Style},
    text::Text,
};
use ratzgo::{
    component::{
        Block, BorderType, Paragraph, ParagraphState, ScrollbarOrientation, ScrollbarParams, block,
        paragraph, scrollbar,
    },
    core::*,
    scroll::ScrollAction,
    text::Line,
};

use crate::ui::{
    LogMsg,
    view::log::{LogFocus, LogLayout},
};

#[derive(Debug)]
pub struct VState<'a> {
    pub state: &'a mut ParagraphState,
    pub area: Option<&'a Rc<Cell<Rect>>>,
    pub log_focus: &'a LogFocus,
    pub view: Text<'a>,
    pub id: Option<&'a str>,
    pub file: Option<&'a str>,
}

pub fn view<'a>(
    VState {
        state,
        area,
        log_focus,
        view,
        id,
        file,
    }: VState<'a>,
) -> impl Component<LogMsg> + 'a {
    let blocking: &dyn Fn(Paragraph<'_, _>) -> Block<'_, _, Paragraph<'_, _>> = match area {
        Some(viewport) => {
            let (h, w) = (view.height(), view.width());
            let (y, x) = state.scroll;
            &move |inner| {
                block(inner.bind_area(viewport))
                    .right_component_opt(
                        scrollbar(ScrollbarParams {
                            content_length: h,
                            viewport: viewport.into(),
                            position: (y as usize).into(),
                        })
                        .on_mouse(|mouse| match mouse.kind {
                            MouseEventKind::ScrollUp => {
                                Some(LogMsg::ScrollDiff(ScrollAction::Fixed(-10)))
                            }
                            MouseEventKind::ScrollDown => {
                                Some(LogMsg::ScrollDiff(ScrollAction::Fixed(10)))
                            }
                            _ => None,
                        }),
                        {
                            let viewport = viewport.clone();
                            move |area| {
                                (h > viewport.get().height as usize)
                                    .then(|| area.centered_vertically(Constraint::Percentage(90)))
                            }
                        },
                    )
                    .bottom_component_opt(
                        scrollbar(ScrollbarParams {
                            content_length: w,
                            viewport: viewport.into(),
                            position: (x as usize).into(),
                        })
                        .orientation(ScrollbarOrientation::HorizontalBottom)
                        .on_mouse(|mouse| match mouse.kind {
                            MouseEventKind::ScrollUp => {
                                Some(LogMsg::ScrollHDiff(ScrollAction::Fixed(-10)))
                            }
                            MouseEventKind::ScrollDown => {
                                Some(LogMsg::ScrollHDiff(ScrollAction::Fixed(10)))
                            }
                            _ => None,
                        })
                        .decorate(|v| v.thumb_symbol("/"))
                        .style(Style::default().fg(Color::LightYellow)),
                        {
                            let viewport = viewport.clone();
                            move |area| {
                                (w > viewport.get().width as usize)
                                    .then(|| area.centered_horizontally(Constraint::Percentage(50)))
                            }
                        },
                    )
            }
        }
        None => &|inner| block(inner),
    };

    let inner = paragraph(view, state)
        .active(log_focus.is_diff())
        .on_key(
            |k| k.code == KeyCode::Esc,
            LogMsg::Layout(LogLayout::FILES_DIFF),
        )
        .on_key(
            |k| matches!(k.code, KeyCode::Char('j') | KeyCode::Down),
            LogMsg::ScrollDiff(ScrollAction::Fixed(1)),
        )
        .on_key(
            |k| matches!(k.code, KeyCode::Char('k') | KeyCode::Up),
            LogMsg::ScrollDiff(ScrollAction::Fixed(-1)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('d') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollDiff(ScrollAction::Viewport(50)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('u') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollDiff(ScrollAction::Viewport(-50)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('f') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollDiff(ScrollAction::Viewport(100)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('b') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollDiff(ScrollAction::Viewport(-100)),
        )
        .on_key(
            |k| matches!(k.code, KeyCode::Char('h') | KeyCode::Left),
            LogMsg::ScrollHDiff(ScrollAction::Viewport(-25)),
        )
        .on_key(
            |k| matches!(k.code, KeyCode::Char('l') | KeyCode::Right),
            LogMsg::ScrollHDiff(ScrollAction::Viewport(25)),
        )
        .on_key(|k| k.code == KeyCode::Char('?'), LogMsg::Help)
        .on_mouse(|mouse, _| {
            let msg = match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) if log_focus.is_files() => {
                    LogMsg::Layout(LogLayout::DIFF)
                }
                MouseEventKind::ScrollUp => LogMsg::ScrollDiff(ScrollAction::Fixed(-10)),
                MouseEventKind::ScrollDown => LogMsg::ScrollDiff(ScrollAction::Fixed(10)),
                _ => return None,
            };
            Some(msg)
        });

    let mut v = blocking(inner);
    if let Some(id) = id {
        v = v.title(Line::from(id).style(Style::default().fg(Color::Indexed(13))));
    }
    if let Some(file) = file {
        v = v.title_top(
            Line::from(file)
                .right_aligned()
                .style(Style::default().fg(Color::Indexed(14))),
        );
    }
    v = v.bordered().border_type(BorderType::Rounded);

    v
}
