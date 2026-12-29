//! Reading `.mrpack` files, as described in
//! <https://support.modrinth.com/en/articles/8802351-modrinth-modpack-format-mrpack>.

use std::{
    collections::{BTreeMap, HashMap},
    io::Read,
    path::{Component, Path},
};

use basalt_core::{
    archive::{Limits, read_zip},
    error::AppError,
    paths::safe_join,
};
use basalt_loaders::Loader;
use reqwest::Url;
use serde::Deserialize;
use sha1::{Digest, Sha1};

use crate::{DISABLED, INDEX};

/// Places where the format allows files to be. Anything else could be changed by anyone.
const HOSTS: &[&str] = &[
    "cdn.modrinth.com",
    "github.com",
    "raw.githubusercontent.com",
    "gitlab.com",
];
/// In the order in which they are applied. The ones for servers are ignored.
const OVERRIDES: &[&str] = &["overrides/", "client-overrides/"];
/// Folders where a file can be disabled.
const CONTENT: &[&str] = &["mods/", "resourcepacks/", "shaderpacks/"];
const MAX_INDEX: u64 = 32 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack {
    pub name: String,
    pub version: String,
    pub summary: Option<String>,
    pub game: String,
    pub loader: Option<(Loader, String)>,
    /// Sorted by path, and each path only once.
    pub files: Vec<PackFile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackFile {
    /// Inside the game folder, with `/` and as if it was enabled.
    pub path: String,
    pub enabled: bool,
    /// The author lets the player choose.
    pub optional: bool,
    pub sha1: String,
    pub size: u64,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Remote {
        url: String,
        sha512: String,
        /// Project in Modrinth, when the address says it.
        project: Option<String>,
    },
    /// Name of the entry in the pack.
    Inside(String),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Index {
    format_version: u32,
    game: String,
    version_id: String,
    name: String,
    summary: Option<String>,
    files: Vec<IndexFile>,
    dependencies: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexFile {
    path: String,
    hashes: Hashes,
    env: Option<Env>,
    downloads: Vec<String>,
    file_size: u64,
}

#[derive(Deserialize)]
struct Hashes {
    sha1: String,
    sha512: String,
}

#[derive(Deserialize)]
struct Env {
    client: Option<Side>,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Side {
    Required,
    Optional,
    Unsupported,
}

fn invalid(why: impl std::fmt::Display) -> AppError {
    AppError::InvalidData(format!("modpack: {why}"))
}

/// Whether files can be downloaded from there.
#[must_use]
pub fn is_allowed(url: &Url) -> bool {
    url.scheme() == "https" && url.host_str().is_some_and(|host| HOSTS.contains(&host))
}

/// The same path written in only one way, or an error if it leaves the game folder.
fn clean(path: &str) -> Result<String, AppError> {
    let safe = safe_join(Path::new(""), path)?;
    let parts: Vec<&str> = safe
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => name.to_str(),
            _ => None,
        })
        .collect();
    if parts.is_empty() {
        return Err(AppError::UnsafePath(path.into()));
    }
    Ok(parts.join("/"))
}

/// `https://cdn.modrinth.com/data/<project>/versions/<version>/<file>`. In old files the version
/// is its number, not its identifier.
fn project(url: &Url) -> Option<String> {
    let parts: Vec<&str> = url.path_segments()?.collect();
    match parts[..] {
        ["data", project, "versions", _, _] => Some(project.into()),
        _ => None,
    }
}

fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn remote(file: IndexFile, allowed: &dyn Fn(&Url) -> bool) -> Result<Option<PackFile>, AppError> {
    let side = file.env.and_then(|env| env.client);
    if side == Some(Side::Unsupported) {
        return Ok(None);
    }
    let path = clean(&file.path)?;
    if !is_hex(&file.hashes.sha1, 40) || !is_hex(&file.hashes.sha512, 128) {
        return Err(invalid(format!("wrong hash of {path}")));
    }
    let urls = file.downloads.iter().filter_map(|url| Url::parse(url).ok());
    let Some(url) = urls.clone().find(|url| allowed(url)) else {
        let host = urls.filter_map(|url| url.host_str().map(Into::into)).next();
        return Err(AppError::ForbiddenHost(host.unwrap_or(path)));
    };
    Ok(Some(PackFile {
        path,
        enabled: true,
        optional: side == Some(Side::Optional),
        sha1: file.hashes.sha1.to_lowercase(),
        size: file.file_size,
        origin: Origin::Remote {
            sha512: file.hashes.sha512.to_lowercase(),
            project: project(&url),
            url: url.into(),
        },
    }))
}

/// Loader and version of the game, by the names of the format.
fn versions(
    mut wanted: BTreeMap<String, String>,
) -> Result<(String, Option<(Loader, String)>), AppError> {
    let game = wanted.remove("minecraft");
    let game = game.ok_or_else(|| invalid("no version of the game"))?;
    let mut loader = None;
    for (name, version) in wanted {
        let kind = match name.as_str() {
            "fabric-loader" => Loader::Fabric,
            "quilt-loader" => Loader::Quilt,
            "forge" => Loader::Forge,
            "neoforge" => Loader::NeoForge,
            // It would not work without it.
            _ => return Err(invalid(format!("it needs {name}, which is unknown"))),
        };
        if loader.replace((kind, version)).is_some() {
            return Err(invalid("two mod loaders"));
        }
    }
    Ok((game, loader))
}

/// Reads and checks a whole pack, without writing anything.
///
/// `allowed` decides where files can come from. It is [`is_allowed`] except in tests.
///
/// # Errors
/// Damaged packs, paths that leave the game folder, places that are not allowed or I/O errors.
pub fn read(path: &Path, allowed: &dyn Fn(&Url) -> bool) -> Result<Pack, AppError> {
    let mut index = None;
    // By path in lowercase, because Windows and macOS do not tell them apart.
    let mut inside: HashMap<String, (usize, PackFile)> = HashMap::new();
    let wanted = |name: &str| name == INDEX || OVERRIDES.iter().any(|root| name.starts_with(root));
    read_zip(path, Limits::default(), wanted, |name, reader| {
        if name == INDEX {
            let mut bytes = Vec::new();
            reader.take(MAX_INDEX).read_to_end(&mut bytes)?;
            index = Some(serde_json::from_slice::<Index>(&bytes).map_err(invalid)?);
            return Ok(());
        }
        let found = OVERRIDES
            .iter()
            .enumerate()
            .find_map(|(order, root)| Some((order, name.strip_prefix(root)?)));
        let Some((order, inner)) = found else {
            return Ok(());
        };
        let mut path = clean(inner)?;
        let mut enabled = true;
        if CONTENT.iter().any(|folder| path.starts_with(folder))
            && let Some(plain) = path.strip_suffix(DISABLED)
        {
            (path, enabled) = (plain.into(), false);
        }
        let (mut hasher, mut size) = (Sha1::new(), 0);
        let mut buffer = vec![0; 1 << 16];
        loop {
            let read = reader.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
            size += read as u64;
        }
        let key = path.to_lowercase();
        if inside.get(&key).is_none_or(|(other, _)| *other <= order) {
            let file = PackFile {
                path,
                enabled,
                optional: false,
                sha1: hex::encode(hasher.finalize()),
                size,
                origin: Origin::Inside(name.into()),
            };
            inside.insert(key, (order, file));
        }
        Ok(())
    })?;
    let index = index.ok_or_else(|| invalid(format!("no {INDEX}")))?;
    if index.format_version != 1 || index.game != "minecraft" {
        return Err(invalid("unknown format"));
    }
    let (game, loader) = versions(index.dependencies)?;
    let mut files = HashMap::new();
    for file in index.files {
        if let Some(file) = remote(file, allowed)? {
            files.insert(file.path.to_lowercase(), file);
        }
    }
    // What comes inside is copied after downloading the rest.
    files.extend(inside.into_iter().map(|(key, (_, file))| (key, file)));
    let mut files: Vec<PackFile> = files.into_values().collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Pack {
        name: index.name,
        version: index.version_id,
        summary: index.summary.filter(|text| !text.trim().is_empty()),
        game,
        loader,
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    fn file(path: &str, url: &str, client: &str) -> String {
        format!(
            r#"{{"path":"{path}","hashes":{{"sha1":"{}","sha512":"{}"}},"downloads":["{url}"],
            "env":{{"client":"{client}","server":"required"}},"fileSize":3}}"#,
            "a".repeat(40),
            "b".repeat(128)
        )
    }

    fn pack(files: &[String], needs: &str, inside: &[(&str, &str)]) -> tempfile::NamedTempFile {
        let temp = tempfile::NamedTempFile::new().unwrap();
        let mut zip = ZipWriter::new(temp.reopen().unwrap());
        let options = SimpleFileOptions::default();
        zip.start_file(INDEX, options).unwrap();
        let text = format!(
            r#"{{"formatVersion":1,"game":"minecraft","versionId":"1.0","name":"P",
            "files":[{}],"dependencies":{needs}}}"#,
            files.join(",")
        );
        zip.write_all(text.as_bytes()).unwrap();
        for (name, text) in inside {
            zip.start_file(*name, options).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        temp
    }

    const FABRIC: &str = r#"{"minecraft":"1.20.1","fabric-loader":"0.16.9"}"#;
    const SODIUM: &str = "https://cdn.modrinth.com/data/AANobbMI/versions/abc/sodium.jar";

    #[test]
    fn reads_what_an_instance_needs() {
        let zip = pack(
            &[
                file("mods/sodium.jar", SODIUM, "required"),
                file("mods/map.jar", "https://github.com/a/map.jar", "optional"),
                file("mods/server.jar", SODIUM, "unsupported"),
            ],
            FABRIC,
            &[
                ("client-overrides/config/a.txt", "client"),
                ("overrides/config/A.txt", "both"),
                ("overrides/mods/extra.jar.disabled", "x"),
                ("server-overrides/config/b.txt", "server"),
                ("overrides/config/", ""),
            ],
        );
        let pack = read(zip.path(), &is_allowed).unwrap();
        assert_eq!(pack.loader, Some((Loader::Fabric, "0.16.9".into())));
        assert_eq!(
            (pack.game.as_str(), pack.version.as_str()),
            ("1.20.1", "1.0")
        );
        let seen: Vec<_> = pack
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.enabled, f.optional, f.size))
            .collect();
        assert_eq!(
            seen,
            [
                ("config/a.txt", true, false, 6),
                ("mods/extra.jar", false, false, 1),
                ("mods/map.jar", true, true, 3),
                ("mods/sodium.jar", true, false, 3),
            ]
        );
        let Origin::Remote { project, .. } = &pack.files[3].origin else {
            panic!("it is downloaded");
        };
        assert_eq!(project.as_deref(), Some("AANobbMI"));
        // `printf client | sha1sum`
        assert_eq!(
            pack.files[0].sha1,
            "d2a04d71301a8915217dd5faf81d12cffd6cd958"
        );
    }

    #[test]
    fn refuses_hostile_packs() {
        let bad = |file: String| read(pack(&[file], FABRIC, &[]).path(), &is_allowed);
        for path in [
            "../a.jar",
            "C:/a.jar",
            "/a.jar",
            "mods/../../a",
            "mods/con.txt",
        ] {
            let result = bad(file(path, SODIUM, "required"));
            assert!(matches!(result, Err(AppError::UnsafePath(_))), "{path}");
        }
        for url in [
            "http://cdn.modrinth.com/a.jar",
            "https://example.com/a.jar",
            "https://cdn.modrinth.com.example.com/a.jar",
            "file:///a.jar",
        ] {
            let result = bad(file("mods/a.jar", url, "required"));
            assert!(matches!(result, Err(AppError::ForbiddenHost(_))), "{url}");
        }
        let zip = pack(&[], FABRIC, &[("overrides/../../evil", "x")]);
        let result = read(zip.path(), &is_allowed);
        assert!(matches!(result, Err(AppError::UnsafePath(_))));
    }

    #[test]
    fn refuses_what_it_does_not_understand() {
        for needs in [
            "{}",
            r#"{"minecraft":"1","other-loader":"2"}"#,
            r#"{"minecraft":"1","forge":"2","fabric-loader":"3"}"#,
        ] {
            let result = read(pack(&[], needs, &[]).path(), &is_allowed);
            assert!(matches!(result, Err(AppError::InvalidData(_))), "{needs}");
        }
        let vanilla = pack(&[], r#"{"minecraft":"1"}"#, &[]);
        assert_eq!(read(vanilla.path(), &is_allowed).unwrap().loader, None);
        let text = tempfile::NamedTempFile::new().unwrap();
        assert!(read(text.path(), &is_allowed).is_err());
    }
}
