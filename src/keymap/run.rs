//! The `run` strings of the keymap: parsed at key press with `usage-rs`.

use std::ffi::OsStr;

use enumflags2::BitFlags;
use ratzgo::scroll::ScrollAction;
use usage_rs::{Args, Cli, Subcommands, ValueEnum};

use crate::{
    keymap::Mode,
    ui::{
        BookmarksMsg, FilesView, HelpMsg, LogLayout, LogMsg, MainState, Message, NavMsg, NotifyMsg,
        OpMsg, Tab, TagsMsg,
    },
    utils::jj::{LogMode, Split, SplitMode},
};

/// One parsed `run`, e.g. `vscroll -3`.
#[derive(Debug, Cli)]
#[usage(bin = "run")]
pub struct Run {
    #[usage(subcommand)]
    pub cmd: Command,
}

#[derive(Debug, Subcommands)]
pub enum Command {
    /// Quit the process
    Quit,
    /// Open the help page of the current tab
    Help,
    /// Switch the nav tab
    Tab(TabArgs),
    /// Pick the layout of the log tab
    Layout(LayoutArgs),
    /// Reset the log modes
    ResetMode,
    /// Pick the list or the tree of the files pane
    FilesView(FilesViewArgs),
    /// Open or close the file tree
    FileTree(FileTreeArgs),
    /// Scroll the active pane vertically
    #[usage(name = "vscroll")]
    VScroll(ScrollArgs),
    /// Scroll the active pane horizontally
    #[usage(name = "hscroll")]
    HScroll(ScrollArgs),
    /// Act on the change under the cursor
    Change(ChangeArgs),
    /// Undo the last operation
    Undo,
    /// Redo the last undone operation
    Redo,
    /// Fetch from remotes
    Fetch,
    /// Push the bookmark or tag under the cursor
    Push,
    /// Paste the yanked change
    Paste,
    /// Dismiss the notification on screen
    Dismiss,
    /// Clear the yanked change
    Unyank,
    /// Open, close or pick from one of the modal lists
    List(ListArgs),
    /// Answer the open confirmation
    Confirm(ConfirmArgs),
    /// Act on the bookmarks tab
    Bookmark(BookmarkArgs),
    /// Act on the tags tab
    Tag(TagArgs),
    /// Act on the help page
    HelpPage(HelpPageArgs),
}

#[derive(Debug, Args)]
pub struct TabArgs {
    #[usage(value_enum)]
    pub action: TabAction,
    /// Required by `select`
    #[usage(value_enum)]
    pub target: Option<TabTarget>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TabAction {
    Select,
    Prev,
    Next,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TabTarget {
    Log,
    Bookmarks,
    Tags,
    Operations,
}

#[derive(Debug, Args)]
pub struct LayoutArgs {
    #[usage(value_enum)]
    pub layout: LayoutName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LayoutName {
    History,
    Diff,
    HistoryFiles,
    FilesDiff,
}

#[derive(Debug, Args)]
pub struct FilesViewArgs {
    #[usage(value_enum)]
    pub view: FilesViewName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FilesViewName {
    List,
    Tree,
    Toggle,
}

#[derive(Debug, Args)]
pub struct FileTreeArgs {
    #[usage(value_enum)]
    pub action: FileTreeAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FileTreeAction {
    Open,
    Close,
}

#[derive(Debug, Args)]
pub struct ScrollArgs {
    #[usage(allow_negative_numbers)]
    pub amount: Amount,
}

/// A scroll distance: `5` is lines, `50%` is a percentage of the viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Amount {
    pub value: i16,
    pub percent: bool,
}

impl Amount {
    pub fn action(self) -> ScrollAction {
        if self.percent {
            ScrollAction::Viewport(self.value)
        } else {
            ScrollAction::Fixed(self.value)
        }
    }
}

impl std::str::FromStr for Amount {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (digits, percent) = match text.strip_suffix('%') {
            Some(v) => (v, true),
            None => (text, false),
        };
        let value = digits
            .parse::<i16>()
            .map_err(|_| format!("`{text}` is neither lines (`3`) nor a percent (`50%`)"))?;

        Ok(Self { value, percent })
    }
}

#[derive(Debug, Args)]
pub struct ChangeArgs {
    #[usage(value_enum)]
    pub action: ChangeAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ChangeAction {
    New,
    Edit,
    Desc,
    Abandon,
    Squash,
    Split,
    SplitParallel,
    Duplicate,
    Rebase,
    Yank,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    #[usage(value_enum)]
    pub list: ListKind,
    #[usage(value_enum)]
    pub action: ListAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ListKind {
    Tag,
    Bookmark,
    Rebase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ListAction {
    Open,
    Close,
    Create,
    Back,
    Select,
}

#[derive(Debug, Args)]
pub struct ConfirmArgs {
    #[usage(value_enum)]
    pub answer: YesNo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum YesNo {
    Yes,
    No,
}

#[derive(Debug, Args)]
pub struct BookmarkArgs {
    #[usage(value_enum)]
    pub action: BookmarkAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BookmarkAction {
    Open,
    Close,
    ViewHistory,
    Track,
    Untrack,
    Delete,
}

#[derive(Debug, Args)]
pub struct TagArgs {
    #[usage(value_enum)]
    pub action: TagAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TagAction {
    Open,
    Close,
    ViewHistory,
    Track,
    Untrack,
    Delete,
    Push,
}

#[derive(Debug, Args)]
pub struct HelpPageArgs {
    #[usage(value_enum)]
    pub action: HelpPageAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum HelpPageAction {
    Select,
    Close,
}

impl Command {
    /// Split one `run` string into words and parse it.
    pub fn parse(run: &str) -> Result<Self, String> {
        let words = shlex::split(run).ok_or_else(|| format!("`{run}`: unbalanced quotes"))?;

        if words.is_empty() {
            return Err(format!("`{run}`: names no command"));
        }

        let argv = words
            .iter()
            .map(|v| OsStr::new(v.as_str()))
            .collect::<Vec<_>>();

        Run::parse_from(&argv).map(|v| v.cmd).map_err(|e| {
            let detail = usage_rs::render_failure_plain(Run::spec(), &argv, &e);

            format!("`{run}`: {detail}")
        })
    }
}

/// The direction a scroll command moves.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Vertical,
    Horizontal,
}

/// The modes that own a pane `vscroll` can move.
const VERTICAL_PANES: &[Mode] = &[
    Mode::LogHistory,
    Mode::LogHistoryShow,
    Mode::LogShow,
    Mode::LogFilesDiff,
    Mode::LogDiff,
    Mode::LogTagList,
    Mode::LogBookmarkList,
    Mode::LogRebaseList,
    Mode::LogUnsync,
    Mode::BookmarksRemotes,
    Mode::BookmarksTree,
    Mode::BookmarksHistory,
    Mode::TagsRemotes,
    Mode::TagsTree,
    Mode::TagsHistory,
    Mode::Operations,
    Mode::Help,
];

/// The modes that own a pane `hscroll` can move: only the diff scrolls sideways.
const HORIZONTAL_PANES: &[Mode] = &[Mode::LogDiff];

/// Where a scroll goes: the mode whose table matched if it owns a pane, otherwise — for a
/// pane-less mode such as `global` — the first active mode that does (bit order, which is
/// the focused pane: `log-history-show` before `log-show`).
fn scroll_mode(mode: Mode, active: BitFlags<Mode>, axis: Axis) -> Option<Mode> {
    let panes = match axis {
        Axis::Vertical => VERTICAL_PANES,
        Axis::Horizontal => HORIZONTAL_PANES,
    };

    panes
        .contains(&mode)
        .then_some(mode)
        .or_else(|| panes.iter().copied().find(|v| active.contains(*v)))
}

/// The message a pane takes for a scroll: `vscroll` moves it up and down, `hscroll` moves
/// the diff sideways. `None` when the mode owns no such pane.
fn scroll_message(
    mode: Mode,
    axis: Axis,
    action: ScrollAction,
    main: &MainState,
) -> Option<Message> {
    Some(match (mode, axis) {
        (
            Mode::LogHistory | Mode::LogHistoryShow | Mode::BookmarksHistory | Mode::TagsHistory,
            Axis::Vertical,
        ) => LogMsg::ScrollHistory(action).into(),
        (Mode::LogShow, Axis::Vertical) => LogMsg::ScrollShow(action).into(),
        (Mode::LogDiff, Axis::Vertical) => LogMsg::ScrollDiff(action).into(),
        (Mode::LogDiff, Axis::Horizontal) => LogMsg::ScrollHDiff(action).into(),
        (Mode::LogFilesDiff, Axis::Vertical) => match main.log_files_view {
            FilesView::List => LogMsg::ScrollFileList(action).into(),
            FilesView::Tree => LogMsg::ScrollFileTree(action).into(),
        },
        (Mode::LogTagList, Axis::Vertical) => LogMsg::TagListScroll(action).into(),
        (Mode::LogBookmarkList, Axis::Vertical) => LogMsg::BookmarkListScroll(action).into(),
        (Mode::LogRebaseList, Axis::Vertical) => LogMsg::RebaseListScroll(action).into(),
        (Mode::LogUnsync, Axis::Vertical) => LogMsg::ScrollUnsync(action).into(),
        (Mode::BookmarksRemotes, Axis::Vertical) => BookmarksMsg::ScrollRemotes(action).into(),
        (Mode::TagsRemotes, Axis::Vertical) => TagsMsg::ScrollRemotes(action).into(),
        (Mode::BookmarksTree, Axis::Vertical) => BookmarksMsg::ScrollTree(action).into(),
        (Mode::TagsTree, Axis::Vertical) => TagsMsg::ScrollTree(action).into(),
        (Mode::Operations, Axis::Vertical) => OpMsg::Scroll(action).into(),
        (Mode::Help, Axis::Vertical) => HelpMsg::Scroll(action).into(),
        _ => return None,
    })
}

/// Turn a parsed `run` into the message it stands for.
///
/// Actions that need state (the hovered change, the open modal) read it here; when it is
/// missing the command simply does nothing.
pub fn dispatch(
    cmd: Command,
    main: &MainState,
    mode: Mode,
    active: BitFlags<Mode>,
) -> Option<Message> {
    let hovered = || {
        main.log_history
            .beacons()
            .get(main.log_history_state.hovered())
            .map(|v| v.id.clone())
    };

    Some(match cmd {
        Command::Quit => Message::Exit,
        Command::Help => Message::Help(HelpMsg::Open),
        Command::Tab(args) => match args.action {
            TabAction::Prev => NavMsg::TabPrev.into(),
            TabAction::Next => NavMsg::TabNext.into(),
            TabAction::Select => NavMsg::TabSelect(match args.target? {
                TabTarget::Log => Tab::Log,
                TabTarget::Bookmarks => Tab::Bookmarks,
                TabTarget::Tags => Tab::Tags,
                TabTarget::Operations => Tab::Operations,
            })
            .into(),
        },
        Command::Layout(args) => LogMsg::Layout(match args.layout {
            LayoutName::History => LogLayout::HISTORY,
            LayoutName::Diff => LogLayout::DIFF,
            LayoutName::HistoryFiles => LogLayout::HISTORY_FILES,
            LayoutName::FilesDiff => LogLayout::FILES_DIFF,
        })
        .into(),
        Command::ResetMode => {
            if main.log_mode == LogMode::Default || main.log_layout != LogLayout::HISTORY {
                return None;
            }

            LogMsg::ResetMode.into()
        }
        Command::FilesView(args) => LogMsg::FilesViewSelect(match args.view {
            FilesViewName::List => FilesView::List,
            FilesViewName::Tree => FilesView::Tree,
            FilesViewName::Toggle => match main.log_files_view {
                FilesView::List => FilesView::Tree,
                FilesView::Tree => FilesView::List,
            },
        })
        .into(),
        Command::FileTree(args) => match args.action {
            FileTreeAction::Open => LogMsg::FileTreeOpen.into(),
            FileTreeAction::Close => LogMsg::FileTreeClose.into(),
        },
        Command::VScroll(args) => {
            let target = scroll_mode(mode, active, Axis::Vertical)?;

            scroll_message(target, Axis::Vertical, args.amount.action(), main)?
        }
        Command::HScroll(args) => {
            let target = scroll_mode(mode, active, Axis::Horizontal)?;

            scroll_message(target, Axis::Horizontal, args.amount.action(), main)?
        }
        Command::Change(args) => {
            let id = hovered()?;

            match args.action {
                ChangeAction::New => LogMsg::New { parent: id }.into(),
                ChangeAction::Edit => LogMsg::Edit { id }.into(),
                ChangeAction::Desc => LogMsg::Desc { id }.into(),
                ChangeAction::Abandon => LogMsg::Abandon { id }.into(),
                ChangeAction::Squash => LogMsg::Squash { id }.into(),
                ChangeAction::Duplicate => LogMsg::Duplicate { id }.into(),
                ChangeAction::Rebase => LogMsg::Rebase { id }.into(),
                ChangeAction::Yank => LogMsg::Yank { id }.into(),
                ChangeAction::Split => LogMsg::Split(Split {
                    id,
                    mode: SplitMode::ParentChild,
                })
                .into(),
                ChangeAction::SplitParallel => LogMsg::Split(Split {
                    id,
                    mode: SplitMode::Parallel,
                })
                .into(),
            }
        }
        Command::Undo => LogMsg::Undo.into(),
        Command::Redo => LogMsg::Redo.into(),
        Command::Fetch => LogMsg::Fetch.into(),
        Command::Paste => LogMsg::Paste.into(),
        Command::Unyank => LogMsg::Unyank.into(),
        Command::Dismiss => Message::Notify(NotifyMsg::Confirm),
        Command::Push => match main.nav_tab {
            Tab::Tags => TagsMsg::Push.into(),
            Tab::Bookmarks => BookmarksMsg::Track.into(),
            _ => LogMsg::Push.into(),
        },
        Command::List(args) => match (args.list, args.action) {
            (ListKind::Tag, ListAction::Open) => LogMsg::TagListOpen.into(),
            (ListKind::Tag, ListAction::Close) => LogMsg::TagListClose.into(),
            (ListKind::Tag, ListAction::Select) => LogMsg::TagListSelect { index: None }.into(),
            (ListKind::Bookmark, ListAction::Open) => LogMsg::BookmarkListOpen.into(),
            (ListKind::Bookmark, ListAction::Close) => LogMsg::BookmarkListClose.into(),
            (ListKind::Bookmark, ListAction::Select) => {
                LogMsg::BookmarkListSelect { index: None }.into()
            }
            (ListKind::Rebase, ListAction::Open) => LogMsg::RebaseListOpen.into(),
            (ListKind::Rebase, ListAction::Close) => LogMsg::RebaseListClose.into(),
            (ListKind::Rebase, ListAction::Back) => {
                if main.log_modal_rebase_from.is_some() {
                    LogMsg::RebaseListBack.into()
                } else {
                    LogMsg::RebaseListClose.into()
                }
            }
            (ListKind::Rebase, ListAction::Select) => LogMsg::RebaseListSelect.into(),
            // typing a new name starts from the key press itself, and only the rebase list
            // knows what going back means
            (_, ListAction::Create | ListAction::Back) => return None,
        },
        Command::Confirm(args) => {
            let yes = args.answer == YesNo::Yes;

            if main.log_abandon.is_some() {
                LogMsg::AbandonConfirm(yes).into()
            } else if main.log_squash.is_some() {
                LogMsg::SquashConfirm(yes).into()
            } else if main.log_rebase.is_some() {
                LogMsg::RebaseConfirm(yes).into()
            } else if main.log_duplicate.is_some() {
                LogMsg::DuplicateConfirm(yes).into()
            } else if main.log_split.is_some() {
                LogMsg::SplitConfirm(yes).into()
            } else if main.log_modal_undo_state {
                LogMsg::UndoConfirm(yes).into()
            } else if main.log_modal_redo_state {
                LogMsg::RedoConfirm(yes).into()
            } else if main.log_modal_unsync.is_some() {
                LogMsg::PushConfirm(yes).into()
            } else if main.bookmarks_modal_delete.is_some() {
                BookmarksMsg::DeleteConfirm(yes).into()
            } else if main.bookmarks_modal_remotes.is_some() {
                BookmarksMsg::TrackConfirm(yes).into()
            } else if main.tags_modal_delete.is_some() {
                TagsMsg::DeleteConfirm(yes).into()
            } else if main.tags_modal_push.is_some() {
                TagsMsg::PushConfirm(yes).into()
            } else if main.tags_modal_remotes.is_some() {
                TagsMsg::TrackConfirm(yes).into()
            } else {
                return None;
            }
        }
        Command::Bookmark(args) => match args.action {
            BookmarkAction::Open => BookmarksMsg::BookmarkOpen.into(),
            BookmarkAction::Close => BookmarksMsg::BookmarkClose.into(),
            BookmarkAction::ViewHistory => BookmarksMsg::ViewHistory.into(),
            BookmarkAction::Track => BookmarksMsg::Track.into(),
            BookmarkAction::Untrack => BookmarksMsg::Untrack.into(),
            BookmarkAction::Delete => BookmarksMsg::Delete.into(),
        },
        Command::Tag(args) => match args.action {
            TagAction::Open => TagsMsg::TagOpen.into(),
            TagAction::Close => TagsMsg::TagClose.into(),
            TagAction::ViewHistory => TagsMsg::ViewHistory.into(),
            TagAction::Track => TagsMsg::Track.into(),
            TagAction::Untrack => TagsMsg::Untrack.into(),
            TagAction::Delete => TagsMsg::Delete.into(),
            TagAction::Push => TagsMsg::Push.into(),
        },
        Command::HelpPage(args) => match args.action {
            HelpPageAction::Select => return None,
            HelpPageAction::Close => HelpMsg::Close.into(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(run: &str) -> Command {
        Command::parse(run).unwrap_or_else(|e| panic!("{run}: {e}"))
    }

    /// Dispatch as if the key came from `mode`'s table with only that mode active.
    fn in_mode(run: &str, main: &MainState, mode: Mode) -> Option<Message> {
        dispatch(parse(run), main, mode, mode.into())
    }

    #[test]
    fn plain_commands() {
        assert!(matches!(parse("quit"), Command::Quit));
        assert!(matches!(parse("help"), Command::Help));
        assert!(matches!(parse("reset-mode"), Command::ResetMode));
        assert!(matches!(parse("unyank"), Command::Unyank));
    }

    #[test]
    fn typed_arguments() {
        let Command::VScroll(args) = parse("vscroll -3") else {
            panic!("expected a scroll");
        };
        assert_eq!(
            args.amount,
            Amount {
                value: -3,
                percent: false,
            }
        );

        let Command::VScroll(args) = parse("vscroll 50%") else {
            panic!("expected a percentage");
        };
        assert_eq!(
            args.amount,
            Amount {
                value: 50,
                percent: true,
            }
        );

        let Command::HScroll(args) = parse("hscroll -25%") else {
            panic!("expected a horizontal scroll");
        };
        assert_eq!(
            args.amount,
            Amount {
                value: -25,
                percent: true,
            }
        );

        let Command::Tab(args) = parse("tab select log") else {
            panic!("expected a tab");
        };
        assert_eq!(args.action, TabAction::Select);
        assert_eq!(args.target, Some(TabTarget::Log));

        let Command::Tab(args) = parse("tab prev") else {
            panic!("expected a tab");
        };
        assert_eq!(args.action, TabAction::Prev);
        assert_eq!(args.target, None);

        let Command::Layout(args) = parse("layout files-diff") else {
            panic!("expected a layout");
        };
        assert_eq!(args.layout, LayoutName::FilesDiff);
    }

    #[test]
    fn stateless_commands_dispatch() {
        let main = MainState::default();

        assert!(matches!(
            in_mode("quit", &main, Mode::Global),
            Some(Message::Exit)
        ));
        assert!(matches!(
            in_mode("tab select tags", &main, Mode::Global),
            Some(Message::Nav(NavMsg::TabSelect(Tab::Tags)))
        ));
        let Some(Message::Log(LogMsg::Layout(layout))) =
            in_mode("layout files-diff", &main, Mode::Global)
        else {
            panic!("layout should dispatch");
        };
        assert_eq!(layout, LogLayout::FILES_DIFF);
    }

    #[test]
    fn scroll_goes_to_the_pane_of_the_mode_that_matched() {
        let main = MainState::default();

        assert!(matches!(
            in_mode("vscroll -3", &main, Mode::LogHistory),
            Some(Message::Log(LogMsg::ScrollHistory(ScrollAction::Fixed(-3))))
        ));
        assert!(matches!(
            in_mode("vscroll 50%", &main, Mode::LogHistory),
            Some(Message::Log(LogMsg::ScrollHistory(ScrollAction::Viewport(
                50
            ))))
        ));
        // the show pane beside the history has its own mode
        assert!(matches!(
            in_mode("vscroll -25%", &main, Mode::LogShow),
            Some(Message::Log(LogMsg::ScrollShow(ScrollAction::Viewport(
                -25
            ))))
        ));
        // only the diff scrolls sideways; elsewhere hscroll does nothing
        assert!(matches!(
            in_mode("hscroll 25%", &main, Mode::LogDiff),
            Some(Message::Log(LogMsg::ScrollHDiff(ScrollAction::Viewport(
                25
            ))))
        ));
        assert!(in_mode("hscroll 25%", &main, Mode::LogHistory).is_none());
        assert!(matches!(
            in_mode("vscroll 1", &main, Mode::LogDiff),
            Some(Message::Log(LogMsg::ScrollDiff(ScrollAction::Fixed(1))))
        ));
        // a binding in a mode without a pane scrolls the focused one among the active modes
        assert!(matches!(
            dispatch(
                parse("vscroll -1000"),
                &main,
                Mode::Global,
                Mode::Global | Mode::LogHistory
            ),
            Some(Message::Log(LogMsg::ScrollHistory(ScrollAction::Fixed(
                -1000
            ))))
        ));
        // with nothing focusable active there is no target to scroll
        assert!(
            dispatch(
                parse("vscroll -1000"),
                &main,
                Mode::Global,
                Mode::Global.into()
            )
            .is_none()
        );
    }

    #[test]
    fn state_dependent_commands_do_nothing_without_state() {
        let main = MainState::default();

        // no hovered change
        assert!(in_mode("change edit", &main, Mode::LogHistory).is_none());
        // no open confirmation
        assert!(in_mode("confirm yes", &main, Mode::ConfirmModal).is_none());
    }

    #[test]
    fn multi_word_values() {
        let Command::Bookmark(args) = parse("bookmark view-history") else {
            panic!("expected a bookmark");
        };
        assert_eq!(args.action, BookmarkAction::ViewHistory);
    }

    #[test]
    fn unknown_things_are_reported_with_the_run_text() {
        for run in [
            "scroll hsitory -3",
            "",
            "quit now",
            "nope",
            "vscroll",
            "vscroll 3x",
        ] {
            let error = Command::parse(run).expect_err(run);
            assert!(error.contains(run) || run.is_empty(), "{run}: {error}");
        }
    }
}
