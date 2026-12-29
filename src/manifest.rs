use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use serde::Deserialize;
use toml_edit::{DocumentMut, Item, Table, value};

use crate::paths::Platform;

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
    pub const ALL: [Section; 3] = [Section::Tools, Section::Brew, Section::Cask];

    pub fn key(self) -> &'static str {
        match self {
            Self::Tools => "tools",
            Self::Brew => "brew",
            Self::Cask => "cask",
        }
    }
}

impl fmt::Display for Section {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}]", self.key())
    }
}

/// Manifest entries that apply to this machine: base + active profiles, platform-filtered.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub tools: BTreeMap<String, String>,
    pub brew: BTreeSet<String>,
    pub cask: BTreeSet<String>,
}

impl Manifest {
    pub fn load(path: &Path) -> Result<Self> {
        let s = fs::read_to_string(path).with_context(|| {
            format!(
                "reading {} (run `oboe init` or `oboe dump`)",
                path.display()
            )
        })?;
        toml_edit::de::from_str(&s).with_context(|| format!("parsing {}", path.display()))
    }

    pub fn all_tool_names(&self) -> BTreeSet<String> {
        self.tools
            .keys()
            .chain(self.profiles.values().flat_map(|p| p.tools.keys()))
            .cloned()
            .collect()
    }

    pub fn select(&self, platform: Platform, profiles: &[String]) -> Result<Selection> {
        let mut sel = Selection {
            tools: self.tools.clone(),
            brew: self.brew.keys().cloned().collect(),
            cask: self.cask.keys().cloned().collect(),
        };
        for name in profiles {
            let Some(p) = self.profiles.get(name) else {
                bail!("unknown profile `{name}`");
            };
            sel.tools.extend(p.tools.clone());
            sel.brew.extend(p.brew.keys().cloned());
            sel.cask.extend(p.cask.keys().cloned());
        }
        if platform == Platform::Linux && !sel.cask.is_empty() {
            eprintln!(
                "warning: [cask] is macOS only, skipping {} entries",
                sel.cask.len()
            );
            sel.cask.clear();
        }
        Ok(sel)
    }
}

/// Comment-preserving editor for oboe.toml.
pub struct ManifestEditor {
    path: PathBuf,
    doc: DocumentMut,
}

impl ManifestEditor {
    pub fn open(path: &Path) -> Result<Self> {
        let doc = if path.exists() {
            fs::read_to_string(path)?
                .parse::<DocumentMut>()
                .with_context(|| format!("parsing {}", path.display()))?
        } else {
            DocumentMut::new()
        };
        Ok(Self {
            path: path.to_path_buf(),
            doc,
        })
    }

    pub fn set(&mut self, section: Section, name: &str, val: &str) {
        let key = section.key();
        if !self.doc.contains_key(key) {
            self.doc[key] = Item::Table(Table::new());
        }
        self.doc[key][name] = value(val);
    }

    pub fn remove(&mut self, section: Section, name: &str) -> bool {
        self.doc
            .get_mut(section.key())
            .and_then(Item::as_table_like_mut)
            .map(|t| t.remove(name).is_some())
            .unwrap_or(false)
    }

    pub fn find(&self, name: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| {
            self.doc
                .get(s.key())
                .and_then(Item::as_table_like)
                .is_some_and(|t| t.contains_key(name))
        })
    }

    pub fn save(&self) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(&self.path, self.doc.to_string())
            .with_context(|| format!("writing {}", self.path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"# my tools
[tools]
go = "1.23" # pinned

[brew]
openssl = "*"
"#;

    #[test]
    fn select_merges_profiles() {
        let m: Manifest = toml_edit::de::from_str(
            r#"
[tools]
go = "1.23"
[cask]
figma = "*"
[profiles.work]
brew = { vpn = "*" }
"#,
        )
        .unwrap();
        let sel = m.select(Platform::MacOS, &["work".into()]).unwrap();
        assert!(sel.brew.contains("vpn"));
        assert!(sel.cask.contains("figma"));
        let linux = m.select(Platform::Linux, &[]).unwrap();
        assert!(linux.cask.is_empty());
        assert!(m.select(Platform::MacOS, &["nope".into()]).is_err());
    }

    #[test]
    fn editor_preserves_comments() {
        let mut e = ManifestEditor {
            path: "/dev/null".into(),
            doc: SRC.parse().unwrap(),
        };
        e.set(Section::Tools, "node", "22");
        e.set(Section::Cask, "figma", "*");
        assert!(e.remove(Section::Brew, "openssl"));
        assert_eq!(e.find("node"), Some(Section::Tools));
        assert_eq!(e.find("openssl"), None);
        let out = e.doc.to_string();
        assert!(out.contains("# my tools"));
        assert!(out.contains(r#"go = "1.23" # pinned"#));
        assert!(out.contains("[cask]\nfigma = \"*\""));
    }

    #[test]
    fn editor_handles_at_in_names() {
        let mut e = ManifestEditor {
            path: "/dev/null".into(),
            doc: SRC.parse().unwrap(),
        };
        e.set(Section::Brew, "postgresql@18", "*");
        let out = e.doc.to_string();
        assert!(out.contains(r#""postgresql@18" = "*""#));
        assert_eq!(e.find("postgresql@18"), Some(Section::Brew));
        assert_eq!(e.find("postgresql"), None);

        let m: Manifest = toml_edit::de::from_str(&out).unwrap();
        let sel = m.select(Platform::MacOS, &[]).unwrap();
        assert!(sel.brew.contains("postgresql@18"));

        let mut e = ManifestEditor {
            path: "/dev/null".into(),
            doc: out.parse().unwrap(),
        };
        assert!(e.remove(Section::Brew, "postgresql@18"));
        assert_eq!(e.find("postgresql@18"), None);
    }
}
