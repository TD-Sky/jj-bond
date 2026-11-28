use std::{cell::Cell, rc::Rc};

use bytestring::ByteString;
use ratatui::{
    crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEventKind},
    layout::{Constraint, Rect},
    style::{Modifier, Style},
    text::Text,
    widgets::Padding,
};
use ratzgo::{
    component::{BorderType, ListState, MountPoint, ScrollbarParams, block, list, scrollbar},
    core::*,
    scroll::ScrollAction,
    text::Line,
};
use smol_str::SmolStr;

use crate::{
    ui::{
        BookmarksMsg, Message,
        components::{Modal, Tree, TreeState, modal_area},
    },
    utils::tui::TreeText,
};

pub struct VState<'a> {
    pub view: &'a TreeText,
    pub state: &'a mut TreeState<ByteString>,
    pub area: &'a Rc<Cell<Rect>>,
    pub mount_point: &'a MountPoint<Message>,
    pub modal_delete: Option<&'a ByteString>,
    pub modal_remotes: Option<(&'a [SmolStr], &'a mut ListState)>,
}

pub fn view<'a>(
    VState {
        view,
        state,
        area,
        mount_point,
        modal_delete,
        modal_remotes,
    }: VState<'a>,
) -> impl Component<BookmarksMsg> + 'a {
    if let Some(bookmark) = modal_delete {
        mount_point.mount(
            Modal::new(
                " Delete Bookmark ",
                format!("delete bookmark `{bookmark}` ?"),
            )
            .on_key(
                |k| k.code == KeyCode::Char('y'),
                BookmarksMsg::DeleteConfirm(true).into(),
            )
            .on_key(
                |k| k.code == KeyCode::Char('n') || k.code == KeyCode::Esc,
                BookmarksMsg::DeleteConfirm(false).into(),
            )
            .on_key(|k| k.code == KeyCode::Char('?'), BookmarksMsg::Help.into())
            .on_click(
                || BookmarksMsg::DeleteConfirm(true).into(),
                || BookmarksMsg::DeleteConfirm(false).into(),
            ),
            modal_area,
        );
    } else if let Some((remotes, state)) = modal_remotes {
        let inner = list(state)
            .items(remotes.iter().map(|v| v.as_str()).collect::<Text<'_>>())
            .decorate(|v| v.highlight_style(Style::default().add_modifier(Modifier::REVERSED)))
            .active(true)
            .on_key_with(|k| {
                let msg = match k.code {
                    KeyCode::Char('k') | KeyCode::Up => {
                        BookmarksMsg::ScrollRemotes(ScrollAction::Fixed(-1))
                    }
                    KeyCode::Char('j') | KeyCode::Down => {
                        BookmarksMsg::ScrollRemotes(ScrollAction::Fixed(1))
                    }
                    KeyCode::Char('d') if k.modifiers == KeyModifiers::CONTROL => {
                        BookmarksMsg::ScrollRemotes(ScrollAction::Viewport(50))
                    }
                    KeyCode::Char('u') if k.modifiers == KeyModifiers::CONTROL => {
                        BookmarksMsg::ScrollRemotes(ScrollAction::Viewport(-50))
                    }
                    KeyCode::Char('f') if k.modifiers == KeyModifiers::CONTROL => {
                        BookmarksMsg::ScrollRemotes(ScrollAction::Viewport(100))
                    }
                    KeyCode::Char('b') if k.modifiers == KeyModifiers::CONTROL => {
                        BookmarksMsg::ScrollRemotes(ScrollAction::Viewport(-100))
                    }
                    KeyCode::Enter => BookmarksMsg::TrackConfirm(true),
                    KeyCode::Esc => BookmarksMsg::TrackConfirm(false),
                    KeyCode::Char('?') => BookmarksMsg::Help,
                    _ => return None,
                };
                Some(msg.into())
            });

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
        .decorate(|v| v.highlight_style(Style::default().add_modifier(Modifier::REVERSED)))
        .on_key_with(|k| {
            let msg = match k.code {
                KeyCode::Char('K') | KeyCode::Up if k.modifiers == KeyModifiers::SHIFT => {
                    BookmarksMsg::ScrollHistory(ScrollAction::Viewport(-25))
                }
                KeyCode::Char('J') | KeyCode::Down if k.modifiers == KeyModifiers::SHIFT => {
                    BookmarksMsg::ScrollHistory(ScrollAction::Viewport(25))
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    BookmarksMsg::ScrollTree(ScrollAction::Fixed(-1))
                }
                KeyCode::Char('j') | KeyCode::Down => {
                    BookmarksMsg::ScrollTree(ScrollAction::Fixed(1))
                }
                KeyCode::Char('d') if k.modifiers == KeyModifiers::CONTROL => {
                    BookmarksMsg::ScrollTree(ScrollAction::Viewport(50))
                }
                KeyCode::Char('u') if k.modifiers == KeyModifiers::CONTROL => {
                    BookmarksMsg::ScrollTree(ScrollAction::Viewport(-50))
                }
                KeyCode::Char('f') if k.modifiers == KeyModifiers::CONTROL => {
                    BookmarksMsg::ScrollTree(ScrollAction::Viewport(100))
                }
                KeyCode::Char('b') if k.modifiers == KeyModifiers::CONTROL => {
                    BookmarksMsg::ScrollTree(ScrollAction::Viewport(-100))
                }
                KeyCode::Char('l') | KeyCode::Right => BookmarksMsg::BookmarkOpen,
                KeyCode::Char('h') | KeyCode::Left => BookmarksMsg::BookmarkClose,
                KeyCode::Char('t') => BookmarksMsg::Track,
                KeyCode::Char('u') => BookmarksMsg::Untrack,
                KeyCode::Char('d') => BookmarksMsg::Delete,
                KeyCode::Enter => BookmarksMsg::ViewHistory,
                KeyCode::Char('?') => BookmarksMsg::Help,
                _ => return None,
            };
            Some(msg)
        })
        .on_mouse(|mouse, at| match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => at.map(BookmarksMsg::SelectTree),
            MouseEventKind::ScrollUp => Some(BookmarksMsg::ScrollTree(ScrollAction::Fixed(-3))),
            MouseEventKind::ScrollDown => Some(BookmarksMsg::ScrollTree(ScrollAction::Fixed(3))),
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
                MouseEventKind::ScrollUp => Some(BookmarksMsg::ScrollTree(ScrollAction::Fixed(-3))),
                MouseEventKind::ScrollDown => {
                    Some(BookmarksMsg::ScrollTree(ScrollAction::Fixed(3)))
                }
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
