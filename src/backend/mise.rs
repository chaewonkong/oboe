use std::collections::BTreeSet;
use std::path::PathBuf;

use anyhow::Result;

use super::{Backend, BackendKind, Installed, Pkg};
use crate::lock::LockedTool;
use crate::runner::Runner;

pub struct Mise {
    bin: PathBuf,
}

impl Mise {
    pub fn locate() -> Result<PathBuf> {
        todo!()
    }

    pub fn new(bin: PathBuf) -> Self {
        todo!()
    }

    pub fn version(&self, r: &dyn Runner) -> Result<String> {
        todo!()
    }

    /// `mise latest <tool>@<fuzzy>` + backend resolution
    pub fn resolve(&self, r: &dyn Runner, tool: &str, fuzzy: &str) -> Result<LockedTool> {
        todo!()
    }

    /// Tool names known to `mise registry`
    pub fn registry(&self, r: &dyn Runner) -> Result<BTreeSet<String>> {
        todo!()
    }

    pub fn prune(&self, r: &dyn Runner) -> Result<()> {
        todo!()
    }
}

impl Backend for Mise {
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

/// Subset of `mise ls --json`
pub mod json {
    use std::collections::BTreeMap;

    use serde::Deserialize;

    pub type Ls = BTreeMap<String, Vec<Tool>>;

    #[derive(Debug, Deserialize)]
    pub struct Tool {
        pub version: String,
        pub installed: bool,
        pub active: Option<bool>,
        pub source: Option<Source>,
    }

    #[derive(Debug, Deserialize)]
    pub struct Source {
        #[serde(rename = "type")]
        pub kind: String,
        pub path: String,
    }
}
