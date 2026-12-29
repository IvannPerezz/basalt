//! The `manifest.json` of the ZIP modpacks of CurseForge. It has the numbers of the files, so
//! somebody has to ask the site what they are.

use basalt_core::error::AppError;
use basalt_loaders::Loader;
use serde::Deserialize;

use crate::{
    Pack,
    mrpack::{clean, invalid},
};

/// A file of the site, by its numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed {
    pub project: u32,
    pub file: u32,
    /// The pack brings it disabled if not.
    pub required: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    minecraft: Minecraft,
    manifest_type: String,
    manifest_version: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    files: Vec<ManifestFile>,
    overrides: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Minecraft {
    version: String,
    #[serde(default)]
    mod_loaders: Vec<ModLoader>,
}

#[derive(Deserialize)]
struct ModLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Deserialize)]
struct ManifestFile {
    #[serde(rename = "projectID")]
    project: u32,
    #[serde(rename = "fileID")]
    file: u32,
    #[serde(default = "yes")]
    required: bool,
}

const fn yes() -> bool {
    true
}

fn loader(all: &[ModLoader]) -> Result<Option<(Loader, String)>, AppError> {
    let Some(one) = all.iter().find(|one| one.primary).or(all.first()) else {
        return Ok(None);
    };
    let (name, version) = one
        .id
        .split_once('-')
        .ok_or_else(|| invalid("wrong mod loader"))?;
    let kind = match name {
        "forge" => Loader::Forge,
        "fabric" => Loader::Fabric,
        "quilt" => Loader::Quilt,
        "neoforge" => Loader::NeoForge,
        _ => return Err(invalid(format!("it needs {name}, which is unknown"))),
    };
    Ok(Some((kind, version.into())))
}

/// The pack without the files inside, and the folder where they are.
pub(crate) fn parse(bytes: &[u8]) -> Result<(Pack, String), AppError> {
    let manifest: Manifest = serde_json::from_slice(bytes).map_err(invalid)?;
    if manifest.manifest_type != "minecraftModpack" || manifest.manifest_version != 1 {
        return Err(invalid("unknown format"));
    }
    let folder = manifest.overrides.unwrap_or_else(|| "overrides".into());
    let pack = Pack {
        name: manifest.name,
        version: manifest.version,
        summary: None,
        loader: loader(&manifest.minecraft.mod_loaders)?,
        game: manifest.minecraft.version,
        files: Vec::new(),
        listed: manifest
            .files
            .into_iter()
            .map(|one| Listed {
                project: one.project,
                file: one.file,
                required: one.required,
            })
            .collect(),
    };
    Ok((pack, format!("{}/", clean(&folder)?)))
}
