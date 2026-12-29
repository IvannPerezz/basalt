//! What Discord shows while playing, if the user wants it: the version of the game and since when.
//! Never the name of the instance, the world or the server.

use std::{io, time::Duration};

use basalt_core::identity;
use serde_json::{Value, json};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::watch,
};

use crate::{Activity, Launcher, lock};

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;
const MAX_ANSWER: u32 = 64 << 10;
/// Discord may be opened later.
const AGAIN: Duration = Duration::from_secs(15);
const ANSWER: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Playing {
    /// Unix time in seconds.
    pub since: u64,
    pub game: String,
    pub loader: Option<&'static str>,
}

impl Playing {
    fn activity(&self) -> Value {
        let mut activity = json!({
            "details": format!("Minecraft {}", self.game),
            "timestamps": { "start": self.since },
        });
        // Discord refuses empty texts.
        if let Some(loader) = self.loader {
            activity["state"] = loader.into();
        }
        activity
    }
}

/// Whether this build has an application of Discord.
#[must_use]
pub fn has_discord() -> bool {
    !identity::DISCORD_APP_ID.is_empty()
}

trait Channel: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Channel for T {}

struct Discord<C>(C);

impl<C: Channel> Discord<C> {
    async fn start(channel: C, id: &str) -> io::Result<Self> {
        let mut discord = Self(channel);
        discord
            .ask(HANDSHAKE, &json!({ "v": 1, "client_id": id }))
            .await?;
        Ok(discord)
    }

    async fn show(&mut self, playing: Option<&Playing>, number: u64) -> io::Result<()> {
        let request = json!({
            "cmd": "SET_ACTIVITY",
            "nonce": number.to_string(),
            "args": {
                "pid": std::process::id(),
                "activity": playing.map(Playing::activity),
            },
        });
        self.ask(FRAME, &request).await
    }

    async fn send(&mut self, kind: u32, body: &[u8]) -> io::Result<()> {
        let length = u32::try_from(body.len()).map_err(io::Error::other)?;
        let mut frame = Vec::with_capacity(body.len() + 8);
        frame.extend(kind.to_le_bytes());
        frame.extend(length.to_le_bytes());
        frame.extend(body);
        self.0.write_all(&frame).await?;
        self.0.flush().await
    }

    /// Sends something and waits for its answer.
    async fn ask(&mut self, kind: u32, body: &Value) -> io::Result<()> {
        self.send(kind, body.to_string().as_bytes()).await?;
        let answer = async {
            loop {
                let kind = self.0.read_u32_le().await?;
                let length = self.0.read_u32_le().await?;
                if length > MAX_ANSWER {
                    return Err(io::Error::other("a very long answer"));
                }
                let mut body = vec![0; length as usize];
                self.0.read_exact(&mut body).await?;
                match kind {
                    PING => self.send(PONG, &body).await?,
                    CLOSE => return Err(io::Error::other("Discord refused it")),
                    _ => return Ok(()),
                }
            }
        };
        tokio::time::timeout(ANSWER, answer)
            .await
            .map_err(io::Error::from)?
    }
}

#[cfg(windows)]
async fn connect() -> io::Result<impl Channel> {
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    for number in 0..10 {
        let name = format!(r"\\.\pipe\discord-ipc-{number}");
        match tokio::net::windows::named_pipe::ClientOptions::new().open(name) {
            Ok(pipe) => return Ok(pipe),
            Err(error) => last = error,
        }
    }
    Err(last)
}

#[cfg(unix)]
async fn connect() -> io::Result<impl Channel> {
    let folder = ["XDG_RUNTIME_DIR", "TMPDIR"]
        .iter()
        .find_map(std::env::var_os)
        .map_or_else(|| "/tmp".into(), std::path::PathBuf::from);
    let mut last = io::Error::from(io::ErrorKind::NotFound);
    // Flatpak and Snap keep it inside a folder of theirs.
    for inside in ["", "app/com.discordapp.Discord", "snap.discord"] {
        for number in 0..10 {
            let name = folder.join(inside).join(format!("discord-ipc-{number}"));
            match tokio::net::UnixStream::connect(name).await {
                Ok(socket) => return Ok(socket),
                Err(error) => last = error,
            }
        }
    }
    Err(last)
}

/// Follows what is being played until nobody can change it.
async fn follow(mut playing: watch::Receiver<Option<Playing>>) {
    let mut discord = None;
    let mut number = 0;
    loop {
        let now = playing.borrow_and_update().clone();
        number += 1;
        let result = async {
            if now.is_some() && discord.is_none() {
                discord = Some(Discord::start(connect().await?, identity::DISCORD_APP_ID).await?);
            }
            if let Some(discord) = &mut discord {
                discord.show(now.as_ref(), number).await?;
            }
            Ok::<_, io::Error>(())
        };
        let failed = result.await.is_err();
        if failed || now.is_none() {
            // Closing it also removes what was shown.
            discord = None;
        }
        tokio::select! {
            change = playing.changed() => if change.is_err() { return },
            () = tokio::time::sleep(AGAIN), if failed && now.is_some() => {}
        }
    }
}

/// Tells Discord what is being played. Nothing starts until there is something to tell.
#[derive(Default)]
pub(crate) struct Presence(Option<watch::Sender<Option<Playing>>>);

impl Presence {
    fn set(&mut self, playing: Option<Playing>) {
        match &self.0 {
            Some(sender) => {
                sender.send_if_modified(|now| {
                    let changed = *now != playing;
                    *now = playing;
                    changed
                });
            }
            None if playing.is_some() => {
                let (sender, receiver) = watch::channel(playing);
                tokio::spawn(follow(receiver));
                self.0 = Some(sender);
            }
            None => {}
        }
    }
}

impl Launcher {
    /// The last game that was opened, if the user wants to show it.
    fn playing(&self) -> Option<Playing> {
        if !self.store.settings().ok()?.discord {
            return None;
        }
        let (id, since) = lock(&self.active)
            .iter()
            .filter_map(|(id, active)| match active.activity {
                Some(Activity::Running { since, .. }) => Some((id.clone(), since)),
                _ => None,
            })
            .max_by_key(|(_, since)| *since)?;
        let instance = self.store.get(&id).ok()?;
        Some(Playing {
            since,
            game: instance.game,
            loader: instance.loader.map(|loader| loader.kind.name()),
        })
    }

    pub(crate) fn show_playing(&self) {
        // The tests never talk to the Discord of who runs them.
        if has_discord() && !cfg!(test) {
            let playing = self.playing();
            lock(&self.presence).set(playing);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Settings,
        tests::{create, open},
    };

    async fn frame(channel: &mut (impl Channel + 'static)) -> (u32, Value) {
        let kind = channel.read_u32_le().await.unwrap();
        let length = channel.read_u32_le().await.unwrap();
        let mut body = vec![0; length as usize];
        channel.read_exact(&mut body).await.unwrap();
        (kind, serde_json::from_slice(&body).unwrap())
    }

    async fn answer(channel: &mut (impl Channel + 'static), kind: u32) {
        let mut bytes = kind.to_le_bytes().to_vec();
        bytes.extend(2_u32.to_le_bytes());
        bytes.extend(b"{}");
        channel.write_all(&bytes).await.unwrap();
    }

    #[tokio::test]
    async fn discord_receives_what_is_played() {
        let (ours, mut theirs) = tokio::io::duplex(1024);
        let server = tokio::spawn(async move {
            let (kind, hello) = frame(&mut theirs).await;
            assert_eq!((kind, &hello["client_id"]), (HANDSHAKE, &"7".into()));
            answer(&mut theirs, FRAME).await;
            let (kind, shown) = frame(&mut theirs).await;
            assert_eq!((kind, &shown["cmd"]), (FRAME, &"SET_ACTIVITY".into()));
            answer(&mut theirs, PING).await;
            assert_eq!(frame(&mut theirs).await.0, PONG);
            answer(&mut theirs, FRAME).await;
            let (_, empty) = frame(&mut theirs).await;
            answer(&mut theirs, CLOSE).await;
            (shown["args"]["activity"].clone(), empty)
        });
        let playing = Playing {
            since: 5,
            game: "1.21.4".into(),
            loader: Some("Fabric"),
        };
        let mut discord = Discord::start(ours, "7").await.unwrap();
        discord.show(Some(&playing), 1).await.unwrap();
        assert!(discord.show(None, 2).await.is_err());
        let (shown, empty) = server.await.unwrap();
        let expected = json!({
            "details": "Minecraft 1.21.4", "state": "Fabric", "timestamps": { "start": 5 },
        });
        assert_eq!(shown, expected);
        assert!(empty["args"]["activity"].is_null());
    }

    #[tokio::test]
    async fn nothing_is_told_unless_the_user_wants_it() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let id = create(&launcher, "Secreto").id;
        let running = Activity::Running {
            since: 9,
            offline: false,
            rosetta: false,
        };
        launcher.reserve(&id, Some(running)).unwrap();
        assert_eq!(launcher.playing(), None);
        let settings = Settings {
            discord: true,
            ..Default::default()
        };
        launcher.save_settings(&settings).unwrap();
        let playing = launcher.playing().unwrap();
        assert_eq!((playing.since, playing.game.as_str()), (9, "26.4.1"));
        assert!(!playing.activity().to_string().contains("Secreto"));
    }
}
