use ratatui::{crossterm::event::KeyEvent, layout::Position};
use ratzgo::scroll::ScrollAction;
use smol_str::SmolStr;

use crate::{
    ui::{
        FilesView,
        view::{log::LogLayout, nav::Tab},
    },
    utils::{
        jj::Split,
        tui::{CompactPathTree, LogText, TreeText},
    },
};

#[derive(Debug)]
pub enum Message {
    Nav(NavMsg),
    Log(LogMsg),
    Bookmarks(BookmarksMsg),
    Tags(TagsMsg),
    Op(OpMsg),
    Notify(NotifyMsg),
    Help(HelpMsg),
    WhichKey(WhichKeyMsg),
    Refresh,
    Exit,
}

#[derive(Debug)]
pub enum NavMsg {
    TabSelect(Tab),
    TabPrev,
    TabNext,
}

#[derive(Debug)]
pub enum LogMsg {
    UpdateHistory(LogText),
    UpdateShow { text: Vec<u8>, version: u32 },
    UpdateFileList(Vec<u8>),
    UpdateFileTree(CompactPathTree),
    UpdateDiff { text: Vec<u8>, version: u32 },
    Layout(LogLayout),
    FilesViewSelect(FilesView),
    FileTreeOpen,
    FileTreeClose,
    ScrollHistory(ScrollAction),
    SelectHistory(usize),
    ScrollDiff(ScrollAction),
    ScrollHDiff(ScrollAction),
    ScrollShow(ScrollAction),
    ScrollFileList(ScrollAction),
    SelectFileList(usize),
    ScrollFileTree(ScrollAction),
    SelectFileTree(Position),
    New { parent: SmolStr },
    Edit { id: SmolStr },
    Desc { id: SmolStr },
    Abandon { id: SmolStr },
    AbandonConfirm(bool),
    Squash { id: SmolStr },
    SquashConfirm(bool),
    Split(Split),
    SplitConfirm(bool),
    Fetch,
    BookmarkListOpen,
    BookmarkListClose,
    BookmarkListSelect { index: Option<usize> },
    BookmarkListScroll(ScrollAction),
    CreatingBookmark { key: KeyEvent },
    TagListOpen,
    TagListClose,
    TagListSelect { index: Option<usize> },
    TagListScroll(ScrollAction),
    CreatingTag { key: KeyEvent },
    Undo,
    UndoConfirm(bool),
    Redo,
    RedoConfirm(bool),
    Yank { id: SmolStr },
    Unyank,
    RebaseListOpen,
    RebaseListClose,
    RebaseListBack,
    RebaseListSelect,
    RebaseListScroll(ScrollAction),
    Rebase { id: SmolStr },
    RebaseConfirm(bool),
    Duplicate { id: SmolStr },
    DuplicateConfirm(bool),
    ResetMode,
    ScrollUnsync(ScrollAction),
    Push,
    PushConfirm(bool),
    Help,
    Paste,
}

#[derive(Debug)]
pub enum BookmarksMsg {
    UpdateTree(TreeText),
    UpdateHistory { text: LogText, version: u32 },
    ScrollTree(ScrollAction),
    SelectTree(Position),
    ScrollHistory(ScrollAction),
    SelectHistory(usize),
    ScrollRemotes(ScrollAction),
    BookmarkOpen,
    BookmarkClose,
    ViewHistory,
    Track,
    TrackConfirm(bool),
    Untrack,
    Delete,
    DeleteConfirm(bool),
    Help,
}

#[derive(Debug)]
pub enum TagsMsg {
    UpdateTree(TreeText),
    ScrollTree(ScrollAction),
    SelectTree(Position),
    ScrollHistory(ScrollAction),
    SelectHistory(usize),
    ScrollRemotes(ScrollAction),
    TagOpen,
    TagClose,
    UpdateHistory { text: LogText, version: u32 },
    ViewHistory,
    Track,
    TrackConfirm(bool),
    Untrack,
    Delete,
    DeleteConfirm(bool),
    Push,
    PushConfirm(bool),
    Help,
}

#[derive(Debug)]
pub enum OpMsg {
    Update(Vec<u8>),
    Scroll(ScrollAction),
    Help,
}

/// What the `WhichKey` state machine has to say about one key press.
#[derive(Debug)]
pub enum WhichKeyMsg {
    /// The key extends a sequence; the popup shows the new candidates.
    Advance,
    /// A sequence was in progress and this key does not continue it.
    Rejected { key_seq: String },
    /// A sequence matched a `run` that does not parse.
    Invalid { run: String, error: String },
    /// A sequence matched an action in the table of `Mode`; `keymap::run::dispatch` turns it
    /// into a message, resolving a scroll's target against the active bits.
    Run(Box<crate::keymap::run::Command>, crate::keymap::Mode),
}

#[derive(Debug)]
pub enum NotifyMsg {
    LogEvent(ratzgo::log::Event),
    Confirm,
}

#[derive(Debug)]
pub enum HelpMsg {
    Page(&'static str),
    Open,
    Scroll(ScrollAction),
    Select(usize),
    Close,
}

impl From<NavMsg> for Message {
    fn from(v: NavMsg) -> Self {
        Self::Nav(v)
    }
}

impl From<LogMsg> for Message {
    fn from(v: LogMsg) -> Self {
        Self::Log(v)
    }
}

impl From<BookmarksMsg> for Message {
    fn from(v: BookmarksMsg) -> Self {
        Self::Bookmarks(v)
    }
}

impl From<TagsMsg> for Message {
    fn from(v: TagsMsg) -> Self {
        Self::Tags(v)
    }
}

impl From<OpMsg> for Message {
    fn from(v: OpMsg) -> Self {
        Self::Op(v)
    }
}

impl From<NotifyMsg> for Message {
    fn from(v: NotifyMsg) -> Self {
        Self::Notify(v)
    }
}

impl From<WhichKeyMsg> for Message {
    fn from(v: WhichKeyMsg) -> Self {
        Self::WhichKey(v)
    }
}

impl From<HelpMsg> for Message {
    fn from(v: HelpMsg) -> Self {
        Self::Help(v)
    }
}
