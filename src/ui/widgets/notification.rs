use std::{any, mem};

use ratatui::{
    crossterm::event::{KeyEvent, MouseButton, MouseEvent, MouseEventKind},
    macros::constraints,
    prelude::*,
    text::Text,
    widgets::{Block, Padding, Paragraph, Wrap},
};
use ratzgo::core::{Component, OnKey, OnKeyBuilder};

type OnMouse<'a, Message> = Box<dyn FnMut(&MouseEvent) -> Option<Message> + 'a>;

pub struct Notification<'a, Message> {
    title: Line<'a>,
    text: Text<'a>,
    area: Rect,
    on_key: OnKey<'a, Message>,
    on_mouse: Option<OnMouse<'a, Message>>,
}

impl<Message> std::fmt::Debug for Notification<'_, Message>
where
    Message: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Notification")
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

impl<'a, Message> Notification<'a, Message> {
    pub fn new(title: impl Into<Line<'a>>, text: impl Into<Text<'a>>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            area: Default::default(),
            on_key: Default::default(),
            on_mouse: None,
        }
    }

    pub fn on_mouse<F>(mut self, f: F) -> Self
    where
        F: FnMut(&MouseEvent) -> Option<Message> + 'a,
    {
        self.on_mouse = Some(Box::new(f));
        self
    }

    pub fn on_click<F>(self, f: F) -> Self
    where
        F: Fn() -> Message + 'a,
    {
        self.on_mouse(move |mouse| (mouse.kind == MouseEventKind::Down(MouseButton::Left)).then(&f))
    }
}

impl<'a, Message> Component<Message> for Notification<'a, Message>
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
        self.on_mouse.as_mut()?(mouse)
    }

    fn adapt(&mut self, buf: &mut Buffer) {
        let [area_content, area_bottom] =
            Layout::vertical(constraints![==100%, ==3]).areas(self.area);

        Paragraph::new(mem::take(&mut self.text))
            .wrap(Wrap { trim: false })
            .block(
                Block::bordered()
                    .title(mem::take(&mut self.title))
                    .padding(Padding::horizontal(1)),
            )
            .render(area_content, buf);
        Paragraph::new("press [Esc] to continue")
            .block(Block::bordered())
            .centered()
            .render(area_bottom, buf);
    }
}

impl<'a, Message> OnKeyBuilder<'a, Message> for Notification<'a, Message> {
    fn on_key_mut(&mut self) -> &mut OnKey<'a, Message> {
        &mut self.on_key
    }
}
