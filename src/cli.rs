use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "edr", version, about = "Share folders and files, all at once.")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    #[command(about = "Create a share ID, or send files directly to a receiver")]
    Make {
        #[command(subcommand)]
        what: Option<MakeTarget>,
    },
    #[command(about = "Create a share ID and wait for a device to connect")]
    Share,
    #[command(about = "Connect to a share using its 5-digit ID")]
    Connect {
        #[arg(help = "5-digit share ID shown by edr make share")]
        id: String,
        #[arg(long, help = "Skip discovery and connect to this IP")]
        host: Option<String>,
    },
    #[command(about = "Send files and folders to a receiver, or copy them into a folder on this laptop")]
    Send {
        #[arg(required = true, help = "Files or folders to send")]
        paths: Vec<PathBuf>,
        #[arg(
            long,
            required_unless_present = "back_to_you",
            conflicts_with = "back_to_you",
            help = "Receiver address, e.g. 192.168.1.20:7878"
        )]
        to: Option<String>,
        #[arg(
            long,
            value_name = "FOLDER",
            conflicts_with = "to",
            help = "Copy into this folder on this laptop instead of sending over the network"
        )]
        back_to_you: Option<PathBuf>,
        #[arg(
            long = "move",
            requires = "back_to_you",
            help = "Delete each original after it has been copied and checked"
        )]
        move_files: bool,
    },
    #[command(about = "Wait for incoming files")]
    Receive {
        #[arg(long, default_value_t = 7878, help = "Port to listen on")]
        port: u16,
        #[arg(long, default_value = ".", help = "Folder to save received files into")]
        out: PathBuf,
    },
    #[command(about = "Update edr to the latest version")]
    Update,
}

#[derive(Subcommand)]
pub enum MakeTarget {
    #[command(about = "Create a share ID and wait for a device to connect")]
    Share,
}
