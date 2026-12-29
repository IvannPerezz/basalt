//! Turns what each loader publishes into a version JSON the launcher can store.

use basalt_core::error::AppError;
use basalt_minecraft::library::Coordinate;
use basalt_net::Client;
use futures::{StreamExt, TryStreamExt};
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

const DEFAULT_REPOSITORY: &str = "https://libraries.minecraft.net/";

/// SHA-1 that Maven repositories publish next to each file.
pub(crate) async fn published_sha1(
    net: &Client,
    url: &str,
    cancel: &CancellationToken,
) -> Result<Option<String>, AppError> {
    let address = format!("{url}.sha1");
    let reply = net.call(cancel, |http| http.get(&address)).await?;
    let text = String::from_utf8_lossy(&reply.body);
    let digest = text.split_whitespace().next().unwrap_or_default();
    let valid = reply.status == 200 && is_sha1(digest);
    Ok(valid.then(|| digest.to_ascii_lowercase()))
}

fn is_sha1(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Gives the version our own id and its parent, and a digest to every library that lacks one.
pub(crate) async fn normalize(
    mut version: Value,
    id: &str,
    game: &str,
    net: &Client,
    cancel: &CancellationToken,
) -> Result<Value, AppError> {
    let invalid = || AppError::InvalidData(format!("{id}: malformed version"));
    let object = version.as_object_mut().ok_or_else(invalid)?;
    object.insert("id".into(), id.into());
    object.insert("inheritsFrom".into(), game.into());
    // The parent provides the game JAR.
    object.remove("jar");
    let libraries = match object.remove("libraries") {
        Some(Value::Array(libraries)) => libraries,
        _ => return Err(invalid()),
    };
    let libraries: Vec<Value> = futures::stream::iter(
        libraries
            .into_iter()
            // Old installers repeat the native code of the game, without its addresses.
            .filter(|l| l.get("natives").is_none() || l.get("downloads").is_some())
            .map(|library| with_digest(library, net, cancel)),
    )
    .buffered(8)
    .try_collect()
    .await?;
    object.insert("libraries".into(), libraries.into());
    Ok(version)
}

async fn with_digest(
    mut library: Value,
    net: &Client,
    cancel: &CancellationToken,
) -> Result<Value, AppError> {
    if library.get("downloads").is_some() || library.get("sha1").is_some() {
        return Ok(library);
    }
    let name = library
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::InvalidData("library without name".into()))?;
    let path = name.parse::<Coordinate>()?.path();
    let repository = library
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or(DEFAULT_REPOSITORY);
    let url = format!("{}/{path}", repository.trim_end_matches('/'));
    let published = published_sha1(net, &url, cancel).await?;
    // Forge lists the digest of the JAR first and that of its compressed form second.
    let listed = library
        .pointer("/checksums/0")
        .and_then(Value::as_str)
        .filter(|d| is_sha1(d));
    match published.or_else(|| listed.map(Into::into)) {
        Some(digest) => library["sha1"] = digest.into(),
        None => tracing::warn!(name, "no digest published, the file cannot be verified"),
    }
    Ok(library)
}

/// Library that is already on disk because it came inside an installer.
pub(crate) fn local_library(name: &str, sha1: &str, size: u64) -> Result<Value, AppError> {
    let path = name.parse::<Coordinate>()?.path();
    Ok(json!({
        "name": name,
        "downloads": { "artifact": { "path": path, "sha1": sha1, "size": size, "url": "" } },
    }))
}
