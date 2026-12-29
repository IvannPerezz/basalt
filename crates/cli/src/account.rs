//! Account commands.

use std::path::PathBuf;

use basalt_auth::{Account, AccountManager, AuthClient, SystemKeyStore};
use basalt_core::{error::AppError, paths::DataDirs};
use basalt_net::Client;
use clap::Subcommand;
use tokio_util::sync::CancellationToken;

#[derive(Subcommand)]
pub enum Command {
    /// Sign in with a Microsoft account and make it the active one.
    Add {
        /// Show a code to type on another device instead of opening the browser.
        #[arg(long)]
        device: bool,
    },
    /// List the accounts. The active one has an asterisk.
    List,
    /// Choose the active account.
    Use { name: String },
    /// Forget an account and its session.
    Remove { name: String },
    /// Save the face of the active account as a PNG.
    Face { file: PathBuf },
}

pub fn manager(net: &Client, dirs: &DataDirs) -> Result<AccountManager, AppError> {
    AccountManager::open(
        AuthClient::new(net.clone()),
        dirs.clone(),
        Box::new(SystemKeyStore),
    )
}

pub fn active(manager: &AccountManager) -> Result<Account, AppError> {
    manager
        .active()?
        .ok_or_else(|| AppError::NotFound("no account; run `account add` first".into()))
}

fn by_name(manager: &AccountManager, name: &str) -> Result<Account, AppError> {
    manager
        .list()?
        .into_iter()
        .find(|a| a.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| AppError::NotFound(format!("account {name}")))
}

pub async fn run(
    command: Command,
    manager: &AccountManager,
    cancel: &CancellationToken,
) -> Result<(), AppError> {
    match command {
        Command::Add { device } => {
            let auth = manager.auth();
            let tokens = if device {
                let login = auth.start_device_login(cancel).await?;
                println!(
                    "Open {} and type {}",
                    login.verification_uri, login.user_code
                );
                auth.finish_device_login(login, cancel).await?
            } else {
                let login = auth.start_browser_login().await?;
                if open::that_detached(&login.url).is_err() {
                    println!("Open this address in your browser:\n{}", login.url);
                }
                println!("Finish the sign-in in the browser...");
                auth.finish_browser_login(login, cancel).await?
            };
            println!("Microsoft accepted the sign-in. Entering Minecraft...");
            let account = manager.add(tokens, cancel).await?;
            println!("Signed in as {}", account.name);
        }
        Command::List => {
            for account in manager.list()? {
                let mark = if account.active { '*' } else { ' ' };
                println!("{mark} {} {}", account.name, account.id);
            }
        }
        Command::Use { name } => manager.set_active(by_name(manager, &name)?.id)?,
        Command::Remove { name } => manager.remove(by_name(manager, &name)?.id).await?,
        Command::Face { file } => {
            let account = manager.refresh_profile(active(manager)?.id, cancel).await?;
            tokio::fs::write(file, manager.face(&account, cancel).await).await?;
        }
    }
    Ok(())
}
