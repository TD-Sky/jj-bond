use ratatui::layout::Rect;
use ratzgo::component::{BorderType, MountPoint, MountView, block};
use thin_cell::unsync::ThinCell;

use crate::{keymap::WhichKeyState, ui::Message, utils::tui_which_key::component::WhichKeyPopup};

/// The which-key popup's view state: the slot the popup renders through. The engine cell
/// itself is NOT view state - it is owned by `State::which_key` and shared with the
/// `WithWhichKey` key-handling layer; this view only reads it.
#[derive(Debug, Default)]
pub struct State {
    /// Mounts the prefix popup above the view tree while a prefix is in progress.
    pub mount_point: MountPoint<Message>,
}

/// Mount the popup while a prefix is in progress and hand back the mounted view, with
/// its `barrier` still chainable (the caller decides what clicks pass through).
pub fn view<'a>(
    State { mount_point }: &'a State,
    which_key: &'a ThinCell<WhichKeyState>,
) -> MountView<'a, Message> {
    // The popup picks its own box through the mount constraint (bottom, full screen width,
    // above the hint bar), with the column count derived from the column width; the border
    // comes from the `block()` wrapper, the popup itself draws only its inner grid.
    let popup = WhichKeyPopup::new(which_key.clone());
    let (w, rows) = popup.metrics();
    if rows > 0 {
        mount_point.mount(
            block(popup).bordered().border_type(BorderType::Rounded),
            move |area: Rect| {
                let n = 1.max((area.width.saturating_sub(2) + 1) / (w + 1)) as usize;
                let height = (rows.div_ceil(n) + 2).min(area.height.saturating_sub(3).into());

                Rect {
                    x: area.x,
                    y: area
                        .bottom()
                        .saturating_sub(height as u16)
                        .saturating_sub(3),
                    width: area.width,
                    height: height as u16,
                }
            },
        );
    }

    mount_point.view()
}
