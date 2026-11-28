use std::{any, mem};

use ratatui::{
    crossterm::event::{KeyEvent, MouseButton, MouseEvent, MouseEventKind},
    macros::{constraint, constraints},
    prelude::*,
    text::Text,
    widgets::{Block, BorderType, Padding, Paragraph, Wrap},
};
use ratzgo::{
    component::Borders,
    core::{Component, OnKey, OnKeyBuilder, RatPosition},
};

type OnMouse<'a, Message> =
    Box<dyn FnMut(&MouseEvent, Option<ModalButton>) -> Option<Message> + 'a>;

pub struct Modal<'a, Message> {
    title: Line<'a>,
    text: Text<'a>,
    area: Rect,
    on_key: OnKey<'a, Message>,
    on_mouse: Option<OnMouse<'a, Message>>,
}

/// The left and the right button of a [`Modal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalButton {
    Yes,
    No,
}

impl<Message> std::fmt::Debug for Modal<'_, Message>
where
    Message: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Modal")
            .field("title", &self.title)
            .field("text", &self.text)
            .field("area", &self.area)
            .field("on_key", &self.on_key)
            .field(
                "on_mouse",
                &format_args!("<closure of `{}`>", any::type_name_of_val(&self.on_mouse)),
            )
            .finish()
    }
}

impl<'a, Message> Modal<'a, Message> {
    pub fn new(title: impl Into<Line<'a>>, text: impl Into<Text<'a>>) -> Self {
        Self {
            title: title.into().centered(),
            text: text.into(),
            area: Default::default(),
            on_key: Default::default(),
            on_mouse: None,
        }
    }

    /// `f` also gets the button under the cursor, if it is on one of the two.
    pub fn on_mouse<F>(mut self, f: F) -> Self
    where
        F: FnMut(&MouseEvent, Option<ModalButton>) -> Option<Message> + 'a,
    {
        self.on_mouse = Some(Box::new(f));
        self
    }

    /// Answer the dialog by clicking: `yes` on the left button, `no` on the right one.
    pub fn on_click<Y, N>(self, yes: Y, no: N) -> Self
    where
        Y: Fn() -> Message + 'a,
        N: Fn() -> Message + 'a,
    {
        self.on_mouse(move |mouse, button| {
            if mouse.kind != MouseEventKind::Down(MouseButton::Left) {
                return None;
            }

            match button {
                Some(ModalButton::Yes) => Some(yes()),
                Some(ModalButton::No) => Some(no()),
                None => None,
            }
        })
    }
}

impl<'a, Message> Modal<'a, Message> {
    /// The content area and the two halves of the bottom row.
    fn layout(&self) -> ([Rect; 2], [Rect; 2]) {
        let inner = Block::bordered()
            .border_type(BorderType::Rounded)
            .inner(self.area);
        let areas = Layout::vertical(constraints![==100%, ==1]).areas(inner);

        (
            areas,
            Layout::horizontal(constraints![*=1, *=1]).areas(areas[1]),
        )
    }

    fn button_at(&self, pos: Position) -> Option<ModalButton> {
        if !self.area.contains(pos) {
            return None;
        }

        let [yes, no] = self.layout().1;

        if yes.contains(pos) {
            Some(ModalButton::Yes)
        } else if no.contains(pos) {
            Some(ModalButton::No)
        } else {
            None
        }
    }
}

impl<'a, Message> Component<Message> for Modal<'a, Message>
where
    Message: std::fmt::Debug,
{
    fn activity(&self) -> bool {
        true
    }

    fn area(&self) -> Rect {
        self.area
    }

    fn set_area(&mut self, area: Rect) {
        self.area = area;
    }

    fn handle_key(&mut self, key: &KeyEvent) -> Option<Message> {
        self.on_key.key(key)
    }

    fn handle_mouse(&mut self, mouse: &MouseEvent) -> Option<Message> {
        let button = self.button_at(mouse.position());
        self.on_mouse.as_mut()?(mouse, button)
    }

    fn adapt(&mut self, buf: &mut Buffer) {
        let outer = Block::bordered()
            .border_type(BorderType::Rounded)
            .title(mem::take(&mut self.title).centered());

        let ([area_content, _], [area_bottom_left, area_bottom_right]) = self.layout();

        Paragraph::new(mem::take(&mut self.text))
            .wrap(Wrap { trim: false })
            .block(
                Block::default()
                    .borders(Borders::BOTTOM)
                    .padding(Padding::horizontal(1)),
            )
            .render(area_content, buf);

        Line::from("[Y]es").centered().render(area_bottom_left, buf);
        Line::from("(N)o").centered().render(area_bottom_right, buf);

        outer.render(self.area, buf);
    }
}

impl<'a, Message> OnKeyBuilder<'a, Message> for Modal<'a, Message> {
    fn on_key_mut(&mut self) -> &mut OnKey<'a, Message> {
        &mut self.on_key
    }
}

pub fn modal_area(area: Rect) -> Rect {
    area.centered(constraint!(==40%), constraint!(==40%))
}
