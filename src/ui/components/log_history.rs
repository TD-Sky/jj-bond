use std::{any, cell::Cell, cmp::Ordering, rc::Rc};

use ratatui::{
    crossterm::event::{KeyEvent, MouseEvent},
    layout::Rect,
    prelude::Buffer,
    style::{Color, Modifier},
    widgets::{Paragraph, Widget},
};
use ratzgo::{
    core::*,
    scroll::{ScrollAction, repos_y_anchored},
    text::Line,
};
use smol_str::SmolStr;

use crate::utils::{
    jj::{ExpandRevsetError, JJHandle},
    tui::{JJChange, LogText},
};

type OnMouse<'a, Message> =
    Box<dyn FnMut(&MouseEvent, &LogHistoryState, ChangeAttrs<'_>) -> Option<Message> + 'a>;

pub struct LogHistory<'a, Message> {
    text: &'a LogText,
    state: &'a mut LogHistoryState,
    activity: bool,
    on_key: OnKey<'a, Message>,
    on_mouse: Option<OnMouse<'a, Message>>,
}

impl<Message> std::fmt::Debug for LogHistory<'_, Message>
where
    Message: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LogHistory")
            .field("text", &self.text)
            .field("state", &self.state)
            .field("activity", &self.activity)
            .field("on_key", &self.on_key)
            .field(
                "on_mouse",
                &format_args!("<closure of `{}`>", any::type_name_of_val(&self.on_mouse)),
            )
            .finish()
    }
}

impl<'a, Message> LogHistory<'a, Message> {
    pub fn new(text: &'a LogText, state: &'a mut LogHistoryState) -> Self {
        Self {
            text,
            state,
            activity: false,
            on_key: Default::default(),
            on_mouse: None,
        }
    }

    pub fn on_mouse<F>(mut self, f: F) -> Self
    where
        F: FnMut(&MouseEvent, &LogHistoryState, ChangeAttrs<'_>) -> Option<Message> + 'a,
    {
        self.on_mouse = Some(Box::new(f));
        self
    }
}

impl<'a, Message> Component<Message> for LogHistory<'a, Message>
where
    Message: std::fmt::Debug,
{
    fn activity(&self) -> bool {
        self.activity
    }

    fn area(&self) -> Rect {
        self.state.area.get()
    }

    fn set_area(&mut self, area: Rect) {
        self.state.area.set(area);
    }

    fn handle_key(&mut self, key: &KeyEvent) -> Option<Message> {
        self.on_key.key(key)
    }

    fn handle_mouse(&mut self, mouse: &MouseEvent) -> Option<Message> {
        let on_mouse = self.on_mouse.as_mut()?;
        let attrs = ChangeAttrs {
            text: self.text,
            area: self.state.area.get(),
            offset: self.state.scroll.0,
            cur: 0,
        };

        on_mouse(mouse, self.state, attrs)
    }

    fn adapt(&mut self, buf: &mut Buffer) {
        if self.text.text().height() == 0 {
            return;
        }

        let mut text = self.text.text().clone();

        if let Some(v) = &mut self.state.yanking {
            match v {
                Yanking::One { id } => {
                    if let Some((_, change)) = self.text.find_by_id(id) {
                        for line in text
                            .lines
                            .get_mut(change.range_line.clone())
                            .into_iter()
                            .flatten()
                        {
                            for span in line.iter_mut() {
                                span.style = span.style.fg(Color::Black).bg(Color::Yellow);
                            }
                        }
                    }
                }
                Yanking::Range { ids, .. } => {
                    for id in ids.lines() {
                        let Some((_, change)) = self.text.find_by_long_id(id) else {
                            continue;
                        };

                        for line in text
                            .lines
                            .get_mut(change.range_line.clone())
                            .into_iter()
                            .flatten()
                        {
                            for span in line.iter_mut() {
                                span.style = span.style.fg(Color::Black).bg(Color::Yellow);
                            }
                        }
                    }
                }
            }
        }

        let Some(change) = self.text.beacons().get(self.state.hover) else {
            return;
        };

        for line in text
            .lines
            .get_mut(change.range_line.clone())
            .into_iter()
            .flatten()
        {
            for span in line.iter_mut() {
                span.style = span.style.add_modifier(Modifier::REVERSED);
            }
        }

        Paragraph::new(text)
            .scroll(self.state.scroll)
            .render(self.area(), buf);
    }
}

/// `(index, area)` of every change visible in the viewport, top to bottom.
#[derive(Debug)]
pub struct ChangeAttrs<'a> {
    text: &'a LogText,
    area: Rect,
    offset: u16,
    cur: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct ChangeAttr {
    pub area: Rect,
}

impl Iterator for ChangeAttrs<'_> {
    type Item = (usize, ChangeAttr);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let change = self.text.beacons().get(self.cur)?;
            let index = self.cur;
            self.cur += 1;

            let offset = usize::from(self.offset);
            let start = change.range_line.start.max(offset);
            let end = change
                .range_line
                .end
                .min(offset + usize::from(self.area.height));
            if start >= end {
                continue;
            }

            return Some((
                index,
                ChangeAttr {
                    area: Rect {
                        y: self.area.y + (start - offset) as u16,
                        height: (end - start) as u16,
                        ..self.area
                    },
                },
            ));
        }
    }
}

#[derive(Debug, Default)]
pub struct LogHistoryState {
    /// `(y, x)` offset for scroll
    scroll: (u16, u16),
    hover: usize,
    yanking: Option<Yanking>,
    area: Area,
}

#[derive(Debug)]
pub enum Yanking {
    One {
        id: SmolStr,
    },
    Range {
        base: (SmolStr, SmolStr),
        ids: Box<str>,
    },
}

impl LogHistoryState {
    pub fn hovered(&self) -> usize {
        self.hover
    }

    pub fn hover(&mut self, index: usize) {
        self.hover = index;
    }

    /// `y` offset for scroll
    pub fn offset(&self) -> usize {
        self.scroll.0 as usize
    }

    pub fn reset(&mut self) {
        self.hover(0);
        self.scroll = (0, 0);
    }

    pub async fn yank(&mut self, log: &LogText, jj: &JJHandle, id: &str) {
        match self.yanking.take() {
            None => {
                self.yanking = Some(Yanking::One { id: id.into() });
            }
            Some(Yanking::One { id: prev_id }) => {
                let Some((prev_i, _)) = log.find_by_id(&prev_id) else {
                    return;
                };
                let Some((i, _)) = log.find_by_id(id) else {
                    return;
                };

                let (start, end) = match prev_i.cmp(&i) {
                    Ordering::Less => (id, prev_id.as_str()),
                    Ordering::Greater => (prev_id.as_str(), id),
                    Ordering::Equal => return,
                };

                let revset = format!("{start}::{end}");

                match jj.expand_revset(&revset).await {
                    Ok(ids) => {
                        self.yanking = Some(Yanking::Range {
                            base: (start.into(), end.into()),
                            ids,
                        })
                    }
                    Err(ExpandRevsetError::Invalid) => {
                        self.yanking = Some(Yanking::One { id: prev_id });
                    }
                    Err(e) => {
                        let mut text = e.into_text();
                        text.lines
                            .insert(0, Line::from(format!("revset: {revset}")));
                        ratzgo::log::error("expanding revset", text);
                    }
                }
            }
            Some(Yanking::Range { .. }) => {
                self.yanking = Some(Yanking::One { id: id.into() });
            }
        }
    }

    pub fn unyank(&mut self) -> Option<Yanking> {
        self.yanking.take()
    }

    pub fn yanking(&self) -> Option<&Yanking> {
        self.yanking.as_ref()
    }

    pub fn area(&self) -> Rect {
        self.area.get()
    }

    pub fn scroll_vertical<'a>(
        &mut self,
        log: &'a LogText,
        action: ScrollAction,
    ) -> Option<&'a JJChange> {
        let (i, change) = match action {
            ScrollAction::Fixed(n) => {
                // `vscroll -9999` / `vscroll 9999` mean "all the way up / down": a step past
                // either end lands on the first or last change instead of finding nothing.
                let last = log.beacons().len().saturating_sub(1);
                let i = self.hover.saturating_add_signed(n as isize).min(last);

                if i == self.hover {
                    return None;
                }

                let change = log.beacons().get(i)?;

                (i, change)
            }
            ScrollAction::Viewport(n) => {
                let beacon = log.beacons().get(self.hover)?;

                let offset = (self.area.get().height as f32 * n as f32 * 0.01) as isize;
                let line = beacon.range_line.start.saturating_add_signed(offset);
                let (i, change) = log.find_by_line(line)?;

                if change.id == beacon.id {
                    return None;
                }

                (i, change)
            }
        };

        self.hover(i);
        self.scroll.0 = repos_y_anchored(
            self.scroll.0,
            log.text().height(),
            self.area.get().height,
            4,
            change.range_line.start,
        );

        Some(change)
    }

    pub fn scroll_vertical_fit(&mut self, log: &LogText) {
        let Some(change) = log.beacons().get(self.hovered()) else {
            return;
        };

        self.scroll.0 = repos_y_anchored(
            self.scroll.0,
            log.text().height(),
            self.area.get().height,
            4,
            change.range_line.start,
        );
    }
}

impl<'a, Message> BindArea for LogHistory<'a, Message> {
    fn bind_area(self, area: &Rc<Cell<Rect>>) -> Self {
        self.state.area = area.into();
        self
    }
}

impl<'a, Message> Activable for LogHistory<'a, Message> {
    fn active_mut(&mut self) -> &mut bool {
        &mut self.activity
    }
}

impl<'a, Message> OnKeyBuilder<'a, Message> for LogHistory<'a, Message> {
    fn on_key_mut(&mut self) -> &mut OnKey<'a, Message> {
        &mut self.on_key
    }
}

#[cfg(test)]
mod tests {
    use ratzgo::scroll::ScrollAction;

    use super::*;
    use crate::utils::tui::LogText;

    fn log(count: usize) -> LogText {
        let mut text = String::new();

        for i in 0..count {
            // one change is two lines: the beacon line and its message line (`parse_changes`
            // skips the line after each beacon)
            text.push_str(&format!(
                "\x1b[35m@\x1b[0m\x1b[36ma{i}\x1b[0m\x1b[33mb{i}\x1b[0m change {i}\n  message {i}\n"
            ));
        }

        LogText::new(text.into_bytes())
    }

    #[test]
    fn a_fixed_step_past_either_end_lands_on_the_end() {
        let log = log(4);
        assert_eq!(log.beacons().len(), 4, "beacons must parse");

        let mut state = LogHistoryState::default();
        state.hover(2);

        let change = state
            .scroll_vertical(&log, ScrollAction::Fixed(-9999))
            .expect("to top");
        assert_eq!(change.id, log.beacons()[0].id);
        assert_eq!(state.hovered(), 0);

        // already at the top: a step further up does nothing
        assert!(
            state
                .scroll_vertical(&log, ScrollAction::Fixed(-1))
                .is_none()
        );
        assert_eq!(state.hovered(), 0);

        let change = state
            .scroll_vertical(&log, ScrollAction::Fixed(9999))
            .expect("to bottom");
        assert_eq!(change.id, log.beacons()[3].id);
        assert_eq!(state.hovered(), 3);
        assert!(
            state
                .scroll_vertical(&log, ScrollAction::Fixed(1))
                .is_none()
        );

        // an ordinary step still moves one change
        state
            .scroll_vertical(&log, ScrollAction::Fixed(-1))
            .expect("one up");
        assert_eq!(state.hovered(), 2);
    }
}
