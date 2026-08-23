# xtask-kit

rust xtask template with justfile recipes wiring.

## Prerequisites

- [mise](https://mise.jdx.dev/)

## Setup

to get necessary deps, which can be seen at [mise.toml](mise.toml), run at the repo root:

```bash 
mise bootstrap
```

## Recommended verb surface

These are just examples, obviously not every project needs `ship` or `fmt-check`, simply pick any that make sense.

```bash
just setup # installs any box-level deps and project-level deps
just fmt # formats code
just fmt-check # readonly format check
just lint # lints
just check # aggregate fmt-check,lint
just fix # automatic linter fixes 
just test # fast test suite
just test --all # full test suite, I recommend splitting to not bloat the base command.
just up # serves dev build
just ship # creates release artifacts
```

## Example shape

```sh
cargo run -p xtask -- fmt # runs fmt via the xtask
just fmt # wired up justfile recipe provides less verbose cmd.
xtask fmt # or you can also configure a shim to make running `xtask` invoke the xtask clap cli surface directly
```

note: the shim to make `xtask foo` run is dependent on your shell env, no script here sets that up for a repo.

## Design notes

The idea is to keep a consistent automation commands API throughout your project's lifecycle as it scales. When devs jump between many different projects on the same day (and with AI becoming as prominent as it is), keeping a strict api surface for core project commands makes building things feel nicer.

### When to use or not use this

If your codebase already is rust, using the same language to handle automations instead of adding another can make things simpler and allow you to be more productive (e.g. reusing db migration setup for scripting test dbs).

However, for simpler or non-rust codebases, I'd recommend using justfile recipes or just your stack's native scripting tools. As a rule of thumb, I recommend only using an xtask if the command:

1. Has conditional and/or mutually exclusive, domain-specific args
2. Combines multiple commands together, e.g. both a `cargo fmt` and `deno task fmt` on the same command
3. Non-trivial filesystem I/O, e.g. a script that must atomically write some `.json` or `.toml` file upon completion.

If not a single one of those 3 are true, you're likely better off simply using justfiles as they are.
