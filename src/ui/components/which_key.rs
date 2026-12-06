//! The `WhichKey` interception layer and, later, its prefix popup.

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyEvent, MouseButton, MouseEvent, MouseEventKind},
    layout::Rect,
    prelude::*,
    widgets::{Block, BorderType, Paragraph},
};
use ratzgo::core::Component;
use thin_cell::unsync::ThinCell;

use crate::{
    keymap::{Fed, WhichKeyState, run::Command, sequence_text},
    ui::{Message, WhichKeyMsg},
};

/// Wraps the whole view tree and feeds every key press to [`WhichKeyState`] first.
///
/// A key that neither continues nor starts a sequence is passed straight down, so single-key
/// bindings keep working exactly as before.
pub struct WhichKeyLayer<'a> {
    inner: Box<dyn Component<Message> + 'a>,
    which_key: ThinCell<WhichKeyState>,
}

impl std::fmt::Debug for WhichKeyLayer<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WhichKeyLayer")
            .field("which_key", &self.which_key)
            .finish_non_exhaustive()
    }
}

impl<'a> WhichKeyLayer<'a> {
    pub fn new(
        inner: Box<dyn Component<Message> + 'a>,
        which_key: ThinCell<WhichKeyState>,
    ) -> Self {
        Self { inner, which_key }
    }
}

impl Component<Message> for WhichKeyLayer<'_> {
    fn activity(&self) -> bool {
        self.inner.activity()
    }

    fn area(&self) -> Rect {
        self.inner.area()
    }

    fn set_area(&mut self, area: Rect) {
        self.inner.set_area(area);
    }

    fn handle_key(&mut self, key: &KeyEvent) -> Option<Message> {
        let fed = self.which_key.borrow().feed(key);

        match fed {
            Fed::Ignored => self.inner.handle_key(key),
            Fed::Advance => Some(WhichKeyMsg::Advance.into()),
            Fed::Rejected(sequence) => Some(WhichKeyMsg::Rejected(sequence).into()),
            Fed::Matched(map) => Some(match Command::parse(&map.run) {
                Ok(cmd) => WhichKeyMsg::Run(Box::new(cmd)).into(),
                Err(error) => WhichKeyMsg::Invalid {
                    run: map.run.clone(),
                    error,
                }
                .into(),
            }),
        }
    }

    fn handle_mouse(&mut self, mouse: &MouseEvent) -> Option<Message> {
        self.inner.handle_mouse(mouse)
    }

    fn handle_paste(&mut self, content: &str) -> Option<Message> {
        self.inner.handle_paste(content)
    }

    fn adapt(&mut self, buf: &mut Buffer) {
        self.inner.adapt(buf);
    }
}

/// The yazi-style list of what the current prefix can still become.
///
/// It sits on top of the view tree: keys fall through it (`activity` is false), but a click
/// inside it is swallowed — by `Stack`'s "topmost area wins" rule — and cancels the sequence.
pub struct WhichKeyPopup {
    which_key: ThinCell<WhichKeyState>,
    outer: Rect,
}

impl std::fmt::Debug for WhichKeyPopup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WhichKeyPopup")
            .field("which_key", &self.which_key)
            .field("outer", &self.outer)
            .finish()
    }
}

pub fn which_key_popup(which_key: ThinCell<WhichKeyState>) -> WhichKeyPopup {
    WhichKeyPopup {
        which_key,
        outer: Rect::ZERO,
    }
}

impl WhichKeyPopup {
    /// The rows: a mode header, then its candidates.
    fn lines(&self) -> Vec<Line<'static>> {
        let state = self.which_key.borrow();
        let mut lines = Vec::new();
        let mut current = None;

        for (mode, map) in state.candidates() {
            if current != Some(mode) {
                current = Some(mode);
                lines.push(
                    Line::from(format!(" {}", mode.name()))
                        .style(Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                );
            }

            lines.push(Line::from(vec![
                Span::raw(format!("   {:<14}", sequence_text(&map.on)))
                    .style(Style::new().fg(Color::Cyan)),
                Span::raw(map.desc.clone()).style(Style::new().fg(Color::Gray)),
            ]));
        }

        lines
    }

    /// Where the popup lands: bottom left, just above the hint bar.
    fn rect(&self) -> Rect {
        let mut lines = self.lines();
        let outer = self.outer;

        if lines.is_empty() || outer.is_empty() {
            return Rect::ZERO;
        }

        let height = u16::try_from(lines.len())
            .unwrap_or(u16::MAX)
            .saturating_add(2)
            .min(outer.height.saturating_sub(3));
        let width = lines
            .iter()
            .map(|v| v.width())
            .max()
            .unwrap_or_default()
            // one column of padding on the right, so the text never touches the border
            .saturating_add(3)
            .min(usize::from(outer.width)) as u16;

        lines.truncate(usize::from(height.saturating_sub(2)));

        Rect {
            x: outer.x,
            y: outer.bottom().saturating_sub(height).saturating_sub(3),
            width,
            height: u16::try_from(lines.len())
                .unwrap_or_default()
                .saturating_add(2),
        }
    }
}

impl Component<Message> for WhichKeyPopup {
    fn activity(&self) -> bool {
        false
    }

    /// The popup rect, not the whole screen: `Stack` hit-tests mouse events by area.
    fn area(&self) -> Rect {
        self.rect()
    }

    fn set_area(&mut self, area: Rect) {
        self.outer = area;
    }

    fn handle_mouse(&mut self, mouse: &MouseEvent) -> Option<Message> {
        if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
            self.which_key.borrow().clear();
        }

        None
    }

    fn adapt(&mut self, buf: &mut ratatui::buffer::Buffer) {
        let mut lines = self.lines();
        let rect = self.rect();

        if rect.is_empty() {
            return;
        }

        lines.truncate(usize::from(rect.height.saturating_sub(2)));

        Paragraph::new(lines)
            .block(Block::bordered().border_type(BorderType::Rounded))
            .render(rect, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::Config,
        keymap::{Mode, parse_key, run::*},
        ui::State,
    };

    fn state() -> State {
        let state = State {
            config: Config::default(),
            ..Default::default()
        };

        let which_key = state.which_key.clone();
        state.config.keymap.install(&mut which_key.borrow());
        state
    }

    #[test]
    fn global_keys_flow_through_the_keymap() {
        let mut state = state();
        let mut view = crate::ui::view::root::view(&mut state);
        let key = |text: &str| parse_key(text).expect("key");

        let Some(Message::WhichKey(WhichKeyMsg::Run(cmd))) = view.handle_key(&key("1")) else {
            panic!("`1` should become a command");
        };
        assert!(matches!(
            *cmd,
            Command::Tab(TabArgs {
                action: TabAction::Select,
                target: Some(TabTarget::Log),
            })
        ));

        let Some(Message::WhichKey(WhichKeyMsg::Run(cmd))) = view.handle_key(&key("q")) else {
            panic!("`q` should become a command");
        };
        assert!(matches!(*cmd, Command::Quit));

        // a bare `j` is nobody's sequence: the component tree handles it instead
        assert!(!matches!(
            view.handle_key(&key("j")),
            Some(Message::WhichKey(_))
        ));
    }

    #[test]
    fn a_sequence_advances_then_matches() {
        let mut state = state();
        let which_key = state.which_key.clone();
        let mut view = crate::ui::view::root::view(&mut state);
        let key = |text: &str| parse_key(text).expect("key");

        assert!(matches!(
            view.handle_key(&key("g")),
            Some(Message::WhichKey(WhichKeyMsg::Advance))
        ));
        assert_eq!(which_key.borrow().current().len(), 1);

        let Some(Message::WhichKey(WhichKeyMsg::Run(cmd))) = view.handle_key(&key("g")) else {
            panic!("`g g` should complete");
        };
        assert!(matches!(
            *cmd,
            Command::Scroll(ScrollArgs {
                pane: Pane::History,
                lines: -1000,
            })
        ));
        assert!(which_key.borrow().current().is_empty());
    }

    #[test]
    fn a_broken_sequence_is_swallowed() {
        let mut state = state();
        let which_key = state.which_key.clone();
        let mut view = crate::ui::view::root::view(&mut state);
        let key = |text: &str| parse_key(text).expect("key");

        view.handle_key(&key("g"));

        let Some(Message::WhichKey(WhichKeyMsg::Rejected(text))) = view.handle_key(&key("z"))
        else {
            panic!("`g z` should be rejected");
        };
        assert_eq!(text, "g z");
        assert!(which_key.borrow().current().is_empty());
    }

    #[test]
    fn unparseable_runs_are_reported() {
        let mut state = state();
        state.which_key.borrow().set(
            Mode::Global,
            vec![crate::keymap::Keymap {
                on: vec![parse_key("z").expect("key")],
                run: "scroll hsitory -3".to_owned(),
                desc: String::new(),
            }],
        );

        let mut view = crate::ui::view::root::view(&mut state);

        let Some(Message::WhichKey(WhichKeyMsg::Invalid { run, error })) =
            view.handle_key(&parse_key("z").expect("key"))
        else {
            panic!("a bad `run` should be reported");
        };
        assert_eq!(run, "scroll hsitory -3");
        assert!(error.contains("scroll hsitory -3"), "{error}");
    }

    #[test]
    fn the_popup_hides_without_a_prefix() {
        let state = state();
        let cpt = which_key_popup(state.which_key.clone());

        assert!(cpt.area().is_empty());
    }

    #[test]
    fn global_keys_stay_off_while_typing_a_name() {
        let mut state = state();
        state.main.log_modal_tag_list_state.1 =
            Some(crate::ui::components::TextAreaState::default());

        let mut view = crate::ui::view::root::view(&mut state);

        assert!(view.handle_key(&parse_key("q").expect("key")).is_none());
    }
}
