use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    str::{self, FromStr},
};

use bytestring::ByteString;
use itertools::Itertools;
use miette::SourceSpan;
use serde::{Deserialize, Deserializer};
use strum::{EnumCount, IntoEnumIterator};

use crate::{
    config::{Config, KeymapDiagnostic, Keymaps, LoadError},
    keymap::Mode,
    ui::FilesView,
    utils::{
        error::SharedSource,
        tui_which_key::{Keymap, key_seq, parse_key},
    },
};

#[derive(Debug, Clone, Deserialize)]
pub struct RawConfig {
    #[serde(default = "Config::default_launch_fetch")]
    pub launch_fetch: bool,

    #[serde(default = "Config::default_log_files_view")]
    pub log_files_view: FilesView,

    #[serde(default)]
    keymap: RawKeymaps,
}

type RawKeymaps = BTreeMap<String, Vec<RawEntry>>;

#[derive(Debug, Clone, Deserialize)]
struct RawEntry {
    on: toml::Spanned<OneOrMany>,
    run: String,
    #[serde(default)]
    desc: String,
}

#[derive(Debug, Clone)]
enum OneOrMany {
    One(String),
    Many(Vec<toml::Spanned<String>>),
}

impl<'de> Deserialize<'de> for OneOrMany {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct OneOrManyVisitor;

        impl<'de> serde::de::Visitor<'de> for OneOrManyVisitor {
            type Value = OneOrMany;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a key string or a sequence of key strings")
            }

            fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
                Ok(OneOrMany::One(v.to_owned()))
            }

            fn visit_string<E>(self, v: String) -> Result<Self::Value, E> {
                Ok(OneOrMany::One(v))
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                let mut out = Vec::new();
                while let Some(v) = seq.next_element::<toml::Spanned<String>>()? {
                    out.push(v);
                }
                Ok(OneOrMany::Many(out))
            }
        }

        deserializer.deserialize_any(OneOrManyVisitor)
    }
}

impl TryFrom<RawEntry> for Keymap {
    type Error = Vec<KeymapDiagnostic>;

    fn try_from(entry: RawEntry) -> Result<Self, Self::Error> {
        let on_span = entry.on.span();
        let texts = match entry.on.into_inner() {
            OneOrMany::One(v) => vec![toml::Spanned::new(on_span.clone(), v)],
            OneOrMany::Many(v) => v,
        };

        if texts.is_empty() {
            return Err(vec![KeymapDiagnostic {
                message: format!("`run = {:?}` has an empty `on`", entry.run),
                span: Some(SourceSpan::from(on_span)),
                source_code: None,
            }]);
        }

        let mut on = Vec::with_capacity(texts.len());
        let mut errors = Vec::new();
        for v in texts {
            let span = v.span();
            let text = v.into_inner();
            match parse_key(&text) {
                Ok(k) => on.push(k),
                Err(e) => {
                    errors.push(KeymapDiagnostic {
                        message: format!("{e} (in the `on` of `{}`)", entry.run),
                        span: Some(SourceSpan::from(span)),
                        source_code: None,
                    });
                }
            }
        }

        if !errors.is_empty() {
            return Err(errors);
        }

        Ok(Keymap {
            on,
            run: entry.run,
            desc: entry.desc,
        })
    }
}

impl Keymaps {
    fn from_raw(raw: RawKeymaps, source: &ByteString) -> Result<Self, Vec<KeymapDiagnostic>> {
        let mut keymaps = vec![vec![]; Mode::COUNT];
        let mut diagnostics = Vec::new();

        for (name, entries) in raw {
            // Mode names are the keys of this map and stay unspanned: toml::Spanned
            // only wraps values, so the unknown-mode diagnostic remains text-only
            // (it already lists the valid mode names).
            let Ok(mode) = Mode::from_str(&name) else {
                let known = Mode::iter().format(", ");

                diagnostics.push(KeymapDiagnostic {
                    message: format!("keymap: unknown mode `{name}`, expected one of {known}"),
                    span: None,
                    source_code: Some(SharedSource(source.clone())),
                });
                continue;
            };

            let mut maps = Vec::with_capacity(entries.len());
            let mut seen: Vec<String> = Vec::new();

            for entry in entries {
                let on_span = entry.on.span();
                match Keymap::try_from(entry) {
                    Ok(v) => {
                        // The same sequence twice inside one mode is a typo: only the
                        // first would ever fire, so the second is reported with its span.
                        let text = key_seq(&v.on).to_string();
                        if seen.contains(&text) {
                            diagnostics.push(KeymapDiagnostic {
                                message: format!("keymap: `{text}` is listed twice in `{mode}`"),
                                span: Some(SourceSpan::from(on_span)),
                                source_code: Some(SharedSource(source.clone())),
                            });
                        } else {
                            seen.push(text);
                        }
                        maps.push(v);
                    }
                    Err(errors) => {
                        for mut e in errors {
                            e.message = format!("keymap.{name}: {}", e.message);
                            e.source_code = Some(SharedSource(source.clone()));
                            diagnostics.push(e);
                        }
                    }
                }
            }

            keymaps[mode.index()] = maps;
        }

        let keymaps = Self { maps: keymaps };

        // Only fall back to the "unbound" note when there is nothing else to report:
        // if merge found problems (bad key, empty on, unknown mode), keep those.
        if keymaps.modes().all(|(_, maps)| maps.is_empty()) && diagnostics.is_empty() {
            diagnostics.push(KeymapDiagnostic {
                message: "keymap: no `keymap = { … }` tables in config.toml, so `q`, the tabs and `?` are unbound"
                    .into(),
                span: None,
                source_code: Some(SharedSource(source.clone())),
            });
        }

        if diagnostics.is_empty() {
            Ok(keymaps)
        } else {
            Err(diagnostics)
        }
    }
}

impl Config {
    pub fn default_launch_fetch() -> bool {
        true
    }

    pub fn default_log_files_view() -> FilesView {
        FilesView::Tree
    }
}

impl Config {
    pub(super) fn read(path: Option<&Path>) -> Result<(RawConfig, ByteString), LoadError> {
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
            fs::create_dir_all(dir).map_err(|source| LoadError::Create {
                path: dir.to_path_buf(),
                source,
            })?;
            let template = str::from_utf8(include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/templates/config.toml"
            )))
            .expect("the shipped config template must be valid UTF-8");
            let source = ByteString::from_static(template);
            fs::write(&file, source.as_bytes()).map_err(|source| LoadError::Create {
                path: file.clone(),
                source,
            })?;

            let raw =
                Self::parse(file, source.clone()).expect("the shipped config template must parse");
            return Ok((raw, source));
        }

        let content = fs::read(&file).map_err(|source| LoadError::Read {
            path: file.clone(),
            source,
        })?;
        // Parse the raw bytes so toml's byte spans index this exact buffer; it
        // also validates UTF-8, so an invalid file becomes a normal parse error.
        let parsed = toml::from_slice(&content);
        let source = match str::from_utf8(&content) {
            Ok(text) => ByteString::from(text),
            Err(_) => ByteString::new(),
        };
        let raw = Self::finish_parse(file, source.clone(), parsed)?;
        Ok((raw, source))
    }

    /// Parse the config text; kept separate so the parse error path is testable
    /// without touching the filesystem.
    fn parse(path: PathBuf, source: ByteString) -> Result<RawConfig, LoadError> {
        let parsed = toml::from_slice(source.as_bytes().as_ref());
        Self::finish_parse(path, source, parsed)
    }

    fn finish_parse(
        path: PathBuf,
        source: ByteString,
        parsed: Result<RawConfig, toml::de::Error>,
    ) -> Result<RawConfig, LoadError> {
        match parsed {
            Ok(v) => Ok(v),
            Err(err) => match err.span() {
                Some(span) => Err(LoadError::Parse {
                    path,
                    source_code: SharedSource(source),
                    span: SourceSpan::from(span),
                    message: err.message().to_owned(),
                }),
                // toml::from_slice reports UTF-8 validation failures without a
                // span; there is no valid UTF-8 source to point into.
                None => Err(LoadError::ParseUtf8 {
                    path,
                    message: err.message().to_owned(),
                }),
            },
        }
    }

    pub(super) fn validate(raw: &RawConfig, source: &ByteString) -> Result<Keymaps, LoadError> {
        Keymaps::from_raw(raw.keymap.clone(), source)
            .map_err(|problems| LoadError::Keymaps { problems })
    }
}
