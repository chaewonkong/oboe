#![allow(dead_code, unused_variables)]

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
    let cli = cli::Cli::parse();
    cli.run()
}
