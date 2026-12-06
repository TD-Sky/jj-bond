//! The `run` strings of the keymap: parsed at key press with `usage-rs`.

use std::ffi::OsStr;

use usage_rs::{Args, Cli, Subcommands, ValueEnum};

/// One parsed `run`, e.g. `scroll history -3`.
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
    /// Scroll a pane by lines
    Scroll(ScrollArgs),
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
    #[usage(value_enum)]
    pub pane: Pane,
    #[usage(allow_negative_numbers)]
    pub lines: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Pane {
    History,
    Show,
    Diff,
    HDiff,
    FileList,
    FileTree,
    TagList,
    BookmarkList,
    RebaseList,
    Remotes,
    Unsync,
    Operations,
    Help,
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

use ratzgo::scroll::ScrollAction;

use crate::{
    ui::{
        BookmarksMsg, FilesView, HelpMsg, LogLayout, LogMsg, MainState, Message, NavMsg, OpMsg,
        Tab, TagsMsg,
    },
    utils::jj::{Split, SplitMode},
};

/// Turn a parsed `run` into the message it stands for.
///
/// Actions that need state (the hovered change, the open modal) read it here; when it is
/// missing the command simply does nothing.
pub fn dispatch(cmd: Command, main: &MainState) -> Option<Message> {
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
        Command::ResetMode => LogMsg::ResetMode.into(),
        Command::FilesView(args) => LogMsg::FilesViewSelect(match args.view {
            FilesViewName::List => FilesView::List,
            FilesViewName::Tree => FilesView::Tree,
        })
        .into(),
        Command::FileTree(args) => match args.action {
            FileTreeAction::Open => LogMsg::FileTreeOpen.into(),
            FileTreeAction::Close => LogMsg::FileTreeClose.into(),
        },
        Command::Scroll(args) => {
            let action = ScrollAction::Fixed(args.lines);

            match args.pane {
                Pane::History => LogMsg::ScrollHistory(action).into(),
                Pane::Show => LogMsg::ScrollShow(action).into(),
                Pane::Diff => LogMsg::ScrollDiff(action).into(),
                Pane::HDiff => LogMsg::ScrollHDiff(action).into(),
                Pane::FileList => LogMsg::ScrollFileList(action).into(),
                Pane::FileTree => LogMsg::ScrollFileTree(action).into(),
                Pane::TagList => LogMsg::TagListScroll(action).into(),
                Pane::BookmarkList => LogMsg::BookmarkListScroll(action).into(),
                Pane::RebaseList => LogMsg::RebaseListScroll(action).into(),
                Pane::Unsync => LogMsg::ScrollUnsync(action).into(),
                Pane::Operations => OpMsg::Scroll(action).into(),
                Pane::Help => HelpMsg::Scroll(action).into(),
                Pane::Remotes => match main.nav_tab {
                    Tab::Tags => TagsMsg::ScrollRemotes(action).into(),
                    _ => BookmarksMsg::ScrollRemotes(action).into(),
                },
            }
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
                // the keybinding has a second variant (`X`), a command has one
                ChangeAction::Split => LogMsg::Split(Split {
                    id,
                    mode: SplitMode::ParentChild,
                })
                .into(),
            }
        }
        Command::Undo => LogMsg::Undo.into(),
        Command::Redo => LogMsg::Redo.into(),
        Command::Fetch => LogMsg::Fetch.into(),
        Command::Paste => LogMsg::Paste.into(),
        Command::Unyank => LogMsg::Unyank.into(),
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
            (ListKind::Rebase, ListAction::Back) => LogMsg::RebaseListBack.into(),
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

    #[test]
    fn plain_commands() {
        assert!(matches!(parse("quit"), Command::Quit));
        assert!(matches!(parse("help"), Command::Help));
        assert!(matches!(parse("reset-mode"), Command::ResetMode));
        assert!(matches!(parse("unyank"), Command::Unyank));
    }

    #[test]
    fn typed_arguments() {
        let Command::Scroll(args) = parse("scroll history -3") else {
            panic!("expected a scroll");
        };
        assert_eq!(args.pane, Pane::History);
        assert_eq!(args.lines, -3);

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
            dispatch(parse("quit"), &main),
            Some(Message::Exit)
        ));
        assert!(matches!(
            dispatch(parse("tab select tags"), &main),
            Some(Message::Nav(NavMsg::TabSelect(Tab::Tags)))
        ));
        let Some(Message::Log(LogMsg::Layout(layout))) =
            dispatch(parse("layout files-diff"), &main)
        else {
            panic!("layout should dispatch");
        };
        assert_eq!(layout, LogLayout::FILES_DIFF);
        assert!(matches!(
            dispatch(parse("scroll history -3"), &main),
            Some(Message::Log(LogMsg::ScrollHistory(ScrollAction::Fixed(-3))))
        ));
    }

    #[test]
    fn state_dependent_commands_do_nothing_without_state() {
        let main = MainState::default();

        // no hovered change
        assert!(dispatch(parse("change edit"), &main).is_none());
        // no open confirmation
        assert!(dispatch(parse("confirm yes"), &main).is_none());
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
            "scroll history",
        ] {
            let error = Command::parse(run).expect_err(run);
            assert!(error.contains(run) || run.is_empty(), "{run}: {error}");
        }
    }
}
