//! Hermetic bare-box simulations of the generated `bootstrap.sh`: no network, no Docker.
//! A PATH-allowlist sandbox decides whether `cargo` exists; a stub `curl` plays rustup.
#![cfg(unix)]

use anyhow::Result;
use xtask_kit_e2e::{generate, sandbox::Sandbox};

/// Fake `cargo` that records an unexpected invocation and fails.
const FAKE_CARGO: &str = "#!/bin/sh\necho called >>\"$CARGO_LOG\"\nexit 9\n";

/// Fake `curl` playing the rustup installer feed: records it ran, then emits an install script
/// (piped into `sh` by bootstrap.sh) that installs [`FAKE_CARGO`] into `$HOME/.cargo/bin` and
/// writes the `$HOME/.cargo/env` PATH shim — the same contract as the real rustup.
const FAKE_RUSTUP_CURL: &str = r#"#!/bin/sh
echo called >>"$CURL_LOG"
cat <<'OUTER'
mkdir -p "$HOME/.cargo/bin"
cat >"$HOME/.cargo/bin/cargo" <<'CARGO'
#!/bin/sh
echo called >>"$CARGO_LOG"
exit 9
CARGO
chmod +x "$HOME/.cargo/bin/cargo"
cat >"$HOME/.cargo/env" <<'ENV'
export PATH="$HOME/.cargo/bin:$PATH"
ENV
OUTER
"#;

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
fn bare_box_installs_toolchain_without_invoking_cargo() -> Result<()> {
    let bare = bare_box()?;
    let cargo_log = bare.sandbox.home().join("cargo.log");
    let curl_log = bare.sandbox.home().join("curl.log");

    bare.sandbox
        .run_script(
            &bare.script,
            &[
                ("CARGO_LOG", cargo_log.to_str().unwrap()),
                ("CURL_LOG", curl_log.to_str().unwrap()),
            ],
        )?
        .expect_success()?;

    assert!(
        curl_log.exists(),
        "the bare box must fetch the rustup installer"
    );
    assert!(
        bare.sandbox.home().join(".cargo/bin/cargo").is_file(),
        "the rustup stub must install Cargo"
    );
    assert!(!cargo_log.exists(), "bootstrap.sh must not invoke Cargo");
    Ok(())
}

#[test]
fn present_toolchain_skips_install_without_invoking_cargo() -> Result<()> {
    let bare = bare_box()?;
    bare.sandbox.write_stub("cargo", FAKE_CARGO)?;
    let cargo_log = bare.sandbox.home().join("cargo.log");
    let curl_log = bare.sandbox.home().join("curl.log");

    bare.sandbox
        .run_script(
            &bare.script,
            &[
                ("CARGO_LOG", cargo_log.to_str().unwrap()),
                ("CURL_LOG", curl_log.to_str().unwrap()),
            ],
        )?
        .expect_success()?;

    assert!(
        !curl_log.exists(),
        "curl must never run when cargo already exists"
    );
    assert!(!cargo_log.exists(), "bootstrap.sh must not invoke Cargo");
    Ok(())
}
