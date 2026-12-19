use std::{
    io,
    path::{Path, PathBuf},
};

use miette::SourceSpan;
use strum::IntoEnumIterator;

use crate::{
    keymap::Mode,
    ui::FilesView,
    utils::{
        error::SharedSource,
        tui_which_key::{Keymap, WhichKey},
    },
};

#[derive(Debug, Clone)]
pub struct Config {
    pub launch_fetch: bool,
    pub log_files_view: FilesView,
    pub keymap: Keymaps,
}

#[derive(Debug, Clone, Default)]
pub struct Keymaps {
    pub(super) maps: Vec<Vec<Keymap>>,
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
    pub fn load(path: Option<&Path>) -> Result<Self, LoadError> {
        let (raw, source) = Self::read(path)?;
        let keymap = Self::validate(&raw, &source)?;

        Ok(Self {
            launch_fetch: raw.launch_fetch,
            log_files_view: raw.log_files_view,
            keymap,
        })
    }
}

impl Keymaps {
    pub fn get(&self, mode: Mode) -> &[Keymap] {
        &self.maps[mode.index()]
    }

    pub fn modes(&self) -> impl Iterator<Item = (Mode, &[Keymap])> {
        Mode::iter().map(|mode| (mode, self.get(mode)))
    }

    pub fn install(&self, which_key: &mut WhichKey<Mode>) {
        for (mode, maps) in self.modes() {
            which_key.set(mode, maps.to_vec());
        }
    }
}

#[derive(Debug, thiserror::Error, miette::Diagnostic)]
pub enum LoadError {
    #[error("failed at reading config file `{path}`")]
    #[diagnostic(help(
        "the default lives at `<config dir>/jj-bond/config.toml`; pass -c/--config to point elsewhere"
    ))]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed at creating the default config file `{path}`")]
    Create {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed at parsing config file `{path}`")]
    Parse {
        path: PathBuf,

        #[source_code]
        source_code: SharedSource,

        #[label("{message}")]
        span: SourceSpan,

        message: String,
    },

    #[error("failed at parsing config file `{path}`: {message}")]
    ParseUtf8 { path: PathBuf, message: String },

    #[error("{} problems in the keymap config", .problems.len())]
    Keymaps {
        #[related]
        problems: Vec<KeymapDiagnostic>,
    },
}

#[derive(Debug, Clone, thiserror::Error, miette::Diagnostic)]
#[error("{message}")]
pub struct KeymapDiagnostic {
    pub message: String,

    #[label("here")]
    pub span: Option<SourceSpan>,

    #[source_code]
    pub(super) source_code: Option<SharedSource>,
}
