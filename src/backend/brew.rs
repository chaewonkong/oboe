use std::collections::BTreeSet;
use std::path::PathBuf;

use anyhow::Result;

use super::{Backend, BackendKind, Installed, Pkg};
use crate::runner::Runner;

const CANDIDATES: &[&str] = &[
    "/opt/homebrew/bin/brew",
    "/usr/local/bin/brew",
    "/home/linuxbrew/.linuxbrew/bin/brew",
];

pub struct Brew {
    bin: PathBuf,
    cask: bool,
}

impl Brew {
    pub fn locate() -> Result<PathBuf> {
        todo!()
    }

    pub fn formula(bin: PathBuf) -> Self {
        todo!()
    }

    pub fn cask(bin: PathBuf) -> Self {
        todo!()
    }

    pub fn version(&self, r: &dyn Runner) -> Result<String> {
        todo!()
    }

    pub fn outdated(&self, r: &dyn Runner) -> Result<BTreeSet<String>> {
        todo!()
    }

    pub fn autoremove(&self, r: &dyn Runner) -> Result<()> {
        todo!()
    }

    /// Formulae installed on request (not as dependencies). For `oboe dump`.
    pub fn installed_on_request(&self, r: &dyn Runner) -> Result<Vec<Installed>> {
        todo!()
    }
}

impl Backend for Brew {
    fn kind(&self) -> BackendKind {
        todo!()
    }

    fn installed(&self, r: &dyn Runner) -> Result<Vec<Installed>> {
        todo!()
    }

    fn install(&self, r: &dyn Runner, pkg: &Pkg) -> Result<()> {
        todo!()
    }

    fn remove(&self, r: &dyn Runner, pkg: &Pkg) -> Result<()> {
        todo!()
    }
}

/// Subset of `brew info --json=v2 --installed`
pub mod json {
    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    pub struct InfoV2 {
        pub formulae: Vec<Formula>,
        pub casks: Vec<Cask>,
    }

    #[derive(Debug, Deserialize)]
    pub struct Formula {
        pub name: String,
        pub installed: Vec<FormulaInstalled>,
    }

    #[derive(Debug, Deserialize)]
    pub struct FormulaInstalled {
        pub version: String,
        pub installed_on_request: bool,
    }

    #[derive(Debug, Deserialize)]
    pub struct Cask {
        pub token: String,
        pub installed: Option<String>,
    }

    #[derive(Debug, Deserialize)]
    pub struct Outdated {
        pub formulae: Vec<OutdatedEntry>,
        pub casks: Vec<OutdatedEntry>,
    }

    #[derive(Debug, Deserialize)]
    pub struct OutdatedEntry {
        pub name: String,
    }
}
