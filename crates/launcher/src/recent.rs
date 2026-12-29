//! Worlds and servers that were played lately, for the home page.

use std::{io::Read, path::Path, sync::LazyLock};

use basalt_core::error::AppError;
use basalt_minecraft::output;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::{Launcher, PlayTarget, blocking, ping::Address, places::newest_worlds};

/// How many are shown, and how many instances are looked at.
const SHOWN: usize = 6;
const LOOKED_AT: usize = 12;
const KEPT_SERVERS: usize = 20;
/// Most of the output of the game that is read.
const MAX_OUTPUT: u64 = 32 << 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct RecentPlace {
    /// Identifier of its instance.
    pub instance: String,
    pub target: PlayTarget,
    pub name: String,
    /// `data:` address of a PNG.
    pub icon: Option<String>,
    /// Unix time in seconds.
    pub played: u64,
}

/// A server that the player joined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Joined {
    pub instance: String,
    pub address: String,
    pub at: u64,
}

/// Servers that the output of the game names, with the time in seconds if it is known.
fn joined(output: &Path) -> Result<Vec<(String, Option<u64>)>, AppError> {
    #[allow(clippy::unwrap_used)] // A constant pattern, used by the tests.
    static LINE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:^|: )Connecting to ([^\s,]+), (\d{1,5})$").unwrap());
    let mut bytes = Vec::new();
    std::fs::File::open(output)?
        .take(MAX_OUTPUT)
        .read_to_end(&mut bytes)?;
    let (lines, _) = output::parse(&bytes, true);
    Ok(lines
        .iter()
        .filter_map(|line| {
            let found = LINE.captures(&line.text)?;
            // Older versions end the name with a dot.
            let host = found[1].trim_end_matches('.');
            let port: u16 = found[2].parse().ok()?;
            let host = if host.contains(':') {
                format!("[{host}]")
            } else {
                host.to_owned()
            };
            let address = match port {
                25565 => host,
                _ => format!("{host}:{port}"),
            };
            Address::parse(&address).ok()?;
            Some((address, line.time.map(|ms| ms / 1000)))
        })
        .collect())
}

/// Newest first, each one once.
fn remember(known: &mut Vec<Joined>, new: Joined) {
    known.retain(|one| one.instance != new.instance || one.address != new.address);
    known.push(new);
    known.sort_by_key(|one| std::cmp::Reverse(one.at));
    known.truncate(KEPT_SERVERS);
}

impl Launcher {
    /// Learns from the output of the game which servers were joined.
    pub(crate) async fn remember_servers(&self, id: &str, end: u64) {
        let result = async {
            let output = self.dirs.run(id)?.join("game.log");
            let found = blocking(move || joined(&output)).await?;
            if found.is_empty() {
                return Ok(());
            }
            let mut known = self.store.joined()?;
            for (address, at) in found {
                let one = Joined {
                    instance: id.into(),
                    address,
                    at: at.unwrap_or(end),
                };
                remember(&mut known, one);
            }
            self.store.set_joined(&known)
        };
        if let Err::<(), AppError>(error) = result.await {
            tracing::warn!(id, %error, "the servers that were joined are not known");
        }
    }

    /// Worlds and servers of every instance, the last one played first.
    ///
    /// # Errors
    /// Database errors.
    pub async fn recent_places(&self) -> Result<Vec<RecentPlace>, AppError> {
        let mut instances = self.store.list()?;
        let mut places = Vec::new();
        for one in self.store.joined()? {
            if !instances.iter().any(|i| i.id == one.instance) {
                continue;
            }
            let game = self.dirs.instance(&one.instance)?;
            let address = one.address.clone();
            // A list that cannot be read only leaves it without name.
            let listed = blocking(move || crate::places::list_servers(&game)).await;
            let listed = listed.unwrap_or_default();
            let listed = listed.into_iter().find(|server| {
                server.address.eq_ignore_ascii_case(&address)
                    || server
                        .address
                        .eq_ignore_ascii_case(&format!("{address}:25565"))
            });
            let (name, icon) = listed.map_or((String::new(), None), |s| (s.name, s.icon));
            places.push(RecentPlace {
                instance: one.instance,
                name: if name.is_empty() {
                    one.address.clone()
                } else {
                    name
                },
                target: PlayTarget::Server {
                    address: one.address,
                },
                icon,
                played: one.at,
            });
        }
        let released = self.releases().await;
        // One that was imported can have worlds without having been played here.
        instances.retain(|one| crate::places::opens_worlds(&released, &one.game));
        instances.sort_by_key(|one| std::cmp::Reverse(one.last_played));
        for one in instances.into_iter().take(LOOKED_AT) {
            let game = self.dirs.instance(&one.id)?;
            let worlds = blocking(move || Ok(newest_worlds(&game, SHOWN))).await?;
            places.extend(worlds.into_iter().filter_map(|world| {
                Some(RecentPlace {
                    instance: one.id.clone(),
                    played: world.last_played?,
                    name: world.name,
                    icon: world.icon,
                    target: PlayTarget::World {
                        folder: world.folder,
                    },
                })
            }));
        }
        places.sort_by_key(|place| std::cmp::Reverse(place.played));
        places.truncate(SHOWN);
        Ok(places)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::tests::{create, open};

    #[tokio::test]
    async fn servers_come_from_the_output_of_the_game() {
        let dir = tempfile::tempdir().unwrap();
        let launcher = open(dir.path());
        let id = create(&launcher, "A").id;
        let run = launcher.dirs.run(&id).unwrap();
        fs::create_dir_all(&run).unwrap();
        fs::write(
            run.join("game.log"),
            "<log4j:Event logger=\"a\" timestamp=\"1700000000123\" level=\"INFO\" thread=\"b\">\n\
             <log4j:Message><![CDATA[Connecting to play.example., 25565]]></log4j:Message>\n\
             </log4j:Event>\n\
             [12:00:00] [Render thread/INFO]: Connecting to 2001:db8::1, 25570\n\
             [12:00:00] [Render thread/INFO]: <x> Connecting to a b, 1\n\
             [12:00:00] [Render thread/INFO]: Connecting to --demo, 25565\n",
        )
        .unwrap();
        for _ in 0..2 {
            launcher.remember_servers(&id, 1_800_000_000).await;
        }
        launcher
            .save_server(&id, None, "Mi servidor", "Play.example")
            .await
            .unwrap();
        let places = launcher.recent_places().await.unwrap();
        let seen: Vec<_> = places.iter().map(|p| (p.name.as_str(), p.played)).collect();
        assert_eq!(
            seen,
            [
                ("[2001:db8::1]:25570", 1_800_000_000),
                ("Mi servidor", 1_700_000_000)
            ]
        );
        launcher.delete(&id).await.unwrap();
        assert!(launcher.recent_places().await.unwrap().is_empty());
    }
}
