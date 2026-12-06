//! 配置驱动的按键映射与 which-key 序列状态机。

use enumflags2::{BitFlags, bitflags};
use strum::{EnumCount, EnumIter, EnumString};

use crate::{
    keymap::run::Command,
    ui::{Message, WhichKeyMsg},
    utils::tui_which_key::Fed,
};

#[bitflags]
#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    EnumCount,
    EnumIter,
    EnumString,
    strum::Display,
    strum::AsRefStr,
)]
#[strum(serialize_all = "kebab-case")]
#[repr(u32)]
pub enum Mode {
    Global = 1 << 0,
    Notification = 1 << 1,
    LogYank = 1 << 2,
    ConfirmModal = 1 << 3,
    LogUnsync = 1 << 4,
    LogRebaseList = 1 << 5,
    LogTagList = 1 << 6,
    LogBookmarkList = 1 << 7,
    LogHistory = 1 << 8,
    LogHistoryShow = 1 << 9,
    LogFilesDiff = 1 << 10,
    LogDiff = 1 << 11,
    BookmarksRemotes = 1 << 12,
    BookmarksTree = 1 << 13,
    TagsRemotes = 1 << 14,
    TagsTree = 1 << 15,
    Operations = 1 << 16,
    Help = 1 << 17,
    LogShow = 1 << 18,
    BookmarksHistory = 1 << 19,
    TagsHistory = 1 << 20,
}

impl Mode {
    /// The bit position, which is also the index into [`WhichKey::maps`].
    pub fn index(self) -> usize {
        (self as u32).trailing_zeros() as usize
    }
}

pub fn mode_of(bits: u32) -> Mode {
    BitFlags::<Mode>::from_bits(bits)
        .ok()
        .and_then(|v| v.iter().next())
        .expect("a matched table names one mode")
}

pub fn fed_msg(fed: Fed<Mode>) -> Option<Message> {
    Some(match fed {
        Fed::Ignored => return None,
        Fed::Advance => WhichKeyMsg::Advance.into(),
        Fed::Rejected { key_seq } => WhichKeyMsg::Rejected { key_seq }.into(),
        Fed::Matched { mode, map } => match Command::parse(&map.run) {
            Ok(cmd) => WhichKeyMsg::Run(Box::new(cmd), mode_of(mode)).into(),
            Err(error) => WhichKeyMsg::Invalid {
                run: map.run.clone(),
                error,
            }
            .into(),
        },
    })
}
