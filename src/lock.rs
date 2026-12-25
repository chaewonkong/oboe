use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Lock {
    #[serde(default)]
    pub tools: BTreeMap<String, LockedTool>,
    /// brew formula versions. Informational only; brew cannot install a pinned version.
    #[serde(default)]
    pub brew: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockedTool {
    /// Full mise backend spec, e.g. "aqua:golangci/golangci-lint" or "core:go"
    pub backend: String,
    pub version: String,
}

impl LockedTool {
    /// `<backend>@<version>` as accepted by `mise use`
    pub fn mise_spec(&self) -> String {
        todo!()
    }
}

impl Lock {
    pub fn load(path: &Path) -> Result<Self> {
        todo!()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        todo!()
    }
}
