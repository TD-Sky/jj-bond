use jj_bond::{cli::Cli, ui::run, utils::log::init_log};

fn main() {
    init_log();

    let cli = Cli::parse();

    compio::runtime::Runtime::new()
        .unwrap()
        .block_on(run(cli.config));
}
