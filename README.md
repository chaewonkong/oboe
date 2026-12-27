# oboe

Declarative dev environment for macOS and Linux, on top of Homebrew and mise.

One `oboe.toml`, one command. Like an orchestra tuning to the oboe's A.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/chaewonkong/oboe/main/install.sh | sh
```

Installs to `~/.local/bin`. Set `OBOE_INSTALL_DIR` to change it, `OBOE_VERSION=v0.1.0` to pin a version.

With cargo:

```sh
cargo install --git https://github.com/chaewonkong/oboe
```

## Quick start

```sh
oboe init     # installs brew and mise if missing, adds shell hooks
oboe dump     # imports what you already have into oboe.toml
oboe tune     # shows the plan, then applies it
```

## Manifest

`~/.config/oboe/oboe.toml`:

```toml
[tools]                  # mise. Version pinned and locked.
go = "1.23"
node = "22"
"ubi:owner/repo" = "1.0" # not in mise registry: use the full backend spec as key

[brew]                   # Homebrew formulae. Always latest.
openssl = "*"

[cask]                   # Homebrew casks. macOS only. Always latest.
visual-studio-code = "*"

[profiles.work]          # enable with --profile work
brew = { awscli = "*" }
```

Rule of thumb: if the version matters, put it in `[tools]`. Otherwise `[brew]`.

## Commands

```sh
oboe tune [--plan]   # reconcile. --plan shows changes without applying
oboe status          # drift, plus installed packages oboe does not manage
oboe add go@1.23     # picks [tools] or [brew] for you; force with --brew / --cask
oboe rm go
oboe upgrade [name]  # brew update + re-resolve locked versions
oboe dump            # import installed packages
oboe init
```

Global flags: `-C <dir>` config directory, `-p <profile>`, `-y` skip confirmation.

## Files

| Path | Commit to dotfiles? |
|---|---|
| `~/.config/oboe/oboe.toml` | yes |
| `~/.config/oboe/oboe.lock` | yes |
| `~/.local/state/oboe/state.json` | no. Tracks what oboe installed on this machine |

oboe only removes packages it installed. Anything you installed by hand is left alone.

## Status

Early. Expect breaking changes.

## License

MIT
