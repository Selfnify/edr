use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub fn ensure_open() {
    let Some(marker) = marker_path() else {
        return;
    };
    if marker.exists() {
        return;
    }
    let opened = if cfg!(windows) {
        open_windows()
    } else {
        open_unix()
    };
    if opened {
        if let Some(dir) = marker.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(&marker, "ok");
    } else {
        eprintln!("warning: could not open the firewall for edr");
        eprintln!("tip: {}", manual_tip());
    }
}

fn manual_tip() -> &'static str {
    if cfg!(windows) {
        "allow edr through Windows Firewall, or open TCP 7878 and 7880 and UDP 7879."
    } else {
        "run: sudo ufw allow 7878/tcp && sudo ufw allow 7879/udp && sudo ufw allow 7880/tcp"
    }
}

fn open_unix() -> bool {
    let ufw_installed = Command::new("ufw")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ufw_installed {
        return true;
    }
    ["7878/tcp", "7879/udp", "7880/tcp"].iter().all(|rule| {
        Command::new("sudo")
            .args(["ufw", "allow", rule])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    })
}

fn open_windows() -> bool {
    let rules = "netsh advfirewall firewall add rule name=edr-control dir=in action=allow protocol=TCP localport=7878 & netsh advfirewall firewall add rule name=edr-discovery dir=in action=allow protocol=UDP localport=7879 & netsh advfirewall firewall add rule name=edr-data dir=in action=allow protocol=TCP localport=7880";
    let script = format!(
        "$p = Start-Process cmd -ArgumentList '/c {rules}' -Verb RunAs -Wait -PassThru; exit $p.ExitCode"
    );
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn marker_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".cache").join("edr").join("firewall-ok"))
}
