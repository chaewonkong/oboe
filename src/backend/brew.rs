use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context as _, Result};

use super::{Backend, BackendKind, Installed, Pkg};
use crate::runner::{Cmd, Runner};

const CANDIDATES: &[&str] = &[
    "/opt/homebrew/bin/brew",
    "/usr/local/bin/brew",
    "/home/linuxbrew/.linuxbrew/bin/brew",
];

pub struct Brew {
    bin: PathBuf,
}

impl Brew {
    pub fn locate() -> Option<PathBuf> {
        which::which("brew")
            .ok()
            .or_else(|| CANDIDATES.iter().map(PathBuf::from).find(|p| p.exists()))
    }

    pub fn new(bin: PathBuf) -> Self {
        Self { bin }
    }

    fn cmd(&self) -> Cmd {
        Cmd::new(&self.bin)
            .env("HOMEBREW_NO_AUTO_UPDATE", "1")
            .env("HOMEBREW_NO_ENV_HINTS", "1")
            .env("HOMEBREW_NO_INSTALL_CLEANUP", "1")
    }

    pub fn update(&self, r: &dyn Runner) -> Result<()> {
        r.run(&self.cmd().arg("update"))
    }

    pub fn autoremove(&self, r: &dyn Runner) -> Result<()> {
        r.run(&self.cmd().arg("autoremove"))
    }

    /// (kind, name) -> latest available version
    pub fn outdated(&self, r: &dyn Runner) -> Result<BTreeMap<(BackendKind, String), String>> {
        let out = r.output(&self.cmd().args(["outdated", "--json=v2"]))?;
        let parsed: json::Outdated = serde_json::from_str(&out).context("parsing brew outdated")?;
        let mut map = BTreeMap::new();
        for e in parsed.formulae {
            map.insert((BackendKind::Brew, e.name), e.current_version);
        }
        for e in parsed.casks {
            map.insert((BackendKind::Cask, e.name), e.current_version);
        }
        Ok(map)
    }
}

fn cask_flag(kind: BackendKind) -> Option<&'static str> {
    (kind == BackendKind::Cask).then_some("--cask")
}

impl Backend for Brew {
    /// Formulae installed on request (not pulled in as dependencies) and casks.
    fn installed(&self, r: &dyn Runner) -> Result<Vec<Installed>> {
        let out = r.output(&self.cmd().args(["info", "--json=v2", "--installed"]))?;
        let parsed: json::InfoV2 = serde_json::from_str(&out).context("parsing brew info")?;
        let mut list = Vec::new();
        for f in parsed.formulae {
            if let Some(i) = f.installed.iter().find(|i| i.installed_on_request) {
                list.push(Installed {
                    kind: BackendKind::Brew,
                    name: f.full_name,
                    version: i.version.clone(),
                });
            }
        }
        for c in parsed.casks {
            if let Some(v) = c.installed {
                list.push(Installed {
                    kind: BackendKind::Cask,
                    name: c.full_token,
                    version: v,
                });
            }
        }
        Ok(list)
    }

    fn install(&self, r: &dyn Runner, pkg: &Pkg) -> Result<()> {
        r.run(
            &self
                .cmd()
                .arg("install")
                .args(cask_flag(pkg.kind))
                .arg(&pkg.name),
        )
    }

    fn upgrade(&self, r: &dyn Runner, pkg: &Pkg, _from: &str) -> Result<()> {
        r.run(
            &self
                .cmd()
                .arg("upgrade")
                .args(cask_flag(pkg.kind))
                .arg(&pkg.name),
        )
    }

    fn remove(&self, r: &dyn Runner, pkg: &Pkg) -> Result<()> {
        r.run(
            &self
                .cmd()
                .arg("uninstall")
                .args(cask_flag(pkg.kind))
                .arg(&pkg.name),
        )
    }
}

/// Subsets of `brew info --json=v2 --installed` and `brew outdated --json=v2`
pub mod json {
    use serde::Deserialize;

    #[derive(Debug, Deserialize)]
    pub struct InfoV2 {
        pub formulae: Vec<Formula>,
        pub casks: Vec<Cask>,
    }

    #[derive(Debug, Deserialize)]
    pub struct Formula {
        pub full_name: String,
        pub installed: Vec<FormulaInstalled>,
    }

    #[derive(Debug, Deserialize)]
    pub struct FormulaInstalled {
        pub version: String,
        pub installed_on_request: bool,
    }

    #[derive(Debug, Deserialize)]
    pub struct Cask {
        pub full_token: String,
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
        pub current_version: String,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::fake::FakeRunner;

    #[test]
    fn parses_installed() {
        let r = FakeRunner::default().with(
            "brew info --json=v2 --installed",
            include_str!("../../tests/fixtures/brew_info.json"),
        );
        let got = Brew::new("/x/brew".into()).installed(&r).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].name, "ffmpeg");
        assert_eq!(got[0].kind, BackendKind::Brew);
        assert_eq!(got[1].name, "figma");
        assert_eq!(got[1].kind, BackendKind::Cask);
    }

    #[test]
    fn parses_outdated() {
        let r = FakeRunner::default().with(
            "brew outdated --json=v2",
            include_str!("../../tests/fixtures/brew_outdated.json"),
        );
        let got = Brew::new("/x/brew".into()).outdated(&r).unwrap();
        assert_eq!(
            got[&(BackendKind::Brew, "ca-certificates".into())],
            "2026-12-03"
        );
        assert!(got.contains_key(&(BackendKind::Cask, "android-studio".into())));
    }
}
