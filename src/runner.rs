use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context as _, Result, bail};

static INTERRUPTED: AtomicBool = AtomicBool::new(false);

pub fn install_ctrlc_handler() {
    let _ = ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::SeqCst));
}

fn check_interrupted() -> Result<()> {
    if INTERRUPTED.load(Ordering::SeqCst) {
        bail!("interrupted");
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct Cmd {
    program: PathBuf,
    args: Vec<String>,
    env: Vec<(String, String)>,
}

impl Cmd {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            env: Vec::new(),
        }
    }

    pub fn arg(mut self, arg: impl Into<String>) -> Self {
        self.args.push(arg.into());
        self
    }

    pub fn args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    pub fn env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    /// `<program basename> <args...>`. Stable across install locations; used as the fake-runner key.
    pub fn display(&self) -> String {
        let name = self
            .program
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        std::iter::once(name)
            .chain(self.args.iter().cloned())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn command(&self) -> Command {
        let mut c = Command::new(&self.program);
        c.args(&self.args);
        c.envs(self.env.iter().map(|(k, v)| (k, v)));
        c
    }
}

pub trait Runner {
    /// Capture stdout. For JSON queries.
    fn output(&self, cmd: &Cmd) -> Result<String>;

    /// Inherit stdio. For installs.
    fn run(&self, cmd: &Cmd) -> Result<()>;
}

pub struct ProcessRunner;

impl Runner for ProcessRunner {
    fn output(&self, cmd: &Cmd) -> Result<String> {
        let out = cmd
            .command()
            .stdin(Stdio::null())
            .stderr(Stdio::inherit())
            .output()
            .with_context(|| format!("failed to run `{}`", cmd.display()))?;
        check_interrupted()?;
        if !out.status.success() {
            bail!("`{}` failed with {}", cmd.display(), out.status);
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn run(&self, cmd: &Cmd) -> Result<()> {
        eprintln!("$ {}", cmd.display());
        let status = cmd
            .command()
            .status()
            .with_context(|| format!("failed to run `{}`", cmd.display()))?;
        check_interrupted()?;
        if !status.success() {
            bail!("`{}` failed with {}", cmd.display(), status);
        }
        Ok(())
    }
}

#[cfg(test)]
pub mod fake {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::*;

    #[derive(Default)]
    pub struct FakeRunner {
        pub outputs: HashMap<String, String>,
        pub calls: RefCell<Vec<String>>,
    }

    impl FakeRunner {
        pub fn with(mut self, cmd: &str, out: &str) -> Self {
            self.outputs.insert(cmd.to_string(), out.to_string());
            self
        }
    }

    impl Runner for FakeRunner {
        fn output(&self, cmd: &Cmd) -> Result<String> {
            let key = cmd.display();
            self.calls.borrow_mut().push(key.clone());
            self.outputs
                .get(&key)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("no fake output for `{key}`"))
        }

        fn run(&self, cmd: &Cmd) -> Result<()> {
            self.calls.borrow_mut().push(cmd.display());
            Ok(())
        }
    }
}
