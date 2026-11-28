use ratatui::{
    crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEventKind},
    macros::constraints,
    prelude::*,
};
use ratzgo::{
    component::{BorderType, ListState, ScrollbarParams, block, column, list, scrollbar},
    core::*,
    scroll::ScrollAction,
};

use crate::ui::{
    LogMsg, Message,
    components::{TextArea, TextAreaState},
};

#[derive(Debug)]
pub struct VState<'a> {
    pub view: &'a Text<'a>,
    pub state: &'a mut ListState,
    pub input: Option<&'a mut TextAreaState>,
}

pub fn view<'a>(VState { view, state, input }: VState<'a>) -> impl Component<Message> + 'a {
    let viewport = state.area.clone();
    let position = state.position.clone();
    // NOTE: One line per tag, plus the "Create tag" header shown while not typing.
    let content_length = view.height() + usize::from(input.is_none());

    let inner: Box<dyn Component<LogMsg> + 'a> = match input {
        Some(input) => {
            let input = TextArea::new(input)
                .active(true)
                .on_key_with(|k| Some(LogMsg::CreatingTag { key: *k }))
                .on_paste(|content, state| {
                    state.insert_str(content.trim());
                    LogMsg::Paste
                });
            column! [
                constraints![==1, ==100%];
                [
                    input,
                    list(state).items(view.clone()),
                ]
            ]
            .boxed()
        }
        None => {
            let mut view = view.clone();
            view.lines.insert(
                0,
                Line::styled("Create tag", Style::default().fg(Color::Yellow)),
            );

            list(state)
                .items(view)
                .decorate(|v| v.highlight_style(Style::default().add_modifier(Modifier::REVERSED)))
                .on_key(
                    |k| matches!(k.code, KeyCode::Char('k') | KeyCode::Up),
                    LogMsg::TagListScroll(ScrollAction::Fixed(-1)),
                )
                .on_key(
                    |k| matches!(k.code, KeyCode::Char('j') | KeyCode::Down),
                    LogMsg::TagListScroll(ScrollAction::Fixed(1)),
                )
                .on_key(
                    |k| k.code == KeyCode::Char('d') && k.modifiers == KeyModifiers::CONTROL,
                    LogMsg::TagListScroll(ScrollAction::Viewport(50)),
                )
                .on_key(
                    |k| k.code == KeyCode::Char('u') && k.modifiers == KeyModifiers::CONTROL,
                    LogMsg::TagListScroll(ScrollAction::Viewport(-50)),
                )
                .on_key(
                    |k| k.code == KeyCode::Char('f') && k.modifiers == KeyModifiers::CONTROL,
                    LogMsg::TagListScroll(ScrollAction::Viewport(100)),
                )
                .on_key(
                    |k| k.code == KeyCode::Char('b') && k.modifiers == KeyModifiers::CONTROL,
                    LogMsg::TagListScroll(ScrollAction::Viewport(-100)),
                )
                .on_key(
                    |k| k.code == KeyCode::Enter,
                    LogMsg::TagListSelect { index: None },
                )
                .on_key(|k| k.code == KeyCode::Esc, LogMsg::TagListClose)
                .on_key(|k| k.code == KeyCode::Char('?'), LogMsg::Help)
                .on_mouse(|event, _, mut attrs| {
                    let pos = event.position();
                    let msg = match event.kind {
                        MouseEventKind::Down(MouseButton::Left) => attrs.find_map(|(i, v)| {
                            v.area
                                .contains(pos)
                                .then_some(LogMsg::TagListSelect { index: Some(i) })
                        })?,
                        MouseEventKind::ScrollDown => LogMsg::TagListScroll(ScrollAction::Fixed(5)),
                        MouseEventKind::ScrollUp => LogMsg::TagListScroll(ScrollAction::Fixed(-5)),
                        _ => return None,
                    };
                    Some(msg)
                })
                .boxed()
        }
    };

    let bar = scrollbar(ScrollbarParams {
        content_length,
        viewport: viewport.clone(),
        position,
    })
    .on_mouse(|mouse| match mouse.kind {
        MouseEventKind::ScrollUp => Some(LogMsg::TagListScroll(ScrollAction::Fixed(-3))),
        MouseEventKind::ScrollDown => Some(LogMsg::TagListScroll(ScrollAction::Fixed(3))),
        _ => None,
    });
    // NOTE: Only show the scrollbar while the tags overflow the visible area.
    let place = move |area: Rect| {
        (content_length > viewport.get().height as usize)
            .then(|| area.centered_vertically(Constraint::Percentage(90)))
    };

    block(inner)
        .bordered()
        .border_type(BorderType::Rounded)
        .right_component_opt(bar, place)
        .map(Message::Log)
}
