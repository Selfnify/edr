mod cli;
mod firewall;
mod local;
mod meter;
mod protocol;
mod receiver;
mod sender;
mod session;
mod terminal;
mod tips;
mod ui;
mod update;

use anyhow::{bail, Result};
use clap::Parser;

#[tokio::main]
async fn main() {
    update::remove_old_exe();
    let args = cli::Cli::parse();
    if !matches!(args.command, cli::Command::Update) {
        update::notify_if_outdated();
    }
    if let Err(e) = run(args.command).await {
        let message = format!("{e:#}");
        eprintln!("Error: {message}");
        if let Some(tip) = tips::for_message(&message) {
            eprintln!("tip: {tip}");
        }
        std::process::exit(1);
    }
}

async fn run(command: cli::Command) -> Result<()> {
    match command {
        cli::Command::Make { what: None | Some(cli::MakeTarget::Share) } | cli::Command::Share => {
            session::make_share().await
        }
        cli::Command::Connect { id, host } => session::connect(id, host).await,
        cli::Command::Send {
            paths,
            to,
            back_to_you,
            move_files,
        } => {
            if move_files && back_to_you.is_none() {
                bail!("--move needs --back-to-you <folder>");
            }
            match (to, back_to_you) {
                (Some(addr), None) => sender::send(paths, addr).await,
                (None, Some(folder)) => local::copy_back(paths, folder, move_files).await,
                _ => bail!("use either --to <address> or --back-to-you <folder>"),
            }
        }
        cli::Command::Receive { port, out } => receiver::receive(port, out).await,
        cli::Command::Update => update::run_update(),
    }
}
