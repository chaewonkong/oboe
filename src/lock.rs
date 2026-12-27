use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

use crate::manifest::Selection;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Lock {
    #[serde(default)]
    pub tools: BTreeMap<String, LockedTool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockedTool {
    /// Version constraint as written in oboe.toml. A change here triggers re-resolution.
    pub requested: String,
    /// Full mise backend spec, e.g. "aqua:golangci/golangci-lint" or "core:go". Informational.
    pub backend: String,
    pub version: String,
}

impl Lock {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let s = fs::read_to_string(path)?;
        toml_edit::de::from_str(&s).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let s = toml_edit::ser::to_string_pretty(self)?;
        fs::write(path, s).with_context(|| format!("writing {}", path.display()))
    }

    /// Resolve tools whose lock entry is missing or whose constraint changed.
    /// Drops entries for tools that no longer appear anywhere in the manifest.
    pub fn sync(
        &mut self,
        sel: &Selection,
        keep: &BTreeSet<String>,
        mut resolve: impl FnMut(&str, &str) -> Result<LockedTool>,
    ) -> Result<bool> {
        let mut changed = false;
        for (name, requested) in &sel.tools {
            let stale = self
                .tools
                .get(name)
                .is_none_or(|l| &l.requested != requested);
            if stale {
                let locked = resolve(name, requested)?;
                eprintln!("resolved {name}@{requested} -> {}", locked.version);
                self.tools.insert(name.clone(), locked);
                changed = true;
            }
        }
        let before = self.tools.len();
        self.tools.retain(|n, _| keep.contains(n));
        Ok(changed || self.tools.len() != before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locked(req: &str, v: &str) -> LockedTool {
        LockedTool {
            requested: req.into(),
            backend: "core:x".into(),
            version: v.into(),
        }
    }

    #[test]
    fn sync_resolves_missing_and_changed() {
        let mut lock = Lock::default();
        lock.tools.insert("go".into(), locked("1.22", "1.22.9"));
        lock.tools.insert("old".into(), locked("1", "1.0.0"));
        let sel = Selection {
            tools: [
                ("go".to_string(), "1.23".to_string()),
                ("node".into(), "22".into()),
            ]
            .into(),
            ..Default::default()
        };
        let keep: BTreeSet<String> = ["go".to_string(), "node".into()].into();
        let changed = lock
            .sync(&sel, &keep, |name, req| {
                Ok(locked(req, &format!("{name}-{req}.0")))
            })
            .unwrap();
        assert!(changed);
        assert_eq!(lock.tools["go"].version, "go-1.23.0");
        assert_eq!(lock.tools["node"].version, "node-22.0");
        assert!(!lock.tools.contains_key("old"));
    }
}
