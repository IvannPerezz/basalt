//! Local server that receives the answer of the browser.

use std::{io, time::Duration};

use basalt_core::{
    error::{AppError, AuthError},
    identity,
    secret::Secret,
};
use basalt_net::Url;
use futures::{StreamExt, future::select_all, stream::FuturesUnordered};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::{sleep, timeout},
};
use tokio_util::sync::CancellationToken;

const MAX_REQUEST: usize = 16 * 1024;
const READ_TIMEOUT: Duration = Duration::from_secs(10);

pub(crate) struct Loopback {
    listeners: Vec<TcpListener>,
    pub port: u16,
}

impl Loopback {
    /// Listens on a free port of both loopback addresses: `localhost` may resolve to either.
    pub async fn bind() -> Result<Self, AppError> {
        for _ in 0..10 {
            let v4 = TcpListener::bind(("127.0.0.1", 0)).await?;
            let port = v4.local_addr()?.port();
            let mut listeners = vec![v4];
            match TcpListener::bind(("::1", port)).await {
                Ok(v6) => listeners.push(v6),
                // Another program has the port there and would receive the answer.
                Err(e) if e.kind() == io::ErrorKind::AddrInUse => continue,
                Err(error) => tracing::debug!(%error, "no IPv6 loopback"),
            }
            return Ok(Self { listeners, port });
        }
        Err(AppError::Internal("no free local port".into()))
    }

    /// Waits for the redirect that carries `state` and returns its authorization code.
    pub async fn wait(
        &self,
        state: &str,
        limit: Duration,
        cancel: &CancellationToken,
    ) -> Result<Secret, AppError> {
        let deadline = sleep(limit);
        tokio::pin!(deadline);
        // Browsers open spare connections, so one that stays silent must not block the rest.
        let mut open = FuturesUnordered::new();
        loop {
            tokio::select! {
                () = cancel.cancelled() => return Err(AppError::Cancelled),
                () = &mut deadline => return Err(AuthError::Timeout.into()),
                stream = self.accept() => open.push(answer(stream, self.port, state)),
                Some(Some(result)) = open.next() => return result.map_err(Into::into),
            }
        }
    }

    async fn accept(&self) -> TcpStream {
        loop {
            let accepts = self.listeners.iter().map(|l| Box::pin(l.accept()));
            match select_all(accepts).await.0 {
                Ok((stream, _)) => return stream,
                Err(error) => {
                    tracing::debug!(%error, "local connection failed");
                    sleep(Duration::from_millis(50)).await;
                }
            }
        }
    }
}

/// Handles one connection. Returns `None` if it was not the expected redirect.
async fn answer(
    mut stream: TcpStream,
    port: u16,
    state: &str,
) -> Option<Result<Secret, AuthError>> {
    let request = timeout(READ_TIMEOUT, read_head(&mut stream)).await.ok()??;
    let result = parse(&request, port, state);
    let spanish = prefers_spanish(&request);
    // Xbox and Minecraft can still reject the account, so the page never says it is done.
    let (status, text) = match (&result, spanish) {
        (Some(Ok(_)), true) => (
            "200 OK",
            "Microsoft ha aceptado el acceso. Cierra esta pestaña y termina en",
        ),
        (Some(Ok(_)), false) => (
            "200 OK",
            "Microsoft accepted the sign-in. Close this tab and finish in",
        ),
        (Some(Err(_)), true) => ("200 OK", "No se ha iniciado sesión. Vuelve a"),
        (Some(Err(_)), false) => ("200 OK", "You are not signed in. Return to"),
        (None, _) => ("404 Not Found", "Nothing here:"),
    };
    let body = format!(
        "<!doctype html><meta charset=utf-8><title>{name}</title>\
         <style>body{{font:18px system-ui;display:grid;place-items:center;height:90vh;\
         color-scheme:light dark}}</style><p>{text} {name}.",
        name = identity::NAME
    );
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Connection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\n\r\n{body}",
        body.len()
    );
    // The page is a courtesy: the sign-in goes on even if the browser already left.
    let _ = timeout(READ_TIMEOUT, async {
        stream.write_all(response.as_bytes()).await?;
        stream.shutdown().await
    })
    .await;
    result
}

async fn read_head(stream: &mut TcpStream) -> Option<String> {
    let mut data = Vec::new();
    let mut chunk = [0; 2048];
    while !data.windows(4).any(|w| w == b"\r\n\r\n") {
        let read = stream.read(&mut chunk).await.ok()?;
        if read == 0 || data.len() + read > MAX_REQUEST {
            return None;
        }
        data.extend_from_slice(&chunk[..read]);
    }
    String::from_utf8(data).ok()
}

fn header<'a>(request: &'a str, name: &str) -> Option<&'a str> {
    request.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then(|| value.trim())
    })
}

fn prefers_spanish(request: &str) -> bool {
    header(request, "accept-language").is_some_and(|v| v.to_ascii_lowercase().starts_with("es"))
}

/// Anything without the right `state` is ignored: other local programs and web pages can reach
/// this port too.
fn parse(request: &str, port: u16, state: &str) -> Option<Result<Secret, AuthError>> {
    let target = request.strip_prefix("GET ")?.split(' ').next()?;
    if header(request, "host")? != format!("localhost:{port}") {
        return None;
    }
    let url = Url::parse("http://localhost").ok()?.join(target).ok()?;
    let value = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    if url.path() != "/" || value("state")? != state {
        return None;
    }
    if let Some(code) = value("code") {
        return Some(Ok(Secret::new(code)));
    }
    Some(Err(match value("error")?.as_str() {
        "access_denied" => AuthError::Declined,
        error => AuthError::Failed(error.chars().take(60).collect()),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(target: &str, host: &str) -> String {
        format!("GET {target} HTTP/1.1\r\nHost: {host}\r\n\r\n")
    }

    #[test]
    fn accepts_only_the_expected_redirect() {
        let ok = parse(&request("/?code=a%2Fb&state=s", "localhost:5"), 5, "s");
        assert_eq!(ok, Some(Ok(Secret::new("a/b"))));
        for (target, host) in [
            ("/?code=a&state=other", "localhost:5"),
            ("/?code=a", "localhost:5"),
            ("/x?code=a&state=s", "localhost:5"),
            ("/?code=a&state=s", "evil.example:5"),
            ("/?state=s", "localhost:5"),
            ("//evil.example/x", "localhost:5"),
        ] {
            assert_eq!(parse(&request(target, host), 5, "s"), None, "{target}");
        }
        assert_eq!(parse("POST / HTTP/1.1\r\n\r\n", 5, "s"), None);
    }

    #[test]
    fn a_declined_sign_in_is_recognized() {
        let declined = request("/?error=access_denied&state=s", "localhost:5");
        assert_eq!(parse(&declined, 5, "s"), Some(Err(AuthError::Declined)));
    }

    #[tokio::test]
    async fn silent_connections_do_not_block_the_answer() {
        let server = Loopback::bind().await.unwrap();
        let _silent = TcpStream::connect(("127.0.0.1", server.port))
            .await
            .unwrap();
        let port = server.port;
        let browser = async move {
            for target in ["/favicon.ico", "/?code=c&state=s"] {
                let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                let text = request(target, &format!("localhost:{port}"));
                stream.write_all(text.as_bytes()).await.unwrap();
                let mut answer = String::new();
                stream.read_to_string(&mut answer).await.unwrap();
                assert!(answer.starts_with("HTTP/1.1"));
            }
        };
        let cancel = CancellationToken::new();
        let wait = server.wait("s", Duration::from_secs(5), &cancel);
        let (code, ()) = tokio::join!(wait, browser);
        assert_eq!(code.unwrap().expose(), "c");
    }

    #[tokio::test]
    async fn waiting_ends_by_time_or_cancellation() {
        let server = Loopback::bind().await.unwrap();
        let cancel = CancellationToken::new();
        let result = server.wait("s", Duration::from_millis(20), &cancel).await;
        assert!(matches!(result, Err(AppError::Auth(AuthError::Timeout))));
        cancel.cancel();
        let result = server.wait("s", Duration::from_secs(60), &cancel).await;
        assert!(matches!(result, Err(AppError::Cancelled)));
    }
}
