//! Player faces cut from skin textures.

use std::io::Cursor;

use basalt_core::{error::AppError, paths::DataDirs};
use basalt_net::{Download, Hash, Url, Verify};
use png::{BitDepth, ColorType, Decoder, Encoder, Limits, Transformations};
use tokio_util::sync::CancellationToken;

use crate::{AuthClient, Skin};

const SIDE: usize = 8;
const WIDTH: usize = 64;
type Rgba = [u8; 4];

impl AuthClient {
    pub(crate) async fn skin_face(
        &self,
        skin: &Skin,
        dirs: &DataDirs,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>, AppError> {
        let hash = texture_hash(&skin.url)?;
        let path = dirs.cache().join("skins").join(format!("{hash}.png"));
        let file = Download {
            url: format!("{}/texture/{hash}", self.endpoints.textures),
            path: path.clone(),
            size: None,
            // The name of a texture is the SHA-256 of its file.
            hash: Some(Hash::Sha256(hash)),
        };
        self.net
            .download_all(vec![file], Verify::Hash, cancel, &|_, _| {})
            .await?;
        face_from_skin(&tokio::fs::read(path).await?)
    }
}

/// Profiles give `http` addresses. Only the hash is used, to build an `https` one.
fn texture_hash(url: &str) -> Result<String, AppError> {
    let invalid = || AppError::InvalidData("unexpected skin address".into());
    let url = Url::parse(url).map_err(|_| invalid())?;
    let hash = url.path().strip_prefix("/texture/").ok_or_else(invalid)?;
    if url.host_str() != Some("textures.minecraft.net")
        || hash.len() != 64
        || !hash.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(invalid());
    }
    Ok(hash.to_ascii_lowercase())
}

/// Cuts the face of a 64×64 or 64×32 skin, with its outer layer on top, as an 8×8 PNG.
/// The UI enlarges it with nearest-neighbor scaling.
///
/// # Errors
/// Fails if `skin` is not a PNG of one of those sizes.
pub fn face_from_skin(skin: &[u8]) -> Result<Vec<u8>, AppError> {
    let invalid = |why: &str| AppError::InvalidData(format!("skin: {why}"));
    let mut decoder = Decoder::new_with_limits(Cursor::new(skin), Limits { bytes: 1 << 20 });
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| invalid(&e.to_string()))?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width != 64 || !matches!(height, 32 | 64) {
        return Err(invalid(&format!("unexpected size {width}x{height}")));
    }
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| invalid("too large"))?;
    let mut data = vec![0; size];
    let frame = reader
        .next_frame(&mut data)
        .map_err(|e| invalid(&e.to_string()))?;
    let pixel = |x: usize, y: usize| -> Rgba {
        let i = y * WIDTH + x;
        match frame.color_type {
            ColorType::GrayscaleAlpha => {
                let gray = data[i * 2];
                [gray, gray, gray, data[i * 2 + 1]]
            }
            _ => [
                data[i * 4],
                data[i * 4 + 1],
                data[i * 4 + 2],
                data[i * 4 + 3],
            ],
        }
    };
    if !matches!(
        frame.color_type,
        ColorType::GrayscaleAlpha | ColorType::Rgba
    ) {
        return Err(invalid("unexpected colors"));
    }

    // Old skins could not have transparency: a layer without any is unused, as in the game.
    let layer_is_used = height == 64 || (0..32).any(|y| (32..WIDTH).any(|x| pixel(x, y)[3] < 128));
    let mut face = [[0; 4]; SIDE * SIDE];
    for (i, out) in face.iter_mut().enumerate() {
        let (x, y) = (i % SIDE, i / SIDE);
        *out = pixel(8 + x, 8 + y);
        if layer_is_used {
            *out = over(pixel(40 + x, 8 + y), *out);
        }
    }
    encode(&face)
}

/// Draws `top` on `bottom`, respecting its alpha.
fn over(top: Rgba, bottom: Rgba) -> Rgba {
    let (ta, ba) = (u32::from(top[3]), u32::from(bottom[3]));
    // Alpha scaled by 255 to stay in integers.
    let alpha = ta * 255 + ba * (255 - ta);
    if alpha == 0 {
        return [0; 4];
    }
    let mut out = [0; 4];
    for i in 0..3 {
        let sum = u32::from(top[i]) * ta * 255 + u32::from(bottom[i]) * ba * (255 - ta);
        out[i] = u8::try_from((sum + alpha / 2) / alpha).unwrap_or(u8::MAX);
    }
    out[3] = u8::try_from((alpha + 127) / 255).unwrap_or(u8::MAX);
    out
}

fn encode(face: &[Rgba; SIDE * SIDE]) -> Result<Vec<u8>, AppError> {
    let mut png = Vec::new();
    let mut encoder = Encoder::new(&mut png, 8, 8);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(face.as_flattened()))
        .map_err(|e| AppError::Internal(format!("cannot write the face: {e}")))?;
    Ok(png)
}

/// Neutral face for accounts whose skin is missing or cannot be loaded.
#[must_use]
pub fn default_face() -> Vec<u8> {
    const LIGHT: Rgba = [154, 160, 168, 255];
    const SHADE: Rgba = [124, 130, 138, 255];
    const DARK: Rgba = [44, 48, 54, 255];
    let mut face = [LIGHT; SIDE * SIDE];
    face[..SIDE * 2].fill(SHADE);
    for x in [1, 2, 5, 6] {
        face[4 * SIDE + x] = DARK;
    }
    for x in 3..5 {
        face[6 * SIDE + x] = SHADE;
    }
    // Encoding a fixed image into memory does not fail.
    encode(&face).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgba = [255, 0, 0, 255];
    const BLUE: Rgba = [0, 0, 255, 255];
    const CLEAR: Rgba = [0; 4];

    fn skin(height: usize, paint: impl Fn(usize, usize) -> Rgba) -> Vec<u8> {
        let data: Vec<u8> = (0..height * WIDTH)
            .flat_map(|i| paint(i % WIDTH, i / WIDTH))
            .collect();
        let mut png = Vec::new();
        let mut encoder = Encoder::new(&mut png, 64, u32::try_from(height).unwrap());
        encoder.set_color(ColorType::Rgba);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&data).unwrap();
        writer.finish().unwrap();
        png
    }

    fn pixels(png: &[u8]) -> Vec<Rgba> {
        let mut reader = Decoder::new(Cursor::new(png)).read_info().unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut data).unwrap();
        data.as_chunks().0.to_vec()
    }

    #[test]
    fn cuts_the_face_and_draws_the_outer_layer() {
        for height in [32, 64] {
            let face = pixels(
                &face_from_skin(&skin(height, |x, y| match (x, y) {
                    (8..16, 8..16) => RED,
                    // One pixel of the outer layer.
                    (47, 15) => BLUE,
                    _ => CLEAR,
                }))
                .unwrap(),
            );
            assert_eq!(face.len(), 64);
            assert!(face[..63].iter().all(|p| *p == RED), "{height}");
            assert_eq!(face[63], BLUE);
        }
    }

    #[test]
    fn old_skins_with_an_opaque_layer_ignore_it() {
        let paint = |x, y| {
            if (8..16).contains(&x) && (8..16).contains(&y) {
                RED
            } else {
                BLUE
            }
        };
        assert_eq!(pixels(&face_from_skin(&skin(32, paint)).unwrap())[0], RED);
        assert_eq!(pixels(&face_from_skin(&skin(64, paint)).unwrap())[0], BLUE);
    }

    #[test]
    fn translucent_layers_are_blended() {
        assert_eq!(over([0, 0, 255, 128], RED), [127, 0, 128, 255]);
        assert_eq!(over(CLEAR, RED), RED);
        assert_eq!(over(BLUE, CLEAR), BLUE);
        assert_eq!(over(CLEAR, CLEAR), CLEAR);
    }

    #[test]
    fn rejects_other_images() {
        assert!(face_from_skin(b"not a png").is_err());
        assert!(face_from_skin(&skin(16, |_, _| RED)).is_err());
    }

    #[test]
    fn the_neutral_face_is_a_valid_image() {
        assert_eq!(pixels(&default_face()).len(), 64);
    }

    #[test]
    fn only_official_textures_are_downloaded() {
        let hash = "a".repeat(64);
        let good = format!("http://textures.minecraft.net/texture/{hash}");
        assert_eq!(texture_hash(&good).unwrap(), hash);
        for bad in [
            format!("http://evil.example/texture/{hash}"),
            "http://textures.minecraft.net/texture/../x".into(),
            "file:///etc/passwd".into(),
        ] {
            assert!(texture_hash(&bad).is_err(), "{bad}");
        }
    }
}
