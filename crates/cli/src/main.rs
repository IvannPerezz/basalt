//! Development binary to exercise the launcher core without the UI.

use basalt_core::identity;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the app identity used across the project.
    Identity,
}

fn main() {
    match Cli::parse().command {
        Command::Identity => {
            println!("name:       {}", identity::NAME);
            println!("version:    {}", identity::VERSION);
            println!("identifier: {}", identity::IDENTIFIER);
            println!("deep link:  {}://", identity::DEEP_LINK_SCHEME);
            println!("user agent: {}", identity::user_agent());
        }
    }
}
