//! User-initiated updates for source installations.

use std::path::{Path, PathBuf};
use tokio::process::Command;

const SOURCE_CHECKOUT: &str = env!("CARGO_MANIFEST_DIR");

pub async fn install_update(tag: String) -> Result<String, String> {
    normalize_release_version(&tag)?;
    if let Some(source) = source_checkout() {
        return install_source_update(&source).await;
    }
    Err("Source checkout not found. Clone the project repository and run make install.".into())
}

fn normalize_release_version(tag: &str) -> Result<&str, String> {
    let version = tag.trim().trim_start_matches(['v', 'V']);
    let components: Vec<&str> = version.split('.').collect();
    if components.len() != 3
        || components.iter().any(|part| {
            part.is_empty() || !part.chars().all(|character| character.is_ascii_digit())
        })
    {
        return Err("The release tag has an unexpected format".into());
    }
    Ok(version)
}

fn source_checkout() -> Option<PathBuf> {
    let path = PathBuf::from(SOURCE_CHECKOUT);
    (path.join("Makefile").is_file() && path.join(".git").exists()).then_some(path)
}

async fn install_source_update(source: &Path) -> Result<String, String> {
    let status = Command::new("make")
        .arg("install")
        .arg("UPDATE=1")
        .arg("SUDO=sudo -n")
        .current_dir(source)
        .status()
        .await
        .map_err(|error| format!("Could not start the source installer: {error}"))?;
    if !status.success() {
        return Err(format!("The source installer exited with status {status}. Run make install in a terminal to authorize system-wide installation."));
    }
    Ok("The latest source version was built and installed. The COSMIC panel is reloading.".into())
}

