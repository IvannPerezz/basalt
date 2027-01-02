//! Sending a log to mclo.gs, only when the user asks for it.

use std::{fmt::Write, net::IpAddr, sync::LazyLock};

use basalt_core::{error::AppError, identity};
use basalt_minecraft::output::{Level, Line};
use basalt_net::Client;
use regex::{Captures, Regex};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::{Launcher, LogKind, lock};

pub(crate) const SITE: &str = "https://api.mclo.gs/1/log";
/// What the service accepts. The end is what explains a failure, so the beginning is cut.
const MAX_LINES: usize = 25_000;
const MAX_BYTES: usize = 10 << 20;

/// One of the files listed by [`Launcher::logs`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct LogPlace {
    pub kind: LogKind,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SharedLog {
    pub id: String,
    pub url: String,
}

#[derive(Deserialize)]
struct Answer {
    success: bool,
    #[serde(default)]
    id: String,
    #[serde(default)]
    url: String,
    /// Allows to delete it.
    #[serde(default)]
    token: String,
    error: Option<String>,
}

/// Hides the addresses of servers and players, except those of the own computer.
pub(crate) fn hide_addresses(text: &str) -> String {
    #[allow(clippy::unwrap_used)] // A constant pattern, used by the tests.
    static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b\d{1,3}(?:\.\d{1,3}){3}\b|[0-9a-fA-F]*:[0-9a-fA-F:]*:[0-9a-fA-F:]*").unwrap()
    });
    let hidden = ADDRESS.replace_all(text, |found: &Captures<'_>| {
        match found[0].parse::<IpAddr>() {
            // `List::add` is also a valid address.
            Ok(address)
                if found[0].contains(|c: char| c.is_ascii_digit())
                    && !address.is_loopback()
                    && !address.is_unspecified() =>
            {
                "<address>".to_owned()
            }
            _ => found[0].to_owned(),
        }
    });
    hidden.into_owned()
}

fn write_lines(lines: &[Line]) -> String {
    let mut text = Vec::new();
    let mut size = 0;
    for line in lines.iter().rev().take(MAX_LINES) {
        let mut out = String::new();
        if let Some(time) = line.time {
            let seconds = time / 1000 % 86_400;
            let level = match line.level {
                Level::Debug => "DEBUG",
                Level::Info => "INFO",
                Level::Warn => "WARN",
                Level::Error => "ERROR",
            };
            let (hour, minute, second) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
            let _ = write!(out, "[{hour:02}:{minute:02}:{second:02}] [main/{level}]: ");
        }
        out.push_str(&hide_addresses(&line.text));
        size += out.len() + 1;
        if size > MAX_BYTES {
            break;
        }
        text.push(out);
    }
    text.reverse();
    text.join("\n")
}

fn read_answer(body: &[u8]) -> Result<Answer, AppError> {
    let answer: Answer = serde_json::from_slice(body)
        .map_err(|_| AppError::InvalidData("answer of mclo.gs".into()))?;
    if answer.success {
        return Ok(answer);
    }
    let message = answer.error.unwrap_or_else(|| "refused".into());
    Err(AppError::Network {
        message: format!("mclo.gs: {message}"),
        retryable: false,
    })
}

async fn send(net: &Client, site: &str, text: &str) -> Result<(SharedLog, String), AppError> {
    let body = serde_json::json!({ "content": text, "source": identity::NAME });
    let reply = net
        .call_once(&CancellationToken::new(), |http| {
            http.post(site).json(&body)
        })
        .await?;
    let answer = read_answer(&reply.body)?;
    // It is opened and copied, so it must be what the user expects.
    let plain = answer.id.chars().all(|c| c.is_ascii_alphanumeric());
    if answer.id.is_empty() || !plain || !answer.url.starts_with("https://mclo.gs/") {
        return Err(AppError::InvalidData("answer of mclo.gs".into()));
    }
    let log = SharedLog {
        id: answer.id,
        url: answer.url,
    };
    Ok((log, answer.token))
}

async fn remove(net: &Client, site: &str, id: &str, token: &str) -> Result<(), AppError> {
    let reply = net
        .call_once(&CancellationToken::new(), |http| {
            http.delete(format!("{site}/{id}")).bearer_auth(token)
        })
        .await?;
    read_answer(&reply.body).map(|_| ())
}

impl Launcher {
    /// Sends a log, or the last output of the game, to mclo.gs. Anybody with its address can read it.
    ///
    /// # Errors
    /// Unknown instance or file, an empty log, I/O or network errors.
    pub async fn share_log(&self, id: &str, log: Option<LogPlace>) -> Result<SharedLog, AppError> {
        let lines = match log {
            Some(log) => self.read_log(id, log.kind, &log.name).await?,
            None => self.console(id, 0).await?.lines,
        };
        let text = write_lines(&lines);
        if text.trim().is_empty() {
            return Err(AppError::NotFound("nothing in the log".into()));
        }
        let (log, token) = send(&self.net, SITE, &text).await?;
        lock(&self.shared_logs).insert(log.id.clone(), token);
        Ok(log)
    }

    /// Deletes a log that was sent since the app opened.
    ///
    /// # Errors
    /// An unknown log or network errors.
    pub async fn unshare_log(&self, id: &str) -> Result<(), AppError> {
        let token = lock(&self.shared_logs).get(id).cloned();
        let token = token.ok_or_else(|| AppError::NotFound(format!("log {id}")))?;
        remove(&self.net, SITE, id, &token).await?;
        lock(&self.shared_logs).remove(id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use basalt_net::NetConfig;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{body_partial_json, header, method, path},
    };

    use super::*;

    #[test]
    fn addresses_are_hidden_and_versions_are_not() {
        for (text, clean) in [
            (
                "Connecting to 203.0.113.7, 25565",
                "Connecting to <address>, 25565",
            ),
            ("from /[2001:db8::1]:25565", "from /[<address>]:25565"),
            ("127.0.0.1 and ::1", "127.0.0.1 and ::1"),
            ("[12:30:11] mod 1.21.4 a::b", "[12:30:11] mod 1.21.4 a::b"),
        ] {
            assert_eq!(hide_addresses(text), clean);
        }
    }

    #[test]
    fn long_logs_lose_their_beginning() {
        let line = |time, text: String| Line {
            level: Level::Warn,
            time,
            text,
        };
        assert_eq!(
            write_lines(&[
                line(Some(3_723_000), "a".into()),
                line(None, "\tat b".into())
            ]),
            "[01:02:03] [main/WARN]: a\n\tat b"
        );
        let many: Vec<_> = (0..MAX_LINES + 5)
            .map(|i| line(None, i.to_string()))
            .collect();
        let text = write_lines(&many);
        assert!(text.starts_with("5\n") && text.lines().count() == MAX_LINES);
        let heavy = vec![line(None, "x".repeat(1 << 20)); 12];
        assert!(write_lines(&heavy).len() <= MAX_BYTES);
    }

    #[tokio::test]
    async fn logs_are_sent_once_and_can_be_deleted() {
        let server = MockServer::start().await;
        let answer = |body: &str| ResponseTemplate::new(200).set_body_string(body);
        Mock::given(method("POST"))
            .and(path("/1/log"))
            .and(body_partial_json(serde_json::json!({ "content": "hola" })))
            .respond_with(answer(
                r#"{"success":true,"id":"Ab1","url":"https://mclo.gs/Ab1","token":"t0"}"#,
            ))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(body_partial_json(serde_json::json!({ "content": "mal" })))
            .respond_with(answer(
                r#"{"success":true,"id":"a","url":"https://example.com","token":"t"}"#,
            ))
            .mount(&server)
            .await;
        Mock::given(method("DELETE"))
            .and(path("/1/log/Ab1"))
            .and(header("authorization", "Bearer t0"))
            .respond_with(answer(r#"{"success":true}"#))
            .expect(1)
            .mount(&server)
            .await;
        let net = Client::new(NetConfig {
            https_only: false,
            ..Default::default()
        })
        .unwrap();
        let site = format!("{}/1/log", server.uri());
        let (log, token) = send(&net, &site, "hola").await.unwrap();
        assert_eq!(log.url, "https://mclo.gs/Ab1");
        assert!(send(&net, &site, "mal").await.is_err());
        remove(&net, &site, &log.id, &token).await.unwrap();
        assert!(read_answer(br#"{"success":false,"error":"no"}"#).is_err());
    }
}
