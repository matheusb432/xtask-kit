//! Arg-surface tests: build the binary and assert the verb surface clap derives. Add a case
//! per real verb, and assert the *message* on rejections (`contains("invalid value")`,
//! `contains("cannot be used with")`), not a bare exit-2 (exit 2 also fires on an unknown
//! subcommand).

use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn help_lists_the_verb_surface() {
    Command::cargo_bin("{{project-name}}")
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
    Command::cargo_bin("{{project-name}}")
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
    Command::cargo_bin("{{project-name}}")
        .unwrap()
        .args(["fmt-check", "--help"])
        .assert()
        .success();
}

#[test]
fn fix_documents_forwarded_args() {
    Command::cargo_bin("{{project-name}}")
        .unwrap()
        .args(["fix", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("clippy"));
}

#[test]
fn bootstrap_is_a_known_verb() {
    Command::cargo_bin("{{project-name}}")
        .unwrap()
        .args(["bootstrap", "--help"])
        .assert()
        .success();
}

#[test]
fn test_exposes_its_flags() {
    Command::cargo_bin("{{project-name}}")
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
    Command::cargo_bin("{{project-name}}")
        .unwrap()
        .args(["test", "--scope", "bogus"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("invalid value"));
}

#[test]
fn test_e2e_and_all_are_mutually_exclusive() {
    Command::cargo_bin("{{project-name}}")
        .unwrap()
        .args(["test", "--e2e", "--all"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("cannot be used with"));
}

#[test]
fn ship_documents_the_force_flag() {
    Command::cargo_bin("{{project-name}}")
        .unwrap()
        .args(["ship", "--help"])
        .assert()
        .success()
        .stdout(predicates::str::contains("--force"));
}

#[test]
fn unknown_verb_is_rejected() {
    Command::cargo_bin("{{project-name}}")
        .unwrap()
        .arg("definitely-not-a-verb")
        .assert()
        .failure()
        .stderr(
            predicates::str::contains("unrecognized subcommand")
                .or(predicates::str::contains("unexpected argument")),
        );
}
