use std::collections::{BTreeMap, BTreeSet};

use crate::backend::{Installed, Pkg};
use crate::lock::LockedTool;
use crate::state::State;

/// What oboe.toml + lock say should be installed on this machine.
#[derive(Debug, Default)]
pub struct Desired {
    pub tools: BTreeMap<String, LockedTool>,
    pub brew: BTreeSet<String>,
    pub cask: BTreeSet<String>,
}

/// What brew and mise report as installed.
#[derive(Debug, Default)]
pub struct Actual {
    pub tools: Vec<Installed>,
    pub brew: Vec<Installed>,
    pub cask: Vec<Installed>,
    pub brew_outdated: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Install(Pkg),
    Upgrade { pkg: Pkg, from: String, to: String },
    Remove(Pkg),
}

#[derive(Debug, Default)]
pub struct Plan {
    pub actions: Vec<Action>,
}

impl Plan {
    pub fn compute(desired: &Desired, actual: &Actual, state: &State) -> Plan {
        todo!()
    }

    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// terraform-style `+ ~ -` listing
    pub fn render(&self) -> String {
        todo!()
    }
}
