use itertools::Itertools;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub fn parse_key(text: &str) -> Result<KeyEvent, String> {
    let text = text.trim();

    if text.is_empty() {
        return Err("empty key".into());
    }

    let mut named = false;
    let mut rest = text
        .strip_circumfix('<', '>')
        .inspect(|_| named = true)
        .unwrap_or(text);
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
        "BackTab" if named => KeyCode::BackTab,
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
        s if named && let Some(v) = s.strip_prefix('F').and_then(|s| s.parse().ok()) => {
            KeyCode::F(v)
        }
        other if other.chars().count() == 1 => {
            let v = other.chars().next().expect("one character");
            if !named && v.is_uppercase() {
                modifiers |= KeyModifiers::SHIFT;
            }
            KeyCode::Char(v)
        }
        _ => {
            return Err(format!("`{text}` is not a key"));
        }
    };

    Ok(KeyEvent::new(code, modifiers))
}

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
    // NOTE: uppercase letters already carry the shift in the character itself
    let shifted = matches!(key.code, KeyCode::Char(v) if !v.is_lowercase());
    if key.modifiers.contains(KeyModifiers::SHIFT) && !shifted {
        modifiers.push_str("S-");
    }

    match (modifiers.is_empty(), key.code) {
        (true, KeyCode::Char(v)) if v != ' ' => name,
        _ => format!("<{modifiers}{name}>"),
    }
}

/// The keys joined with one space, materialized. Returning the join lazily (`impl
/// Display`) leaked the caller's format flags into every element: itertools' `Format`
/// hands the same `Formatter` to each item, so `format!("{:<14}", ..)` padded every key
/// to 14 columns instead of the whole string.
pub fn key_seq(keys: &[KeyEvent]) -> String {
    keys.iter().map(format_key).format(" ").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `{:<14}` pads the whole sequence, not each key: the lazy-`Display` version
    /// leaked the width flag into every element.
    #[test]
    fn key_seq_pads_as_one_string() {
        let seq = [parse_key("g").expect("key"), parse_key("h").expect("key")];

        assert_eq!(format!("{:<14}", key_seq(&seq)), "g h           ");
    }

    #[test]
    fn keys_round_trip() {
        for text in [
            "g",
            "G",
            "1",
            "?",
            "<Space>",
            "<Esc>",
            "<BackTab>",
            "<C-BackTab>",
            "<S-BackTab>",
            "<C-d>",
            "<A-x>",
            "<C-S-x>",
            "<F5>",
        ] {
            assert_eq!(format_key(&parse_key(text).unwrap()), text);
        }
    }

    #[test]
    fn bare_named_key_is_invalid() {
        let err = parse_key("BackTab").expect_err("bare named keys stay invalid");
        assert!(err.contains("BackTab"), "unexpected error: {err}");
    }
}
