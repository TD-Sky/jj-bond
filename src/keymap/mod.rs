//! 配置驱动的按键映射与 which-key 序列状态机。

use enumflags2::{BitFlags, bitflags};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// One `[[keymap.<mode>]]` entry from `config.toml`.
#[derive(Debug, Clone)]
pub struct Keymap {
    pub on: Vec<KeyEvent>,
    pub run: String,
    pub desc: String,
}

/// The "tabs" a keymap belongs to; names match the `[keymap.<mode>]` config keys.
#[bitflags]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[repr(u16)]
pub enum Mode {
    Global = 1 << 0,
    LogHistory = 1 << 1,
    LogHistoryShow = 1 << 2,
    LogFilesDiff = 1 << 3,
    LogDiff = 1 << 4,
    LogRebaseList = 1 << 5,
    LogTagList = 1 << 6,
    LogBookmarkList = 1 << 7,
    ConfirmModal = 1 << 8,
    LogUnsync = 1 << 9,
    BookmarksRemotes = 1 << 10,
    BookmarksTree = 1 << 11,
    TagsTree = 1 << 12,
    TagsRemotes = 1 << 13,
    Operations = 1 << 14,
    Help = 1 << 15,
}

impl Mode {
    /// How many modes there are, i.e. the `N` of [`WhichKey`].
    pub const COUNT: usize = 16;

    pub const ALL: [Self; Self::COUNT] = [
        Self::Global,
        Self::LogHistory,
        Self::LogHistoryShow,
        Self::LogFilesDiff,
        Self::LogDiff,
        Self::LogRebaseList,
        Self::LogTagList,
        Self::LogBookmarkList,
        Self::ConfirmModal,
        Self::LogUnsync,
        Self::BookmarksRemotes,
        Self::BookmarksTree,
        Self::TagsTree,
        Self::TagsRemotes,
        Self::Operations,
        Self::Help,
    ];

    /// The bit position, which is also the index into [`WhichKey::maps`].
    pub fn index(self) -> usize {
        (self as u16).trailing_zeros() as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::LogHistory => "log-history",
            Self::LogHistoryShow => "log-history-show",
            Self::LogFilesDiff => "log-files-diff",
            Self::LogDiff => "log-diff",
            Self::LogRebaseList => "log-rebase-list",
            Self::LogTagList => "log-tag-list",
            Self::LogBookmarkList => "log-bookmark-list",
            Self::ConfirmModal => "confirm-modal",
            Self::LogUnsync => "log-unsync",
            Self::BookmarksRemotes => "bookmarks-remotes",
            Self::BookmarksTree => "bookmarks-tree",
            Self::TagsTree => "tags-tree",
            Self::TagsRemotes => "tags-remotes",
            Self::Operations => "operations",
            Self::Help => "help",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.name() == name)
    }
}

/// What [`WhichKey::feed`] made of one key.
#[derive(Debug)]
pub enum Fed {
    /// Nothing starts with this key, so the component tree keeps it.
    Ignored,
    /// The key extends a sequence.
    Advance,
    /// A whole sequence matched.
    Matched(Keymap),
    /// A sequence was in progress and this key does not continue it.
    Rejected(String),
}

/// A keymap table size: `[Vec<Keymap>; N]`, indexed by [`Mode::index`].
pub struct WhichKey<const N: usize> {
    current: Vec<KeyEvent>,
    maps: [Vec<Keymap>; N],
    active: BitFlags<Mode>,
}

/// The concrete state machine, sized by the number of modes.
pub type WhichKeyState = WhichKey<{ Mode::COUNT }>;

impl<const N: usize> std::fmt::Debug for WhichKey<N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WhichKey")
            .field("current", &sequence_text(&self.current))
            .field("active", &self.active)
            .finish_non_exhaustive()
    }
}

impl<const N: usize> Default for WhichKey<N> {
    fn default() -> Self {
        Self {
            current: Default::default(),
            maps: std::array::from_fn(|_| Vec::new()),
            active: Mode::Global.into(),
        }
    }
}

impl<const N: usize> WhichKey<N> {
    /// Install the table of one mode, replacing whatever was there.
    pub fn set(&mut self, mode: Mode, maps: Vec<Keymap>) {
        if let Some(slot) = self.maps.get_mut(mode.index()) {
            *slot = maps;
        }
    }

    pub fn maps(&self, mode: Mode) -> &[Keymap] {
        self.maps.get(mode.index()).map_or(&[], Vec::as_slice)
    }

    /// The modes whose tables take part in matching; recomputed every frame.
    pub fn active(&self) -> BitFlags<Mode> {
        self.active
    }

    pub fn set_active(&mut self, active: BitFlags<Mode>) {
        self.active = active;
    }

    pub fn current(&self) -> &[KeyEvent] {
        &self.current
    }

    pub fn clear(&mut self) {
        self.current.clear();
    }

    /// The bindings that still start with [`Self::current`], grouped by mode.
    pub fn candidates(&self) -> Vec<(Mode, &Keymap)> {
        let mut out = Vec::new();

        if self.current.is_empty() {
            return out;
        }

        for mode in self.active {
            for map in self.maps(mode) {
                if is_prefix(&map.on, &self.current) {
                    out.push((mode, map));
                }
            }
        }

        out
    }

    /// Feed one key event: never `Press` events, only whole sequences.
    pub fn feed(&mut self, key: &KeyEvent) -> Fed {
        if key.kind != KeyEventKind::Press {
            return Fed::Ignored;
        }

        let mut next = self.current.clone();
        next.push(*key);

        let mut prefix = false;
        let mut matched = None;

        'outer: for mode in self.active {
            for map in self.maps(mode) {
                if map.on == next {
                    matched = Some(map.clone());
                    break 'outer;
                }

                if is_prefix(&map.on, &next) {
                    prefix = true;
                }
            }
        }

        if let Some(map) = matched {
            self.current.clear();
            return Fed::Matched(map);
        }

        if prefix {
            self.current = next;
            return Fed::Advance;
        }

        let was_partial = !self.current.is_empty();
        self.current.clear();

        if was_partial {
            Fed::Rejected(sequence_text(&next))
        } else {
            Fed::Ignored
        }
    }
}

/// `on` starts with `next`; compares code and modifiers, ignoring event kind/state.
fn is_prefix(on: &[KeyEvent], next: &[KeyEvent]) -> bool {
    on.len() >= next.len()
        && on
            .iter()
            .zip(next)
            .all(|(a, b)| a.code == b.code && a.modifiers == b.modifiers)
}

/// `<C-d>`, `<Esc>`, `<Space>`, `G` — the inverse of [`parse_key`].
pub fn format_key(key: &KeyEvent) -> String {
    let name = match key.code {
        KeyCode::Char(' ') => "Space".to_owned(),
        KeyCode::Char(v) => v.to_string(),
        KeyCode::Esc => "Esc".to_owned(),
        KeyCode::Enter => "Enter".to_owned(),
        KeyCode::Tab => "Tab".to_owned(),
        KeyCode::BackTab => "BackTab".to_owned(),
        KeyCode::Backspace => "Backspace".to_owned(),
        KeyCode::Delete => "Delete".to_owned(),
        KeyCode::Insert => "Insert".to_owned(),
        KeyCode::Up => "Up".to_owned(),
        KeyCode::Down => "Down".to_owned(),
        KeyCode::Left => "Left".to_owned(),
        KeyCode::Right => "Right".to_owned(),
        KeyCode::Home => "Home".to_owned(),
        KeyCode::End => "End".to_owned(),
        KeyCode::PageUp => "PageUp".to_owned(),
        KeyCode::PageDown => "PageDown".to_owned(),
        KeyCode::F(v) => format!("F{v}"),
        other => format!("{other:?}"),
    };

    let mut modifiers = String::new();
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        modifiers.push_str("C-");
    }
    if key.modifiers.contains(KeyModifiers::ALT) {
        modifiers.push_str("A-");
    }
    // uppercase letters already carry the shift in the character itself
    let shifted = matches!(key.code, KeyCode::Char(v) if !v.is_lowercase());
    if key.modifiers.contains(KeyModifiers::SHIFT) && !shifted {
        modifiers.push_str("S-");
    }

    match (modifiers.is_empty(), key.code) {
        (true, KeyCode::Char(v)) if v != ' ' => name,
        _ => format!("<{modifiers}{name}>"),
    }
}

/// `g` / `<C-d>` / `<Space>` — the inverse of [`format_key`].
pub fn parse_key(text: &str) -> Result<KeyEvent, String> {
    let text = text.trim();

    if text.is_empty() {
        return Err("empty key".to_owned());
    }

    let named = text.starts_with('<') && text.ends_with('>');
    let mut rest = if named {
        &text[1..text.len() - 1]
    } else {
        text
    };

    let mut modifiers = KeyModifiers::NONE;

    if named {
        loop {
            if let Some(v) = rest.strip_prefix("C-") {
                modifiers |= KeyModifiers::CONTROL;
                rest = v;
            } else if let Some(v) = rest.strip_prefix("A-") {
                modifiers |= KeyModifiers::ALT;
                rest = v;
            } else if let Some(v) = rest.strip_prefix("S-") {
                modifiers |= KeyModifiers::SHIFT;
                rest = v;
            } else {
                break;
            }
        }
    }

    let code = match rest {
        "Esc" if named => KeyCode::Esc,
        "Space" if named => KeyCode::Char(' '),
        "Enter" if named => KeyCode::Enter,
        "Tab" if named => KeyCode::Tab,
        "Backspace" if named => KeyCode::Backspace,
        "Delete" if named => KeyCode::Delete,
        "Insert" if named => KeyCode::Insert,
        "Up" if named => KeyCode::Up,
        "Down" if named => KeyCode::Down,
        "Left" if named => KeyCode::Left,
        "Right" if named => KeyCode::Right,
        "Home" if named => KeyCode::Home,
        "End" if named => KeyCode::End,
        "PageUp" if named => KeyCode::PageUp,
        "PageDown" if named => KeyCode::PageDown,
        other => {
            if let Some(v) = other
                .strip_prefix('F')
                .and_then(|v| v.parse::<u8>().ok())
                .filter(|_| named)
            {
                KeyCode::F(v)
            } else if other.chars().count() == 1 {
                let v = other.chars().next().expect("one character");
                if !named && v.is_uppercase() {
                    modifiers |= KeyModifiers::SHIFT;
                }
                KeyCode::Char(v)
            } else {
                return Err(format!("`{text}` is not a key"));
            }
        }
    };

    Ok(KeyEvent::new(code, modifiers))
}

/// `g g`, `g <C-d>` — keys joined by spaces for prompts and the popup.
pub fn sequence_text(keys: &[KeyEvent]) -> String {
    keys.iter().map(format_key).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> KeyEvent {
        parse_key(text).expect("valid key")
    }

    fn map(on: &[&str], run: &str) -> Keymap {
        Keymap {
            on: on.iter().map(|v| key(v)).collect(),
            run: run.to_owned(),
            desc: run.to_owned(),
        }
    }

    fn which_key() -> WhichKey<2> {
        let mut global = WhichKey::<2>::default();
        global.set(
            Mode::Global,
            vec![
                map(&["q"], "quit"),
                map(&["g", "g"], "scroll history -1000"),
            ],
        );
        global.set(
            Mode::LogHistory,
            vec![
                map(&["q"], "reset-mode"),
                map(&["g", "h"], "layout history"),
            ],
        );
        global.set_active(Mode::Global | Mode::LogHistory);
        global
    }

    #[test]
    fn sequence_lifecycle() {
        let mut wk = which_key();

        assert!(matches!(wk.feed(&key("g")), Fed::Advance));
        assert_eq!(sequence_text(wk.current()), "g");

        let Fed::Matched(hit) = wk.feed(&key("g")) else {
            panic!("second g should complete the sequence");
        };
        assert_eq!(hit.run, "scroll history -1000");
        assert!(wk.current().is_empty());
    }

    #[test]
    fn unmatched_key_is_ignored_when_idle() {
        let mut wk = which_key();

        assert!(matches!(wk.feed(&key("z")), Fed::Ignored));
        assert!(wk.current().is_empty());
    }

    #[test]
    fn broken_sequence_is_rejected_and_cleared() {
        let mut wk = which_key();

        assert!(matches!(wk.feed(&key("g")), Fed::Advance));

        let Fed::Rejected(seq) = wk.feed(&key("x")) else {
            panic!("x should reject the sequence");
        };
        assert_eq!(seq, "g x");
        assert!(wk.current().is_empty());
    }

    #[test]
    fn escape_after_prefix_is_swallowed() {
        let mut wk = which_key();

        assert!(matches!(wk.feed(&key("g")), Fed::Advance));
        assert!(matches!(wk.feed(&key("<Esc>")), Fed::Rejected(_)));
        assert!(wk.current().is_empty());
    }

    #[test]
    fn escape_when_idle_falls_through() {
        let mut wk = which_key();

        assert!(matches!(wk.feed(&key("<Esc>")), Fed::Ignored));
    }

    #[test]
    fn inactive_modes_do_not_match() {
        let mut wk = which_key();
        wk.set_active(Mode::Global.into());

        let Fed::Matched(hit) = wk.feed(&key("q")) else {
            panic!("q should match");
        };
        assert_eq!(hit.run, "quit");
        assert_eq!(wk.candidates().len(), 0);
    }

    #[test]
    fn first_mode_by_bit_order_wins() {
        let mut wk = which_key();

        let Fed::Matched(hit) = wk.feed(&key("q")) else {
            panic!("q should match in both modes");
        };
        assert_eq!(
            hit.run, "quit",
            "global sits on a lower bit than log-history"
        );
    }

    #[test]
    fn non_press_events_are_ignored() {
        let mut wk = which_key();
        let mut event = key("g");
        event.kind = KeyEventKind::Release;

        assert!(matches!(wk.feed(&event), Fed::Ignored));
        assert!(wk.current().is_empty());
    }

    #[test]
    fn candidates_follow_the_prefix() {
        let mut wk = which_key();

        wk.feed(&key("g"));

        let runs = wk
            .candidates()
            .into_iter()
            .map(|(mode, map)| (mode.name(), map.run.as_str()))
            .collect::<Vec<_>>();

        assert_eq!(
            runs,
            [
                ("global", "scroll history -1000"),
                ("log-history", "layout history")
            ]
        );
    }

    #[test]
    fn keys_round_trip() {
        for text in [
            "g", "G", "1", "<Space>", "<Esc>", "<C-d>", "<A-x>", "<C-S-x>", "<F5>",
        ] {
            assert_eq!(format_key(&key(text)), text, "{text}");
        }
    }

    #[test]
    fn unknown_keys_do_not_parse() {
        assert!(parse_key("").is_err());
        assert!(parse_key("<Nope>").is_err());
        assert!(parse_key("gg").is_err());
    }
}

pub mod run;
