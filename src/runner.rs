use std::path::PathBuf;

use anyhow::Result;

#[derive(Debug, Clone)]
pub struct Cmd {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl Cmd {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        todo!()
    }

    pub fn arg(self, arg: impl Into<String>) -> Self {
        todo!()
    }

    pub fn args<I, S>(self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        todo!()
    }

    pub fn env(self, key: impl Into<String>, value: impl Into<String>) -> Self {
        todo!()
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
        todo!()
    }

    fn run(&self, cmd: &Cmd) -> Result<()> {
        todo!()
    }
}

/// Prints commands instead of running them. Queries are delegated to `inner`.
pub struct DryRunner {
    pub inner: Box<dyn Runner>,
}

impl Runner for DryRunner {
    fn output(&self, cmd: &Cmd) -> Result<String> {
        todo!()
    }

    fn run(&self, cmd: &Cmd) -> Result<()> {
        todo!()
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
        pub calls: RefCell<Vec<Cmd>>,
    }

    impl Runner for FakeRunner {
        fn output(&self, cmd: &Cmd) -> Result<String> {
            todo!()
        }

        fn run(&self, cmd: &Cmd) -> Result<()> {
            todo!()
        }
    }
}
