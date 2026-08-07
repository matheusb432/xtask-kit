#![cfg(unix)]

mod support;

use std::path::{Path, PathBuf};

use anyhow::Result;
use support::Sandbox;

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

fn bootstrap_script() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("bootstrap.sh")
}

fn sandbox() -> Result<Sandbox> {
    let sandbox = Sandbox::new()?;
    sandbox.write_stub("curl", FAKE_RUSTUP_CURL)?;
    Ok(sandbox)
}

#[test]
fn missing_cargo_installs_rustup_without_running_cargo() -> Result<()> {
    let sandbox = sandbox()?;
    let cargo_log = sandbox.home_directory().join("cargo.log");
    let curl_log = sandbox.home_directory().join("curl.log");

    sandbox.run_script(
        &bootstrap_script(),
        &[
            ("CARGO_LOG", cargo_log.as_os_str()),
            ("CURL_LOG", curl_log.as_os_str()),
        ],
    )?;

    assert!(curl_log.exists(), "bootstrap.sh must invoke curl");
    assert!(
        sandbox.home_directory().join(".cargo/bin/cargo").is_file(),
        "the rustup stub must install Cargo"
    );
    assert!(!cargo_log.exists(), "bootstrap.sh must not invoke Cargo");
    Ok(())
}

#[test]
fn available_cargo_skips_rustup_without_running_cargo() -> Result<()> {
    let sandbox = sandbox()?;
    sandbox.write_stub("cargo", FAKE_CARGO)?;
    let cargo_log = sandbox.home_directory().join("cargo.log");
    let curl_log = sandbox.home_directory().join("curl.log");

    sandbox.run_script(
        &bootstrap_script(),
        &[
            ("CARGO_LOG", cargo_log.as_os_str()),
            ("CURL_LOG", curl_log.as_os_str()),
        ],
    )?;

    assert!(!curl_log.exists(), "bootstrap.sh must not invoke curl");
    assert!(!cargo_log.exists(), "bootstrap.sh must not invoke Cargo");
    Ok(())
}
