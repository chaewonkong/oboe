use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use owo_colors::OwoColorize;

use super::{Backend, BackendKind, Installed, Pkg};
use crate::lock::LockedTool;
use crate::runner::{self, Cmd, Runner};

pub struct Mise {
    bin: PathBuf,
    registry: OnceCell<BTreeMap<String, String>>,
}

impl Mise {
    pub fn locate() -> Option<PathBuf> {
        which::which("mise").ok().or_else(|| {
            let p = dirs::home_dir()?.join(".local/bin/mise");
            p.exists().then_some(p)
        })
    }

    pub fn new(bin: PathBuf) -> Self {
        Self {
            bin,
            registry: OnceCell::new(),
        }
    }

    fn cmd(&self) -> Cmd {
        Cmd::new(&self.bin).env("MISE_YES", "1")
    }

    /// short name -> preferred backend, from `mise registry`
    pub fn registry(&self, r: &dyn Runner) -> Result<&BTreeMap<String, String>> {
        if let Some(m) = self.registry.get() {
            return Ok(m);
        }
        let out = r.output(&self.cmd().arg("registry"))?;
        let map = out
            .lines()
            .filter_map(|l| {
                let mut it = l.split_whitespace();
                Some((it.next()?.to_string(), it.next()?.to_string()))
            })
            .collect();
        let _ = self.registry.set(map);
        Ok(self.registry.get().expect("just set"))
    }

    pub fn in_registry(&self, r: &dyn Runner, name: &str) -> Result<bool> {
        Ok(name.contains(':') || self.registry(r)?.contains_key(name))
    }

    /// Full backend spec for a manifest key. Keys with a `:` are already specs.
    pub fn backend_of(&self, r: &dyn Runner, name: &str) -> Result<String> {
        if name.contains(':') {
            return Ok(name.to_string());
        }
        self.registry(r)?
            .get(name)
            .cloned()
            .with_context(|| format!("{name} not found in mise registry"))
    }

    pub fn latest(&self, r: &dyn Runner, name: &str, requested: &str) -> Result<String> {
        let spec = match requested {
            "latest" | "*" | "" => name.to_string(),
            v => format!("{name}@{v}"),
        };
        let out = r.output(&self.cmd().arg("latest").arg(&spec))?;
        let v = out.trim();
        if v.is_empty() {
            bail!("mise latest returned nothing for {spec}");
        }
        Ok(v.to_string())
    }

    pub fn resolve(&self, r: &dyn Runner, name: &str, requested: &str) -> Result<LockedTool> {
        Ok(LockedTool {
            requested: requested.to_string(),
            backend: self.backend_of(r, name)?,
            version: self.latest(r, name, requested)?,
        })
    }
}

impl Backend for Mise {
    /// Tools referenced by the global mise config.
    fn installed(&self, r: &dyn Runner) -> Result<Vec<Installed>> {
        let out = r.output(&self.cmd().args(["ls", "--json", "--global"]))?;
        let parsed: json::Ls = serde_json::from_str(&out).context("parsing mise ls")?;
        let mut list = Vec::new();
        for (name, entries) in parsed {
            let pick = entries
                .iter()
                .find(|t| t.installed && t.requested_version.is_some())
                .or_else(|| entries.iter().find(|t| t.installed));
            if let Some(t) = pick {
                list.push(Installed {
                    kind: BackendKind::Mise,
                    name,
                    version: t.version.clone(),
                });
            }
        }
        Ok(list)
    }

    fn install(&self, r: &dyn Runner, pkg: &Pkg) -> Result<()> {
        let Some(v) = &pkg.version else {
            bail!("{}: mise tools need an exact version", pkg.name);
        };
        r.run(
            &self
                .cmd()
                .args(["use", "-g", "--pin"])
                .arg(format!("{}@{v}", pkg.name)),
        )
    }

    fn upgrade(&self, r: &dyn Runner, pkg: &Pkg, from: &str) -> Result<()> {
        self.install(r, pkg)?;
        let old = format!("{}@{from}", pkg.name);
        match r.run(&self.cmd().arg("uninstall").arg(&old)) {
            Err(e) if !runner::interrupted() => {
                eprintln!(
                    "{} upgraded {}, but removing {old} failed: {e:#}",
                    "warning:".yellow(),
                    pkg.name
                );
                Ok(())
            }
            res => res,
        }
    }

    fn remove(&self, r: &dyn Runner, pkg: &Pkg) -> Result<()> {
        r.run(&self.cmd().args(["unuse", "-g"]).arg(&pkg.name))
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
        pub requested_version: Option<String>,
        pub installed: bool,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::fake::FakeRunner;

    #[test]
    fn parses_ls_preferring_requested() {
        let r = FakeRunner::default().with(
            "mise ls --json --global",
            include_str!("../../tests/fixtures/mise_ls.json"),
        );
        let got = Mise::new("/x/mise".into()).installed(&r).unwrap();
        let go = got.iter().find(|i| i.name == "go").unwrap();
        assert_eq!(go.version, "1.27.0");
        assert!(got.iter().any(|i| i.name == "cargo:sqlx-cli"));
    }

    #[test]
    fn resolves_backend_and_version() {
        let r = FakeRunner::default()
            .with(
                "mise registry",
                "go  core:go\ngolangci-lint  aqua:golangci/golangci-lint asdf:x\n",
            )
            .with("mise latest golangci-lint@2", "2.16.0\n");
        let m = Mise::new("/x/mise".into());
        let l = m.resolve(&r, "golangci-lint", "2").unwrap();
        assert_eq!(l.backend, "aqua:golangci/golangci-lint");
        assert_eq!(l.version, "2.16.0");
        assert_eq!(m.backend_of(&r, "ubi:a/b").unwrap(), "ubi:a/b");
    }

    #[test]
    fn upgrade_tolerates_failed_old_uninstall() {
        let r = FakeRunner::default().failing("mise uninstall go@1.22.0");
        let pkg = Pkg::new(BackendKind::Mise, "go").with_version("1.23.5");
        Mise::new("/x/mise".into())
            .upgrade(&r, &pkg, "1.22.0")
            .unwrap();
        assert_eq!(
            *r.calls.borrow(),
            ["mise use -g --pin go@1.23.5", "mise uninstall go@1.22.0"]
        );
    }

    #[test]
    fn upgrade_fails_when_install_fails() {
        let r = FakeRunner::default().failing("mise use -g --pin go@1.23.5");
        let pkg = Pkg::new(BackendKind::Mise, "go").with_version("1.23.5");
        assert!(
            Mise::new("/x/mise".into())
                .upgrade(&r, &pkg, "1.22.0")
                .is_err()
        );
        assert_eq!(*r.calls.borrow(), ["mise use -g --pin go@1.23.5"]);
    }
}
