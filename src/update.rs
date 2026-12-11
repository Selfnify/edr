use anyhow::{bail, Result};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const REPO_URL: &str = "https://github.com/Selfnify/edr";
const CARGO_TOML_URL: &str = "https://raw.githubusercontent.com/Selfnify/edr/main/Cargo.toml";
const INSTALL_COMMAND: &str =
    "curl -fsSL https://raw.githubusercontent.com/Selfnify/edr/main/install.sh | sh";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const GRAY: &str = "\x1b[90m";
const RESET: &str = "\x1b[0m";

pub fn notify_if_outdated() {
    if let Some(latest) = fetch_latest() {
        if is_newer(&latest, CURRENT) {
            eprintln!(
                "{GRAY}Update available: edr {latest} is out (you have {CURRENT}). Run `edr update` to get it.{RESET}"
            );
        }
    }
}

pub fn run_update() -> Result<()> {
    let latest = fetch_latest();
    match &latest {
        Some(latest) if !is_newer(latest, CURRENT) => {
            println!("edr is already up to date ({CURRENT}).");
            return Ok(());
        }
        Some(latest) => println!("Updating edr {CURRENT} -> {latest}..."),
        None => println!("Updating edr..."),
    }

    if !cargo_available() {
        bail!("cargo was not found. Reinstall edr with:\n  {INSTALL_COMMAND}");
    }

    let parked = park_running_exe();
    let result = Command::new("cargo")
        .args(["install", "--git", REPO_URL, "--locked", "--force"])
        .status();
    let succeeded = matches!(&result, Ok(status) if status.success());
    if !succeeded {
        if let Some((exe, old)) = &parked {
            let _ = fs::rename(old, exe);
        }
        bail!("update failed. Try again, or reinstall with:\n  {INSTALL_COMMAND}");
    }

    println!("edr is now up to date.");
    Ok(())
}

pub fn remove_old_exe() {
    #[cfg(windows)]
    if let Ok(exe) = std::env::current_exe() {
        let _ = fs::remove_file(exe.with_extension("exe.old"));
    }
}

#[cfg(windows)]
fn park_running_exe() -> Option<(PathBuf, PathBuf)> {
    let exe = std::env::current_exe().ok()?;
    let old = exe.with_extension("exe.old");
    let _ = fs::remove_file(&old);
    fs::rename(&exe, &old).ok()?;
    Some((exe, old))
}

#[cfg(not(windows))]
fn park_running_exe() -> Option<(PathBuf, PathBuf)> {
    None
}

fn cargo_available() -> bool {
    Command::new("cargo")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn fetch_latest() -> Option<String> {
    let output = Command::new("curl")
        .args(["-fsSL", "--max-time", "3", CARGO_TOML_URL])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let body = String::from_utf8(output.stdout).ok()?;
    body.lines()
        .find_map(|line| line.trim().strip_prefix("version = \"")?.strip_suffix('"'))
        .map(str::to_string)
}

fn is_newer(a: &str, b: &str) -> bool {
    match (parse_version(a), parse_version(b)) {
        (Some(x), Some(y)) => x > y,
        _ => false,
    }
}

fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let mut parts = v.trim().split('.').map(|p| p.parse::<u64>().ok());
    let major = parts.next()??;
    let minor = parts.next()??;
    let patch = parts.next()??;
    Some((major, minor, patch))
}
