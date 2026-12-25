use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Deserialize;
use toml_edit::DocumentMut;

use crate::paths::Platform;
use crate::plan::Desired;
use crate::lock::Lock;

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    #[serde(default)]
    pub tools: BTreeMap<String, String>,
    #[serde(default)]
    pub brew: BTreeMap<String, String>,
    #[serde(default)]
    pub cask: BTreeMap<String, String>,
    #[serde(default)]
    pub profiles: BTreeMap<String, Profile>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    #[serde(default)]
    pub tools: BTreeMap<String, String>,
    #[serde(default)]
    pub brew: BTreeMap<String, String>,
    #[serde(default)]
    pub cask: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Tools,
    Brew,
    Cask,
}

impl Section {
    pub fn key(self) -> &'static str {
        todo!()
    }
}

impl Manifest {
    pub fn load(path: &Path) -> Result<Self> {
        todo!()
    }

    /// Merge base + active profiles, drop sections not supported on `platform`,
    /// then overlay locked versions.
    pub fn desired(&self, platform: Platform, profiles: &[String], lock: &Lock) -> Result<Desired> {
        todo!()
    }
}

/// Comment-preserving editor for oboe.toml.
pub struct ManifestEditor {
    path: PathBuf,
    doc: DocumentMut,
}

impl ManifestEditor {
    pub fn open(path: &Path) -> Result<Self> {
        todo!()
    }

    pub fn set(&mut self, section: Section, name: &str, value: &str) {
        todo!()
    }

    pub fn remove(&mut self, section: Section, name: &str) -> bool {
        todo!()
    }

    pub fn find(&self, name: &str) -> Option<Section> {
        todo!()
    }

    pub fn save(&self) -> Result<()> {
        todo!()
    }
}
