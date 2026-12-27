use std::env;
use std::fmt;
use std::path::PathBuf;

use anyhow::{Result, bail};

pub struct Paths {
    pub config_dir: PathBuf,
    pub manifest: PathBuf,
    pub lock: PathBuf,
    pub state: PathBuf,
}

impl Paths {
    pub fn resolve(config_dir: Option<PathBuf>) -> Result<Self> {
        let Some(home) = dirs::home_dir() else {
            bail!("cannot determine home directory");
        };
        let config_dir = config_dir
            .or_else(|| env::var_os("OBOE_CONFIG").map(PathBuf::from))
            .unwrap_or_else(|| xdg("XDG_CONFIG_HOME", home.join(".config")).join("oboe"));
        let state_dir = xdg("XDG_STATE_HOME", home.join(".local/state")).join("oboe");
        Ok(Self {
            manifest: config_dir.join("oboe.toml"),
            lock: config_dir.join("oboe.lock"),
            state: state_dir.join("state.json"),
            config_dir,
        })
    }
}

fn xdg(var: &str, default: PathBuf) -> PathBuf {
    env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or(default)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOS,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOS
        } else {
            Self::Linux
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MacOS => "macos",
            Self::Linux => "linux",
        })
    }
}
