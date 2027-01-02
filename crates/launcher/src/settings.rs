//! Preferences for every instance, and the ones an instance changes.

use std::collections::BTreeMap;

use basalt_content::Channel;
use basalt_core::error::AppError;
use basalt_minecraft::process::split_command;
use serde::{Deserialize, Serialize};

use crate::sharing::Share;

/// How to run the game. `None` takes the value from the general settings, and there it means what
/// Mojang recommends.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct GameOptions {
    pub memory_mb: Option<u32>,
    pub jvm_args: Option<String>,
    pub env: Option<Vec<Variable>>,
    pub resolution: Option<Resolution>,
    pub fullscreen: Option<bool>,
    pub hooks: Option<Hooks>,
    /// Java executable. Only for an instance: in general there is one for each major version.
    pub java: Option<String>,
    /// Keeps its own settings of the game and resource packs. Only for an instance.
    pub apart: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Variable {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

/// Commands of the user. Empty ones do nothing. They never go through a shell.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Hooks {
    pub before: String,
    /// Starts Java: receives its command as arguments.
    pub wrapper: String,
    pub after: String,
}

/// What the window does while playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "snake_case")]
pub enum OnPlay {
    #[default]
    Keep,
    Minimize,
    /// Destroys the window, which frees its memory, and opens it again at the end.
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Settings {
    pub game: GameOptions,
    /// Java executable for each major version, instead of the one from Mojang.
    pub java: BTreeMap<u32, String>,
    /// Simultaneous downloads.
    pub concurrency: u32,
    pub on_play: OnPlay,
    /// Least finished versions of mods that are chosen without asking.
    pub channel: Channel,
    pub share: Share,
    /// Shows in Discord what is being played.
    pub discord: bool,
    /// Notices of the system when something ends and the window is not in front.
    pub notices: bool,
    /// Shows how long each instance was played.
    pub playtime: bool,
    /// Installs at once what only adds files. Anything else is always shown first.
    pub quick_install: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            game: GameOptions::default(),
            java: BTreeMap::new(),
            concurrency: 16,
            on_play: OnPlay::default(),
            channel: Channel::default(),
            share: Share::default(),
            discord: false,
            notices: true,
            playtime: true,
            quick_install: false,
        }
    }
}

fn invalid<T>(why: impl Into<String>) -> Result<T, AppError> {
    Err(AppError::InvalidInput(why.into()))
}

impl GameOptions {
    /// Options of an instance on top of the general ones.
    #[must_use]
    pub fn over(self, general: &Self) -> Self {
        let general = general.clone();
        Self {
            memory_mb: self.memory_mb.or(general.memory_mb),
            jvm_args: self.jvm_args.or(general.jvm_args),
            env: self.env.or(general.env),
            resolution: self.resolution.or(general.resolution),
            fullscreen: self.fullscreen.or(general.fullscreen),
            hooks: self.hooks.or(general.hooks),
            java: self.java.or(general.java),
            apart: self.apart,
        }
    }

    pub(crate) fn is_apart(&self) -> bool {
        self.apart == Some(true)
    }

    /// # Errors
    /// [`AppError::InvalidInput`] if a value could not work.
    pub fn check(&self) -> Result<(), AppError> {
        if self.memory_mb.is_some_and(|mb| mb < 256) {
            return invalid("too little memory");
        }
        if let Some(size) = self.resolution
            && !((1..=16384).contains(&size.width) && (1..=16384).contains(&size.height))
        {
            return invalid("window size");
        }
        for variable in self.env.iter().flatten() {
            if variable.name.is_empty()
                || variable.name.contains(['=', '\0'])
                || variable.value.contains('\0')
            {
                return invalid(format!("environment variable {:?}", variable.name));
            }
        }
        let hooks = self.hooks.clone().unwrap_or_default();
        let args = self.jvm_args.clone().unwrap_or_default();
        for command in [hooks.before, hooks.wrapper, hooks.after, args] {
            split_command(&command)?;
        }
        Ok(())
    }
}

impl Settings {
    /// # Errors
    /// [`AppError::InvalidInput`] if a value could not work.
    pub fn check(&self) -> Result<(), AppError> {
        if !(1..=64).contains(&self.concurrency) {
            return invalid("simultaneous downloads");
        }
        self.game.check()
    }

    /// Reads stored settings. What is missing or no longer valid takes its default.
    pub(crate) fn parse(stored: &str) -> Self {
        let Ok(serde_json::Value::Object(stored)) = serde_json::from_str(stored) else {
            return Self::default();
        };
        let mut settings = Self::default();
        for (key, value) in stored {
            let Ok(serde_json::Value::Object(mut all)) = serde_json::to_value(&settings) else {
                break;
            };
            all.insert(key, value);
            if let Ok(accepted) = serde_json::from_value(all.into()) {
                settings = accepted;
            }
        }
        settings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_instance_only_replaces_what_it_changes() {
        let general = GameOptions {
            memory_mb: Some(4096),
            fullscreen: Some(true),
            ..Default::default()
        };
        let own = GameOptions {
            fullscreen: Some(false),
            ..Default::default()
        };
        let result = own.over(&general);
        assert_eq!(result.memory_mb, Some(4096));
        assert_eq!(result.fullscreen, Some(false));
    }

    #[test]
    fn stored_settings_survive_changes_of_format() {
        let settings = Settings::parse(
            r#"{"concurrency":4,"on_play":"dance","old":1,"game":{"memory_mb":2048}}"#,
        );
        assert_eq!(settings.concurrency, 4);
        // What was shared stays when there is more to share.
        let old = Settings::parse(r#"{"share":{"options":true,"resource_packs":true}}"#);
        assert!(old.share.options && old.share.resource_packs && !old.share.servers);
        assert_eq!(settings.on_play, OnPlay::Keep);
        assert_eq!(settings.game.memory_mb, Some(2048));
        assert_eq!(Settings::parse("nonsense"), Settings::default());
    }

    #[test]
    fn rejects_values_that_cannot_work() {
        let options = |change: fn(&mut GameOptions)| {
            let mut options = GameOptions::default();
            change(&mut options);
            options.check()
        };
        assert!(options(|_| ()).is_ok());
        assert!(options(|o| o.memory_mb = Some(1)).is_err());
        assert!(options(|o| o.jvm_args = Some("\"-Dx".into())).is_err());
        let zero = |o: &mut GameOptions| {
            o.resolution = Some(Resolution {
                width: 0,
                height: 5,
            });
        };
        assert!(options(zero).is_err());
        let name = |o: &mut GameOptions| {
            o.env = Some(vec![Variable {
                name: "A=B".into(),
                value: String::new(),
            }]);
        };
        assert!(options(name).is_err());
    }
}
