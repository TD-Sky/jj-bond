use enumflags2::{BitFlag, BitFlags};
use ratatui::crossterm::event::{KeyEvent, KeyEventKind};

use crate::utils::tui_which_key::key_seq;

/// One `[[keymap.<mode>]]` entry from `config.toml`.
#[derive(Debug, Clone)]
pub struct Keymap {
    pub on: Vec<KeyEvent>,
    pub run: String,
    pub desc: String,
}

/// What [`WhichKey::feed`] made of one key.
#[derive(Debug)]
pub enum Fed<M>
where
    M: BitFlag,
{
    /// Nothing starts with this key, so the component tree keeps it.
    Ignored,
    /// The key extends a sequence.
    Advance,
    /// A whole sequence matched; `mode` is the raw bit of the table the entry came from
    /// (an `F::Numeric`), which the caller turns back into its own flag.
    Matched { mode: M::Numeric, map: Keymap },
    /// A sequence was in progress and this key does not continue it.
    Rejected { keys: String },
}

/// The state machine: one table of keymaps per flag in `active`, indexed by the flag's
/// position in [`BitFlag::all`].
pub struct WhichKey<M>
where
    M: BitFlag,
{
    current: Vec<KeyEvent>,
    maps: Vec<Vec<Keymap>>,
    active: BitFlags<M>,
}

impl<M> std::fmt::Debug for WhichKey<M>
where
    M: BitFlag,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WhichKey")
            .field("current", &key_seq(&self.current))
            .field("active", &self.active.bits())
            .finish_non_exhaustive()
    }
}

impl<M> Default for WhichKey<M>
where
    M: BitFlag,
{
    fn default() -> Self {
        Self {
            current: Default::default(),
            maps: Vec::new(),
            active: BitFlags::empty(),
        }
    }
}

impl<M> WhichKey<M>
where
    M: BitFlag + PartialEq,
{
    /// Install the table of one flag, replacing whatever was there.
    pub fn set(&mut self, mode: M, maps: Vec<Keymap>) {
        let Some(slot) = Self::index(mode) else {
            return;
        };

        if self.maps.len() <= slot {
            self.maps.resize_with(slot + 1, Vec::new);
        }

        self.maps[slot] = maps;
    }

    pub fn maps(&self, mode: M) -> &[Keymap] {
        Self::index(mode)
            .and_then(|v| self.maps.get(v))
            .map_or(&[], Vec::as_slice)
    }

    /// The flags whose tables take part in matching; recomputed every frame.
    pub fn active(&self) -> BitFlags<M> {
        self.active
    }

    pub fn set_active(&mut self, active: BitFlags<M>) {
        self.active = active;
    }

    pub fn current(&self) -> &[KeyEvent] {
        &self.current
    }

    pub fn clear(&mut self) {
        self.current.clear();
    }

    /// The bindings that still start with [`Self::current`], grouped by flag.
    pub fn candidates(&self) -> Vec<(M, &Keymap)> {
        let mut out = Vec::new();

        if self.current.is_empty() {
            return out;
        }

        for mode in self.active {
            for map in self.maps(mode) {
                if prefix_with(&map.on, &self.current) {
                    out.push((mode, map));
                }
            }
        }

        out
    }

    /// Feed one key event: never `Press` events, only whole sequences.
    pub fn feed(&mut self, key: &KeyEvent) -> Fed<M> {
        if key.kind != KeyEventKind::Press {
            return Fed::Ignored;
        }

        let mut next = self.current.clone();
        next.push(*key);

        let mut prefix = false;
        let mut matched = None;

        'outer: for mode in self.active {
            for map in self.maps(mode) {
                if are_same(&map.on, &next) {
                    matched = Some((mode, map.clone()));
                    break 'outer;
                }

                if prefix_with(&map.on, &next) {
                    prefix = true;
                }
            }
        }

        if let Some((mode, map)) = matched {
            self.current.clear();
            return Fed::Matched {
                mode: BitFlags::<M>::from(mode).bits(),
                map,
            };
        }

        if prefix {
            self.current = next;
            return Fed::Advance;
        }

        let was_partial = !self.current.is_empty();
        self.current.clear();

        if was_partial {
            return Fed::Rejected {
                keys: key_seq(&next),
            };
        }

        Fed::Ignored
    }
}

impl<M> WhichKey<M>
where
    M: BitFlag + PartialEq,
{
    /// The flag's slot in [`Self::maps`]: its position among all flags.
    fn index(flag: M) -> Option<usize> {
        BitFlags::<M>::all().iter().position(|v| v == flag)
    }
}

/// Binding identity: `code` and `modifiers` only. `kind` is settled before matching
/// (`feed` only looks at `Press`) and `state` is terminal noise (Windows sets `KEYPAD`,
/// caps lock sets `CAPS_LOCK`) that config-parsed keys never carry, so neither may take
/// part in a match — `KeyEvent`'s own `==` compares all four fields.
fn same_key(a: &KeyEvent, b: &KeyEvent) -> bool {
    a.code == b.code && a.modifiers == b.modifiers
}

/// `on` starts with `next`, by binding identity.
fn prefix_with(on: &[KeyEvent], next: &[KeyEvent]) -> bool {
    on.len() >= next.len() && on.iter().zip(next).all(|(a, b)| same_key(a, b))
}

/// Whole-sequence identity: same length and the same fields `is_prefix` compares, so a
/// prefix in progress can always be completed even when the terminal adds state bits.
fn are_same(on: &[KeyEvent], next: &[KeyEvent]) -> bool {
    on.len() == next.len() && prefix_with(on, next)
}

#[cfg(test)]
mod tests {
    use enumflags2::bitflags;
    use ratatui::crossterm::event::KeyEventState;

    use super::*;
    use crate::utils::tui_which_key::parse_key;

    #[bitflags]
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    #[repr(u8)]
    enum Mode {
        Global,
    }

    /// Windows sets `KEYPAD` on the state of some presses; a binding must still match, or a
    /// sequence could advance forever without ever completing.
    #[test]
    fn terminal_state_noise_does_not_break_matching() {
        let key = |text: &str| parse_key(text).expect("key");
        let mut wk = WhichKey::default();
        wk.set(
            Mode::Global,
            vec![Keymap {
                on: vec![key("g"), key("g")],
                run: "vscroll -9999".to_owned(),
                desc: "top".to_owned(),
            }],
        );
        wk.set_active(Mode::Global.into());

        let mut key = key("g");
        key.state = KeyEventState::KEYPAD;

        assert!(matches!(wk.feed(&key), Fed::Advance));
        assert!(matches!(wk.feed(&key), Fed::Matched { .. }));
    }
}
