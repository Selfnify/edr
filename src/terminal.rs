use anyhow::{bail, Context, Result};
use std::io::{BufRead, IsTerminal, Write};
use std::process::{Command, Stdio};

pub struct EchoGuard {
    active: bool,
}

impl EchoGuard {
    pub fn disable() -> Self {
        let active = std::io::stdin().is_terminal() && set_echo(false);
        if active {
            tokio::spawn(async {
                if tokio::signal::ctrl_c().await.is_ok() {
                    set_echo(true);
                    std::process::exit(130);
                }
            });
        }
        Self { active }
    }
}

impl Drop for EchoGuard {
    fn drop(&mut self) {
        if self.active {
            set_echo(true);
        }
    }
}

fn set_echo(on: bool) -> bool {
    Command::new("stty")
        .arg(if on { "echo" } else { "-echo" })
        .stdin(Stdio::inherit())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn prompt(question: &str) -> Result<String> {
    print!("{question}");
    std::io::stdout().flush().context("cannot write prompt")?;
    let mut line = String::new();
    let read = std::io::stdin()
        .lock()
        .read_line(&mut line)
        .context("cannot read input")?;
    if read == 0 {
        bail!("input closed before an answer was given");
    }
    Ok(line.trim().to_string())
}
