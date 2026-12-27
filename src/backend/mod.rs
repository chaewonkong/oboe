pub mod brew;
pub mod mise;

use std::fmt;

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

impl fmt::Display for BackendKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Mise => "mise",
            Self::Brew => "brew",
            Self::Cask => "cask",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pkg {
    pub kind: BackendKind,
    pub name: String,
    /// Exact version. mise only.
    pub version: Option<String>,
}

impl Pkg {
    pub fn new(kind: BackendKind, name: impl Into<String>) -> Self {
        Self {
            kind,
            name: name.into(),
            version: None,
        }
    }

    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub kind: BackendKind,
    pub name: String,
    pub version: String,
}

pub trait Backend {
    fn installed(&self, r: &dyn Runner) -> Result<Vec<Installed>>;
    fn install(&self, r: &dyn Runner, pkg: &Pkg) -> Result<()>;
    fn upgrade(&self, r: &dyn Runner, pkg: &Pkg, from: &str) -> Result<()>;
    fn remove(&self, r: &dyn Runner, pkg: &Pkg) -> Result<()>;
}
