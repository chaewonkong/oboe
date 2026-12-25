use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::backend::{BackendKind, Pkg};

/// Machine-local record of packages oboe installed. Only owned packages are removed.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub owned: BTreeMap<String, Owned>,
    pub last_tune: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Owned {
    pub kind: BackendKind,
    pub name: String,
    pub version: Option<String>,
}

impl State {
    pub fn load(path: &Path) -> Result<Self> {
        todo!()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        todo!()
    }

    pub fn own(&mut self, pkg: &Pkg, version: Option<String>) {
        todo!()
    }

    pub fn disown(&mut self, kind: BackendKind, name: &str) {
        todo!()
    }

    pub fn is_owned(&self, kind: BackendKind, name: &str) -> bool {
        todo!()
    }

    fn key(kind: BackendKind, name: &str) -> String {
        todo!()
    }
}
