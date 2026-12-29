//! Account sign-in: Microsoft, Xbox Live, XSTS and Minecraft services.

mod accounts;
mod chain;
mod loopback;
mod oauth;
mod player;
mod skin;
mod store;

pub use accounts::{Account, AccountManager, Cape, Look, PlaySession};
pub use chain::{LookChange, Skin, SkinVariant};
pub use oauth::{BrowserLogin, DeviceLogin, MicrosoftTokens};
pub use skin::{Texture, default_face, face_from_skin, read_skin};
pub use store::{KeyStore, SystemKeyStore};

use basalt_core::{error::AppError, identity};
use basalt_net::Client;

/// Base URLs of every service. Only tests change them.
#[derive(Debug, Clone)]
pub struct Endpoints {
    pub microsoft: String,
    pub xbox_user: String,
    pub xsts: String,
    pub minecraft: String,
    pub textures: String,
    /// Finds players by their name.
    pub names: String,
    pub sessions: String,
}

impl Default for Endpoints {
    fn default() -> Self {
        Self {
            microsoft: "https://login.microsoftonline.com/consumers/oauth2/v2.0".into(),
            xbox_user: "https://user.auth.xboxlive.com".into(),
            xsts: "https://xsts.auth.xboxlive.com".into(),
            minecraft: "https://api.minecraftservices.com".into(),
            textures: "https://textures.minecraft.net".into(),
            names: "https://api.mojang.com".into(),
            sessions: "https://sessionserver.mojang.com".into(),
        }
    }
}

/// Talks to the sign-in services. It keeps no accounts; see [`AccountManager`].
#[derive(Clone)]
pub struct AuthClient {
    net: Client,
    endpoints: Endpoints,
    client_id: String,
}

impl AuthClient {
    #[must_use]
    pub fn new(net: Client) -> Self {
        Self::with_endpoints(net, Endpoints::default())
    }

    #[must_use]
    pub fn with_endpoints(net: Client, endpoints: Endpoints) -> Self {
        Self {
            net,
            endpoints,
            client_id: identity::MSA_CLIENT_ID.into(),
        }
    }
}

fn random<const N: usize>() -> Result<[u8; N], AppError> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)
        .map_err(|e| AppError::Internal(format!("no source of random numbers: {e}")))?;
    Ok(bytes)
}
