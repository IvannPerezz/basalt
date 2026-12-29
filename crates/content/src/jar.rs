//! What a mod says about itself.

use std::{fs::File, io::Read, path::Path};

use basalt_core::error::AppError;
use serde::Deserialize;
use zip::ZipArchive;

/// More than enough for a description of a mod.
const MAX_BYTES: u64 = 1 << 20;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModInfo {
    /// Identifier that the loader uses. Two files cannot have the same one.
    pub id: String,
    pub name: Option<String>,
    pub version: Option<String>,
    /// Loader it was made for, as written in the instances.
    pub loader: &'static str,
}

fn text(zip: &mut ZipArchive<File>, name: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let entry = zip.by_name(name).ok()?;
    entry.take(MAX_BYTES).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Some mods have line breaks and tabs inside their texts, which JSON forbids and loaders accept.
fn json<T: for<'a> Deserialize<'a>>(text: &str) -> Option<T> {
    let text = text.trim_start_matches('\u{feff}');
    serde_json::from_str(text).ok().or_else(|| {
        let flat: String = text
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        serde_json::from_str(&flat).ok()
    })
}

#[derive(Deserialize)]
struct Fabric {
    id: String,
    name: Option<String>,
    version: Option<String>,
}

#[derive(Deserialize)]
struct Quilt {
    quilt_loader: QuiltLoader,
}
#[derive(Deserialize)]
struct QuiltLoader {
    id: String,
    version: Option<String>,
    metadata: Option<QuiltMetadata>,
}
#[derive(Deserialize)]
struct QuiltMetadata {
    name: Option<String>,
}

#[derive(Deserialize)]
struct Forge {
    #[serde(default)]
    mods: Vec<ForgeMod>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ForgeMod {
    mod_id: String,
    display_name: Option<String>,
    version: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Old {
    List(Vec<OldMod>),
    Wrapped {
        #[serde(rename = "modList")]
        list: Vec<OldMod>,
    },
}
#[derive(Deserialize)]
struct OldMod {
    modid: String,
    name: Option<String>,
    version: Option<String>,
}

/// Version written in the manifest, for the mods that only point to it.
fn manifest_version(zip: &mut ZipArchive<File>) -> Option<String> {
    let manifest = text(zip, "META-INF/MANIFEST.MF")?;
    let value = manifest
        .lines()
        .find_map(|line| line.strip_prefix("Implementation-Version:"))?;
    Some(value.trim().to_owned())
}

/// Reads the description of a mod. `loader` is the one of the instance: some files work with
/// several, and each one has its own description.
///
/// Returns `None` if the file has no known description, such as a library.
///
/// # Errors
/// The file cannot be read, or it is not a JAR.
pub fn read_mod(path: &Path, loader: Option<&str>) -> Result<Option<ModInfo>, AppError> {
    let mut zip = ZipArchive::new(File::open(path)?)
        .map_err(|e| AppError::InvalidData(format!("not a JAR: {e}")))?;
    type Reader = fn(&mut ZipArchive<File>) -> Option<ModInfo>;
    let mut readers: Vec<(&str, Reader)> = vec![
        ("fabric", fabric),
        ("quilt", quilt),
        ("neoforge", neoforge),
        ("forge", forge),
        ("forge", old_forge),
    ];
    readers.sort_by_key(|(name, _)| Some(*name) != loader);
    let info = readers.into_iter().find_map(|(_, read)| read(&mut zip));
    Ok(info.map(|mut info| {
        // Templates that the build did not fill in.
        if info.version.as_ref().is_some_and(|v| v.contains("${")) {
            info.version = manifest_version(&mut zip);
        }
        info
    }))
}

fn fabric(zip: &mut ZipArchive<File>) -> Option<ModInfo> {
    let found: Fabric = json(&text(zip, "fabric.mod.json")?)?;
    Some(ModInfo {
        id: found.id,
        name: found.name,
        version: found.version,
        loader: "fabric",
    })
}

fn quilt(zip: &mut ZipArchive<File>) -> Option<ModInfo> {
    let found: Quilt = json(&text(zip, "quilt.mod.json")?)?;
    Some(ModInfo {
        id: found.quilt_loader.id,
        name: found.quilt_loader.metadata.and_then(|m| m.name),
        version: found.quilt_loader.version,
        loader: "quilt",
    })
}

fn tables(zip: &mut ZipArchive<File>, name: &str, loader: &'static str) -> Option<ModInfo> {
    let found: Forge = toml::from_str(&text(zip, name)?).ok()?;
    let first = found.mods.into_iter().next()?;
    Some(ModInfo {
        id: first.mod_id,
        name: first.display_name,
        version: first.version,
        loader,
    })
}

fn neoforge(zip: &mut ZipArchive<File>) -> Option<ModInfo> {
    tables(zip, "META-INF/neoforge.mods.toml", "neoforge")
}

fn forge(zip: &mut ZipArchive<File>) -> Option<ModInfo> {
    tables(zip, "META-INF/mods.toml", "forge")
}

fn old_forge(zip: &mut ZipArchive<File>) -> Option<ModInfo> {
    let (Old::List(list) | Old::Wrapped { list }) = json(&text(zip, "mcmod.info")?)?;
    let first = list.into_iter().next()?;
    Some(ModInfo {
        id: first.modid,
        name: first.name,
        version: first.version,
        loader: "forge",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    fn read(files: &[(&str, &str)], loader: Option<&str>) -> Option<ModInfo> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jar");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        for (name, content) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        read_mod(&path, loader).unwrap()
    }

    fn info(id: &str, name: &str, version: &str, loader: &'static str) -> Option<ModInfo> {
        Some(ModInfo {
            id: id.into(),
            name: Some(name.into()),
            version: Some(version.into()),
            loader,
        })
    }

    #[test]
    fn reads_every_format() {
        let fabric = (
            "fabric.mod.json",
            "{\"schemaVersion\":1,\"id\":\"a\",\"name\":\"A\",\"version\":\"1\",\"description\":\"two\nlines\"}",
        );
        assert_eq!(read(&[fabric], None), info("a", "A", "1", "fabric"));
        let quilt = (
            "quilt.mod.json",
            r#"{"quilt_loader":{"id":"q","version":"2","metadata":{"name":"Q"}}}"#,
        );
        assert_eq!(
            read(&[fabric, quilt], Some("quilt")),
            info("q", "Q", "2", "quilt")
        );
        let toml = "[[mods]]\nmodId=\"f\"\ndisplayName=\"F\"\nversion=\"${file.jarVersion}\"\n";
        let manifest = (
            "META-INF/MANIFEST.MF",
            "Manifest-Version: 1.0\r\nImplementation-Version: 3.1\r\n",
        );
        assert_eq!(
            read(&[("META-INF/mods.toml", toml), manifest], Some("forge")),
            info("f", "F", "3.1", "forge")
        );
        assert_eq!(
            read(
                &[("META-INF/neoforge.mods.toml", toml), manifest],
                Some("neoforge")
            ),
            info("f", "F", "3.1", "neoforge")
        );
        let old = r#"[{"modid":"o","name":"O","version":"4"}]"#;
        assert_eq!(
            read(&[("mcmod.info", old)], None),
            info("o", "O", "4", "forge")
        );
        let wrapped = r#"{"modListVersion":2,"modList":[{"modid":"o","name":"O","version":"4"}]}"#;
        assert_eq!(
            read(&[("mcmod.info", wrapped)], None),
            info("o", "O", "4", "forge")
        );
    }

    #[test]
    fn unknown_or_damaged_descriptions_are_not_errors() {
        assert_eq!(read(&[("a.class", "")], None), None);
        assert_eq!(read(&[("fabric.mod.json", "{")], None), None);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.jar");
        std::fs::write(&path, "no").unwrap();
        assert!(matches!(
            read_mod(&path, None),
            Err(AppError::InvalidData(_))
        ));
    }
}
