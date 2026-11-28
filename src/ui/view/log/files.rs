use std::{cell::Cell, rc::Rc};

use bytestring::ByteString;
use ratatui::{
    crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEventKind},
    layout::{Constraint, Rect},
    style::{Color, Modifier, Style},
    text::Text,
};
use ratzgo::{
    component::{
        BorderType, ListState, ScrollbarParams, TabElementKind, Tabs, block, list as list_widget,
        scrollbar,
    },
    core::*,
    scroll::ScrollAction,
    text::Line,
};

use crate::{
    ui::{
        FilesView, LogMsg,
        components::{Tree, TreeState},
        view::log::{LogFocus, LogLayout},
    },
    utils::tui::CompactPathTree,
};

const TABS: [&str; 2] = ["list", "tree"];

const VIEWS: [FilesView; 2] = [FilesView::List, FilesView::Tree];

#[derive(Debug)]
pub struct VState<'a> {
    pub state: &'a mut ListState,
    pub area: &'a Rc<Cell<Rect>>,
    pub log_focus: &'a LogFocus,
    pub view: Text<'a>,
    pub tab: FilesView,
    pub tree_view: &'a CompactPathTree,
    pub tree_state: &'a mut TreeState<ByteString>,
    pub id: Option<&'a str>,
}

pub fn view<'a>(
    VState {
        state,
        area,
        log_focus,
        view,
        tab,
        tree_view,
        tree_state,
        id,
    }: VState<'a>,
) -> impl Component<LogMsg> + 'a {
    let content_height = match tab {
        FilesView::List => view.height(),
        FilesView::Tree => tree_state.flatten(tree_view.get()).len(),
    };
    let position = match tab {
        FilesView::List => state.position.clone(),
        FilesView::Tree => tree_state.position.clone(),
    };

    let inner = match tab {
        FilesView::List => list(state, area, log_focus, view).boxed(),
        FilesView::Tree => tree(tree_state, tree_view, area, log_focus).boxed(),
    };

    let mut v = block(inner);
    if let Some(id) = id {
        v = v.title(Line::from(id).style(Style::default().fg(Color::Indexed(13))));
    }

    v.bordered()
        .border_type(BorderType::Rounded)
        .on_key(
            |k| k.code == KeyCode::Tab,
            LogMsg::FilesViewSelect(toggled(tab)),
        )
        .top_component(tabs(tab), tabs_area)
        .right_component_opt(
            scrollbar(ScrollbarParams {
                content_length: content_height,
                viewport: area.into(),
                position,
            })
            .on_mouse(move |mouse| {
                let msg = |action| match tab {
                    FilesView::List => LogMsg::ScrollFileList(action),
                    FilesView::Tree => LogMsg::ScrollFileTree(action),
                };

                match mouse.kind {
                    MouseEventKind::ScrollUp => Some(msg(ScrollAction::Fixed(-3))),
                    MouseEventKind::ScrollDown => Some(msg(ScrollAction::Fixed(3))),
                    _ => None,
                }
            }),
            {
                let viewport = area.clone();
                move |area| {
                    (content_height > viewport.get().height as usize)
                        .then(|| area.centered_vertically(Constraint::Percentage(90)))
                }
            },
        )
}

fn tabs<'a>(tab: FilesView) -> impl Component<LogMsg> + 'a {
    let index = VIEWS.iter().position(|v| *v == tab).unwrap_or_default();

    Tabs::new(TABS.iter().map(|title| Line::from(*title)))
        .select(index)
        .decorate(|v| v.highlight_style(Style::new().fg(Color::Indexed(1))))
        .on_mouse(|mouse, mut elmts| {
            if mouse.kind != MouseEventKind::Down(MouseButton::Left) {
                return None;
            }

            let position = mouse.position();

            elmts.find_map(|v| match v.kind {
                TabElementKind::Title { index } => v
                    .area
                    .contains(position)
                    .then(|| LogMsg::FilesViewSelect(VIEWS[index])),
                _ => None,
            })
        })
}

fn tabs_area(border: Rect) -> Rect {
    let end = border.right().saturating_sub(1);
    let width = TABS
        .iter()
        .map(|title| Line::from(*title).width() as u16 + 2)
        .sum::<u16>()
        + TABS.len() as u16
        - 1;
    let width = width.min(end.saturating_sub(border.x));

    Rect {
        x: end.saturating_sub(width),
        width,
        ..border
    }
}

fn list<'a>(
    state: &'a mut ListState,
    area: &'a Rc<Cell<Rect>>,
    log_focus: &'a LogFocus,
    view: Text<'a>,
) -> impl Component<LogMsg> + 'a {
    list_widget(state)
        .items(view)
        .bind_area(area)
        .active(log_focus.is_files())
        .decorate(|v| v.highlight_style(Style::new().add_modifier(Modifier::REVERSED)))
        .on_key(
            |k| matches!(k.code, KeyCode::Char('j') | KeyCode::Down),
            LogMsg::ScrollFileList(ScrollAction::Fixed(1)),
        )
        .on_key(
            |k| matches!(k.code, KeyCode::Char('k') | KeyCode::Up),
            LogMsg::ScrollFileList(ScrollAction::Fixed(-1)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('d') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollFileList(ScrollAction::Viewport(50)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('u') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollFileList(ScrollAction::Viewport(-50)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('f') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollFileList(ScrollAction::Viewport(100)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('b') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollFileList(ScrollAction::Viewport(-100)),
        )
        .on_key(
            |k| k.code == KeyCode::Enter,
            LogMsg::Layout(LogLayout::DIFF),
        )
        .on_key(
            |k| k.code == KeyCode::Esc,
            LogMsg::Layout(LogLayout::HISTORY_FILES),
        )
        .on_key(|k| k.code == KeyCode::Char('?'), LogMsg::Help)
        .on_mouse(|mouse, _, mut attrs| match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let (index, _) = attrs.find(|(_, v)| v.area.contains(mouse.position()))?;

                Some(LogMsg::SelectFileList(index))
            }
            MouseEventKind::ScrollUp => Some(LogMsg::ScrollFileList(ScrollAction::Fixed(-3))),
            MouseEventKind::ScrollDown => Some(LogMsg::ScrollFileList(ScrollAction::Fixed(3))),
            _ => None,
        })
}

fn tree<'a>(
    state: &'a mut TreeState<ByteString>,
    view: &'a CompactPathTree,
    area: &'a Rc<Cell<Rect>>,
    log_focus: &'a LogFocus,
) -> impl Component<LogMsg> + 'a {
    Tree::new(view.get(), state)
        .bind_area(area)
        .active(log_focus.is_files())
        .decorate(|v| v.highlight_style(Style::new().add_modifier(Modifier::REVERSED)))
        .on_key(
            |k| matches!(k.code, KeyCode::Char('j') | KeyCode::Down),
            LogMsg::ScrollFileTree(ScrollAction::Fixed(1)),
        )
        .on_key(
            |k| matches!(k.code, KeyCode::Char('k') | KeyCode::Up),
            LogMsg::ScrollFileTree(ScrollAction::Fixed(-1)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('d') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollFileTree(ScrollAction::Viewport(50)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('u') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollFileTree(ScrollAction::Viewport(-50)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('f') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollFileTree(ScrollAction::Viewport(100)),
        )
        .on_key(
            |k| k.code == KeyCode::Char('b') && k.modifiers == KeyModifiers::CONTROL,
            LogMsg::ScrollFileTree(ScrollAction::Viewport(-100)),
        )
        .on_key(
            |k| matches!(k.code, KeyCode::Char('l') | KeyCode::Right),
            LogMsg::FileTreeOpen,
        )
        .on_key(
            |k| matches!(k.code, KeyCode::Char('h') | KeyCode::Left),
            LogMsg::FileTreeClose,
        )
        .on_key(
            |k| k.code == KeyCode::Enter,
            LogMsg::Layout(LogLayout::DIFF),
        )
        .on_key(
            |k| k.code == KeyCode::Esc,
            LogMsg::Layout(LogLayout::HISTORY_FILES),
        )
        .on_key(|k| k.code == KeyCode::Char('?'), LogMsg::Help)
        .on_mouse(|mouse, at| match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => at.map(LogMsg::SelectFileTree),
            MouseEventKind::ScrollUp => Some(LogMsg::ScrollFileTree(ScrollAction::Fixed(-3))),
            MouseEventKind::ScrollDown => Some(LogMsg::ScrollFileTree(ScrollAction::Fixed(3))),
            _ => None,
        })
}

fn toggled(tab: FilesView) -> FilesView {
    match tab {
        FilesView::List => FilesView::Tree,
        FilesView::Tree => FilesView::List,
    }
}
