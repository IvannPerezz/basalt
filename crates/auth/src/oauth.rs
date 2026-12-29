//! Microsoft sign-in: authorization code with PKCE, and device code as an alternative.

use std::time::Duration;

use basalt_core::{
    error::{AppError, AuthError},
    secret::Secret,
};
use basalt_net::Url;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use tokio::time::{Instant, sleep};
use tokio_util::sync::CancellationToken;

use crate::{AuthClient, loopback::Loopback, random};

const SCOPES: &str = "XboxLive.signin offline_access";
const BROWSER_LIMIT: Duration = Duration::from_secs(5 * 60);

/// Tokens of the Microsoft account, before entering Xbox.
#[derive(Debug, Clone)]
pub struct MicrosoftTokens {
    pub(crate) access: Secret,
    pub(crate) refresh: Secret,
}

/// Sign-in waiting for the user in the browser.
pub struct BrowserLogin {
    /// Address to open in the browser of the system.
    pub url: String,
    server: Loopback,
    redirect_uri: String,
    state: String,
    verifier: Secret,
}

/// Sign-in the user completes on any device by typing a code.
#[derive(Debug, Clone)]
pub struct DeviceLogin {
    pub user_code: String,
    /// Page where the user types the code.
    pub verification_uri: String,
    device_code: Secret,
    interval: Duration,
    deadline: Instant,
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    refresh_token: String,
}

#[derive(Deserialize)]
struct DeviceAnswer {
    user_code: String,
    device_code: String,
    verification_uri: String,
    expires_in: u64,
    #[serde(default = "default_interval")]
    interval: u64,
}

fn default_interval() -> u64 {
    5
}

#[derive(Deserialize)]
struct ErrorAnswer {
    error: String,
    #[serde(default)]
    error_description: String,
}

impl ErrorAnswer {
    /// Only codes: the full description may name the account.
    fn into_error(self) -> AuthError {
        let detail = self.error_description.split(':').next().unwrap_or_default();
        if detail.starts_with("AADSTS") {
            AuthError::Failed(format!("{} ({detail})", self.error))
        } else {
            AuthError::Failed(self.error)
        }
    }
}

impl AuthClient {
    /// Starts the local server and prepares the address to open in the browser.
    ///
    /// # Errors
    /// Fails if no local port is available.
    pub async fn start_browser_login(&self) -> Result<BrowserLogin, AppError> {
        let server = Loopback::bind().await?;
        let redirect_uri = format!("http://localhost:{}", server.port);
        let state = URL_SAFE_NO_PAD.encode(random::<16>()?);
        let verifier = URL_SAFE_NO_PAD.encode(random::<32>()?);
        let url = Url::parse_with_params(
            &format!("{}/authorize", self.endpoints.microsoft),
            [
                ("client_id", self.client_id.as_str()),
                ("response_type", "code"),
                ("response_mode", "query"),
                ("redirect_uri", &redirect_uri),
                ("scope", SCOPES),
                ("state", &state),
                ("code_challenge", &challenge(&verifier)),
                ("code_challenge_method", "S256"),
                // Without it, a second account could not be added.
                ("prompt", "select_account"),
            ],
        )
        .map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(BrowserLogin {
            url: url.into(),
            server,
            redirect_uri,
            state,
            verifier: Secret::new(verifier),
        })
    }

    /// Waits until the user finishes in the browser.
    ///
    /// # Errors
    /// Declined or late sign-in, network errors or cancellation.
    pub async fn finish_browser_login(
        &self,
        login: BrowserLogin,
        cancel: &CancellationToken,
    ) -> Result<MicrosoftTokens, AppError> {
        let code = login
            .server
            .wait(&login.state, BROWSER_LIMIT, cancel)
            .await?;
        let form = [
            ("grant_type", "authorization_code"),
            ("code", code.expose()),
            ("redirect_uri", &login.redirect_uri),
            ("code_verifier", login.verifier.expose()),
        ];
        self.tokens(&form, cancel)
            .await?
            .map_err(|e| e.into_error().into())
    }

    /// Asks for a code the user can type on another device.
    ///
    /// # Errors
    /// Network errors, cancellation or a rejected request.
    pub async fn start_device_login(
        &self,
        cancel: &CancellationToken,
    ) -> Result<DeviceLogin, AppError> {
        let answer: DeviceAnswer = self
            .microsoft("devicecode", &[("scope", SCOPES)], cancel)
            .await?
            .map_err(ErrorAnswer::into_error)?;
        Ok(DeviceLogin {
            user_code: answer.user_code,
            verification_uri: answer.verification_uri,
            device_code: Secret::new(answer.device_code),
            interval: Duration::from_secs(answer.interval),
            deadline: Instant::now() + Duration::from_secs(answer.expires_in),
        })
    }

    /// Waits until the user types the code.
    ///
    /// # Errors
    /// Declined or late sign-in, network errors or cancellation.
    pub async fn finish_device_login(
        &self,
        login: DeviceLogin,
        cancel: &CancellationToken,
    ) -> Result<MicrosoftTokens, AppError> {
        let mut interval = login.interval;
        let form = [
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("device_code", login.device_code.expose()),
        ];
        loop {
            tokio::select! {
                () = cancel.cancelled() => return Err(AppError::Cancelled),
                () = sleep(interval) => {}
            }
            if Instant::now() >= login.deadline {
                return Err(AuthError::Timeout.into());
            }
            let error = match self.tokens(&form, cancel).await? {
                Ok(tokens) => return Ok(tokens),
                Err(error) => error,
            };
            match error.error.as_str() {
                "authorization_pending" => {}
                "slow_down" => interval += Duration::from_secs(5),
                "authorization_declined" | "access_denied" => {
                    return Err(AuthError::Declined.into());
                }
                "expired_token" => return Err(AuthError::Timeout.into()),
                _ => return Err(error.into_error().into()),
            }
        }
    }

    pub(crate) async fn refresh(
        &self,
        refresh: &Secret,
        cancel: &CancellationToken,
    ) -> Result<MicrosoftTokens, AppError> {
        let form = [
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh.expose()),
            ("scope", SCOPES),
        ];
        self.tokens(&form, cancel).await?.map_err(|e| {
            if matches!(e.error.as_str(), "invalid_grant" | "interaction_required") {
                AuthError::Expired.into()
            } else {
                e.into_error().into()
            }
        })
    }

    async fn tokens(
        &self,
        form: &[(&str, &str)],
        cancel: &CancellationToken,
    ) -> Result<Result<MicrosoftTokens, ErrorAnswer>, AppError> {
        let answer = self.microsoft::<TokenAnswer>("token", form, cancel).await?;
        Ok(answer.map(|t| MicrosoftTokens {
            access: Secret::new(t.access_token),
            refresh: Secret::new(t.refresh_token),
        }))
    }

    async fn microsoft<T: DeserializeOwned>(
        &self,
        path: &str,
        form: &[(&str, &str)],
        cancel: &CancellationToken,
    ) -> Result<Result<T, ErrorAnswer>, AppError> {
        let url = format!("{}/{path}", self.endpoints.microsoft);
        let mut fields = vec![("client_id", self.client_id.as_str())];
        fields.extend_from_slice(form);
        let reply = self
            .net
            .call(cancel, |http| http.post(&url).form(&fields))
            .await?;
        // The body is left out of the error because it may contain tokens.
        let invalid = |_| AppError::InvalidData(format!("unexpected answer from {path}"));
        if reply.status == 200 {
            serde_json::from_slice(&reply.body).map(Ok).map_err(invalid)
        } else {
            serde_json::from_slice(&reply.body)
                .map(Err)
                .map_err(invalid)
        }
    }
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_matches_the_example_of_rfc_7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn errors_keep_the_code_and_drop_the_description() {
        let answer = ErrorAnswer {
            error: "invalid_client".into(),
            error_description: "AADSTS50020: User account 'someone@example.com' ...".into(),
        };
        let text = answer.into_error().to_string();
        assert!(text.contains("AADSTS50020") && !text.contains("example.com"));
    }
}
