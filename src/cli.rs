use std::path::PathBuf;

const VERSION: &str = constcat::concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    match option_env!("VERGEN_GIT_SHA") {
        Some(s) => s,
        None => "no-git",
    },
    " ",
    env!("VERGEN_BUILD_DATE"),
    ")",
);

/// jujutsu TUI
#[derive(Debug, usage_rs::Cli)]
#[usage(bin = "jb", version = VERSION, about)]
pub struct Cli {
    /// Read the configuration from this file instead of the default one
    #[usage(short, long, value_hint = usage_rs::ValueHint::FilePath)]
    pub config: Option<PathBuf>,
}

#[cfg(test)]
mod tests {
    use std::{ffi::OsStr, path::Path};

    use super::*;

    #[test]
    fn config_can_be_pointed_elsewhere() {
        for argv in [["-c", "/tmp/x.toml"], ["--config", "/tmp/x.toml"]] {
            let argv = argv.map(OsStr::new);
            let cli = Cli::parse_from(&argv).expect("valid argv");

            assert_eq!(cli.config.as_deref(), Some(Path::new("/tmp/x.toml")));
        }

        let cli = Cli::parse_from(&[] as &[&OsStr]).expect("valid argv");
        assert_eq!(cli.config, None);
    }
}
