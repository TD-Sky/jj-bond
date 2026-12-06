use std::{cell::Cell, rc::Rc};

use ratatui::{
    crossterm::event::{MouseButton, MouseEventKind},
    layout::{Constraint, Rect},
    macros::constraint,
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

use crate::{
    ui::{
        LogMsg, Message,
        components::{LogHistory, LogHistoryState, Modal, TextAreaState, modal_area, rebase},
        view::log::{LogFocus, bookmark_list, tag_list},
    },
    utils::{
        jj::{Abandon, Duplicate, Rebase, Split, SplitMode, Squash},
        tui::{BoxText, LogText},
    },
};

#[derive(Debug)]
pub struct VState<'a> {
    pub state: &'a mut LogHistoryState,
    pub area: &'a Rc<Cell<Rect>>,
    pub view: &'a LogText,
    pub log_focus: &'a LogFocus,
    pub mount_point: &'a MountPoint<Message>,
    pub modal_abandon: Option<&'a Abandon>,
    pub modal_squash: Option<&'a Squash>,
    pub modal_rebase: Option<&'a Rebase>,
    pub modal_rebase_list: Option<&'a Text<'a>>,
    pub modal_rebase_list_state: (&'a mut ListState, &'a mut ListState),
    pub modal_rebase_from: Option<&'a str>,
    pub modal_split: Option<&'a Split>,
    pub modal_duplicate: Option<&'a Duplicate>,
    pub modal_bookmark_list: Option<&'a Text<'a>>,
    pub modal_bookmark_list_state: &'a mut ListState,
    pub modal_bookmark_list_input: Option<&'a mut TextAreaState>,
    pub modal_tag_list: Option<&'a Text<'a>>,
    pub modal_tag_list_state: &'a mut ListState,
    pub modal_tag_list_input: Option<&'a mut TextAreaState>,
    pub modal_undo: bool,
    pub modal_redo: bool,
    pub modal_unsync: Option<(&'a BoxText, &'a mut ListState)>,
}

pub fn view<'a>(
    VState {
        state,
        area,
        view,
        log_focus,
        mount_point,
        modal_abandon,
        modal_squash,
        modal_rebase,
        modal_rebase_list,
        modal_rebase_list_state,
        modal_rebase_from,
        modal_split,
        modal_duplicate,
        modal_bookmark_list,
        modal_bookmark_list_state,
        modal_bookmark_list_input,
        modal_tag_list,
        modal_tag_list_state,
        modal_tag_list_input,
        modal_undo,
        modal_redo,
        modal_unsync,
    }: VState<'a>,
) -> impl Component<LogMsg> + 'a {
    let offset = state.offset();
    let height = view.text().height();

    if let Some(v) = modal_abandon {
        mount_point.mount(
            Modal::new(" Abandon ", v.msg()).on_click(
                || LogMsg::AbandonConfirm(true).into(),
                || LogMsg::AbandonConfirm(false).into(),
            ),
            modal_area,
        );
    } else if let Some(squash) = modal_squash {
        mount_point.mount(
            Modal::new(" Squash ", squash.msg()).on_click(
                || LogMsg::SquashConfirm(true).into(),
                || LogMsg::SquashConfirm(false).into(),
            ),
            modal_area,
        );
    } else if let Some(text) = modal_rebase_list {
        let (from_state, to_state) = modal_rebase_list_state;
        mount_point.mount(
            rebase::view(rebase::VState {
                view: text,
                from_state,
                to_state,
                from: modal_rebase_from,
            })
            .map(Into::into),
            |area| area.centered(constraint!(==50%), constraint!(==50%)),
        );
    } else if let Some(rebase) = modal_rebase {
        mount_point.mount(
            Modal::new(" Rebase ", rebase.msg()).on_click(
                || LogMsg::RebaseConfirm(true).into(),
                || LogMsg::RebaseConfirm(false).into(),
            ),
            modal_area,
        );
    } else if let Some(dup) = modal_duplicate {
        mount_point.mount(
            Modal::new(" Duplicate ", dup.msg()).on_click(
                || LogMsg::DuplicateConfirm(true).into(),
                || LogMsg::DuplicateConfirm(false).into(),
            ),
            modal_area,
        );
    } else if let Some(Split { id, mode }) = modal_split {
        let content = match mode {
            SplitMode::ParentChild => format!("split {id}"),
            SplitMode::Parallel => format!("split {id} parallelly"),
        };

        mount_point.mount(
            Modal::new(" Split ", content).on_click(
                || LogMsg::SplitConfirm(true).into(),
                || LogMsg::SplitConfirm(false).into(),
            ),
            modal_area,
        );
    } else if let Some(text) = modal_bookmark_list {
        let list = bookmark_list::view(bookmark_list::VState {
            view: text,
            state: modal_bookmark_list_state,
            input: modal_bookmark_list_input,
        });
        mount_point.mount(list, |area| {
            area.centered(constraint!(==40%), constraint!(==40%))
        });
    } else if let Some(text) = modal_tag_list {
        let list = tag_list::view(tag_list::VState {
            view: text,
            state: modal_tag_list_state,
            input: modal_tag_list_input,
        });
        mount_point.mount(list, |area| {
            area.centered(constraint!(==40%), constraint!(==40%))
        });
    } else if modal_undo {
        mount_point.mount(
            Modal::new(" Undo ", "undo an operation?").on_click(
                || LogMsg::UndoConfirm(true).into(),
                || LogMsg::UndoConfirm(false).into(),
            ),
            modal_area,
        );
    } else if modal_redo {
        mount_point.mount(
            Modal::new(" Redo ", "redo an operation?").on_click(
                || LogMsg::RedoConfirm(true).into(),
                || LogMsg::RedoConfirm(false).into(),
            ),
            modal_area,
        );
    } else if let Some((bookmarks, state)) = modal_unsync {
        let inner = list(state)
            .items(bookmarks.get())
            .decorate(|v| v.highlight_style(Style::default().add_modifier(Modifier::REVERSED)))
            .active(true);

        mount_point.mount(
            block(inner)
                .bordered()
                .border_type(BorderType::Rounded)
                .title(Line::from(" Push bookmark ").centered()),
            modal_area,
        );
    }
    let inner = LogHistory::new(view, state)
        .bind_area(area)
        .active(log_focus.is_history())
        .on_mouse(|mouse, _, mut attrs| {
            let pos = mouse.position();
            match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    let (index, _) = attrs.find(|(_, v)| v.area.contains(pos))?;

                    Some(LogMsg::SelectHistory(index))
                }
                MouseEventKind::ScrollUp => Some(LogMsg::ScrollHistory(ScrollAction::Fixed(-3))),
                MouseEventKind::ScrollDown => Some(LogMsg::ScrollHistory(ScrollAction::Fixed(3))),
                _ => None,
            }
        });

    block(inner)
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
                MouseEventKind::ScrollUp => Some(LogMsg::ScrollHistory(ScrollAction::Fixed(-3))),
                MouseEventKind::ScrollDown => Some(LogMsg::ScrollHistory(ScrollAction::Fixed(3))),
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
