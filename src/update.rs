use anyhow::{bail, Result};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const REPO_URL: &str = "https://github.com/Selfnify/Edr";
const CARGO_TOML_URL: &str = "https://raw.githubusercontent.com/Selfnify/Edr/main/Cargo.toml";
const INSTALL_COMMAND: &str =
    "curl -fsSL https://raw.githubusercontent.com/Selfnify/Edr/main/install.sh | sh";
const CHECK_INTERVAL: u64 = 60 * 60 * 24;
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const GRAY: &str = "\x1b[90m";
const RESET: &str = "\x1b[0m";

pub fn notify_if_outdated() {
    let latest = read_cache().or_else(|| {
        let fetched = fetch_latest()?;
        write_cache(&fetched);
        Some(fetched)
    });
    if let Some(latest) = latest {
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

    let status = Command::new("cargo")
        .args(["install", "--git", REPO_URL, "--locked", "--force"])
        .status()?;
    if !status.success() {
        bail!("update failed. Try again, or reinstall with:\n  {INSTALL_COMMAND}");
    }

    if let Some(latest) = latest {
        write_cache(&latest);
    }
    println!("edr is now up to date.");
    Ok(())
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

fn cache_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(
        PathBuf::from(home)
            .join(".cache")
            .join("edr")
            .join("latest-version"),
    )
}

fn read_cache() -> Option<String> {
    let text = fs::read_to_string(cache_path()?).ok()?;
    let mut parts = text.split_whitespace();
    let stamp: u64 = parts.next()?.parse().ok()?;
    let version = parts.next()?.to_string();
    if now_secs().saturating_sub(stamp) < CHECK_INTERVAL {
        Some(version)
    } else {
        None
    }
}

fn write_cache(version: &str) {
    if let Some(path) = cache_path() {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(path, format!("{} {}", now_secs(), version));
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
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
