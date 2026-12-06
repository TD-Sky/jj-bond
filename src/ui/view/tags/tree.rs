use std::{cell::Cell, rc::Rc};

use bytestring::ByteString;
use ratatui::{
    crossterm::event::{MouseButton, MouseEventKind},
    layout::{Constraint, Rect},
    style::{Modifier, Style},
    widgets::Padding,
};
use ratzgo::{
    component::{BorderType, ListState, MountPoint, ScrollbarParams, block, list, scrollbar},
    core::*,
    scroll::ScrollAction,
    text::{Line, Text},
};
use smol_str::SmolStr;

use crate::{
    ui::{
        Message, TagPush, TagsMsg,
        components::{Modal, Tree, TreeState, modal_area},
    },
    utils::tui::TreeText,
};

#[derive(Debug)]
pub struct VState<'a> {
    pub state: &'a mut TreeState<ByteString>,
    pub view: &'a TreeText,
    pub area: &'a Rc<Cell<Rect>>,
    pub mount_point: &'a MountPoint<Message>,
    pub modal_delete: Option<&'a str>,
    pub modal_push: Option<&'a TagPush>,
    pub modal_remotes: Option<(&'a [SmolStr], &'a mut ListState)>,
}

pub fn view<'a>(
    VState {
        state,
        view,
        area,
        modal_delete,
        modal_push,
        mount_point,
        modal_remotes,
    }: VState<'a>,
) -> impl Component<TagsMsg> + 'a {
    if let Some(tag) = modal_delete {
        mount_point.mount(
            Modal::new(" Delete Tag ", format!("delete tag `{tag}` ?")).on_click(
                || TagsMsg::DeleteConfirm(true).into(),
                || TagsMsg::DeleteConfirm(false).into(),
            ),
            modal_area,
        );
    } else if let Some(push) = modal_push {
        mount_point.mount(
            Modal::new(
                " Push Tag ",
                format!("push tag `{}` to `{}` ?", push.name, push.remote),
            )
            .on_click(
                || TagsMsg::PushConfirm(true).into(),
                || TagsMsg::PushConfirm(false).into(),
            ),
            modal_area,
        );
    } else if let Some((remotes, state)) = modal_remotes {
        let inner = list(state)
            .items(remotes.iter().map(|v| v.as_str()).collect::<Text<'_>>())
            .decorate(|v| v.highlight_style(Style::default().add_modifier(Modifier::REVERSED)))
            .active(true);

        mount_point.mount(
            block(inner)
                .bordered()
                .border_type(BorderType::Rounded)
                .title(Line::from(" Track ").centered()),
            modal_area,
        );
    }

    let height = state.flatten(view.get()).len();
    let position = state.position.clone();

    let inner = Tree::new(view.get(), state)
        .bind_area(area)
        .active(true)
        .decorate(|v| v.highlight_style(Style::new().add_modifier(Modifier::REVERSED)))
        .on_mouse(|mouse, at| match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => at.map(TagsMsg::SelectTree),
            MouseEventKind::ScrollUp => Some(TagsMsg::ScrollTree(ScrollAction::Fixed(-3))),
            MouseEventKind::ScrollDown => Some(TagsMsg::ScrollTree(ScrollAction::Fixed(3))),
            _ => None,
        });

    block(inner)
        .bordered()
        .border_type(BorderType::Rounded)
        .decorate(|v| v.padding(Padding::horizontal(1)))
        .right_component_opt(
            scrollbar(ScrollbarParams {
                content_length: height,
                viewport: area.into(),
                position,
            })
            .on_mouse(|mouse| match mouse.kind {
                MouseEventKind::ScrollUp => Some(TagsMsg::ScrollTree(ScrollAction::Fixed(-3))),
                MouseEventKind::ScrollDown => Some(TagsMsg::ScrollTree(ScrollAction::Fixed(3))),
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
