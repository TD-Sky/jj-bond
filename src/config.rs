use std::{collections::BTreeMap, fs};

use eros::Context;
use serde::{Deserialize, Deserializer, Serialize, Serializer, ser::SerializeMap};

use crate::{
    keymap::{Keymap, Mode, WhichKeyState, format_key, parse_key},
    ui::FilesView,
};

const DEFAULT_KEYMAPS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/templates/keymaps.toml"
));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "Config::default_launch_fetch")]
    pub launch_fetch: bool,

    #[serde(default = "Config::default_log_files_view")]
    pub log_files_view: FilesView,

    #[serde(default, deserialize_with = "de_keymaps")]
    pub keymap: Keymaps,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            launch_fetch: Self::default_launch_fetch(),
            log_files_view: Self::default_log_files_view(),
            keymap: Keymaps::default(),
        }
    }
}

impl Config {
    pub fn load_or_default() -> eros::Result<Self> {
        let mut file = dirs::config_dir()
            .expect("the operating system should provide a user config directory");
        file.extend(["jj-bond", "config.toml"]);

        match file.exists() {
            true => {
                let content = fs::read(&file).with_context(|| {
                    format!("failed at reading config file `{}`", file.display())
                })?;
                let v: Self = toml::from_slice(&content).with_context(|| {
                    format!("failed at parsing config file `{}`", file.display())
                })?;
                Ok(v)
            }
            false => {
                let dir = file.parent().expect(
                    "config file path should have a parent because it is built from config_dir",
                );
                fs::create_dir_all(dir).with_context(|| {
                    format!("failed at creating config directory `{}`", dir.display())
                })?;
                fs::write(
                    &file,
                    include_str!(concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/templates/config.toml"
                    )),
                )
                .with_context(|| {
                    format!("failed at writing default config file `{}`", file.display())
                })?;
                Ok(Self::default())
            }
        }
    }
}

impl Config {
    fn default_launch_fetch() -> bool {
        true
    }

    fn default_log_files_view() -> FilesView {
        FilesView::Tree
    }
}

/// The `[keymap.<mode>]` tables, indexed by [`Mode`].
///
/// A mode present in the user config replaces that whole mode; modes the user leaves out keep
/// the built-in defaults.
#[derive(Debug, Clone)]
pub struct Keymaps {
    maps: [Vec<Keymap>; Mode::COUNT],
    diagnostics: Vec<String>,
}

impl Default for Keymaps {
    fn default() -> Self {
        Self::parse(DEFAULT_KEYMAPS).expect("the built-in keymap must be valid")
    }
}

impl Keymaps {
    pub fn get(&self, mode: Mode) -> &[Keymap] {
        &self.maps[mode.index()]
    }

    pub fn modes(&self) -> impl Iterator<Item = (Mode, &[Keymap])> {
        Mode::ALL.into_iter().map(|mode| (mode, self.get(mode)))
    }

    /// Problems found while loading, meant for the notification bar.
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Hand the tables to the state machine.
    pub fn install(&self, which_key: &mut WhichKeyState) {
        for (mode, maps) in self.modes() {
            which_key.set(mode, maps.to_vec());
        }
    }

    /// Parse a standalone `[[keymap.<mode>]]` document, e.g. the built-in defaults.
    pub fn parse(text: &str) -> Result<Self, String> {
        let doc: Document = toml::from_str(text).map_err(|e| e.to_string())?;

        Ok(Self::empty().merge(doc.keymap))
    }

    /// Lay `raw` over `self`: a mode present in `raw` replaces that mode entirely.
    fn merge(mut self, raw: RawKeymaps) -> Self {
        for (name, entries) in raw {
            let Some(mode) = Mode::from_name(&name) else {
                let known = Mode::ALL
                    .iter()
                    .map(|v| v.name())
                    .collect::<Vec<_>>()
                    .join(", ");

                self.diagnostics.push(format!(
                    "keymap: unknown mode `{name}`, expected one of {known}"
                ));
                continue;
            };

            let mut maps = Vec::with_capacity(entries.len());

            for entry in entries {
                match entry.into_keymap() {
                    Ok(v) => maps.push(v),
                    Err(e) => self.diagnostics.push(format!("keymap.{name}: {e}")),
                }
            }

            self.maps[mode.index()] = maps;
        }

        self.diagnostics.extend(conflicts(&self.maps));
        self
    }

    fn empty() -> Self {
        Self {
            maps: std::array::from_fn(|_| Vec::new()),
            diagnostics: Vec::new(),
        }
    }
}

/// The same sequence in two modes is ambiguous; the lower bit wins at runtime, but it is
/// almost always a mistake in the table, so say so.
fn conflicts(maps: &[Vec<Keymap>]) -> Vec<String> {
    let mut seen: Vec<(String, Mode)> = Vec::new();
    let mut out = Vec::new();

    for mode in Mode::ALL {
        for map in maps.get(mode.index()).into_iter().flatten() {
            let text = crate::keymap::sequence_text(&map.on);

            match seen.iter().find(|(v, _)| *v == text) {
                Some((_, other)) => out.push(format!(
                    "keymap: `{text}` is bound in both `{}` and `{}`; the one in `{}` never fires",
                    other.name(),
                    mode.name(),
                    mode.name()
                )),
                None => seen.push((text, mode)),
            }
        }
    }

    out
}

fn de_keymaps<'de, D>(deserializer: D) -> Result<Keymaps, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = RawKeymaps::deserialize(deserializer)?;

    Ok(Keymaps::default().merge(raw))
}

impl Serialize for Keymaps {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut out = serializer.serialize_map(Some(Mode::COUNT))?;

        for (mode, maps) in self.modes() {
            let entries = maps
                .iter()
                .map(|v| SerialEntry {
                    on: v.on.iter().map(format_key).collect(),
                    run: &v.run,
                    desc: &v.desc,
                })
                .collect::<Vec<_>>();

            out.serialize_entry(mode.name(), &entries)?;
        }

        out.end()
    }
}

#[derive(Serialize)]
struct SerialEntry<'a> {
    on: Vec<String>,
    run: &'a str,
    desc: &'a str,
}

/// A whole file: `[[keymap.<mode>]]` tables.
#[derive(Debug, Default, Deserialize)]
struct Document {
    #[serde(default)]
    keymap: RawKeymaps,
}

type RawKeymaps = BTreeMap<String, Vec<RawEntry>>;

#[derive(Debug, Deserialize)]
struct RawEntry {
    on: OneOrMany,
    run: String,
    #[serde(default)]
    desc: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl RawEntry {
    fn into_keymap(self) -> Result<Keymap, String> {
        let texts = match self.on {
            OneOrMany::One(v) => vec![v],
            OneOrMany::Many(v) => v,
        };

        if texts.is_empty() {
            return Err(format!("`run = {:?}` has an empty `on`", self.run));
        }

        let on = texts
            .into_iter()
            .map(|v| parse_key(&v).map_err(|e| format!("{e} (in the `on` of `{}`)", self.run)))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Keymap {
            on,
            run: self.run,
            desc: self.desc,
        })
    }
}

#[cfg(test)]
mod keymap_tests {
    use super::*;

    #[test]
    fn builtin_defaults_load() {
        let keymaps = Keymaps::default();

        assert!(
            keymaps.diagnostics().is_empty(),
            "{:?}",
            keymaps.diagnostics()
        );
        assert_eq!(keymaps.get(Mode::Global).len(), 13);
        assert_eq!(keymaps.get(Mode::LogHistory).len(), 0);
    }

    #[test]
    fn a_mode_replaces_the_defaults_and_the_rest_is_kept() {
        let user = Keymaps::default().merge(
            toml::from_str(
                r#"
                [[global]]
                on = "z"
                run = "quit"
            "#,
            )
            .unwrap(),
        );

        assert_eq!(user.get(Mode::Global).len(), 1);
        assert_eq!(user.get(Mode::Global)[0].run, "quit");
        assert_eq!(user.get(Mode::LogHistory).len(), 0);
    }

    #[test]
    fn sequences_and_unknown_modes() {
        let keymaps = Keymaps::empty().merge(
            toml::from_str(
                r#"
            [[log-history]]
            on = ["g", "g"]
            run = "scroll history -1000"

            [[nope]]
            on = "x"
            run = "quit"
        "#,
            )
            .unwrap(),
        );

        assert_eq!(keymaps.get(Mode::LogHistory).len(), 1);
        assert_eq!(keymaps.get(Mode::LogHistory)[0].on.len(), 2);
        assert!(
            keymaps
                .diagnostics()
                .iter()
                .any(|v| v.contains("unknown mode `nope`"))
        );
    }

    #[test]
    fn bad_keys_are_reported_not_fatal() {
        let keymaps = Keymaps::empty().merge(
            toml::from_str(
                r#"
            [[global]]
            on = "<Nope>"
            run = "quit"
            desc = "x"
        "#,
            )
            .unwrap(),
        );

        assert!(keymaps.get(Mode::Global).is_empty());
        assert_eq!(keymaps.diagnostics().len(), 1);
    }

    #[test]
    fn duplicates_across_modes_are_reported() {
        let keymaps = Keymaps::empty().merge(
            toml::from_str(
                r#"
            [[global]]
            on = "q"
            run = "quit"

            [[log-history]]
            on = "q"
            run = "reset-mode"
        "#,
            )
            .unwrap(),
        );

        assert_eq!(keymaps.get(Mode::Global).len(), 1);
        assert_eq!(keymaps.get(Mode::LogHistory).len(), 1);
        assert_eq!(keymaps.diagnostics().len(), 1);
        assert!(keymaps.diagnostics()[0].contains("never fires"));
    }

    #[test]
    fn config_toml_carries_the_keymap() {
        let config: Config = toml::from_str(
            r#"
            launch_fetch = false

            [[keymap.global]]
            on = "x"
            run = "help"
        "#,
        )
        .unwrap();

        assert!(!config.launch_fetch);
        assert_eq!(config.keymap.get(Mode::Global).len(), 1);
        assert!(config.keymap.diagnostics().is_empty());
    }

    #[test]
    fn user_config_without_keymap_keeps_defaults() {
        let config: Config = toml::from_str("launch_fetch = true").unwrap();

        assert_eq!(config.keymap.get(Mode::Global).len(), 13);
    }
}
