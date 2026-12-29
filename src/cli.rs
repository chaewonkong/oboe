use std::env;
use std::fs;
use std::io::{self, BufRead as _, IsTerminal as _, Write as _};
use std::path::PathBuf;

use anyhow::{Context as _, Result, bail};
use clap::{Parser, Subcommand};
use owo_colors::OwoColorize;

use crate::backend::brew::Brew;
use crate::backend::mise::Mise;
use crate::backend::{Backend, BackendKind, Pkg};
use crate::lock::{Lock, LockedTool};
use crate::manifest::{Manifest, ManifestEditor, Section};
use crate::paths::{Paths, Platform};
use crate::plan::{Action, Actual, Desired, Plan};
use crate::runner::{self, Cmd, ProcessRunner, Runner};
use crate::state::State;

#[derive(Parser)]
#[command(name = "oboe", version, about)]
pub struct Cli {
    /// Config directory (default: ~/.config/oboe, or $OBOE_CONFIG)
    #[arg(short = 'C', long, global = true)]
    pub config: Option<PathBuf>,

    /// Skip confirmation prompts
    #[arg(short, long, global = true)]
    pub yes: bool,

    /// Activate profiles (repeatable)
    #[arg(short, long, global = true)]
    pub profile: Vec<String>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Reconcile installed packages with oboe.toml
    Tune {
        /// Show plan without applying
        #[arg(long)]
        plan: bool,
    },
    /// Show what tune would do
    Plan,
    /// Add a package (name[@version])
    Add {
        spec: String,
        #[arg(long, conflicts_with = "cask")]
        brew: bool,
        #[arg(long)]
        cask: bool,
    },
    /// Remove a package
    Rm { name: String },
    /// Refresh brew and re-resolve locked versions
    Upgrade { name: Option<String> },
    /// Show drift and unmanaged packages
    Status,
    /// Import currently installed brew/mise packages
    Dump,
    /// Install brew, mise and shell hooks
    Init,
}

pub struct Context {
    pub paths: Paths,
    pub platform: Platform,
    pub runner: Box<dyn Runner>,
    pub brew: Option<Brew>,
    pub mise: Option<Mise>,
    pub yes: bool,
    pub profiles: Vec<String>,
}

impl Context {
    fn brew(&self) -> Result<&Brew> {
        self.brew
            .as_ref()
            .context("brew not found; run `oboe init`")
    }

    fn mise(&self) -> Result<&Mise> {
        self.mise
            .as_ref()
            .context("mise not found; run `oboe init`")
    }

    fn backend(&self, kind: BackendKind) -> Result<&dyn Backend> {
        Ok(match kind {
            BackendKind::Mise => self.mise()?,
            BackendKind::Brew | BackendKind::Cask => self.brew()?,
        })
    }

    fn r(&self) -> &dyn Runner {
        self.runner.as_ref()
    }

    fn confirm(&self, prompt: &str) -> Result<bool> {
        if self.yes {
            return Ok(true);
        }
        if !io::stdin().is_terminal() {
            bail!("refusing to apply without --yes in a non-interactive session");
        }
        print!("{prompt} [y/N] ");
        io::stdout().flush()?;
        let mut line = String::new();
        io::stdin().lock().read_line(&mut line)?;
        Ok(matches!(line.trim(), "y" | "Y" | "yes"))
    }
}

/// Everything loaded from disk plus the current machine state.
struct Workspace {
    state: State,
    desired: Desired,
    actual: Actual,
}

impl Workspace {
    fn load(ctx: &Context) -> Result<Self> {
        let manifest = Manifest::load(&ctx.paths.manifest)?;
        let selection = manifest.select(ctx.platform, &ctx.profiles)?;
        let mut lock = Lock::load(&ctx.paths.lock)?;
        let state = State::load(&ctx.paths.state)?;

        if !selection.tools.is_empty() {
            let mise = ctx.mise()?;
            let changed = lock.sync(&selection, &manifest.all_tool_names(), |name, req| {
                mise.resolve(ctx.r(), name, req)
            })?;
            if changed {
                lock.save(&ctx.paths.lock)?;
            }
        }

        let desired = Desired::new(&selection, &lock)?;
        let actual = collect_actual(ctx, &desired, &state)?;
        Ok(Self {
            state,
            desired,
            actual,
        })
    }
}

fn collect_actual(ctx: &Context, desired: &Desired, state: &State) -> Result<Actual> {
    let mut actual = Actual::default();
    let needs = |kinds: &[BackendKind]| {
        kinds.iter().any(|k| {
            state.owned.values().any(|o| o.kind == *k)
                || match k {
                    BackendKind::Mise => !desired.tools.is_empty(),
                    BackendKind::Brew => !desired.brew.is_empty(),
                    BackendKind::Cask => !desired.cask.is_empty(),
                }
        })
    };
    if needs(&[BackendKind::Brew, BackendKind::Cask]) {
        let brew = ctx.brew()?;
        actual.installed.extend(brew.installed(ctx.r())?);
        actual.outdated = brew.outdated(ctx.r())?;
    }
    if needs(&[BackendKind::Mise]) {
        actual.installed.extend(ctx.mise()?.installed(ctx.r())?);
    }
    Ok(actual)
}

impl Cli {
    pub fn run(self) -> Result<()> {
        let ctx = Context {
            paths: Paths::resolve(self.config)?,
            platform: Platform::current(),
            runner: Box::new(ProcessRunner),
            brew: Brew::locate().map(Brew::new),
            mise: Mise::locate().map(Mise::new),
            yes: self.yes,
            profiles: self.profile,
        };
        self.command.run(&ctx)
    }
}

impl Command {
    pub fn run(self, ctx: &Context) -> Result<()> {
        match self {
            Command::Tune { plan } => tune(ctx, !plan),
            Command::Plan => tune(ctx, false),
            Command::Add { spec, brew, cask } => add(ctx, &spec, brew, cask),
            Command::Rm { name } => rm(ctx, &name),
            Command::Upgrade { name } => upgrade(ctx, name.as_deref()),
            Command::Status => status(ctx),
            Command::Dump => dump(ctx),
            Command::Init => init(ctx),
        }
    }
}

fn tune(ctx: &Context, apply: bool) -> Result<()> {
    let mut ws = Workspace::load(ctx)?;
    let plan = Plan::compute(&ws.desired, &ws.actual, &ws.state);

    if !plan.forget.is_empty() {
        for p in &plan.forget {
            ws.state.disown(p.kind, &p.name);
        }
        ws.state.save(&ctx.paths.state)?;
    }

    if plan.is_empty() {
        println!("In tune. Nothing to do.");
        return Ok(());
    }
    println!("{}", plan.render());
    if !apply || !ctx.confirm("Apply?")? {
        return Ok(());
    }

    let outcome = apply_actions(ctx, &plan.actions, &mut ws.state)?;
    ws.state.touch();
    ws.state.save(&ctx.paths.state)?;

    let failed = outcome.failures.len();
    println!("Done: {} succeeded, {failed} failed.", outcome.succeeded);
    if failed == 0 {
        return Ok(());
    }
    for f in &outcome.failures {
        println!("  {} {}: {:#}", "x".red(), f.label, f.error);
    }
    bail!("{failed} of {} actions failed", plan.actions.len())
}

struct Outcome {
    succeeded: usize,
    failures: Vec<Failure>,
}

struct Failure {
    label: String,
    error: anyhow::Error,
}

/// Runs every action independently, owning or disowning only what succeeded. Stops early on Ctrl-C.
fn apply_actions(ctx: &Context, actions: &[Action], state: &mut State) -> Result<Outcome> {
    let mut outcome = Outcome {
        succeeded: 0,
        failures: Vec::new(),
    };
    let mut removed_formula = false;
    for action in actions {
        let pkg = action.pkg();
        let result = ctx.backend(pkg.kind).and_then(|backend| match action {
            Action::Install(_) => backend.install(ctx.r(), pkg),
            Action::Upgrade { from, .. } => backend.upgrade(ctx.r(), pkg, from),
            Action::Remove(_) => backend.remove(ctx.r(), pkg),
        });
        match result {
            Ok(()) => {
                if let Action::Remove(_) = action {
                    state.disown(pkg.kind, &pkg.name);
                    removed_formula |= pkg.kind == BackendKind::Brew;
                } else {
                    state.own(pkg);
                }
                state.save(&ctx.paths.state)?;
                outcome.succeeded += 1;
            }
            Err(e) if runner::interrupted() => return Err(e),
            Err(e) => {
                eprintln!("{} {} ({}): {e:#}", "error:".red(), pkg.name, pkg.kind);
                outcome.failures.push(Failure {
                    label: format!("{} ({})", pkg.name, pkg.kind),
                    error: e,
                });
            }
        }
    }
    if removed_formula && let Err(e) = ctx.brew().and_then(|b| b.autoremove(ctx.r())) {
        if runner::interrupted() {
            return Err(e);
        }
        eprintln!("{} brew autoremove failed: {e:#}", "warning:".yellow());
    }
    Ok(outcome)
}

fn status(ctx: &Context) -> Result<()> {
    let ws = Workspace::load(ctx)?;
    let plan = Plan::compute(&ws.desired, &ws.actual, &ws.state);
    if plan.is_empty() {
        println!("In tune.");
    } else {
        println!("{}", plan.render());
    }

    let unmanaged: Vec<_> = ws
        .actual
        .installed
        .iter()
        .filter(|i| !ws.state.is_owned(i.kind, &i.name) && !ws.desired.contains(i.kind, &i.name))
        .collect();
    if !unmanaged.is_empty() {
        println!("\nUnmanaged (installed, not in oboe.toml):");
        for i in unmanaged {
            println!("  {} {} ({})", i.name, i.version, i.kind);
        }
    }
    Ok(())
}

fn split_spec(spec: &str) -> (&str, Option<&str>) {
    match spec.rsplit_once('@') {
        Some((name, v)) if !name.is_empty() => (name, Some(v)),
        _ => (spec, None),
    }
}

/// Decide where `oboe add <spec>` goes. Brew/cask names may contain `@`
/// (postgresql@18), so with an explicit flag, or when `name@version` doesn't
/// name a mise tool, the whole spec is the package name.
fn classify_add(
    spec: &str,
    brew: bool,
    cask: bool,
    in_registry: impl FnOnce(&str) -> Result<bool>,
) -> Result<(Section, &str, Option<&str>)> {
    if brew {
        return Ok((Section::Brew, spec, None));
    }
    if cask {
        return Ok((Section::Cask, spec, None));
    }
    let (name, version) = split_spec(spec);
    if in_registry(name)? {
        Ok((Section::Tools, name, version))
    } else {
        Ok((Section::Brew, spec, None))
    }
}

fn add(ctx: &Context, spec: &str, brew: bool, cask: bool) -> Result<()> {
    let (section, name, version) =
        classify_add(spec, brew, cask, |n| ctx.mise()?.in_registry(ctx.r(), n))?;
    let mut editor = ManifestEditor::open(&ctx.paths.manifest)?;

    if let Some(existing) = editor.find(name)
        && existing != section
    {
        bail!("{name} is already in {existing}; remove it first");
    }

    match section {
        Section::Tools => {
            let mise = ctx.mise()?;
            let requested = match version {
                Some(v) if v != "latest" => v.to_string(),
                _ => mise.latest(ctx.r(), name, "latest")?,
            };
            let locked = mise.resolve(ctx.r(), name, &requested)?;
            let mut lock = Lock::load(&ctx.paths.lock)?;
            editor.set(section, name, &requested);
            editor.save()?;
            println!(
                "added {name} = \"{requested}\" to {section} (locked {})",
                locked.version
            );
            lock.tools.insert(name.to_string(), locked);
            lock.save(&ctx.paths.lock)?;
        }
        Section::Brew | Section::Cask => {
            editor.set(section, name, "*");
            editor.save()?;
            println!("added {name} to {section}");
        }
    }
    println!("run `oboe tune` to apply");
    Ok(())
}

fn rm(ctx: &Context, name: &str) -> Result<()> {
    let mut editor = ManifestEditor::open(&ctx.paths.manifest)?;
    let Some(section) = editor.find(name) else {
        bail!("{name} is not in oboe.toml");
    };
    editor.remove(section, name);
    editor.save()?;
    if section == Section::Tools {
        let mut lock = Lock::load(&ctx.paths.lock)?;
        if lock.tools.remove(name).is_some() {
            lock.save(&ctx.paths.lock)?;
        }
    }
    println!("removed {name} from {section}");
    println!("run `oboe tune` to apply");
    Ok(())
}

fn upgrade(ctx: &Context, name: Option<&str>) -> Result<()> {
    let manifest = Manifest::load(&ctx.paths.manifest)?;
    let selection = manifest.select(ctx.platform, &ctx.profiles)?;
    let mut lock = Lock::load(&ctx.paths.lock)?;

    if let Some(brew) = &ctx.brew
        && name.is_none()
    {
        brew.update(ctx.r())?;
    }

    let targets: Vec<(&String, &String)> = match name {
        Some(n) => {
            let req = selection.tools.get(n);
            match req {
                Some(req) => vec![(selection.tools.get_key_value(n).unwrap().0, req)],
                None if selection.brew.contains(n) || selection.cask.contains(n) => {
                    println!("{n} is a brew package; `oboe tune` upgrades it");
                    return Ok(());
                }
                None => bail!("{n} is not in oboe.toml"),
            }
        }
        None => selection.tools.iter().collect(),
    };

    let mise = ctx.mise()?;
    let mut changed = false;
    for (tool, requested) in targets {
        let new = mise.resolve(ctx.r(), tool, requested)?;
        let old = lock.tools.get(tool).map(|l| l.version.clone());
        if old.as_deref() != Some(&new.version) {
            println!(
                "{tool}: {} -> {}",
                old.as_deref().unwrap_or("(none)"),
                new.version
            );
            lock.tools.insert(tool.clone(), new);
            changed = true;
        }
    }
    if changed {
        lock.save(&ctx.paths.lock)?;
        println!("run `oboe tune` to apply");
    } else {
        println!("lock is up to date");
    }
    Ok(())
}

fn dump(ctx: &Context) -> Result<()> {
    let mut editor = ManifestEditor::open(&ctx.paths.manifest)?;
    let mut lock = Lock::load(&ctx.paths.lock)?;
    let mut state = State::load(&ctx.paths.state)?;
    let mut added = 0;

    if let Some(mise) = &ctx.mise {
        for i in mise.installed(ctx.r())? {
            if editor.find(&i.name).is_none() {
                editor.set(Section::Tools, &i.name, &i.version);
                added += 1;
            }
            lock.tools.entry(i.name.clone()).or_insert(LockedTool {
                requested: i.version.clone(),
                backend: mise.backend_of(ctx.r(), &i.name)?,
                version: i.version.clone(),
            });
            state.own(&Pkg::new(BackendKind::Mise, &i.name).with_version(&i.version));
        }
    }
    if let Some(brew) = &ctx.brew {
        for i in brew.installed(ctx.r())? {
            let section = if i.kind == BackendKind::Cask {
                Section::Cask
            } else {
                Section::Brew
            };
            if editor.find(&i.name).is_none() {
                editor.set(section, &i.name, "*");
                added += 1;
            }
            state.own(&Pkg::new(i.kind, &i.name));
        }
    }

    editor.save()?;
    lock.save(&ctx.paths.lock)?;
    state.save(&ctx.paths.state)?;
    println!(
        "imported {added} new entries into {}",
        ctx.paths.manifest.display()
    );
    Ok(())
}

const MANIFEST_TEMPLATE: &str = r#"# oboe manifest. Run `oboe tune` to apply.

[tools]   # mise, version pinned

[brew]    # Homebrew formulae, always latest

[cask]    # Homebrew casks, macOS only
"#;

const BREW_INSTALL: &str =
    "curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh | /bin/bash";

fn init(ctx: &Context) -> Result<()> {
    let r = ctx.r();

    let brew_bin = match Brew::locate() {
        Some(p) => p,
        None => {
            println!("installing Homebrew");
            let mut cmd = Cmd::new("/bin/bash").args(["-c", BREW_INSTALL]);
            if ctx.yes {
                cmd = cmd.env("NONINTERACTIVE", "1");
            }
            r.run(&cmd)?;
            Brew::locate().context("brew still not found after install")?
        }
    };
    let brew = Brew::new(brew_bin.clone());

    if Mise::locate().is_none() {
        println!("installing mise");
        brew.install(r, &Pkg::new(BackendKind::Brew, "mise"))?;
    }

    let shell = env::var("SHELL").unwrap_or_default();
    let shell = shell.rsplit('/').next().unwrap_or("zsh");
    let shell = if shell.is_empty() { "zsh" } else { shell };
    let rc_name = match shell {
        "bash" => ".bashrc",
        "fish" => ".config/fish/config.fish",
        _ => ".zshrc",
    };
    let rc = dirs::home_dir().context("no home dir")?.join(rc_name);
    let mut lines = Vec::new();
    if which::which("brew").is_err() {
        lines.push(format!(r#"eval "$({} shellenv)""#, brew_bin.display()));
    }
    lines.push(format!(r#"eval "$(mise activate {shell})""#));
    append_missing(&rc, &lines)?;

    if !ctx.paths.manifest.exists() {
        fs::create_dir_all(&ctx.paths.config_dir)?;
        fs::write(&ctx.paths.manifest, MANIFEST_TEMPLATE)?;
        println!("created {}", ctx.paths.manifest.display());
    }
    println!("ready. restart your shell, then `oboe add` or `oboe dump`");
    Ok(())
}

fn append_missing(rc: &PathBuf, lines: &[String]) -> Result<()> {
    let existing = fs::read_to_string(rc).unwrap_or_default();
    let missing: Vec<&String> = lines
        .iter()
        .filter(|l| {
            let needle = if l.contains("mise activate") {
                "mise activate"
            } else {
                "shellenv"
            };
            !existing.contains(needle)
        })
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    if let Some(dir) = rc.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut f = fs::OpenOptions::new().create(true).append(true).open(rc)?;
    writeln!(f, "\n# oboe")?;
    for l in &missing {
        writeln!(f, "{l}")?;
        println!("added to {}: {l}", rc.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::runner::fake::FakeRunner;

    fn ctx(runner: Rc<FakeRunner>, dir: &std::path::Path) -> Context {
        Context {
            paths: Paths {
                config_dir: dir.into(),
                manifest: dir.join("oboe.toml"),
                lock: dir.join("oboe.lock"),
                state: dir.join("state.json"),
            },
            platform: Platform::current(),
            runner: Box::new(runner),
            brew: Some(Brew::new("/x/brew".into())),
            mise: Some(Mise::new("/x/mise".into())),
            yes: true,
            profiles: Vec::new(),
        }
    }

    #[test]
    fn apply_continues_after_failure() {
        let dir = env::temp_dir().join(format!("oboe-apply-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let runner = Rc::new(FakeRunner::default().failing("mise use -g --pin uv@0.14.0"));
        let ctx = ctx(runner.clone(), &dir);
        let mut state = State::default();
        state.own(&Pkg::new(BackendKind::Brew, "yq"));
        let actions = [
            Action::Install(Pkg::new(BackendKind::Mise, "uv").with_version("0.14.0")),
            Action::Install(Pkg::new(BackendKind::Brew, "jq")),
            Action::Install(Pkg::new(BackendKind::Cask, "figma")),
            Action::Remove(Pkg::new(BackendKind::Brew, "yq")),
        ];

        let outcome = apply_actions(&ctx, &actions, &mut state).unwrap();

        assert_eq!(
            *runner.calls.borrow(),
            [
                "mise use -g --pin uv@0.14.0",
                "brew install jq",
                "brew install --cask figma",
                "brew uninstall yq",
                "brew autoremove",
            ]
        );
        assert_eq!(outcome.succeeded, 3);
        assert_eq!(outcome.failures.len(), 1);
        assert_eq!(outcome.failures[0].label, "uv (mise)");

        let keys: Vec<&str> = state.owned.keys().map(String::as_str).collect();
        assert_eq!(keys, ["brew:jq", "cask:figma"]);
        let saved = State::load(&ctx.paths.state).unwrap();
        assert_eq!(saved.owned.len(), 2);
        assert!(!saved.is_owned(BackendKind::Mise, "uv"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn autoremove_failure_is_not_counted() {
        let dir = env::temp_dir().join(format!("oboe-autoremove-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let runner = Rc::new(FakeRunner::default().failing("brew autoremove"));
        let ctx = ctx(runner.clone(), &dir);
        let mut state = State::default();
        state.own(&Pkg::new(BackendKind::Brew, "yq"));

        let actions = [Action::Remove(Pkg::new(BackendKind::Brew, "yq"))];
        let outcome = apply_actions(&ctx, &actions, &mut state).unwrap();

        assert_eq!(
            *runner.calls.borrow(),
            ["brew uninstall yq", "brew autoremove"]
        );
        assert_eq!(outcome.succeeded, 1);
        assert!(outcome.failures.is_empty());
        assert!(state.owned.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tune_saves_successes_and_errors_on_failure() {
        let dir = env::temp_dir().join(format!("oboe-tune-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("oboe.toml"), "[brew]\nfd = \"*\"\njq = \"*\"\n").unwrap();
        let empty = r#"{"formulae":[],"casks":[]}"#;
        let runner = Rc::new(
            FakeRunner::default()
                .with("brew info --json=v2 --installed", empty)
                .with("brew outdated --json=v2", empty)
                .failing("brew install fd"),
        );
        let ctx = ctx(runner.clone(), &dir);

        let err = tune(&ctx, true).unwrap_err();

        assert_eq!(err.to_string(), "1 of 2 actions failed");
        assert!(
            runner
                .calls
                .borrow()
                .contains(&"brew install jq".to_string())
        );
        let saved = State::load(&ctx.paths.state).unwrap();
        assert!(saved.is_owned(BackendKind::Brew, "jq"));
        assert!(!saved.is_owned(BackendKind::Brew, "fd"));
        assert!(saved.last_tune.is_some());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn splits_spec() {
        assert_eq!(split_spec("go@1.23"), ("go", Some("1.23")));
        assert_eq!(split_spec("ripgrep"), ("ripgrep", None));
        assert_eq!(split_spec("ubi:a/b@1.0"), ("ubi:a/b", Some("1.0")));
        assert_eq!(split_spec("@weird"), ("@weird", None));
    }

    #[test]
    fn classify_add_keeps_at_in_brew_names() {
        let never = |_: &str| -> anyhow::Result<bool> { panic!("registry not consulted") };
        assert_eq!(
            classify_add("postgresql@18", true, false, never).unwrap(),
            (Section::Brew, "postgresql@18", None)
        );
        assert_eq!(
            classify_add("temurin@21", false, true, never).unwrap(),
            (Section::Cask, "temurin@21", None)
        );

        let registry = |n: &str| Ok(matches!(n, "go" | "python") || n.contains(':'));
        assert_eq!(
            classify_add("go@1.23", false, false, registry).unwrap(),
            (Section::Tools, "go", Some("1.23"))
        );
        assert_eq!(
            classify_add("ubi:a/b@1.0", false, false, registry).unwrap(),
            (Section::Tools, "ubi:a/b", Some("1.0"))
        );
        assert_eq!(
            classify_add("go", false, false, registry).unwrap(),
            (Section::Tools, "go", None)
        );
        assert_eq!(
            classify_add("openssl@3", false, false, registry).unwrap(),
            (Section::Brew, "openssl@3", None)
        );
        assert_eq!(
            classify_add("ripgrep", false, false, registry).unwrap(),
            (Section::Brew, "ripgrep", None)
        );
    }
}
