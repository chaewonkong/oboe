pub mod brew;
pub mod mise;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::runner::Runner;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackendKind {
    Mise,
    Brew,
    Cask,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pkg {
    pub kind: BackendKind,
    pub name: String,
    /// mise only: `<backend>@<version>`
    pub spec: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub kind: BackendKind,
    pub name: String,
    pub version: String,
}

pub trait Backend {
    fn kind(&self) -> BackendKind;
    fn installed(&self, r: &dyn Runner) -> Result<Vec<Installed>>;
    fn install(&self, r: &dyn Runner, pkg: &Pkg) -> Result<()>;
    fn remove(&self, r: &dyn Runner, pkg: &Pkg) -> Result<()>;
}
