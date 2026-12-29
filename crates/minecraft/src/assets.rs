//! Sounds, languages and other files shared by all versions.

use std::{collections::BTreeMap, fs, path::Path};

use basalt_core::{error::AppError, paths::safe_join};
use basalt_net::{Download, Hash};
use serde::Deserialize;

const RESOURCES: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Deserialize)]
pub struct AssetIndex {
    pub objects: BTreeMap<String, AssetObject>,
    /// 1.6 to 1.7.2: the game reads the files by name from a shared folder.
    #[serde(default, rename = "virtual")]
    pub is_virtual: bool,
    /// Before 1.6: the game reads the files by name from its own `resources` folder.
    #[serde(default)]
    pub map_to_resources: bool,
}

#[derive(Debug, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

impl AssetObject {
    fn relative_path(&self) -> Result<String, AppError> {
        if self.hash.len() != 40 || !self.hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(AppError::InvalidData(format!("asset hash {:?}", self.hash)));
        }
        Ok(format!("{}/{}", &self.hash[..2], self.hash))
    }
}

impl AssetIndex {
    /// Downloads of all the objects, stored by hash under `assets`.
    ///
    /// # Errors
    /// Fails if the index contains a malformed hash.
    pub fn downloads(&self, assets: &Path) -> Result<Vec<Download>, AppError> {
        let objects = assets.join("objects");
        self.objects
            .values()
            .map(|object| {
                let relative = object.relative_path()?;
                Ok(Download {
                    url: format!("{RESOURCES}/{relative}"),
                    path: objects.join(relative),
                    size: Some(object.size),
                    hash: Some(Hash::Sha1(object.hash.clone())),
                })
            })
            .collect()
    }

    /// Copies the objects to `target` under their real names. Files with the right size stay.
    ///
    /// # Errors
    /// Fails on unsafe names or I/O errors.
    pub fn copy_by_name(&self, assets: &Path, target: &Path) -> Result<(), AppError> {
        for (name, object) in &self.objects {
            let to = safe_join(target, name)?;
            if fs::metadata(&to).is_ok_and(|m| m.len() == object.size) {
                continue;
            }
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(assets.join("objects").join(object.relative_path()?), to)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "2aae6c35c94fcfb415dbe95f408b9ce91ee846ed";

    fn index(name: &str, hash: &str) -> AssetIndex {
        serde_json::from_str(&format!(
            r#"{{"virtual":true,"objects":{{"{name}":{{"hash":"{hash}","size":11}}}}}}"#
        ))
        .unwrap()
    }

    #[test]
    fn objects_are_stored_by_hash_and_copied_by_name() {
        let dir = tempfile::tempdir().unwrap();
        let index = index("lang/es_ES.lang", HASH);
        let file = &index.downloads(dir.path()).unwrap()[0];
        assert_eq!(file.url, format!("{RESOURCES}/2a/{HASH}"));

        fs::create_dir_all(file.path.parent().unwrap()).unwrap();
        fs::write(&file.path, "hello world").unwrap();
        let target = dir.path().join("virtual");
        index.copy_by_name(dir.path(), &target).unwrap();
        assert_eq!(
            fs::read_to_string(target.join("lang/es_ES.lang")).unwrap(),
            "hello world"
        );
    }

    #[test]
    fn rejects_hostile_indexes() {
        let dir = Path::new("assets");
        assert!(index("a", "../../../evil").downloads(dir).is_err());
        assert!(index("../evil", HASH).copy_by_name(dir, dir).is_err());
    }
}
