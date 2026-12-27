mod backend;
mod cli;
mod lock;
mod manifest;
mod paths;
mod plan;
mod runner;
mod state;

use anyhow::Result;
use clap::Parser;

fn main() -> Result<()> {
    runner::install_ctrlc_handler();
    cli::Cli::parse().run()
}
