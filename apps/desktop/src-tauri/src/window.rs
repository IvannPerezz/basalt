//! The main window, and what it does while a game is open.

use std::{
    collections::HashSet,
    sync::{Mutex, PoisonError},
};

use basalt_core::identity;
use basalt_launcher::OnPlay;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::commands::Core;

const MAIN: &str = "main";

#[derive(Default)]
struct State {
    /// Set once the games of the last time were found. Those never hide the window.
    ready: bool,
    games: HashSet<String>,
    /// What was done to the window when the first game opened.
    done: Option<OnPlay>,
}

/// Games that are open, to know when the window can come back.
#[derive(Default)]
pub struct Playing(Mutex<State>);

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::default())
        .title(identity::NAME)
        .inner_size(1280.0, 800.0)
        .min_inner_size(900.0, 600.0);
    // macOS keeps its own buttons over the page. Elsewhere the page draws them.
    #[cfg(target_os = "macos")]
    let window = window
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);
    #[cfg(not(target_os = "macos"))]
    let window = window.decorations(false);
    window.build()?;
    Ok(())
}

/// Brings the window to the front, or opens it again.
pub fn show(app: &AppHandle) {
    with(app, |state| state.done = None);
    let result = match app.get_webview_window(MAIN) {
        Some(window) => window.unminimize().and_then(|()| window.set_focus()),
        None => create(app),
    };
    if let Err(error) = result {
        tracing::error!(%error, "the window could not be shown");
    }
}

fn with<T>(app: &AppHandle, change: impl FnOnce(&mut State) -> T) -> Option<T> {
    let playing = app.try_state::<Playing>()?;
    let mut state = playing.0.lock().unwrap_or_else(PoisonError::into_inner);
    Some(change(&mut state))
}

/// From now on a game that opens can hide the window.
pub fn ready(app: &AppHandle) {
    with(app, |state| state.ready = true);
}

/// Whether there is no window because the user wanted it closed while playing.
pub fn hidden_by_game(app: &AppHandle) -> bool {
    with(app, |state| {
        state.done == Some(OnPlay::Close) && !state.games.is_empty()
    })
    .unwrap_or(false)
}

/// Hides the window when the first game opens and brings it back when the last one closes.
pub fn follow_game(app: &AppHandle, id: &str, running: bool) {
    let change = with(app, |state| {
        let before = state.games.len();
        if running {
            state.games.insert(id.into());
        } else {
            state.games.remove(id);
        }
        (before, state.games.len(), state.ready)
    });
    match change {
        Some((0, 1, true)) => {
            let core = app.try_state::<Core>();
            let settings = core.and_then(|core| core.0.as_ref().ok()?.settings().ok());
            let wanted = settings.map(|s| s.on_play).unwrap_or_default();
            // A window that is already minimized is not ours to bring back.
            let window = app
                .get_webview_window(MAIN)
                .filter(|w| !w.is_minimized().unwrap_or(false));
            if let Some(window) = window
                && wanted != OnPlay::Keep
            {
                with(app, |state| state.done = Some(wanted));
                let result = if wanted == OnPlay::Close {
                    window.destroy()
                } else {
                    window.minimize()
                };
                if let Err(error) = result {
                    tracing::warn!(%error, "the window stays open");
                }
            }
        }
        Some((1, 0, _)) if with(app, |state| state.done.take()).flatten().is_some() => show(app),
        _ => {}
    }
}
