# oboe

Declarative dev environment for macOS and Linux, on top of Homebrew and mise.

One `oboe.toml`, one command. Like an orchestra tuning to the oboe's A.

```toml
[tools]              # mise, version pinned
go = "1.23"
node = "22"

[brew]               # Homebrew formula, always latest
openssl = "*"

[cask]               # Homebrew cask, macOS only
visual-studio-code = "*"
```

```sh
oboe tune            # plan and apply
oboe add go@1.23
oboe rm node
oboe upgrade
```

## Status

Early development. Not usable yet.

## License

MIT
