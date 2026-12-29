//! Behavior of the download manager against local servers.
#![allow(clippy::unwrap_used)] // The lint setting for tests skips helper functions.

use std::{
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use basalt_core::error::AppError;
use basalt_net::{Client, Download, Hash, NetConfig, Summary, Verify};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;
use wiremock::{
    Mock, MockServer, Request, ResponseTemplate,
    matchers::{method, path},
};

const BODY: &[u8] = b"hello world";
const SHA1: &str = "2aae6c35c94fcfb415dbe95f408b9ce91ee846ed";

fn client(attempts: u32) -> Client {
    Client::new(NetConfig {
        attempts,
        backoff: Duration::from_millis(5),
        https_only: false,
        ..NetConfig::default()
    })
    .unwrap()
}

fn file(base: &str, dir: &Path) -> Download {
    Download {
        url: format!("{base}/f"),
        path: dir.join("sub/f.bin"),
        size: Some(BODY.len() as u64),
        hash: Some(Hash::Sha1(SHA1.into())),
    }
}

async fn run(client: &Client, files: Vec<Download>, verify: Verify) -> Result<Summary, AppError> {
    client
        .download_all(files, verify, &CancellationToken::new(), &|_, _| {})
        .await
}

async fn server(responses: Vec<ResponseTemplate>) -> MockServer {
    let server = MockServer::start().await;
    let next = AtomicUsize::new(0);
    Mock::given(method("GET"))
        .and(path("/f"))
        .respond_with(move |_: &Request| {
            let i = next.fetch_add(1, Ordering::SeqCst);
            responses[i.min(responses.len() - 1)].clone()
        })
        .mount(&server)
        .await;
    server
}

fn ok() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_bytes(BODY)
}

async fn requests(server: &MockServer) -> usize {
    server.received_requests().await.unwrap().len()
}

#[tokio::test]
async fn second_run_sends_no_requests() {
    let server = server(vec![ok()]).await;
    let dir = tempfile::tempdir().unwrap();
    let client = client(1);
    let files = vec![file(&server.uri(), dir.path()); 2]; // The repeated file counts once.

    let first = run(&client, files.clone(), Verify::Size).await.unwrap();
    assert_eq!((first.downloaded, first.bytes), (1, 11));
    assert_eq!(std::fs::read(dir.path().join("sub/f.bin")).unwrap(), BODY);

    for verify in [Verify::Size, Verify::Hash] {
        assert_eq!(
            run(&client, files.clone(), verify)
                .await
                .unwrap()
                .downloaded,
            0
        );
    }
    assert_eq!(requests(&server).await, 1);
}

#[tokio::test]
async fn repair_replaces_files_with_the_right_size_but_wrong_content() {
    let server = server(vec![ok()]).await;
    let dir = tempfile::tempdir().unwrap();
    let f = file(&server.uri(), dir.path());
    std::fs::create_dir_all(dir.path().join("sub")).unwrap();
    std::fs::write(&f.path, b"HELLO WORLD").unwrap();

    let c = client(1);
    assert_eq!(
        run(&c, vec![f.clone()], Verify::Size)
            .await
            .unwrap()
            .downloaded,
        0
    );
    assert_eq!(
        run(&c, vec![f.clone()], Verify::Hash)
            .await
            .unwrap()
            .downloaded,
        1
    );
    assert_eq!(std::fs::read(&f.path).unwrap(), BODY);
}

#[tokio::test]
async fn retries_server_errors_and_honors_retry_after() {
    let server = server(vec![
        ResponseTemplate::new(503),
        ResponseTemplate::new(429).insert_header("retry-after", "1"),
        ok(),
    ])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let start = Instant::now();
    run(
        &client(3),
        vec![file(&server.uri(), dir.path())],
        Verify::Size,
    )
    .await
    .unwrap();
    assert!(start.elapsed() >= Duration::from_secs(1));
    assert_eq!(requests(&server).await, 3);
}

#[tokio::test]
async fn missing_files_are_not_retried() {
    let server = server(vec![ResponseTemplate::new(404)]).await;
    let dir = tempfile::tempdir().unwrap();
    let result = run(
        &client(5),
        vec![file(&server.uri(), dir.path())],
        Verify::Size,
    )
    .await;
    assert!(matches!(result, Err(AppError::NotFound(_))));
    assert_eq!(requests(&server).await, 1);
}

#[tokio::test]
async fn wrong_hash_never_reaches_the_destination() {
    let bad = ResponseTemplate::new(200).set_body_bytes(&b"HELLO WORLD"[..]);
    let server = server(vec![bad]).await;
    let dir = tempfile::tempdir().unwrap();
    let f = file(&server.uri(), dir.path());
    let result = run(&client(2), vec![f.clone()], Verify::Size).await;
    assert!(matches!(result, Err(AppError::HashMismatch { .. })));
    assert_eq!(requests(&server).await, 2);
    assert_eq!(
        std::fs::read_dir(dir.path().join("sub")).unwrap().count(),
        0
    );
}

/// Serves the first half, drops the connection, and expects a range request for the rest.
#[tokio::test]
async fn resumes_after_a_dropped_connection() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let mut seen = Vec::new();
        for reply in [
            &b"HTTP/1.1 200 OK\r\ncontent-length: 11\r\n\r\nhello"[..],
            &b"HTTP/1.1 206 Partial Content\r\ncontent-length: 6\r\ncontent-range: bytes 5-10/11\r\n\r\n world"[..],
        ] {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0; 4096];
            let n = socket.read(&mut buffer).await.unwrap();
            seen.push(String::from_utf8_lossy(&buffer[..n]).to_lowercase());
            socket.write_all(reply).await.unwrap();
            socket.shutdown().await.unwrap();
        }
        seen
    });
    let dir = tempfile::tempdir().unwrap();
    let f = file(&base, dir.path());
    let seen_progress = Mutex::new(Vec::new());
    client(3)
        .download_all(
            vec![f.clone()],
            Verify::Size,
            &CancellationToken::new(),
            &|done, total| seen_progress.lock().unwrap().push((done, total)),
        )
        .await
        .unwrap();
    assert_eq!(std::fs::read(&f.path).unwrap(), BODY);
    let requests = server.await.unwrap();
    assert!(!requests[0].contains("range:"));
    assert!(requests[1].contains("range: bytes=5-"));
    // Resumed bytes are not counted twice.
    assert_eq!(seen_progress.lock().unwrap().last(), Some(&(11, 11)));
}

#[tokio::test]
async fn cancelling_stops_a_slow_download() {
    let server = server(vec![ok().set_delay(Duration::from_secs(30))]).await;
    let dir = tempfile::tempdir().unwrap();
    let cancel = CancellationToken::new();
    let trigger = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        trigger.cancel();
    });
    let f = file(&server.uri(), dir.path());
    let start = Instant::now();
    let result = client(3)
        .download_all(vec![f.clone()], Verify::Size, &cancel, &|_, _| {})
        .await;
    assert!(matches!(result, Err(AppError::Cancelled)));
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(!f.path.exists());
}

#[tokio::test]
async fn refuses_plain_http_by_default() {
    let server = server(vec![ok()]).await;
    let dir = tempfile::tempdir().unwrap();
    let secure = Client::new(NetConfig::default()).unwrap();
    let result = run(&secure, vec![file(&server.uri(), dir.path())], Verify::Size).await;
    assert!(
        matches!(
            result,
            Err(AppError::Network {
                retryable: false,
                ..
            })
        ),
        "{result:?}"
    );
    assert_eq!(requests(&server).await, 0);
}

#[tokio::test]
async fn cached_json_survives_an_outage() {
    let server = server(vec![
        ResponseTemplate::new(200).set_body_string("[1]"),
        ResponseTemplate::new(500),
    ])
    .await;
    let dir = tempfile::tempdir().unwrap();
    let (url, cache) = (format!("{}/f", server.uri()), dir.path().join("c.json"));
    let client = client(1);
    let cancel = CancellationToken::new();
    for max_age in [
        Duration::from_secs(60),
        Duration::from_secs(60),
        Duration::ZERO,
    ] {
        let value: Vec<u8> = client
            .get_json_cached(&url, &cache, max_age, &cancel)
            .await
            .unwrap();
        assert_eq!(value, [1]);
    }
    // First fetch, one served from disk, one failed refresh.
    assert_eq!(requests(&server).await, 2);
}

#[tokio::test]
async fn the_hash_decides_over_a_wrong_size() {
    let server = server(vec![ResponseTemplate::new(200).set_body_bytes(BODY)]).await;
    let dir = tempfile::tempdir().unwrap();
    for (name, size) in [("more", BODY.len() + 1), ("less", BODY.len() - 1)] {
        let file = Download {
            path: dir.path().join(name),
            size: Some(size as u64),
            ..file(&server.uri(), dir.path())
        };
        let unproven = Download {
            hash: None,
            path: dir.path().join("unproven"),
            ..file.clone()
        };
        let result = run(&client(1), vec![file], Verify::Hash).await;
        assert_eq!(result.unwrap().downloaded, 1);
        assert_eq!(std::fs::read(dir.path().join(name)).unwrap(), BODY);
        let result = run(&client(1), vec![unproven], Verify::Hash).await;
        assert!(matches!(result, Err(AppError::Network { .. })));
    }
}
