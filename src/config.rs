use std::{collections::BTreeMap, fs, path::Path};

use eros::Context;
use serde::{Deserialize, Deserializer, Serialize, Serializer, ser::SerializeMap};

use crate::{
    keymap::{Mode, WhichKeyState},
    ui::FilesView,
    utils::tui_which_key::{Keymap, format_key, key_seq, parse_key},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "Config::default_launch_fetch")]
    pub launch_fetch: bool,

    #[serde(default = "Config::default_log_files_view")]
    pub log_files_view: FilesView,

    #[serde(default = "Keymaps::unbound", deserialize_with = "de_keymaps")]
    pub keymap: Keymaps,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            launch_fetch: Self::default_launch_fetch(),
            log_files_view: Self::default_log_files_view(),
            keymap: Keymaps::unbound(),
        }
    }
}

impl Config {
    /// Read `path` when given (`-c` / `--config`); otherwise the usual config file,
    /// created from the shipped template on first run.
    ///
    /// An explicit path is read as it is — nothing is created where the user points.
    pub fn load(path: Option<&Path>) -> eros::Result<Self> {
        let file = match path {
            Some(v) => v.to_path_buf(),
            None => {
                let mut v = dirs::config_dir()
                    .expect("the operating system should provide a user config directory");
                v.extend(["jj-bond", "config.toml"]);
                v
            }
        };

        if path.is_none() && !file.exists() {
            let dir = file.parent().expect(
                "config file path should have a parent because it is built from config_dir",
            );
            fs::create_dir_all(dir).with_context(|| {
                format!("failed at creating config directory `{}`", dir.display())
            })?;
            let template = include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/templates/config.toml"
            ));
            fs::write(&file, template).with_context(|| {
                format!("failed at writing default config file `{}`", file.display())
            })?;

            let v: Self = toml::from_slice(template.as_bytes())
                .expect("the shipped config template must parse");
            return Ok(v);
        }

        let content = fs::read(&file)
            .with_context(|| format!("failed at reading config file `{}`", file.display()))?;
        let v: Self = toml::from_slice(&content)
            .with_context(|| format!("failed at parsing config file `{}`", file.display()))?;
        Ok(v)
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

/// The `keymap.<mode>` tables, indexed by [`Mode`].
///
/// Written as a TOML 1.1 inline table: `keymap = { global = [ { on = "q", run = "quit" } ] }`.
/// There are no built-in bindings: every table comes from the user's `config.toml`.
#[derive(Debug, Clone, Default)]
pub struct Keymaps {
    maps: [Vec<Keymap>; Mode::COUNT],
    diagnostics: Vec<String>,
}

impl Keymaps {
    /// An empty table set, with the note that nothing will respond to keys.
    fn unbound() -> Self {
        let mut keymaps = Self::empty();
        keymaps.diagnostics.push(
            "keymap: no `keymap = { … }` tables in config.toml, so `q`, the tabs and `?` are unbound"
                .to_owned(),
        );
        keymaps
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

/// The same sequence twice inside one mode is a typo: only the first would ever fire.
///
/// Across modes it is fine — a key can legitimately do different things in different modes,
/// and when two active modes share one, the lower mode bit wins.
fn conflicts(maps: &[Vec<Keymap>]) -> Vec<String> {
    let mut out = Vec::new();

    for mode in Mode::ALL {
        let mut seen: Vec<String> = Vec::new();

        for map in maps.get(mode.index()).into_iter().flatten() {
            let text = key_seq(&map.on);

            if seen.contains(&text) {
                out.push(format!(
                    "keymap: `{text}` is listed twice in `{}`",
                    mode.name()
                ));
            } else {
                seen.push(text);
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
    let keymaps = Keymaps::empty().merge(raw);

    if keymaps.modes().all(|(_, maps)| maps.is_empty()) {
        return Ok(Keymaps::unbound());
    }

    Ok(keymaps)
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
    fn inline_style_tables_parse() {
        let config: Config = toml::from_str(
            r#"
            keymap = {
              global = [
                { on = "q", run = "quit", desc = "quit" },
                { on = ["g", "g"], run = "scroll history -1000" },
              ],
              "log-history" = [
                { on = "j", run = "scroll history 1", desc = "down" },
              ],
            }
        "#,
        )
        .unwrap();

        assert_eq!(config.keymap.get(Mode::Global).len(), 2);
        assert_eq!(config.keymap.get(Mode::LogHistory).len(), 1);
        assert!(
            config.keymap.diagnostics().is_empty(),
            "{:?}",
            config.keymap.diagnostics()
        );
    }

    #[test]
    fn the_shipped_config_carries_the_default_bindings() {
        let config: Config = toml::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/templates/config.toml"
        )))
        .unwrap();

        assert!(
            config.keymap.diagnostics().is_empty(),
            "{:?}",
            config.keymap.diagnostics()
        );
        assert!(!config.keymap.get(Mode::Global).is_empty());
        assert!(
            Mode::ALL
                .into_iter()
                .all(|mode| !config.keymap.get(mode).is_empty()),
            "every mode should have bindings in the shipped config"
        );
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
    fn an_explicit_path_is_read_as_it_is() {
        let dir = std::env::temp_dir().join(format!("jj-bond-config-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("custom.toml");
        std::fs::write(
            &file,
            "keymap = { global = [ { on = \"q\", run = \"quit\" } ] }",
        )
        .unwrap();

        let config = Config::load(Some(&file)).unwrap();
        assert_eq!(config.keymap.get(Mode::Global).len(), 1);

        let missing = dir.join("nope.toml");
        assert!(Config::load(Some(&missing)).is_err());
        assert!(
            !missing.exists(),
            "an explicit path must not be created on disk"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_shipped_run_parses() {
        let config: Config = toml::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/templates/config.toml"
        )))
        .unwrap();

        for (mode, maps) in config.keymap.modes() {
            for map in maps {
                crate::keymap::run::Command::parse(&map.run)
                    .unwrap_or_else(|e| panic!("keymap.{}: {e}", mode.name()));
            }
        }
    }

    #[test]
    fn the_same_key_in_two_modes_is_fine() {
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
        assert!(
            keymaps.diagnostics().is_empty(),
            "{:?}",
            keymaps.diagnostics()
        );
    }

    #[test]
    fn duplicates_in_one_mode_are_reported() {
        let keymaps = Keymaps::empty().merge(
            toml::from_str(
                r#"
            [[global]]
            on = "q"
            run = "quit"

            [[global]]
            on = "q"
            run = "help"
        "#,
            )
            .unwrap(),
        );

        assert_eq!(keymaps.get(Mode::Global).len(), 2);
        assert_eq!(keymaps.diagnostics().len(), 1);
        assert!(keymaps.diagnostics()[0].contains("listed twice"));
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
    fn user_config_without_keymap_has_no_bindings() {
        let config: Config = toml::from_str("launch_fetch = true").unwrap();

        assert!(config.keymap.modes().all(|(_, maps)| maps.is_empty()));
        assert_eq!(config.keymap.diagnostics().len(), 1);
        assert!(config.keymap.diagnostics()[0].contains("unbound"));
    }
}
