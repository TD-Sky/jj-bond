use std::{collections::BTreeMap, fs, path::Path, str::FromStr};

use eros::Context;
use itertools::Itertools;
use serde::{Deserialize, Deserializer, Serialize, Serializer, ser::SerializeMap};
use strum::{EnumCount, IntoEnumIterator};

use crate::{
    keymap::Mode,
    ui::FilesView,
    utils::tui_which_key::{Keymap, WhichKey, format_key, key_seq, parse_key},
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
                let template = include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/templates/config.toml"
                ));
                fs::write(&file, template).with_context(|| {
                    format!("failed at writing default config file `{}`", file.display())
                })?;

                let v: Self = toml::from_slice(template.as_bytes())
                    .expect("the shipped config template must parse");
                Ok(v)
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
                .into(),
        );
        keymaps
    }
}

impl Keymaps {
    pub fn get(&self, mode: Mode) -> &[Keymap] {
        &self.maps[mode.index()]
    }

    pub fn modes(&self) -> impl Iterator<Item = (Mode, &[Keymap])> {
        Mode::iter().map(|mode| (mode, self.get(mode)))
    }

    /// Problems found while loading, meant for the notification bar.
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Hand the tables to the state machine.
    pub fn install(&self, which_key: &mut WhichKey<Mode>) {
        for (mode, maps) in self.modes() {
            which_key.set(mode, maps.to_vec());
        }
    }

    /// Lay `raw` over `self`: a mode present in `raw` replaces that mode entirely.
    fn merge(mut self, raw: RawKeymaps) -> Self {
        for (name, entries) in raw {
            let Ok(mode) = Mode::from_str(&name) else {
                let known = Mode::iter().format(", ");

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

    for mode in Mode::iter() {
        let mut seen: Vec<String> = Vec::new();

        for map in maps.get(mode.index()).into_iter().flatten() {
            let text = key_seq(&map.on).to_string();

            if seen.contains(&text) {
                out.push(format!("keymap: `{text}` is listed twice in `{mode}`"));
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

            out.serialize_entry(mode.as_ref(), &entries)?;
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
