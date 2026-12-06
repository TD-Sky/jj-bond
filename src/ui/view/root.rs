use std::time::Duration;

use enumflags2::BitFlags;
use futures_util::StreamExt;
use ratatui::macros::constraints;
use ratzgo::{
    component::{column, stack},
    core::*,
    event::RuntimeContext,
    scroll::ScrollPosition,
};

use crate::{
    config::Config,
    keymap::{self, Mode, fed_msg},
    ui::{
        BookmarksMsg, HelpMsg, LogLayout, LogMsg, Message, NotifyMsg, OpMsg, State, TagsMsg,
        WhichKeyMsg,
        view::{
            bookmarks, help, hint, log,
            log::LogFocus,
            nav::{self, Tab},
            notification, operations, tags, which_key,
        },
    },
    utils::{jj::NotifyGitChange, tui_which_key::component::ComponentWithWhichKey},
};

pub async fn init(state: &mut State, ctx: &mut RuntimeContext<Message, State>) {
    let log_stream = ratzgo::log::init();

    match Config::load_or_default() {
        Ok(v) => {
            state.main.log_files_view = v.log_files_view;
            state.config = v;
        }
        Err(e) => {
            ratzgo::log::error("load-config", format!("{e:?}"));
        }
    }

    let debounce_duration = Duration::from_millis(50);
    state
        .main
        .log_show_debounce
        .set(ctx.make_debounce(debounce_duration))
        .expect("log show debounce must only be initialized once");
    state
        .main
        .log_diff_debounce
        .set(ctx.make_debounce(debounce_duration))
        .expect("log diff debounce must only be initialized once");
    state
        .main
        .bookmarks_history_debounce
        .set(ctx.make_debounce(debounce_duration))
        .expect("bookmarks history debounce must only be initialized once");
    state
        .main
        .tags_history_debounce
        .set(ctx.make_debounce(debounce_duration))
        .expect("tags history debounce must only be initialized once");

    state.config.keymap.install(&mut state.which_key.borrow());

    for diagnostic in state.config.keymap.diagnostics() {
        ratzgo::log::error("keymap", diagnostic.clone());
    }

    state.main.log_file_tree_state.position = ScrollPosition::shared();
    state.main.log_modal_tag_list_state.0.area = Area::shared();
    state.main.log_modal_tag_list_state.0.position = ScrollPosition::shared();
    state.main.log_modal_bookmark_list_state.0.area = Area::shared();
    state.main.log_modal_bookmark_list_state.0.position = ScrollPosition::shared();

    match NotifyGitChange::new(state.main.jj_handle.clone()) {
        Ok(notify) => {
            ctx.select_mut()
                .source(notify.into_stream().map(|_| Message::Refresh));
        }
        Err(e) => {
            tracing::error!(error = %e, "watch .jj/working_copy failed");
            ctx.exit(true);
            return;
        }
    }
    ctx.select_mut()
        .source(log_stream.map(|ev| Message::Notify(NotifyMsg::LogEvent(ev))));

    if let Err(e) = state.main.jj_handle.workspace_update_stale().await {
        ratzgo::log::error("workspace update-stale", e.into_text());
    }

    if state.config.launch_fetch {
        ctx.queue().push(LogMsg::Fetch);
    }
    ctx.queue().push(Message::Refresh);
    sync_modes(state);
}

/// Refresh the stored active mode bits from the state.
///
/// Runs after every state change (`init` and the end of `update`); the keymap layer and the
/// popup read the bits, so anything that decides a mode has to be changed through those paths.
pub fn sync_modes(state: &State) {
    state.which_key.borrow().set_active(active_modes(state));
}

/// Which keymap modes take part in matching right now.
///
/// Overlays and modals own the keyboard while they are up, so they are the only active mode
/// (they used to sit on top of the active stack and swallow every key).
fn active_modes(state: &State) -> BitFlags<Mode> {
    let main = &state.main;

    // while a name is being typed every key belongs to the textarea
    if main.log_modal_tag_list_state.1.is_some() || main.log_modal_bookmark_list_state.1.is_some() {
        return BitFlags::empty();
    }

    if !state.notify.events.is_empty() {
        return Mode::Notification.into();
    }

    if state.help.page.is_some() {
        return Mode::Help.into();
    }

    match main.nav_tab {
        Tab::Log => {
            let confirm = main.log_abandon.is_some()
                || main.log_squash.is_some()
                || main.log_rebase.is_some()
                || main.log_duplicate.is_some()
                || main.log_split.is_some()
                || main.log_modal_undo_state
                || main.log_modal_redo_state;

            if confirm {
                return Mode::ConfirmModal.into();
            }
            if main.log_modal_unsync.is_some() {
                return Mode::LogUnsync.into();
            }
            if main.log_modal_tag_list.is_some() {
                return Mode::LogTagList.into();
            }
            if main.log_modal_bookmark_list.is_some() {
                return Mode::LogBookmarkList.into();
            }
            if main.log_modal_rebase_list.is_some() {
                return Mode::LogRebaseList.into();
            }

            let mut modes = BitFlags::from(Mode::Global);

            // `log-show` is what `K`/`J` scroll: the `show` pane beside the history
            if main.log_focus.is_history() && main.log_layout != LogLayout::HISTORY {
                modes |= Mode::LogShow;
            }

            modes |= match main.log_focus {
                LogFocus::History => {
                    if main.log_layout == LogLayout::HISTORY {
                        Mode::LogHistory
                    } else {
                        Mode::LogHistoryShow
                    }
                }
                LogFocus::Files => Mode::LogFilesDiff,
                LogFocus::Diff => Mode::LogDiff,
            };

            if main.log_focus.is_history() && main.log_history_state.yanking().is_some() {
                modes |= Mode::LogYank;
            }

            modes
        }
        Tab::Bookmarks => {
            if main.bookmarks_modal_delete.is_some() {
                return Mode::ConfirmModal.into();
            }
            if main.bookmarks_modal_remotes.is_some() {
                return Mode::BookmarksRemotes.into();
            }

            BitFlags::from(Mode::BookmarksTree) | Mode::BookmarksHistory | Mode::Global
        }
        Tab::Tags => {
            if main.tags_modal_delete.is_some() || main.tags_modal_push.is_some() {
                return Mode::ConfirmModal.into();
            }
            if main.tags_modal_remotes.is_some() {
                return Mode::TagsRemotes.into();
            }

            BitFlags::from(Mode::TagsTree) | Mode::TagsHistory | Mode::Global
        }
        Tab::Operations => BitFlags::from(Mode::Operations) | Mode::Global,
    }
}

pub fn view(state: &mut State) -> Box<dyn Component<Message> + '_> {
    let which_key = state.which_key.clone();

    let hint_vstate = hint::State {
        fetching: state.main.log_fetching.clone(),
        pushing: state.main.log_pushing.clone(),
    };

    // `barrier(false)`: only clicks inside the popup box go to it, the rest of the screen
    // keeps reaching the panes under it
    let which_key_mp = which_key::view(&state.which_key_popup, &state.which_key).barrier(false);

    let main_mp = state.main.mount_point.view();
    stack![
        column! [
            constraints![==3, ==100%, ==3];
            [
                nav::view(state.main.nav_tab).map(Into::into),
                match state.main.nav_tab {
                    Tab::Log => log::view(&mut state.main).map(Into::into).boxed(),
                    Tab::Bookmarks => bookmarks::view(&mut state.main).map(Into::into).boxed(),
                    Tab::Tags => tags::view(&mut state.main).map(Into::into).boxed(),
                    Tab::Operations => operations::view(&mut state.main).map(Into::into).boxed(),
                },
                hint::view(hint_vstate)
            ]
        ]
        // the global keys (`1`–`4`, `H`/`L`, arrows, `q`, `?`) come from `config.toml`
        .active(true),
        main_mp,
        help::view(&mut state.help),
        notification::view(&state.notify),
        which_key_mp,
    ]
    // NOTE: Windows will capture key release events,
    //       jj-bond doesn't need them.
    .filter_key(|k| !k.is_release())
    .which_key(which_key)
    .on_fed(fed_msg)
    .boxed()
}

pub async fn update(state: &mut State, msg: Message, ctx: &mut RuntimeContext<Message, State>) {
    match msg {
        Message::Nav(msg) => {
            nav::update(&mut state.main, msg, ctx);
        }
        Message::Log(msg) => {
            log::update(&mut state.main, msg, ctx).await;
        }
        Message::Bookmarks(msg) => {
            bookmarks::update(&mut state.main, msg, ctx).await;
        }
        Message::Tags(msg) => {
            tags::update(&mut state.main, msg, ctx).await;
        }
        Message::Op(msg) => {
            operations::update(&mut state.main, msg, ctx);
        }
        Message::Notify(msg) => {
            /*
             * A notification appearing collapses the active modes to Notification
             * (see `active_modes`), which buries a half-typed which-key sequence:
             * its popup loses all candidates while `current` survives.
             * Cancel the sequence here so it cannot
             * resurrect when the notification is dismissed. The user starts over.
             */
            if matches!(msg, NotifyMsg::LogEvent(_)) {
                state.which_key.borrow().clear();
            }
            notification::update(&mut state.notify, msg);
        }
        Message::Help(HelpMsg::Open) => {
            ctx.queue().push(match state.main.nav_tab {
                Tab::Log => Message::Log(LogMsg::Help),
                Tab::Bookmarks => Message::Bookmarks(BookmarksMsg::Help),
                Tab::Tags => Message::Tags(TagsMsg::Help),
                Tab::Operations => Message::Op(OpMsg::Help),
            });
        }
        Message::Help(msg) => help::update(&mut state.help, msg),
        // step 6 turns a parsed `run` into the message it stands for
        Message::WhichKey(msg) => match msg {
            WhichKeyMsg::Run(cmd, mode) => {
                let active = state.which_key.borrow().active();

                if let Some(msg) = keymap::run::dispatch(*cmd, &state.main, mode, active) {
                    ctx.queue().push(msg);
                }
            }
            WhichKeyMsg::Invalid { error, .. } => ratzgo::log::error("keymap", error),
            // the popup already reflects both of these
            WhichKeyMsg::Advance | WhichKeyMsg::Rejected { .. } => {}
        },
        Message::Refresh => match state.main.nav_tab {
            Tab::Log => log::refresh(&mut state.main, ctx),
            Tab::Bookmarks => bookmarks::refresh(&mut state.main, ctx),
            Tab::Tags => tags::refresh(&mut state.main, ctx),
            Tab::Operations => operations::refresh(&mut state.main, ctx),
        },
        Message::Exit => ctx.exit(true),
    }

    sync_modes(state);
}
