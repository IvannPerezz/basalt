//! A key of an API that only its own servers may receive.

use std::sync::Arc;

use basalt_core::{error::AppError, secret::Secret};
use reqwest::{
    Method, RequestBuilder, Response, Url,
    header::{HeaderName, HeaderValue, LOCATION},
};

use crate::client::{Failure, network_error, place};

const MAX_REDIRECTS: usize = 5;

/// Which addresses may receive a key.
pub type Allowed = Arc<dyn Fn(&Url) -> bool + Send + Sync>;

#[derive(Clone)]
pub(crate) struct Guard {
    header: HeaderName,
    value: HeaderValue,
    allowed: Allowed,
}

impl Guard {
    pub fn new(header: &'static str, key: &Secret, allowed: Allowed) -> Result<Self, AppError> {
        // The error would say nothing else, and the value must not appear in it.
        let mut value = HeaderValue::from_str(key.expose())
            .map_err(|_| AppError::InvalidInput("key".into()))?;
        value.set_sensitive(true);
        Ok(Self {
            header: HeaderName::from_static(header),
            value,
            allowed,
        })
    }

    /// Sends a request and follows its redirects, deciding in each step whether the key goes too.
    /// The HTTP client must not follow them on its own: it would repeat the header anywhere.
    pub async fn send(
        &self,
        http: &reqwest::Client,
        request: RequestBuilder,
    ) -> Result<Response, Failure> {
        let mut request = request.build().map_err(network_error)?;
        for _ in 0..=MAX_REDIRECTS {
            request.headers_mut().remove(&self.header);
            if (self.allowed)(request.url()) {
                request
                    .headers_mut()
                    .insert(self.header.clone(), self.value.clone());
            }
            let again = Some(&request)
                .filter(|request| request.method() == Method::GET)
                .and_then(reqwest::Request::try_clone);
            let response = http.execute(request).await.map_err(network_error)?;
            if !response.status().is_redirection() {
                return Ok(response);
            }
            let next = response
                .headers()
                .get(LOCATION)
                .and_then(|to| response.url().join(to.to_str().ok()?).ok());
            let (Some(mut again), Some(next)) = (again, next) else {
                return Ok(response);
            };
            *again.url_mut() = next;
            request = again;
        }
        Err(AppError::Network {
            message: format!("{}: too many redirects", place(request.url())),
            retryable: false,
        }
        .into())
    }
}
