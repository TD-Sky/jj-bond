use ratatui::layout::Rect;
use ratzgo::component::{BorderType, MountPoint, MountView, block};
use thin_cell::unsync::ThinCell;

use crate::{
    keymap::Mode,
    ui::Message,
    utils::tui_which_key::{WhichKey, component::WhichKeyMenu},
};

#[derive(Debug, Default)]
pub struct State {
    /// Mounts the prefix popup above the view tree while a prefix is in progress.
    pub mount_point: MountPoint<Message>,
}

/// Mount the popup while a prefix is in progress and hand back the mounted view, with
/// its `barrier` still chainable (the caller decides what clicks pass through).
pub fn view<'a>(
    State { mount_point }: &'a State,
    which_key: &'a ThinCell<WhichKey<Mode>>,
) -> MountView<'a, Message> {
    let popup = WhichKeyMenu::new(which_key.clone());
    if popup.has_candidates() {
        // The closure is content-blind policy: the bottom fifth of the screen, full
        // width. The `block()` wrapper frames that whole zone; the popup draws only its
        // inner grid (clicks on the border ring are a known gap, deferred).
        mount_point.mount(
            block(popup).bordered().border_type(BorderType::Rounded),
            move |area: Rect| {
                let height = area.height / 5;
                Rect {
                    x: area.x,
                    y: area.bottom().saturating_sub(height),
                    width: area.width,
                    height,
                }
            },
        );
    }

    mount_point.view()
}
