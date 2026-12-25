use std::{env, path::Path, process::Command};

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
}

fn track_git_path(name: &str) {
    if let Some(path) = git(&["rev-parse", "--git-path", name]) {
        if Path::new(&path).exists() {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(wayland_platform)");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let version = env::var("CARGO_PKG_VERSION").expect("Cargo package version");

    // Only inspect this repository, not a parent repository containing a
    // source archive. Git is optional when building packaged sources.
    let pr = if git(&["rev-parse", "--show-prefix"]).as_deref() == Some("") {
        // Re-run even if a merge changes only documentation or metadata.
        track_git_path("HEAD");
        track_git_path("packed-refs");
        if let Some(branch) = git(&["symbolic-ref", "--quiet", "HEAD"]) {
            track_git_path(&branch);
        }
        git(&["log", "--first-parent", "--format=%s"]).and_then(|subjects| {
            subjects.lines().find_map(|subject| {
                let (_, suffix) = subject.rsplit_once(" (#")?;
                let number = suffix.strip_suffix(')')?;
                (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| number.to_owned())
            })
        })
    } else {
        None
    };

    let display = match pr {
        Some(number) => format!("{version}-{number}"),
        None => version,
    };
    println!("cargo:rustc-env=APP_DISPLAY_VERSION={display}");
}
