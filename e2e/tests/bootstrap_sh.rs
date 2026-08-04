#![cfg(test)]

//! Offline `bootstrap.sh` tests.
#![cfg(unix)]

use anyhow::Result;
use xtask_kit_e2e::{generate, sandbox::Sandbox};

const FAKE_CARGO: &str = "#!/bin/sh\necho called >>\"$CARGO_LOG\"\nexit 9\n";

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
    _temporary_directory: tempfile::TempDir,
}

fn bare_box() -> Result<BareBox> {
    let temporary_directory = tempfile::tempdir()?;
    let crate_directory = generate::generate(temporary_directory.path(), "xtask")?;
    let sandbox = Sandbox::new()?;
    sandbox.write_stub("curl", FAKE_RUSTUP_CURL)?;
    Ok(BareBox {
        sandbox,
        script: crate_directory.join("bootstrap.sh"),
        _temporary_directory: temporary_directory,
    })
}

#[test]
fn bare_box_installs_toolchain_without_invoking_cargo() -> Result<()> {
    let bare = bare_box()?;
    let cargo_log = bare.sandbox.home_directory().join("cargo.log");
    let curl_log = bare.sandbox.home_directory().join("curl.log");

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
        bare.sandbox
            .home_directory()
            .join(".cargo/bin/cargo")
            .is_file(),
        "the rustup stub must install Cargo"
    );
    assert!(!cargo_log.exists(), "bootstrap.sh must not invoke Cargo");
    Ok(())
}

#[test]
fn present_toolchain_skips_install_without_invoking_cargo() -> Result<()> {
    let bare = bare_box()?;
    bare.sandbox.write_stub("cargo", FAKE_CARGO)?;
    let cargo_log = bare.sandbox.home_directory().join("cargo.log");
    let curl_log = bare.sandbox.home_directory().join("curl.log");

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
