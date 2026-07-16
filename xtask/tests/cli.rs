//! Arg-surface tests: build the binary and assert the verb surface clap derives. Add a case
//! per real verb, and assert the *message* on rejections (`contains("invalid value")`,
//! `contains("cannot be used with")`), not a bare exit-2 (exit 2 also fires on an unknown
//! subcommand).

#[cfg(unix)]
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use assert_cmd::Command;
use predicates::prelude::*;

#[cfg(unix)]
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask crate sits one level under the repo root")
        .to_path_buf()
}

#[cfg(unix)]
fn write_stub(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
fn recorded_commands(args: &[&str]) -> String {
    let temp = tempfile::tempdir().unwrap();
    let bin = temp.path().join("bin");
    fs::create_dir(&bin).unwrap();

    write_stub(
        &bin.join("cargo"),
        "#!/bin/sh\nprintf 'cargo %s\\n' \"$*\" >>\"$COMMAND_LOG\"\n",
    );
    write_stub(
        &bin.join("git"),
        r#"#!/bin/sh
printf 'git %s\n' "$*" >>"$COMMAND_LOG"
for arg do
    if [ "$arg" = 'template/**/*.rs' ]; then
        printf 'template/src/main.rs\000'
    fi
done
"#,
    );
    write_stub(
        &bin.join("rustup"),
        "#!/bin/sh\nprintf 'rustup %s\\n' \"$*\" >>\"$COMMAND_LOG\"\n",
    );

    let command_log = temp.path().join("commands.log");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    Command::cargo_bin("xtask")
        .unwrap()
        .current_dir(repo_root())
        .env("COMMAND_LOG", &command_log)
        .env("PATH", path)
        .args(args)
        .assert()
        .success();

    fs::read_to_string(command_log).unwrap_or_default()
}

#[test]
fn help_lists_the_verb_surface() {
    Command::cargo_bin("xtask")
        .unwrap()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicates::str::contains("fmt"))
        .stdout(predicates::str::contains("fmt-check"))
        .stdout(predicates::str::contains("fix"))
        .stdout(predicates::str::contains("bootstrap"))
        .stdout(predicates::str::contains("test"))
        .stdout(predicates::str::contains("up"))
        .stdout(predicates::str::contains("ship"));
}

#[test]
fn forced_color_help_uses_cargo_palette() {
    Command::cargo_bin("xtask")
        .unwrap()
        .arg("--help")
        .env_remove("NO_COLOR")
        .env("CLICOLOR_FORCE", "1")
        .assert()
        .success()
        .stdout(predicates::str::contains("\u{1b}["))
        .stdout(predicates::str::contains("36m"));
}

#[test]
fn fmt_check_is_a_known_verb() {
    Command::cargo_bin("xtask")
        .unwrap()
        .args(["fmt-check", "--help"])
        .assert()
        .success();
}

#[test]
fn fix_documents_forwarded_args() {
    Command::cargo_bin("xtask")
        .unwrap()
        .args(["fix", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("clippy"));
}

#[test]
fn bootstrap_is_a_known_verb() {
    Command::cargo_bin("xtask")
        .unwrap()
        .args(["bootstrap", "--help"])
        .assert()
        .success();
}

#[test]
fn test_exposes_its_flags() {
    Command::cargo_bin("xtask")
        .unwrap()
        .args(["test", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("--verbose"))
        .stdout(predicates::str::contains("--scope"))
        .stdout(predicates::str::contains("unit, e2e, all"))
        .stdout(predicates::str::contains("--e2e"))
        .stdout(predicates::str::contains("--all"));
}

#[test]
fn test_rejects_an_unknown_scope() {
    Command::cargo_bin("xtask")
        .unwrap()
        .args(["test", "--scope", "bogus"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("invalid value"));
}

#[test]
fn test_e2e_and_all_are_mutually_exclusive() {
    Command::cargo_bin("xtask")
        .unwrap()
        .args(["test", "--e2e", "--all"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("cannot be used with"));
}

#[test]
fn ship_documents_the_force_flag() {
    Command::cargo_bin("xtask")
        .unwrap()
        .args(["ship", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("--force"));
}

#[test]
fn unknown_verb_is_rejected() {
    Command::cargo_bin("xtask")
        .unwrap()
        .arg("definitely-not-a-verb")
        .assert()
        .failure()
        .stderr(
            predicates::str::contains("unrecognized subcommand")
                .or(predicates::str::contains("unexpected argument")),
        );
}

#[cfg(unix)]
#[test]
fn test_defaults_to_the_quiet_full_workspace() {
    let commands = recorded_commands(&["test"]);
    assert_eq!(commands, "cargo test --quiet --workspace\n");
}

#[cfg(unix)]
#[test]
fn test_unit_selects_workspace_library_and_binary_targets() {
    let commands = recorded_commands(&["test", "--scope", "unit"]);
    assert_eq!(commands, "cargo test --quiet --workspace --lib --bins\n");
}

#[cfg(unix)]
#[test]
fn test_e2e_verbose_selects_the_harness_and_streams_output() {
    let commands = recorded_commands(&["test", "--e2e", "--verbose"]);
    assert_eq!(
        commands,
        "cargo test -p xtask-kit-e2e --tests -- --nocapture\n"
    );
}

#[cfg(unix)]
#[test]
fn fmt_check_covers_template_rust_protected_docs_and_denied_warnings() {
    let commands = recorded_commands(&["fmt-check"]);
    assert!(
        commands
            .contains("git ls-files --cached --others --exclude-standard -z -- template/**/*.rs"),
        "missing template source discovery:\n{commands}"
    );
    assert!(
        commands.contains(
            "git ls-files --cached --others --exclude-standard -z -- *.md :!AGENTS.md :!README.md"
        ),
        "missing protected-doc exclusions:\n{commands}"
    );
    assert!(
        commands.contains("rustup run nightly-2026-06-23 rustfmt --check template/src/main.rs"),
        "missing template rustfmt check:\n{commands}"
    );
    assert!(
        commands.contains("cargo clippy --workspace --all-targets -- -D warnings"),
        "missing denied-warning Clippy gate:\n{commands}"
    );
}
