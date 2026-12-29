//! From a Microsoft token to a Minecraft profile: Xbox Live, XSTS and Minecraft services.

use basalt_core::{
    error::{AppError, AuthError},
    secret::Secret,
};
use basalt_net::Reply;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::AuthClient;

pub(crate) struct MinecraftToken {
    pub token: Secret,
    /// Seconds.
    pub expires_in: u64,
}

pub(crate) struct Profile {
    pub id: Uuid,
    pub name: String,
    pub skin: Option<Skin>,
}

/// Skin a player is wearing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Skin {
    pub url: String,
    pub variant: SkinVariant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum SkinVariant {
    #[serde(alias = "CLASSIC")]
    Classic,
    #[serde(alias = "SLIM")]
    Slim,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XboxAnswer {
    token: String,
    display_claims: DisplayClaims,
}

#[derive(Deserialize)]
struct DisplayClaims {
    xui: Vec<Xui>,
}

#[derive(Deserialize)]
struct Xui {
    uhs: String,
}

#[derive(Deserialize)]
struct XstsError {
    #[serde(rename = "XErr")]
    code: u64,
}

#[derive(Deserialize)]
struct MinecraftAnswer {
    access_token: String,
    expires_in: u64,
}

#[derive(Deserialize)]
struct Entitlements {
    #[serde(default)]
    items: Vec<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct ProfileAnswer {
    id: Uuid,
    name: String,
    #[serde(default)]
    skins: Vec<ProfileSkin>,
}

#[derive(Deserialize)]
struct ProfileSkin {
    state: String,
    #[serde(flatten)]
    skin: Skin,
}

impl AuthClient {
    pub(crate) async fn minecraft_token(
        &self,
        microsoft: &Secret,
        cancel: &CancellationToken,
    ) -> Result<MinecraftToken, AppError> {
        let url = format!("{}/user/authenticate", self.endpoints.xbox_user);
        let body = json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={}", microsoft.expose()),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        });
        let user: XboxAnswer = success(&self.post(&url, &body, cancel).await?, "Xbox Live")?;

        let url = format!("{}/xsts/authorize", self.endpoints.xsts);
        let body = json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [user.token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT",
        });
        let reply = self.post(&url, &body, cancel).await?;
        if reply.status == 401
            && let Ok(error) = serde_json::from_slice::<XstsError>(&reply.body)
        {
            return Err(xsts_error(error.code).into());
        }
        let xsts: XboxAnswer = success(&reply, "XSTS")?;
        let hash = &xsts
            .display_claims
            .xui
            .first()
            .ok_or_else(|| AppError::InvalidData("XSTS answer without user hash".into()))?
            .uhs;

        let url = format!(
            "{}/authentication/login_with_xbox",
            self.endpoints.minecraft
        );
        let body = json!({ "identityToken": format!("XBL3.0 x={hash};{}", xsts.token) });
        let reply = self.post(&url, &body, cancel).await?;
        if reply.status == 403 {
            return Err(AuthError::AppNotApproved.into());
        }
        let answer: MinecraftAnswer = success(&reply, "Minecraft sign-in")?;
        Ok(MinecraftToken {
            token: Secret::new(answer.access_token),
            expires_in: answer.expires_in,
        })
    }

    /// Reads the profile and checks that the account has the game.
    ///
    /// Game Pass accounts may have a profile and no purchase, so the profile is what counts. The
    /// purchases only tell apart who has to buy the game from who has to choose a name.
    pub(crate) async fn profile(
        &self,
        token: &Secret,
        cancel: &CancellationToken,
    ) -> Result<Profile, AppError> {
        let reply = self.get("minecraft/profile", token, cancel).await?;
        if reply.status == 404 {
            let owned: Entitlements = success(
                &self.get("entitlements/mcstore", token, cancel).await?,
                "Minecraft purchases",
            )?;
            return Err(if owned.items.is_empty() {
                AuthError::GameNotOwned
            } else {
                AuthError::NoGameProfile
            }
            .into());
        }
        let profile: ProfileAnswer = success(&reply, "Minecraft profile")?;
        Ok(Profile {
            id: profile.id,
            name: profile.name,
            skin: profile
                .skins
                .into_iter()
                .find(|s| s.state == "ACTIVE")
                .map(|s| s.skin),
        })
    }

    async fn post(
        &self,
        url: &str,
        body: &Value,
        cancel: &CancellationToken,
    ) -> Result<Reply, AppError> {
        self.net
            .call(cancel, |http| {
                http.post(url)
                    .header("accept", "application/json")
                    .json(body)
            })
            .await
    }

    async fn get(
        &self,
        path: &str,
        token: &Secret,
        cancel: &CancellationToken,
    ) -> Result<Reply, AppError> {
        let url = format!("{}/{path}", self.endpoints.minecraft);
        self.net
            .call(cancel, |http| http.get(&url).bearer_auth(token.expose()))
            .await
    }
}

/// Parses a good answer. A token the service rejects means the session is no longer valid.
fn success<T: DeserializeOwned>(reply: &Reply, service: &str) -> Result<T, AppError> {
    match reply.status {
        200 => serde_json::from_slice(&reply.body)
            .map_err(|_| AppError::InvalidData(format!("unexpected answer from {service}"))),
        401 => Err(AuthError::Expired.into()),
        status => Err(AuthError::Failed(format!("{service} answered {status}")).into()),
    }
}

fn xsts_error(code: u64) -> AuthError {
    match code {
        2_148_916_227 => AuthError::XboxBanned,
        2_148_916_233 => AuthError::XboxNoProfile,
        2_148_916_235 => AuthError::XboxRegion,
        2_148_916_222 | 2_148_916_236 | 2_148_916_237 => AuthError::XboxAgeVerification,
        2_148_916_238 => AuthError::XboxChildAccount,
        other => AuthError::XboxDenied(other),
    }
}
