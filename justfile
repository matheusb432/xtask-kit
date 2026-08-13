set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

_default:
    @just --list --unsorted

# Report missing Mise-managed tools without changing the host.
[group('quality')]
doctor:
    @mise ls --local --missing --locked --no-header

# Provision system packages and development tools with Mise.
[group('setup')]
bootstrap *args:
    mise bootstrap --yes {{ args }}

# Fetch the Rust dependencies for this checkout.
[group('setup')]
setup *args:
    cargo fetch {{ args }}

# Format Markdown and Rust.
[group('quality')]
fmt:
    #!/usr/bin/bash
    set -euo pipefail
    template_files=()
    while IFS= read -r -d '' file; do [[ -f "$file" ]] && template_files+=("$file"); done < <(git ls-files --cached --others --exclude-standard -z -- 'template/**/*.rs')
    if [[ -f .rustfmt-nightly ]]; then
        rustfmt_toolchain="$(sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' .rustfmt-nightly)"
        test -n "$rustfmt_toolchain"
        cargo +"$rustfmt_toolchain" fmt --all
        cargo +"$rustfmt_toolchain" fmt --all
        if ((${#template_files[@]})); then
            rustup run "$rustfmt_toolchain" rustfmt "${template_files[@]}"
            rustup run "$rustfmt_toolchain" rustfmt "${template_files[@]}"
        fi
    else
        cargo fmt --all
        if ((${#template_files[@]})); then rustfmt "${template_files[@]}"; fi
    fi
    if [[ -f .rumdl.toml ]]; then
        markdown_files=()
        while IFS= read -r -d '' file; do
            case "${file##*/}" in AGENTS.md|development tooling.md|README.md) continue;; esac
            [[ -f "$file" ]] && markdown_files+=("$file")
        done < <(git ls-files --cached --others --exclude-standard -z -- '*.md')
        if ((${#markdown_files[@]})); then rumdl fmt "${markdown_files[@]}"; fi
    fi

# Check formatting without modifying files.
[group('quality')]
fmt-check:
    #!/usr/bin/bash
    set -euo pipefail
    template_files=()
    while IFS= read -r -d '' file; do [[ -f "$file" ]] && template_files+=("$file"); done < <(git ls-files --cached --others --exclude-standard -z -- 'template/**/*.rs')
    if [[ -f .rustfmt-nightly ]]; then
        rustfmt_toolchain="$(sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' .rustfmt-nightly)"
        test -n "$rustfmt_toolchain"
        cargo +"$rustfmt_toolchain" fmt --all --check
        if ((${#template_files[@]})); then rustup run "$rustfmt_toolchain" rustfmt --check "${template_files[@]}"; fi
    else
        cargo fmt --all --check
        if ((${#template_files[@]})); then rustfmt --check "${template_files[@]}"; fi
    fi
    if [[ -f .rumdl.toml ]]; then
        markdown_files=()
        while IFS= read -r -d '' file; do
            case "${file##*/}" in AGENTS.md|development tooling.md|README.md) continue;; esac
            [[ -f "$file" ]] && markdown_files+=("$file")
        done < <(git ls-files --cached --others --exclude-standard -z -- '*.md')
        if ((${#markdown_files[@]})); then rumdl fmt --check "${markdown_files[@]}"; fi
    fi

# Run repository linters.
[group('quality')]
lint:
    cargo clippy --workspace --all-targets -- -D warnings

# Run the complete read-only static quality gate.
[group('quality')]
check: fmt-check lint
    if [[ -f sgconfig.yml ]]; then ast-grep scan; fi

# Apply Clippy fixes, then format.
[group('quality')]
fix *args:
    cargo clippy --fix --workspace --all-targets --allow-dirty {{ args }}
    just fmt

# Run tests, or use `just test coverage`; coverage defaults to quiet and forwards cargo-llvm-cov arguments.
[group('quality')]
test *args:
    @cargo run --quiet -p xtask -- test {{ args }}

# Run the Actix Web example; -r/--release selects release mode.
[group('development')]
up *args:
    cargo run --quiet -p xtask -- up {{ args }}

# Run the release stub; -f/--force skips the test preflight.
[group('release')]
ship *args:
    cargo run --quiet -p xtask -- ship {{ args }}
