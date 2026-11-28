use ratatui::crossterm::event::{MouseButton, MouseEventKind};
use ratzgo::{
    component::{BorderType, TabElementKind, Tabs, block},
    core::{Component, RatPosition},
    text::Line,
};
use thin_cell::unsync::ThinCell;

use crate::ui::{HelpMsg, Message};

/// Title positions in the hint bar.
const HELP: usize = 0;
const QUIT: usize = 1;

#[derive(Debug)]
pub struct State {
    pub fetching: ThinCell<bool>,
    pub pushing: ThinCell<bool>,
}

pub fn view(State { fetching, pushing }: State) -> impl Component<Message> + 'static {
    let mut items = vec![Line::from("Help [?]"), Line::from("Quit [q]")];

    if *fetching.borrow() {
        items.push(Line::from("fetching......"));
    }

    if *pushing.borrow() {
        items.push(Line::from("pushing......"));
    }

    let inner = Tabs::new(items)
        .decorate(|v| v.select(None))
        .on_mouse(|mouse, mut elmts| {
            if mouse.kind != MouseEventKind::Down(MouseButton::Left) {
                return None;
            }

            let pos = mouse.position();

            elmts.find_map(|v| {
                let TabElementKind::Title { index } = v.kind else {
                    return None;
                };
                if !v.area.contains(pos) {
                    return None;
                }

                match index {
                    HELP => Some(Message::Help(HelpMsg::Open)),
                    QUIT => Some(Message::Exit),
                    _ => None,
                }
            })
        });

    block(inner).bordered().border_type(BorderType::Rounded)
}
