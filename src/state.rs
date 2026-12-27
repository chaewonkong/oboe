use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

use crate::backend::{BackendKind, Pkg};

/// Machine-local record of packages oboe installed. Only owned packages are ever removed.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub owned: BTreeMap<String, Owned>,
    pub last_tune: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Owned {
    pub kind: BackendKind,
    pub name: String,
    pub version: Option<String>,
}

impl State {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let s = fs::read_to_string(path)?;
        serde_json::from_str(&s).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let s = serde_json::to_string_pretty(self)?;
        fs::write(path, s).with_context(|| format!("writing {}", path.display()))
    }

    pub fn own(&mut self, pkg: &Pkg) {
        self.owned.insert(
            Self::key(pkg.kind, &pkg.name),
            Owned {
                kind: pkg.kind,
                name: pkg.name.clone(),
                version: pkg.version.clone(),
            },
        );
    }

    pub fn disown(&mut self, kind: BackendKind, name: &str) {
        self.owned.remove(&Self::key(kind, name));
    }

    pub fn is_owned(&self, kind: BackendKind, name: &str) -> bool {
        self.owned.contains_key(&Self::key(kind, name))
    }

    pub fn touch(&mut self) {
        self.last_tune = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs());
    }

    fn key(kind: BackendKind, name: &str) -> String {
        format!("{kind}:{name}")
    }
}
