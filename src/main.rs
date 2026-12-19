use compio::runtime::Runtime;
use jj_bond::{cli::Cli, config::Config, ui::run, utils::log::init_log};

fn main() -> miette::Result<()> {
    init_log();

    let cli = Cli::parse();

    let config = Config::load(cli.config.as_deref())?;

    Runtime::new().unwrap().block_on(run(config));

    Ok(())
}
