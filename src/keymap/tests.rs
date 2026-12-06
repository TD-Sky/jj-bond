#[cfg(test)]
mod tests {
    use ratatui::crossterm::event::{KeyEvent, KeyEventKind};

    use enumflags2::BitFlags;

    use crate::keymap::*;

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

    fn which_key() -> WhichKeyState {
        let mut global = WhichKeyState::default();
        global.set(
            Mode::Global,
            vec![map(&["q"], "quit"), map(&["g", "g"], "vscroll -1000")],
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

        let Fed::Matched { mode, map } = wk.feed(&key("g")) else {
            panic!("second g should complete the sequence");
        };
        assert_eq!(mode, BitFlags::<Mode>::from(Mode::Global).bits());
        assert_eq!(map.run, "vscroll -1000");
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

        let Fed::Matched { map, .. } = wk.feed(&key("q")) else {
            panic!("q should match");
        };
        assert_eq!(map.run, "quit");
        assert_eq!(wk.candidates().len(), 0);
    }

    #[test]
    fn first_mode_by_bit_order_wins() {
        let mut wk = which_key();

        let Fed::Matched { map, .. } = wk.feed(&key("q")) else {
            panic!("q should match in both modes");
        };
        assert_eq!(
            map.run, "quit",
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
                ("global", "vscroll -1000"),
                ("log-history", "layout history")
            ]
        );
    }

    #[test]
    fn keys_round_trip() {
        for text in [
            "g", "G", "1", "<Space>", "<Esc>", "<BackTab>", "<C-BackTab>", "<C-d>", "<A-x>",
            "<C-S-x>", "<F5>",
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
