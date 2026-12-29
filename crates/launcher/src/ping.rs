//! Asks a server how it is, like the list of the game does.

use std::time::{Duration, Instant};

use basalt_core::error::AppError;
use hickory_resolver::{TokioResolver, proto::rr::RData};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

const PATIENCE: Duration = Duration::from_secs(6);
const RESOLVING: Duration = Duration::from_secs(3);
const DEFAULT_PORT: u16 = 25565;
/// The game allows 32767 characters. The icon is most of it.
const MAX_ANSWER: usize = 256 << 10;
const MAX_MOTD: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ServerStatus {
    /// Its message, without colors.
    pub motd: String,
    pub version: String,
    pub online: i32,
    pub max: i32,
    pub ping_ms: u32,
    /// `data:` address of a PNG.
    pub icon: Option<String>,
}

/// Address of a server as the player writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Address {
    pub host: String,
    pub port: Option<u16>,
}

impl Address {
    pub fn parse(text: &str) -> Result<Self, AppError> {
        let bad = || AppError::InvalidInput("address of the server".into());
        let text = text.trim();
        let (host, port) = match text.strip_prefix('[') {
            Some(rest) => {
                let (host, after) = rest.split_once(']').ok_or_else(bad)?;
                host.parse::<std::net::Ipv6Addr>().map_err(|_| bad())?;
                (host, after.strip_prefix(':'))
            }
            // More than one colon is an IPv6 address without a port.
            None if text.matches(':').count() == 1 => {
                let (host, port) = text.split_once(':').ok_or_else(bad)?;
                (host, Some(port))
            }
            None => (text, None),
        };
        let port = match port {
            Some(port) => Some(port.parse().ok().filter(|p| *p != 0).ok_or_else(bad)?),
            None => None,
        };
        let is_name = host
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'));
        // It ends in the command line of the game: it must not look like one of its options.
        if host.is_empty() || host.len() > 253 || !is_name || host.starts_with('-') {
            return Err(bad());
        }
        Ok(Self {
            host: host.into(),
            port,
        })
    }

    /// Where it really is: many servers publish their port in the DNS.
    pub async fn resolve(&self) -> (String, u16) {
        let direct = || (self.host.clone(), self.port.unwrap_or(DEFAULT_PORT));
        if self.port.is_some() || self.host.parse::<std::net::IpAddr>().is_ok() {
            return direct();
        }
        let published = async {
            let resolver = TokioResolver::builder_tokio().ok()?.build().ok()?;
            let name = format!("_minecraft._tcp.{}.", self.host.trim_end_matches('.'));
            let answer = resolver.srv_lookup(name).await.ok()?;
            answer
                .answers()
                .iter()
                .find_map(|record| match &record.data {
                    RData::SRV(srv) => {
                        let host = srv.target.to_utf8();
                        let host = host.trim_end_matches('.').to_owned();
                        (!host.is_empty() && srv.port != 0).then_some((host, srv.port))
                    }
                    _ => None,
                })
        };
        timeout(RESOLVING, published)
            .await
            .ok()
            .flatten()
            .unwrap_or_else(direct)
    }
}

fn put_varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push(value.to_le_bytes()[0] | 0x80);
        value >>= 7;
    }
    out.push(value.to_le_bytes()[0]);
}

fn packet(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    put_varint(&mut out, u32::try_from(body.len()).unwrap_or(0));
    out.extend(body);
    out
}

fn strange() -> AppError {
    AppError::InvalidData("answer of the server".into())
}

async fn varint(stream: &mut TcpStream) -> Result<usize, AppError> {
    let mut value = 0;
    for shift in (0..35).step_by(7) {
        let byte = stream.read_u8().await?;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return usize::try_from(value).map_err(|_| strange());
        }
    }
    Err(strange())
}

fn take_varint(bytes: &mut &[u8]) -> Result<usize, AppError> {
    let mut value = 0;
    for shift in (0..35).step_by(7) {
        let (byte, rest) = bytes.split_first().ok_or_else(strange)?;
        *bytes = rest;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return usize::try_from(value).map_err(|_| strange());
        }
    }
    Err(strange())
}

async fn receive(stream: &mut TcpStream) -> Result<Vec<u8>, AppError> {
    let length = varint(stream).await?;
    if length > MAX_ANSWER {
        return Err(strange());
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).await?;
    Ok(body)
}

/// Text of a message, which can be plain or in pieces with their own style.
fn plain(message: &Value, out: &mut String, depth: usize) {
    if depth > 16 || out.len() > MAX_MOTD * 4 {
        return;
    }
    match message {
        Value::String(text) => out.push_str(text),
        Value::Array(pieces) => pieces.iter().for_each(|p| plain(p, out, depth + 1)),
        Value::Object(piece) => {
            for part in ["text", "extra"] {
                if let Some(inside) = piece.get(part) {
                    plain(inside, out, depth + 1);
                }
            }
        }
        _ => {}
    }
}

/// Leaves out the codes of color, and the spaces that center the text.
fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '§' => {
                chars.next();
            }
            c if c.is_whitespace() => {
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            c if !c.is_control() => out.push(c),
            _ => {}
        }
    }
    out.trim().chars().take(MAX_MOTD).collect()
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Answer {
    description: Value,
    version: Named,
    players: Players,
    favicon: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Named {
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Players {
    online: i32,
    max: i32,
}

pub(crate) async fn ping(address: &Address) -> Result<ServerStatus, AppError> {
    let unreachable = |message: String| AppError::Network {
        message,
        retryable: true,
    };
    let (host, port) = address.resolve().await;
    let work = async {
        let mut stream = TcpStream::connect((host.as_str(), port)).await?;
        stream.set_nodelay(true)?;
        let name = address.host.as_bytes();
        let mut hello = vec![0];
        // The version of the protocol that means "I only want to know which one is yours".
        put_varint(&mut hello, u32::MAX);
        put_varint(&mut hello, u32::try_from(name.len()).unwrap_or(0));
        hello.extend(name);
        hello.extend(port.to_be_bytes());
        hello.push(1);
        stream
            .write_all(&[packet(&hello), packet(&[0])].concat())
            .await?;
        let body = receive(&mut stream).await?;
        let mut body = body.as_slice();
        if take_varint(&mut body)? != 0 {
            return Err(strange());
        }
        let length = take_varint(&mut body)?;
        let json = body.get(..length).ok_or_else(strange)?;
        let answer: Answer = serde_json::from_slice(json).map_err(|_| strange())?;

        let sent = Instant::now();
        stream
            .write_all(&packet(&[&[1][..], &[0; 8]].concat()))
            .await?;
        receive(&mut stream).await?;
        let ping_ms = u32::try_from(sent.elapsed().as_millis()).unwrap_or(u32::MAX);
        let mut motd = String::new();
        plain(&answer.description, &mut motd, 0);
        Ok(ServerStatus {
            motd: clean(&motd),
            version: clean(&answer.version.name),
            online: answer.players.online,
            max: answer.players.max,
            ping_ms,
            icon: answer.favicon.and_then(|icon| {
                let data = icon.strip_prefix("data:image/png;base64,")?;
                crate::places::picture(&data.replace('\n', ""))
            }),
        })
    };
    match timeout(PATIENCE, work).await {
        Ok(Err(AppError::Io(error))) => Err(unreachable(error.to_string())),
        Ok(result) => result,
        Err(_) => Err(unreachable("the server did not answer in time".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    #[test]
    fn understands_addresses() {
        let of = |text| Address::parse(text).map(|a| (a.host, a.port)).ok();
        assert_eq!(
            of(" mc.example.com "),
            Some(("mc.example.com".into(), None))
        );
        assert_eq!(of("a.b:25566"), Some(("a.b".into(), Some(25566))));
        assert_eq!(of("[::1]:7"), Some(("::1".into(), Some(7))));
        assert_eq!(of("::1"), Some(("::1".into(), None)));
        for bad in [
            "", ":1", "a:0", "a:99999", "a:b", "--demo", "a b", "a/b", "[x]:1", "a\n",
        ] {
            // A line break at the end is only space.
            assert_eq!(of(bad).is_some(), bad == "a\n", "{bad:?}");
        }
    }

    #[test]
    fn cleans_messages() {
        let message = serde_json::json!({
            "text": "§aHi ", "extra": [{ "text": "  §lyou" }, "\nthere", { "extra": ["!"] }]
        });
        let mut out = String::new();
        plain(&message, &mut out, 0);
        assert_eq!(clean(&out), "Hi you there!");
    }

    async fn server(answer: Vec<u8>) -> Address {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let hello = receive(&mut stream).await.unwrap();
            assert_eq!(hello.last(), Some(&1));
            receive(&mut stream).await.unwrap();
            stream.write_all(&answer).await.unwrap();
            if let Ok(question) = receive(&mut stream).await {
                stream.write_all(&packet(&question)).await.unwrap();
            }
        });
        Address {
            host: "127.0.0.1".into(),
            port: Some(port),
        }
    }

    fn answer(json: &str) -> Vec<u8> {
        let mut body = vec![0];
        put_varint(&mut body, u32::try_from(json.len()).unwrap());
        body.extend(json.as_bytes());
        packet(&body)
    }

    #[tokio::test]
    async fn asks_how_a_server_is() {
        let json = r#"{"version":{"name":"Paper 26.4.1","protocol":800},"players":{"max":20,"online":3},
            "description":"§6Hello","favicon":"data:image/png;base64,not a picture"}"#;
        let status = ping(&server(answer(json)).await).await.unwrap();
        assert_eq!((status.online, status.max), (3, 20));
        assert_eq!((&*status.motd, &*status.version), ("Hello", "Paper 26.4.1"));
        assert_eq!(status.icon, None);
    }

    #[tokio::test]
    async fn survives_strange_servers() {
        let mut huge = Vec::new();
        put_varint(&mut huge, u32::MAX);
        for bad in [answer("not json"), huge, vec![0xff; 9], packet(&[7])] {
            let result = ping(&server(bad).await).await;
            assert!(
                matches!(result, Err(AppError::InvalidData(_))),
                "{result:?}"
            );
        }
        let nobody = ping(&Address::parse("127.0.0.1:1").unwrap()).await;
        assert!(matches!(nobody, Err(AppError::Network { .. })));
    }
}
