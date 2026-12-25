use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

use crate::paths::Paths;
use crate::runner::Runner;

#[derive(Parser)]
#[command(name = "oboe", version, about)]
pub struct Cli {
    /// Config directory (default: ~/.config/oboe, or $OBOE_CONFIG)
    #[arg(short = 'C', long, global = true)]
    pub config: Option<PathBuf>,

    /// Skip confirmation prompts
    #[arg(short, long, global = true)]
    pub yes: bool,

    /// Activate profiles (repeatable)
    #[arg(short, long, global = true)]
    pub profile: Vec<String>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Reconcile installed packages with oboe.toml
    Tune {
        /// Show plan without applying
        #[arg(long)]
        plan: bool,
    },
    /// Show what tune would do
    Plan,
    /// Add a package (name[@version])
    Add {
        spec: String,
        #[arg(long, conflicts_with = "cask")]
        brew: bool,
        #[arg(long)]
        cask: bool,
    },
    /// Remove a package
    Rm { name: String },
    /// Re-resolve locked versions
    Upgrade { name: Option<String> },
    /// Show drift and unowned packages
    Status,
    /// Import currently installed brew/mise packages
    Dump,
    /// Install brew, mise and shell hooks
    Init,
}

pub struct Context {
    pub paths: Paths,
    pub runner: Box<dyn Runner>,
    pub yes: bool,
    pub profiles: Vec<String>,
}

impl Cli {
    pub fn run(self) -> Result<()> {
        todo!()
    }
}

impl Command {
    pub fn run(self, ctx: &Context) -> Result<()> {
        todo!()
    }
}
