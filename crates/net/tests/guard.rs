#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use basalt_core::secret::Secret;
use basalt_net::{Client, Download, NetConfig, Verify};
use tokio_util::sync::CancellationToken;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::path};

fn keys(requests: &[Request]) -> Vec<Option<&str>> {
    let key = |r: &Request| {
        r.headers
            .get("x-api-key")
            .map(|v| v.to_str().unwrap().len())
    };
    assert!(requests.iter().filter_map(key).all(|length| length == 6));
    requests
        .iter()
        .map(|r| r.headers.get("x-api-key").map(|v| v.to_str().unwrap()))
        .collect()
}

/// A client whose key is only for `own`.
fn client(own: &MockServer) -> Client {
    let port = own.address().port();
    let config = NetConfig {
        https_only: false,
        attempts: 1,
        ..NetConfig::default()
    };
    Client::new(config)
        .unwrap()
        .with_key(
            "x-api-key",
            &Secret::new("secret"),
            Arc::new(move |url| url.port() == Some(port)),
        )
        .unwrap()
}

#[tokio::test]
async fn a_redirect_to_another_host_does_not_get_the_key() {
    let (own, other) = (MockServer::start().await, MockServer::start().await);
    let to = |url: String| ResponseTemplate::new(302).insert_header("location", url);
    Mock::given(path("/file"))
        .respond_with(to("/moved".into()))
        .mount(&own)
        .await;
    Mock::given(path("/moved"))
        .respond_with(to(format!("{}/file", other.uri())))
        .mount(&own)
        .await;
    Mock::given(path("/file"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes("content"))
        .mount(&other)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let file = Download {
        url: format!("{}/file", own.uri()),
        path: dir.path().join("file"),
        size: Some(7),
        hash: None,
    };
    client(&own)
        .download_all(
            vec![file],
            Verify::Hash,
            &CancellationToken::new(),
            &|_, _| {},
        )
        .await
        .unwrap();
    assert_eq!(std::fs::read(dir.path().join("file")).unwrap(), b"content");
    let own = own.received_requests().await.unwrap();
    assert_eq!(keys(&own), [Some("secret"), Some("secret")]);
    assert_eq!(keys(&other.received_requests().await.unwrap()), [None]);
}

#[tokio::test]
async fn redirects_end_and_a_post_is_not_repeated() {
    let own = MockServer::start().await;
    let loops = ResponseTemplate::new(302).insert_header("location", "/again");
    Mock::given(path("/again"))
        .respond_with(loops)
        .mount(&own)
        .await;
    let (client, never) = (client(&own), CancellationToken::new());
    let url = format!("{}/again", own.uri());
    let result = client.call(&never, |http| http.get(&url)).await;
    assert!(result.is_err());
    let before = own.received_requests().await.unwrap().len();
    let reply = client.call(&never, |http| http.post(&url)).await.unwrap();
    assert_eq!(reply.status, 302);
    assert_eq!(own.received_requests().await.unwrap().len(), before + 1);
}
