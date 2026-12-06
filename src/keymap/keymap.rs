//! 配置驱动的按键映射与 which-key 序列状态机。

use enumflags2::bitflags;

use crate::{
    keymap::run::Command,
    ui::{Message, WhichKeyMsg},
    utils::tui_which_key::{Fed, WhichKey},
};

/// The "tabs" a keymap belongs to; names match the `[keymap.<mode>]` config keys.
#[bitflags]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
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
    /// How many modes there are, i.e. the `N` of [`WhichKey`].
    pub const COUNT: usize = 21;

    /// In bit order: the lower the bit, the earlier it is matched.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Global,
        Self::Notification,
        Self::LogYank,
        Self::ConfirmModal,
        Self::LogUnsync,
        Self::LogRebaseList,
        Self::LogTagList,
        Self::LogBookmarkList,
        Self::LogHistory,
        Self::LogHistoryShow,
        Self::LogFilesDiff,
        Self::LogDiff,
        Self::BookmarksRemotes,
        Self::BookmarksTree,
        Self::TagsRemotes,
        Self::TagsTree,
        Self::Operations,
        Self::Help,
        Self::LogShow,
        Self::BookmarksHistory,
        Self::TagsHistory,
    ];

    /// The bit position, which is also the index into [`WhichKey::maps`].
    pub fn index(self) -> usize {
        (self as u32).trailing_zeros() as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Notification => "notification",
            Self::LogYank => "log-yank",
            Self::ConfirmModal => "confirm-modal",
            Self::LogUnsync => "log-unsync",
            Self::LogRebaseList => "log-rebase-list",
            Self::LogTagList => "log-tag-list",
            Self::LogBookmarkList => "log-bookmark-list",
            Self::LogHistory => "log-history",
            Self::LogHistoryShow => "log-history-show",
            Self::LogFilesDiff => "log-files-diff",
            Self::LogDiff => "log-diff",
            Self::BookmarksRemotes => "bookmarks-remotes",
            Self::BookmarksTree => "bookmarks-tree",
            Self::TagsRemotes => "tags-remotes",
            Self::TagsTree => "tags-tree",
            Self::Operations => "operations",
            Self::Help => "help",
            Self::LogShow => "log-show",
            Self::BookmarksHistory => "bookmarks-history",
            Self::TagsHistory => "tags-history",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.name() == name)
    }
}

impl std::fmt::Display for Mode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// The concrete state machine for jj-bond's [`Mode`].
pub type WhichKeyState = WhichKey<Mode>;

/// Turn the raw bit [`Fed::Matched`] carries back into the flag it names.
pub fn mode_of(bits: u32) -> Mode {
    enumflags2::BitFlags::<Mode>::from_bits(bits)
        .ok()
        .and_then(|v| v.iter().next())
        .expect("a matched table names one mode")
}

/// Turn what `WhichKey::feed` made of a key into the message to send.
///
/// `Ignored` never reaches the layer's `on_fed` (that key is handed to the tree), so it
/// maps to `None` here as well.
pub fn fed_msg(fed: Fed<Mode>) -> Option<Message> {
    Some(match fed {
        Fed::Ignored => return None,
        Fed::Advance => WhichKeyMsg::Advance.into(),
        Fed::Rejected { keys } => WhichKeyMsg::Rejected { keys }.into(),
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

#[cfg(test)]
mod tests {
    use ratzgo::core::Component;

    use super::*;
    use crate::{
        config::Config,
        keymap::{Mode, run::*},
        ui::State,
        utils::tui_which_key::{Keymap, parse_key},
    };

    /// Sync the mode bits the way the event loop does before a render.
    fn view(state: &mut State) -> Box<dyn Component<Message> + '_> {
        crate::ui::root::sync_modes(state);
        crate::ui::root::view(state)
    }

    fn state() -> State {
        let config: Config = toml::from_str(
            r#"
            keymap = {
              global = [
                { on = "1", run = "tab select log" },
                { on = "q", run = "quit" },
                { on = ["g", "h"], run = "layout history" },
                { on = ["g", "d"], run = "layout files-diff" },
                { on = ["g", "g"], run = "vscroll -1000" },
              ],
            }
        "#,
        )
        .expect("config");

        let state = State {
            config,
            ..Default::default()
        };

        let which_key = state.which_key.clone();
        state.config.keymap.install(&mut which_key.borrow());
        state
    }

    #[test]
    fn global_keys_flow_through_the_keymap() {
        let mut state = state();
        let mut view = view(&mut state);
        let key = |text: &str| parse_key(text).expect("key");

        let Some(Message::WhichKey(WhichKeyMsg::Run(cmd, _))) = view.handle_key(&key("1")) else {
            panic!("`1` should become a command");
        };
        assert!(matches!(
            *cmd,
            Command::Tab(TabArgs {
                action: TabAction::Select,
                target: Some(TabTarget::Log),
            })
        ));

        let Some(Message::WhichKey(WhichKeyMsg::Run(cmd, _))) = view.handle_key(&key("q")) else {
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
        let mut view = view(&mut state);
        let key = |text: &str| parse_key(text).expect("key");

        assert!(matches!(
            view.handle_key(&key("g")),
            Some(Message::WhichKey(WhichKeyMsg::Advance))
        ));
        assert_eq!(which_key.borrow().current().len(), 1);

        let Some(Message::WhichKey(WhichKeyMsg::Run(cmd, _))) = view.handle_key(&key("g")) else {
            panic!("`g g` should complete");
        };
        assert!(matches!(
            *cmd,
            Command::VScroll(ScrollArgs {
                amount: Amount {
                    value: -1000,
                    percent: false,
                },
            })
        ));
        assert!(which_key.borrow().current().is_empty());
    }

    #[test]
    fn a_broken_sequence_is_swallowed() {
        let mut state = state();
        let which_key = state.which_key.clone();
        let mut view = view(&mut state);
        let key = |text: &str| parse_key(text).expect("key");

        view.handle_key(&key("g"));

        let Some(Message::WhichKey(WhichKeyMsg::Rejected { keys: text })) =
            view.handle_key(&key("z"))
        else {
            panic!("`g z` should be rejected");
        };
        assert_eq!(text, "g z");
        assert!(which_key.borrow().current().is_empty());
    }

    #[test]
    fn unparsable_runs_are_reported() {
        let mut state = state();
        state.which_key.borrow().set(
            Mode::Global,
            vec![Keymap {
                on: vec![parse_key("z").expect("key")],
                run: "vscroll nope".to_owned(),
                desc: String::new(),
            }],
        );

        let mut view = view(&mut state);

        let Some(Message::WhichKey(WhichKeyMsg::Invalid { run, error })) =
            view.handle_key(&parse_key("z").expect("key"))
        else {
            panic!("a bad `run` should be reported");
        };
        assert_eq!(run, "vscroll nope");
        assert!(error.contains("vscroll nope"), "{error}");
    }

    #[test]
    fn global_keys_stay_off_while_typing_a_name() {
        let mut state = state();
        state.main.log_modal_tag_list_state.1 = Some(Default::default());

        let mut view = view(&mut state);

        assert!(view.handle_key(&parse_key("q").expect("key")).is_none());
    }
}

/// Drives the real root view with the shipped `templates/config.toml`, so every mode's keys
/// are checked against the bindings that actually ship.
#[cfg(test)]
mod mode_tests {
    use enumflags2::BitFlags;
    use ratzgo::core::Component;

    use super::*;
    use crate::{
        config::Config,
        keymap::{Mode, run::*},
        ui::{LogLayout, State, Tab},
        utils::{tui::BoxText, tui_which_key::parse_key},
    };

    /// Sync the mode bits the way the event loop does before a render.
    fn view(state: &mut State) -> Box<dyn Component<Message> + '_> {
        crate::ui::root::sync_modes(state);
        crate::ui::root::view(state)
    }

    fn state() -> State {
        let config: Config = toml::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/templates/config.toml"
        )))
        .expect("template");

        let state = State {
            config,
            ..Default::default()
        };

        let which_key = state.which_key.clone();
        state.config.keymap.install(&mut which_key.borrow());
        state
    }

    fn run(state: &mut State, key: &str) -> Option<Command> {
        let mut view = view(state);
        let msg = view.handle_key(&parse_key(key).expect("key"));

        match msg {
            Some(Message::WhichKey(WhichKeyMsg::Run(cmd, _))) => Some(*cmd),
            other => {
                println!("  {key} -> {other:?}");
                None
            }
        }
    }

    fn check(state: &mut State, cases: &[(&str, &str)]) {
        for (key, want) in cases {
            let got =
                run(state, key).unwrap_or_else(|| panic!("{key} produced nothing, want {want}"));
            let got = format!("{got:?}");
            assert!(got.contains(want), "{key}: got {got}, want {want}");
        }
    }

    #[test]
    fn log_history() {
        let mut state = state();
        state.main.log_layout = LogLayout::HISTORY;
        state.main.log_focus = state.main.log_layout.into();
        check(
            &mut state,
            &[
                (
                    "j",
                    "VScroll(ScrollArgs { amount: Amount { value: 1, percent: false }",
                ),
                (
                    "<C-d>",
                    "VScroll(ScrollArgs { amount: Amount { value: 50, percent: true }",
                ),
                ("x", "Change(ChangeArgs { action: Split"),
                ("X", "action: SplitParallel"),
                ("<Enter>", "Layout(LayoutArgs { layout: HistoryFiles"),
                ("<Esc>", "ResetMode"),
                ("?", "Help"),
                ("1", "Tab(TabArgs { action: Select, target: Some(Log)"),
                ("<C-r>", "Redo"),
            ],
        );
    }

    #[test]
    fn log_history_show() {
        let mut state = state();
        state.main.log_layout = LogLayout::HISTORY_FILES;
        state.main.log_focus = state.main.log_layout.into();

        check(
            &mut state,
            &[
                (
                    "K",
                    "VScroll(ScrollArgs { amount: Amount { value: -25, percent: true }",
                ),
                (
                    "J",
                    "VScroll(ScrollArgs { amount: Amount { value: 25, percent: true }",
                ),
                ("<S-Up>", "amount: Amount { value: -25, percent: true }"),
                ("<Enter>", "layout: FilesDiff"),
                ("<Esc>", "layout: History"),
                ("j", "amount: Amount { value: 1, percent: false }"),
            ],
        );
    }

    #[test]
    fn log_files_diff() {
        let mut state = state();
        state.main.log_layout = LogLayout::FILES_DIFF;
        state.main.log_focus = state.main.log_layout.into();

        check(
            &mut state,
            &[
                ("j", "amount: Amount { value: 1, percent: false }"),
                ("<C-f>", "amount: Amount { value: 100, percent: true }"),
                ("<Tab>", "FilesView(FilesViewArgs { view: Toggle"),
                ("l", "FileTree(FileTreeArgs { action: Open"),
                ("h", "FileTree(FileTreeArgs { action: Close"),
                ("<Enter>", "layout: Diff"),
                ("<Esc>", "layout: HistoryFiles"),
            ],
        );
    }

    #[test]
    fn log_diff() {
        let mut state = state();
        state.main.log_layout = LogLayout::DIFF;
        state.main.log_focus = state.main.log_layout.into();

        check(
            &mut state,
            &[
                ("j", "amount: Amount { value: 1, percent: false }"),
                ("h", "amount: Amount { value: -25, percent: true }"),
                ("l", "amount: Amount { value: 25, percent: true }"),
                ("<Esc>", "layout: FilesDiff"),
            ],
        );
    }

    #[test]
    fn log_modal_lists() {
        let mut state = state();
        state.main.log_modal_tag_list = Some(BoxText::default());
        check(
            &mut state,
            &[
                ("j", "amount: Amount { value: 1, percent: false }"),
                ("<Enter>", "List(ListArgs { list: Tag, action: Select"),
                ("<Esc>", "List(ListArgs { list: Tag, action: Close"),
                ("?", "Help"),
            ],
        );

        // typing a name hands every key to the textarea
        state.main.log_modal_tag_list_state.1 = Some(Default::default());
        assert!(run(&mut state, "j").is_none());
        assert!(run(&mut state, "q").is_none());
        state.main.log_modal_tag_list_state.1 = None;
        state.main.log_modal_tag_list = None;

        state.main.log_modal_unsync = Some(BoxText::default());
        check(
            &mut state,
            &[
                ("j", "amount: Amount { value: 1, percent: false }"),
                ("<Enter>", "Confirm(ConfirmArgs { answer: Yes"),
                ("<Esc>", "Confirm(ConfirmArgs { answer: No"),
            ],
        );
    }

    #[test]
    fn bookmarks_tree_and_modal() {
        let mut state = state();
        state.main.nav_tab = Tab::Bookmarks;
        check(
            &mut state,
            &[
                ("t", "Bookmark(BookmarkArgs { action: Track"),
                ("d", "Bookmark(BookmarkArgs { action: Delete"),
                (
                    "J",
                    "VScroll(ScrollArgs { amount: Amount { value: 25, percent: true }",
                ),
                ("j", "amount: Amount { value: 1, percent: false }"),
                ("?", "Help"),
            ],
        );

        state.main.bookmarks_modal_delete = Some("b".into());
        check(
            &mut state,
            &[
                ("y", "Confirm(ConfirmArgs { answer: Yes"),
                ("n", "Confirm(ConfirmArgs { answer: No"),
                ("<Esc>", "Confirm(ConfirmArgs { answer: No"),
                ("?", "Help"),
            ],
        );
        assert!(
            run(&mut state, "q").is_none(),
            "no globals while a modal is up"
        );
    }

    #[test]
    fn tags_tree_and_operations() {
        let mut state = state();
        state.main.nav_tab = Tab::Tags;
        check(
            &mut state,
            &[
                ("p", "Tag(TagArgs { action: Push"),
                ("<Enter>", "Tag(TagArgs { action: ViewHistory"),
                ("j", "amount: Amount { value: 1, percent: false }"),
            ],
        );

        state.main.nav_tab = Tab::Operations;
        check(
            &mut state,
            &[
                ("j", "amount: Amount { value: 1, percent: false }"),
                ("<C-b>", "amount: Amount { value: -100, percent: true }"),
                ("?", "Help"),
            ],
        );
    }

    #[test]
    fn notification_takes_the_keyboard() {
        let mut state = state();
        state.notify.events.push_front(ratzgo::log::Event {
            level: ratzgo::log::Level::ERROR,
            target: "test",
            text: "boom".into(),
        });

        check(&mut state, &[("<Esc>", "Dismiss")]);
        assert!(
            run(&mut state, "q").is_none(),
            "no globals under a notification"
        );
    }

    #[test]
    fn help_page() {
        let mut state = state();
        state.help.page = Some("global");
        check(
            &mut state,
            &[
                ("<Esc>", "HelpPage(HelpPageArgs { action: Close"),
                ("j", "amount: Amount { value: 1, percent: false }"),
            ],
        );
        assert!(
            run(&mut state, "q").is_none(),
            "no globals while help is up"
        );
    }

    #[test]
    fn modes_follow_the_state() {
        use crate::ui::root::sync_modes;

        let mut state = state();
        // the default layout is HISTORY_FILES: history and the show pane share the screen
        sync_modes(&state);
        assert_eq!(
            state.which_key.borrow().active(),
            Mode::Global | Mode::LogHistoryShow | Mode::LogShow
        );

        state.main.log_layout = LogLayout::HISTORY;
        state.main.log_focus = state.main.log_layout.into();
        sync_modes(&state);
        assert_eq!(
            state.which_key.borrow().active(),
            Mode::Global | Mode::LogHistory
        );

        state.main.nav_tab = Tab::Bookmarks;
        sync_modes(&state);
        assert_eq!(
            state.which_key.borrow().active(),
            Mode::Global | Mode::BookmarksTree | Mode::BookmarksHistory
        );

        state.main.bookmarks_modal_delete = Some("b".into());
        sync_modes(&state);
        assert_eq!(
            state.which_key.borrow().active(),
            BitFlags::<Mode>::from(Mode::ConfirmModal)
        );

        state.notify.events.push_front(ratzgo::log::Event {
            level: ratzgo::log::Level::INFO,
            target: "test",
            text: "hi".into(),
        });
        sync_modes(&state);
        assert_eq!(
            state.which_key.borrow().active(),
            BitFlags::<Mode>::from(Mode::Notification)
        );
    }

    #[test]
    fn scrolls_target_the_matched_mode_or_the_focused_active_one() {
        use crate::ui::{LogMsg, Message};

        let mut state = state();
        crate::ui::root::sync_modes(&state);
        let active = state.which_key.borrow().active();
        assert!(
            active.contains(Mode::LogHistoryShow) && active.contains(Mode::LogShow),
            "both the focused history and the show pane are active: {active:?}"
        );

        // `g g` and `G` come from `global`, which owns no pane: the first active pane
        // mode (`log-history-show` → history) takes it
        for keys in [&["g", "g"][..], &["G"][..]] {
            let msg = {
                let mut v = view(&mut state);
                let mut msg = None;
                for k in keys {
                    msg = v.handle_key(&parse_key(k).expect("key"));
                }
                msg
            };

            let Some(Message::WhichKey(WhichKeyMsg::Run(cmd, mode))) = msg else {
                panic!("{keys:?} should match the global table");
            };
            assert_eq!(mode, Mode::Global);

            let msg = crate::keymap::run::dispatch(*cmd, &state.main, mode, active)
                .expect("a scroll command");
            assert!(
                matches!(msg, Message::Log(LogMsg::ScrollHistory(_))),
                "{keys:?} should scroll the history: {msg:?}"
            );
        }

        // `K` is bound in `log-show`: the matched mode's own pane (show) wins over the
        // first active pane mode (history)
        let msg = {
            let mut v = view(&mut state);
            v.handle_key(&parse_key("K").expect("key"))
        };
        let Some(Message::WhichKey(WhichKeyMsg::Run(cmd, mode))) = msg else {
            panic!("K should match the log-show table");
        };
        assert_eq!(mode, Mode::LogShow);

        let msg = crate::keymap::run::dispatch(*cmd, &state.main, mode, active)
            .expect("a scroll command");
        assert!(
            matches!(msg, Message::Log(LogMsg::ScrollShow(_))),
            "K should scroll the show pane: {msg:?}"
        );
    }
}
