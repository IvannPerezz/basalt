//! New versions of the app. They come from the releases of the repository, signed with our key.

use std::sync::{Mutex, PoisonError};

use basalt_core::{
    error::{AppError, IpcError},
    identity,
};
use basalt_launcher::Activity;
use serde::Serialize;
use tauri::{AppHandle, Url};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use crate::commands::Core;

/// The version that was found, until it is installed.
#[derive(Default)]
pub struct Found(Mutex<Option<Update>>);

#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct AppUpdate {
    version: String,
    notes: Option<String>,
}

/// Without a key nothing could be verified, so updates do not exist.
pub fn has_updates() -> bool {
    !identity::UPDATER_KEY.is_empty()
}

fn failed(error: &Error) -> AppError {
    match error {
        Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_) => {
            AppError::InvalidData(format!("signature of the update: {error}"))
        }
        _ => AppError::Network {
            message: error.to_string(),
            retryable: true,
        },
    }
}

pub async fn find(app: &AppHandle, found: &Found) -> Result<Option<AppUpdate>, IpcError> {
    if !has_updates() {
        return Ok(None);
    }
    let address = format!(
        "{}/releases/latest/download/latest.json",
        identity::REPOSITORY
    );
    let address = Url::parse(&address).map_err(|e| AppError::Internal(e.to_string()))?;
    let update = app
        .updater_builder()
        .pubkey(identity::UPDATER_KEY)
        .endpoints(vec![address])
        .and_then(|builder| builder.header("User-Agent", identity::user_agent()))
        .and_then(tauri_plugin_updater::UpdaterBuilder::build)
        .map_err(|error| failed(&error))?
        .check()
        .await;
    let update = match update {
        // There is no release yet, or it is not for this system.
        Err(Error::ReleaseNotFound | Error::TargetNotFound(_) | Error::TargetsNotFound(_)) => None,
        other => other.map_err(|error| failed(&error))?,
    };
    let view = update.as_ref().map(|update| AppUpdate {
        version: update.version.clone(),
        notes: update.body.clone(),
    });
    *found.0.lock().unwrap_or_else(PoisonError::into_inner) = update;
    Ok(view)
}

/// Installs the version that was found and opens it. Games that are open go on.
pub async fn install(app: &AppHandle, core: &Core, found: &Found) -> Result<(), IpcError> {
    let update = found
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let update = update.ok_or_else(|| AppError::NotFound("no new version".into()))?;
    let file = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|error| failed(&error))?;
    // Asked at the end: something could start during the download.
    if let Ok(launcher) = &core.0 {
        let working = |activity: &Activity| !matches!(activity, Activity::Running { .. });
        if let Some(busy) = launcher
            .instances()?
            .into_iter()
            .find(|instance| instance.activity.as_ref().is_some_and(working))
        {
            return Err(AppError::Busy(busy.name).into());
        }
    }
    // On Windows this closes the app.
    update.install(file).map_err(|error| failed(&error))?;
    app.restart();
}
