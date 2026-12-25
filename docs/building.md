# Building and changing SoulPlots

You need [Rust](https://rustup.rs) (the toolchain of `rust-toolchain.toml` installs itself), git, bash and Python 3.11 or newer.

## Build

```sh
scripts/package.sh --native   # dist/soulplots.soul for this system
scripts/release.sh            # dist/release/: for all systems, licences, checksums, notes (Linux)
scripts/server.py run         # a test server with the plugin
```

## Check

```sh
scripts/quick-check.sh        # before every push; needs cargo-deny (cargo install --locked cargo-deny)
scripts/check.sh              # everything, with both packages
scripts/server.py test        # both builds on a real server
scripts/server.py tricks      # the known tricks one by one, on a real server
scripts/server.py costs       # what plots cost a server
scripts/interface.py          # the interface for other plugins, with examples/market and, with JAVA_HOME, its plugin in Java
```

## The crates

| Crate | Holds |
|---|---|
| `soulplots-core` | plots, rules, the ground, settings, files; knows no server |
| `soulplots-commands` | the commands; knows no server |
| `soulplots-api` | for other plugins: the functions and events of SoulPlots, and flags of their own |
| `soulplots` | the plugin |

What protects places comes from [SoulKit](https://github.com/hthoene/SoulKit), the engine that changes the ground from [SoulEdit](https://github.com/hthoene/SoulEdit), as libraries.

## Add something

A new command is one file in `crates/soulplots-commands/src/<area>/`, its name in the list of that folder, and its texts in `lang/<area>/en_us.json`. [How a flag, a setting or another part is added](architecture.md#128-growing-how-something-new-is-added).

`UPDATE_REFERENCE=1 cargo test --package=soulplots-commands reference` writes [reference.md](reference.md) again; the check fails while it is out of date.

## Read on

- [Conventions](CONVENTIONS.md): the rules for code, texts and changes
- [Architecture](architecture.md): crates, how a decision is made, how something new is added
- [Specification](specification.md): what every command, flag and setting does
