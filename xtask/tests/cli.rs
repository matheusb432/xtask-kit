#![cfg(test)]

//! CLI contract tests.

use assert_cmd::Command;

#[test]
fn forced_color_help_uses_cargo_palette() {
    Command::cargo_bin(env!("CARGO_PKG_NAME"))
        .unwrap()
        .arg("--help")
        .env_remove("NO_COLOR")
        .env("CLICOLOR_FORCE", "1")
        .assert()
        .success()
        .stdout(predicates::str::contains("\u{1b}["))
        .stdout(predicates::str::contains("36m"));
}
