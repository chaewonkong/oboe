use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use anyhow::{Context as _, Result};
use owo_colors::OwoColorize;

use crate::backend::{BackendKind, Installed, Pkg};
use crate::lock::{Lock, LockedTool};
use crate::manifest::Selection;
use crate::state::State;

/// What oboe.toml + lock say should be present on this machine.
#[derive(Debug, Default)]
pub struct Desired {
    pub tools: BTreeMap<String, LockedTool>,
    pub brew: BTreeSet<String>,
    pub cask: BTreeSet<String>,
}

impl Desired {
    pub fn new(sel: &Selection, lock: &Lock) -> Result<Self> {
        let mut tools = BTreeMap::new();
        for name in sel.tools.keys() {
            let l = lock
                .tools
                .get(name)
                .with_context(|| format!("{name} is not locked"))?;
            tools.insert(name.clone(), l.clone());
        }
        Ok(Self {
            tools,
            brew: sel.brew.clone(),
            cask: sel.cask.clone(),
        })
    }

    pub fn contains(&self, kind: BackendKind, name: &str) -> bool {
        match kind {
            BackendKind::Mise => self.tools.contains_key(name),
            BackendKind::Brew => self.brew.contains(name),
            BackendKind::Cask => self.cask.contains(name),
        }
    }
}

/// What brew and mise report.
#[derive(Debug, Default)]
pub struct Actual {
    pub installed: Vec<Installed>,
    /// (kind, name) -> latest available version
    pub outdated: BTreeMap<(BackendKind, String), String>,
}

impl Actual {
    pub fn get(&self, kind: BackendKind, name: &str) -> Option<&Installed> {
        self.installed
            .iter()
            .find(|i| i.kind == kind && i.name == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Install(Pkg),
    Upgrade { pkg: Pkg, from: String, to: String },
    Remove(Pkg),
}

impl Action {
    pub fn pkg(&self) -> &Pkg {
        match self {
            Self::Install(p) | Self::Remove(p) => p,
            Self::Upgrade { pkg, .. } => pkg,
        }
    }
}

#[derive(Debug, Default)]
pub struct Plan {
    pub actions: Vec<Action>,
    /// Owned but no longer installed or desired. Dropped from state without running anything.
    pub forget: Vec<Pkg>,
}

impl Plan {
    pub fn compute(desired: &Desired, actual: &Actual, state: &State) -> Plan {
        let mut plan = Plan::default();

        for (name, locked) in &desired.tools {
            let pkg = Pkg::new(BackendKind::Mise, name).with_version(&locked.version);
            match actual.get(BackendKind::Mise, name) {
                None => plan.actions.push(Action::Install(pkg)),
                Some(i) if i.version != locked.version => plan.actions.push(Action::Upgrade {
                    pkg,
                    from: i.version.clone(),
                    to: locked.version.clone(),
                }),
                Some(_) => {}
            }
        }

        for (kind, names) in [
            (BackendKind::Brew, &desired.brew),
            (BackendKind::Cask, &desired.cask),
        ] {
            for name in names {
                let pkg = Pkg::new(kind, name);
                match actual.get(kind, name) {
                    None => plan.actions.push(Action::Install(pkg)),
                    Some(i) => {
                        if let Some(latest) = actual.outdated.get(&(kind, name.clone())) {
                            plan.actions.push(Action::Upgrade {
                                pkg,
                                from: i.version.clone(),
                                to: latest.clone(),
                            });
                        }
                    }
                }
            }
        }

        for owned in state.owned.values() {
            if desired.contains(owned.kind, &owned.name) {
                continue;
            }
            let pkg = Pkg::new(owned.kind, &owned.name);
            if actual.get(owned.kind, &owned.name).is_some() {
                plan.actions.push(Action::Remove(pkg));
            } else {
                plan.forget.push(pkg);
            }
        }

        plan
    }

    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        let (mut add, mut up, mut rm) = (0, 0, 0);
        for a in &self.actions {
            let p = a.pkg();
            match a {
                Action::Install(_) => {
                    add += 1;
                    let v = p
                        .version
                        .as_deref()
                        .map(|v| format!(" {v}"))
                        .unwrap_or_default();
                    let _ = writeln!(out, "  {} {}{v} ({})", "+".green(), p.name, p.kind);
                }
                Action::Upgrade { from, to, .. } => {
                    up += 1;
                    let _ = writeln!(
                        out,
                        "  {} {} {from} -> {to} ({})",
                        "~".yellow(),
                        p.name,
                        p.kind
                    );
                }
                Action::Remove(_) => {
                    rm += 1;
                    let _ = writeln!(out, "  {} {} ({})", "-".red(), p.name, p.kind);
                }
            }
        }
        let _ = write!(
            out,
            "Plan: {add} to install, {up} to upgrade, {rm} to remove."
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(kind: BackendKind, name: &str, v: &str) -> Installed {
        Installed {
            kind,
            name: name.into(),
            version: v.into(),
        }
    }

    #[test]
    fn computes_all_action_kinds() {
        let mut desired = Desired::default();
        desired.tools.insert(
            "go".into(),
            LockedTool {
                requested: "1.23".into(),
                backend: "core:go".into(),
                version: "1.23.5".into(),
            },
        );
        desired.tools.insert(
            "node".into(),
            LockedTool {
                requested: "22".into(),
                backend: "core:node".into(),
                version: "22.1.0".into(),
            },
        );
        desired.brew.insert("ripgrep".into());
        desired.brew.insert("jq".into());

        let actual = Actual {
            installed: vec![
                installed(BackendKind::Mise, "go", "1.22.0"),
                installed(BackendKind::Brew, "jq", "1.7"),
                installed(BackendKind::Brew, "yq", "4.0"),
            ],
            outdated: [((BackendKind::Brew, "jq".to_string()), "1.8".to_string())].into(),
        };

        let mut state = State::default();
        state.own(&Pkg::new(BackendKind::Brew, "yq"));
        state.own(&Pkg::new(BackendKind::Mise, "gone"));

        let plan = Plan::compute(&desired, &actual, &state);
        let names: Vec<String> = plan
            .actions
            .iter()
            .map(|a| match a {
                Action::Install(p) => format!("+{}", p.name),
                Action::Upgrade { pkg, .. } => format!("~{}", pkg.name),
                Action::Remove(p) => format!("-{}", p.name),
            })
            .collect();
        assert_eq!(names, ["~go", "+node", "~jq", "+ripgrep", "-yq"]);
        assert_eq!(plan.forget.len(), 1);
        assert_eq!(plan.forget[0].name, "gone");
    }
}
