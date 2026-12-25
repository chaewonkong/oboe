use std::path::PathBuf;

use anyhow::Result;

pub struct Paths {
    pub config_dir: PathBuf,
    pub manifest: PathBuf,
    pub lock: PathBuf,
    pub state: PathBuf,
}

impl Paths {
    pub fn resolve(config_dir: Option<PathBuf>) -> Result<Self> {
        todo!()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOS,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        todo!()
    }
}
