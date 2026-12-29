use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime},
};

use basalt_core::{error::AppError, identity, secret::Secret};
use reqwest::{RequestBuilder, Response, StatusCode, header::RETRY_AFTER, redirect::Policy};
use serde::de::DeserializeOwned;
use tokio_util::sync::CancellationToken;

use crate::guard::{Allowed, Guard};

#[derive(Debug, Clone)]
pub struct NetConfig {
    /// Simultaneous downloads.
    pub concurrency: usize,
    /// Tries per request, including the first one.
    pub attempts: u32,
    /// Wait before the first retry. It doubles each time.
    pub backoff: Duration,
    /// Refuse plain HTTP, also after redirects. Only tests against local servers turn this off.
    pub https_only: bool,
}

impl Default for NetConfig {
    fn default() -> Self {
        Self {
            concurrency: 16,
            attempts: 5,
            backoff: Duration::from_millis(500),
            https_only: true,
        }
    }
}

const MAX_BACKOFF: Duration = Duration::from_secs(30);
/// Longest server-requested wait we accept before giving up.
const MAX_RETRY_AFTER: Duration = Duration::from_secs(120);

/// HTTP client shared by the whole app. Cloning it is cheap and keeps the same connection pool.
#[derive(Clone)]
pub struct Client {
    pub(crate) http: reqwest::Client,
    pub(crate) config: NetConfig,
    concurrency: Arc<AtomicUsize>,
    requests: Arc<AtomicU64>,
    guard: Option<Guard>,
}

/// Answer of an API. It has no `Debug` because it may contain tokens.
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

/// A failed attempt and how long the server asked to wait, if it did.
pub(crate) struct Failure {
    pub error: AppError,
    pub retry_after: Option<Duration>,
}

impl<E: Into<AppError>> From<E> for Failure {
    fn from(error: E) -> Self {
        Self {
            error: error.into(),
            retry_after: None,
        }
    }
}

impl Client {
    /// # Errors
    /// Fails if the TLS backend cannot start.
    pub fn new(config: NetConfig) -> Result<Self, AppError> {
        // Fails only if another part of the process already installed a provider, which is fine.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        Ok(Self {
            http: build(&config, Policy::default())?,
            concurrency: Arc::new(AtomicUsize::new(config.concurrency)),
            config,
            requests: Arc::default(),
            guard: None,
        })
    }

    /// The same client with a key in a header, which only the `allowed` addresses receive, also
    /// after a redirect. It shares the limit of simultaneous downloads.
    ///
    /// # Errors
    /// [`AppError::InvalidInput`] if the key cannot go in a header.
    pub fn with_key(
        &self,
        header: &'static str,
        key: &Secret,
        allowed: Allowed,
    ) -> Result<Self, AppError> {
        Ok(Self {
            http: build(&self.config, Policy::none())?,
            guard: Some(Guard::new(header, key, allowed)?),
            ..self.clone()
        })
    }

    /// Changes the number of simultaneous downloads, starting with the next batch.
    pub fn set_concurrency(&self, downloads: usize) {
        self.concurrency.store(downloads.max(1), Ordering::Relaxed);
    }

    pub(crate) fn concurrency(&self) -> usize {
        self.concurrency.load(Ordering::Relaxed)
    }

    /// Number of HTTP requests sent since the client was created.
    #[must_use]
    pub fn requests_sent(&self) -> u64 {
        self.requests.load(Ordering::Relaxed)
    }

    async fn dispatch(&self, request: RequestBuilder) -> Result<Response, Failure> {
        self.requests.fetch_add(1, Ordering::Relaxed);
        match &self.guard {
            Some(guard) => guard.send(&self.http, request).await,
            None => Ok(request.send().await.map_err(network_error)?),
        }
    }

    pub(crate) async fn send(&self, request: RequestBuilder) -> Result<Response, Failure> {
        let response = self.dispatch(request).await?;
        if response.status().is_success() {
            Ok(response)
        } else {
            Err(Self::failure(&response))
        }
    }

    /// Calls an API whose error answers carry meaning. Rate limits and server failures are
    /// retried; any other status is returned.
    ///
    /// # Errors
    /// Network errors or cancellation.
    pub async fn call(
        &self,
        cancel: &CancellationToken,
        build: impl Fn(&reqwest::Client) -> RequestBuilder,
    ) -> Result<Reply, AppError> {
        self.retry(cancel, || self.reply(&build)).await
    }

    /// Like [`Self::call`], for what must not be sent twice.
    ///
    /// # Errors
    /// Network errors or cancellation.
    pub async fn call_once(
        &self,
        cancel: &CancellationToken,
        build: impl Fn(&reqwest::Client) -> RequestBuilder,
    ) -> Result<Reply, AppError> {
        tokio::select! {
            biased;
            () = cancel.cancelled() => Err(AppError::Cancelled),
            reply = self.reply(&build) => reply.map_err(|failure| failure.error),
        }
    }

    async fn reply(
        &self,
        build: &impl Fn(&reqwest::Client) -> RequestBuilder,
    ) -> Result<Reply, Failure> {
        let response = self.dispatch(build(&self.http)).await?;
        let status = response.status();
        if status.is_server_error() || matches!(status.as_u16(), 408 | 425 | 429) {
            return Err(Self::failure(&response));
        }
        Ok(Reply {
            status: status.as_u16(),
            body: response.bytes().await.map_err(network_error)?.to_vec(),
        })
    }

    fn failure(response: &Response) -> Failure {
        let status = response.status();
        let retry_after = response
            .headers()
            .get(RETRY_AFTER)
            .or_else(|| {
                // Modrinth has its own name for it.
                let limited = status == StatusCode::TOO_MANY_REQUESTS;
                response
                    .headers()
                    .get("x-ratelimit-reset")
                    .filter(|_| limited)
            })
            .and_then(|v| v.to_str().ok()?.trim().parse().ok())
            .map(Duration::from_secs);
        let place = place(response.url());
        let error = if matches!(status, StatusCode::NOT_FOUND | StatusCode::GONE) {
            AppError::NotFound(place)
        } else if status == StatusCode::TOO_MANY_REQUESTS {
            AppError::RateLimited(place)
        } else {
            AppError::Network {
                message: format!("{status} from {place}"),
                retryable: status.is_server_error() || matches!(status.as_u16(), 408 | 416 | 425),
            }
        };
        Failure { error, retry_after }
    }

    /// Runs `attempt` until it succeeds, fails for good, runs out of tries or is cancelled.
    pub(crate) async fn retry<T, F>(
        &self,
        cancel: &CancellationToken,
        mut attempt: impl FnMut() -> F,
    ) -> Result<T, AppError>
    where
        F: Future<Output = Result<T, Failure>>,
    {
        let mut tries = 0;
        loop {
            tries += 1;
            let result = tokio::select! {
                biased;
                () = cancel.cancelled() => return Err(AppError::Cancelled),
                result = attempt() => result,
            };
            let Failure { error, retry_after } = match result {
                Ok(value) => return Ok(value),
                Err(failure) => failure,
            };
            if !error.retryable()
                || tries >= self.config.attempts
                || retry_after.is_some_and(|wait| wait > MAX_RETRY_AFTER)
            {
                return Err(error);
            }
            let wait = retry_after.unwrap_or_else(|| self.backoff(tries));
            tracing::warn!(%error, ?wait, tries, "request failed, retrying");
            tokio::select! {
                () = cancel.cancelled() => return Err(AppError::Cancelled),
                () = tokio::time::sleep(wait) => {}
            }
        }
    }

    /// Exponential backoff with jitter, so parallel downloads do not retry at the same instant.
    fn backoff(&self, tries: u32) -> Duration {
        let full = self
            .config
            .backoff
            .saturating_mul(1 << (tries - 1).min(10))
            .min(MAX_BACKOFF);
        full.mul_f64(0.5 + fastrand::f64() / 2.0)
    }

    /// Downloads and parses a JSON document, keeping the result in memory only.
    ///
    /// # Errors
    /// Network errors, cancellation or invalid JSON.
    pub async fn get_json<T: DeserializeOwned>(
        &self,
        url: &str,
        cancel: &CancellationToken,
    ) -> Result<T, AppError> {
        parse(&self.get_bytes(url, cancel).await?, url)
    }

    async fn get_bytes(&self, url: &str, cancel: &CancellationToken) -> Result<Vec<u8>, AppError> {
        self.retry(cancel, || async {
            let response = self.send(self.http.get(url)).await?;
            Ok(response.bytes().await.map_err(network_error)?.to_vec())
        })
        .await
    }

    /// Like [`get_json`](Self::get_json), but reuses the copy at `cache` while it is younger than
    /// `max_age`, and also when the network fails.
    ///
    /// # Errors
    /// The network error, if there is no usable copy on disk.
    pub async fn get_json_cached<T: DeserializeOwned>(
        &self,
        url: &str,
        cache: &Path,
        max_age: Duration,
        cancel: &CancellationToken,
    ) -> Result<T, AppError> {
        let stored = tokio::fs::read(cache)
            .await
            .ok()
            .and_then(|bytes| parse::<T>(&bytes, url).ok());
        let fresh = std::fs::metadata(cache)
            .and_then(|m| m.modified())
            .is_ok_and(|at| {
                SystemTime::now()
                    .duration_since(at)
                    .is_ok_and(|age| age < max_age)
            });
        if fresh && let Some(value) = stored {
            return Ok(value);
        }
        let bytes = match self.get_bytes(url, cancel).await {
            Ok(bytes) => bytes,
            Err(AppError::Cancelled) => return Err(AppError::Cancelled),
            Err(error) => {
                tracing::warn!(%error, "using the stored copy");
                return stored.ok_or(error);
            }
        };
        let value = parse(&bytes, url)?;
        if let Some(parent) = cache.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let temp = cache.with_extension("part");
        tokio::fs::write(&temp, &bytes).await?;
        tokio::fs::rename(&temp, cache).await?;
        Ok(value)
    }
}

fn build(config: &NetConfig, redirects: Policy) -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .user_agent(identity::user_agent())
        .https_only(config.https_only)
        .redirect(redirects)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| AppError::Internal(format!("cannot create the HTTP client: {e}")))
}

fn parse<T: DeserializeOwned>(bytes: &[u8], url: &str) -> Result<T, AppError> {
    serde_json::from_slice(bytes).map_err(|e| AppError::InvalidData(format!("{url}: {e}")))
}

/// Host and path only: query strings may carry private data.
pub(crate) fn place(url: &reqwest::Url) -> String {
    format!("{}{}", url.host_str().unwrap_or_default(), url.path())
}

pub(crate) fn network_error(error: reqwest::Error) -> AppError {
    let place = error.url().map(place).unwrap_or_default();
    let retryable = !error.is_builder() && !error.is_redirect();
    let error = error.without_url();
    // The useful cause ("connection refused", "certificate expired") is the innermost one.
    let mut cause: &dyn std::error::Error = &error;
    while let Some(inner) = cause.source() {
        cause = inner;
    }
    AppError::Network {
        message: format!("{place}: {cause}"),
        retryable,
    }
}
