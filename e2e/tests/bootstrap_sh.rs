//! Hermetic bare-box simulations of the generated `bootstrap.sh`: no network, no Docker.
//! A PATH-allowlist sandbox decides whether `cargo` exists; a stub `curl` plays rustup.
#![cfg(unix)]

use anyhow::Result;
use xtask_kit_e2e::{generate, sandbox::Sandbox};

/// Fake `cargo` that records its argv and succeeds — the hand-off observer.
const FAKE_CARGO: &str = "#!/bin/sh\necho \"$*\" >>\"$ARGV_LOG\"\nexit 0\n";

/// Fake `curl` playing the rustup installer feed: records it ran, then emits an install script
/// (piped into `sh` by bootstrap.sh) that installs [`FAKE_CARGO`] into `$HOME/.cargo/bin` and
/// writes the `$HOME/.cargo/env` PATH shim — the same contract as the real rustup.
const FAKE_RUSTUP_CURL: &str = r#"#!/bin/sh
echo called >>"$CURL_LOG"
cat <<'OUTER'
mkdir -p "$HOME/.cargo/bin"
cat >"$HOME/.cargo/bin/cargo" <<'CARGO'
#!/bin/sh
echo "$*" >>"$ARGV_LOG"
exit 0
CARGO
chmod +x "$HOME/.cargo/bin/cargo"
cat >"$HOME/.cargo/env" <<'ENV'
export PATH="$HOME/.cargo/bin:$PATH"
ENV
OUTER
"#;

/// The exact hand-off bootstrap.sh must exec once the toolchain exists.
const HANDOFF_ARGV: &str = "run --quiet -p xtask -- bootstrap";

struct BareBox {
    sandbox: Sandbox,
    script: std::path::PathBuf,
    _tmp: tempfile::TempDir,
}

fn bare_box() -> Result<BareBox> {
    let tmp = tempfile::tempdir()?;
    let crate_dir = generate::generate(tmp.path(), "xtask")?;
    let sandbox = Sandbox::new()?;
    sandbox.write_stub("curl", FAKE_RUSTUP_CURL)?;
    Ok(BareBox {
        sandbox,
        script: crate_dir.join("bootstrap.sh"),
        _tmp: tmp,
    })
}

#[test]
fn bare_box_installs_toolchain_then_hands_off() -> Result<()> {
    let bare = bare_box()?;
    let argv_log = bare.sandbox.home().join("argv.log");
    let curl_log = bare.sandbox.home().join("curl.log");

    bare.sandbox
        .run_script(
            &bare.script,
            &[
                ("ARGV_LOG", argv_log.to_str().unwrap()),
                ("CURL_LOG", curl_log.to_str().unwrap()),
            ],
        )?
        .expect_success()?;

    assert!(
        curl_log.exists(),
        "the bare box must fetch the rustup installer"
    );
    let argv = std::fs::read_to_string(&argv_log)?;
    assert_eq!(argv.trim(), HANDOFF_ARGV);
    Ok(())
}

#[test]
fn present_toolchain_skips_install_and_hands_off() -> Result<()> {
    let bare = bare_box()?;
    bare.sandbox.write_stub("cargo", FAKE_CARGO)?;
    let argv_log = bare.sandbox.home().join("argv.log");
    let curl_log = bare.sandbox.home().join("curl.log");

    bare.sandbox
        .run_script(
            &bare.script,
            &[
                ("ARGV_LOG", argv_log.to_str().unwrap()),
                ("CURL_LOG", curl_log.to_str().unwrap()),
            ],
        )?
        .expect_success()?;

    assert!(
        !curl_log.exists(),
        "curl must never run when cargo already exists"
    );
    let argv = std::fs::read_to_string(&argv_log)?;
    assert_eq!(argv.trim(), HANDOFF_ARGV);
    Ok(())
}
