//! Public skins of other players. It needs no account.

use basalt_core::{error::AppError, paths::DataDirs};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, de::DeserializeOwned};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{AuthClient, SkinVariant, Texture, read_skin};

#[derive(Deserialize)]
struct Named {
    id: Uuid,
    name: String,
}

#[derive(Deserialize)]
struct Profile {
    #[serde(default)]
    properties: Vec<Property>,
}

#[derive(Deserialize)]
struct Property {
    name: String,
    value: String,
}

#[derive(Deserialize)]
struct Textures {
    textures: Worn,
}

#[derive(Deserialize)]
struct Worn {
    #[serde(rename = "SKIN")]
    skin: Option<Skin>,
}

#[derive(Deserialize)]
struct Skin {
    url: String,
    metadata: Option<Model>,
}

#[derive(Deserialize)]
struct Model {
    model: Option<String>,
}

impl AuthClient {
    /// The name of a player, as they write it, and the skin that they wear.
    ///
    /// # Errors
    /// [`AppError::NotFound`] if nobody has that name or they have no skin; network errors.
    pub async fn player_skin(
        &self,
        name: &str,
        dirs: &DataDirs,
        cancel: &CancellationToken,
    ) -> Result<(String, Texture), AppError> {
        let name = name.trim();
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '_';
        if name.is_empty() || name.len() > 25 || !name.chars().all(plain) {
            return Err(AppError::InvalidInput("name of the player".into()));
        }
        let nobody = || AppError::NotFound(format!("player {name}"));
        let url = format!("{}/users/profiles/minecraft/{name}", self.endpoints.names);
        let player: Named = self.ask(&url, cancel).await?.ok_or_else(nobody)?;
        let id = player.id.simple();
        let url = format!("{}/session/minecraft/profile/{id}", self.endpoints.sessions);
        let profile: Profile = self.ask(&url, cancel).await?.ok_or_else(nobody)?;
        let skin = profile
            .properties
            .iter()
            .find(|property| property.name == "textures")
            .map(|property| {
                let text = STANDARD.decode(&property.value).ok();
                let textures = text.and_then(|t| serde_json::from_slice::<Textures>(&t).ok());
                textures.ok_or_else(|| AppError::InvalidData("skin of a player".into()))
            })
            .transpose()?
            .and_then(|textures| textures.textures.skin)
            .ok_or_else(nobody)?;
        let mut texture = read_skin(&self.skin_texture(&skin.url, dirs, cancel).await?)?;
        let model = skin.metadata.and_then(|meta| meta.model);
        // Here it is known, not guessed.
        texture.variant = if model.as_deref() == Some("slim") {
            SkinVariant::Slim
        } else {
            SkinVariant::Classic
        };
        Ok((player.name, texture))
    }

    async fn ask<T: DeserializeOwned>(
        &self,
        url: &str,
        cancel: &CancellationToken,
    ) -> Result<Option<T>, AppError> {
        let reply = self.net.call(cancel, |http| http.get(url)).await?;
        match reply.status {
            200 => serde_json::from_slice(&reply.body)
                .map(Some)
                .map_err(|_| AppError::InvalidData("answer about a player".into())),
            204 | 400 | 404 => Ok(None),
            status => Err(AppError::Network {
                message: format!("HTTP {status}"),
                retryable: false,
            }),
        }
    }
}
