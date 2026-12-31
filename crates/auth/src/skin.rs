//! Skin textures: their files, their shape and the face of the player.

use std::io::Cursor;

use basalt_core::{error::AppError, paths::DataDirs};
use basalt_net::{Download, Hash, Url, Verify};
use png::{BitDepth, ColorType, Decoder, Encoder, Limits, Transformations};
use tokio_util::sync::CancellationToken;

use crate::{AuthClient, SkinVariant};

const SIDE: usize = 8;
const WIDTH: usize = 64;
type Rgba = [u8; 4];

impl AuthClient {
    /// File of a skin, which stays in the cache.
    pub(crate) async fn skin_texture(
        &self,
        url: &str,
        dirs: &DataDirs,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>, AppError> {
        // Its name is the SHA-256 of the file, without the zeros at the start.
        let hash = format!("{:0>64}", texture_name(url)?);
        self.texture(url, Some(Hash::Sha256(hash)), dirs, cancel)
            .await
    }

    /// File of a cape, which stays in the cache. The names of some official ones are not the hash
    /// of their file, so there is nothing to verify them with.
    pub(crate) async fn cape_texture(
        &self,
        url: &str,
        dirs: &DataDirs,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>, AppError> {
        self.texture(url, None, dirs, cancel).await
    }

    async fn texture(
        &self,
        url: &str,
        hash: Option<Hash>,
        dirs: &DataDirs,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>, AppError> {
        let name = texture_name(url)?;
        let path = dirs.cache().join("skins").join(format!("{name}.png"));
        let file = Download {
            url: format!("{}/texture/{name}", self.endpoints.textures),
            path: path.clone(),
            size: None,
            hash,
        };
        self.net
            .download_all(vec![file], Verify::Hash, cancel, &|_, _| {})
            .await?;
        Ok(tokio::fs::read(path).await?)
    }
}

/// Profiles give `http` addresses. Only the name is used, to build an `https` one.
fn texture_name(url: &str) -> Result<String, AppError> {
    let invalid = || AppError::InvalidData("unexpected skin address".into());
    let url = Url::parse(url).map_err(|_| invalid())?;
    let name = url.path().strip_prefix("/texture/").ok_or_else(invalid)?;
    if url.host_str() != Some("textures.minecraft.net")
        || !(1..=64).contains(&name.len())
        || !name.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(invalid());
    }
    Ok(name.to_ascii_lowercase())
}

/// Pixels of a skin of 64×64 or 64×32.
struct Pixels {
    height: usize,
    data: Vec<Rgba>,
}

impl Pixels {
    fn read(skin: &[u8]) -> Result<Self, AppError> {
        let invalid = |why: &str| AppError::InvalidData(format!("skin: {why}"));
        let mut decoder = Decoder::new_with_limits(Cursor::new(skin), Limits { bytes: 1 << 20 });
        decoder
            .set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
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
        let data = match frame.color_type {
            ColorType::GrayscaleAlpha => data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|[gray, alpha]| [*gray, *gray, *gray, *alpha])
                .collect(),
            ColorType::Rgba => data.as_chunks::<4>().0.to_vec(),
            _ => return Err(invalid("unexpected colors")),
        };
        Ok(Self {
            height: height as usize,
            data,
        })
    }

    fn at(&self, x: usize, y: usize) -> Rgba {
        self.data[y * WIDTH + x]
    }

    /// Old skins could not have transparency: a layer without any is unused, as in the game.
    fn has_hat(&self) -> bool {
        self.height == 64 || (0..32).any(|y| (32..WIDTH).any(|x| self.at(x, y)[3] < 128))
    }
}

/// Cuts the face of a 64×64 or 64×32 skin, with its outer layer on top, as an 8×8 PNG.
/// The UI enlarges it with nearest-neighbor scaling.
///
/// # Errors
/// Fails if `skin` is not a PNG of one of those sizes.
pub fn face_from_skin(skin: &[u8]) -> Result<Vec<u8>, AppError> {
    let skin = Pixels::read(skin)?;
    let hat = skin.has_hat();
    let mut face = [[0; 4]; SIDE * SIDE];
    for (i, out) in face.iter_mut().enumerate() {
        let (x, y) = (i % SIDE, i / SIDE);
        *out = skin.at(8 + x, 8 + y);
        if hat {
            *out = over(skin.at(40 + x, 8 + y), *out);
        }
    }
    encode(&face, SIDE)
}

/// A skin with the current shape, and the arms it seems to be drawn for.
pub struct Texture {
    /// 64×64, with nothing of the original file but its colors.
    pub png: Vec<u8>,
    pub variant: SkinVariant,
}

/// Areas of the inner layer: x, y, width and height.
const INNER: [[usize; 4]; 3] = [[0, 0, 32, 16], [0, 16, 56, 16], [16, 48, 32, 16]];

/// Reads a skin that comes from outside. The old ones, with one arm and one leg, get the others like
/// in the game.
///
/// # Errors
/// Fails if `skin` is not a PNG of 64×64 or 64×32.
pub fn read_skin(skin: &[u8]) -> Result<Texture, AppError> {
    let old = Pixels::read(skin)?;
    // Slim arms leave the last column of the wide ones empty.
    let slim = old.height == 64 && (20..32).all(|y| old.at(54, y)[3] == 0);
    let mut all = vec![[0; 4]; WIDTH * WIDTH];
    all[..old.data.len()].copy_from_slice(&old.data);
    if old.height == 32 {
        if !old.has_hat() {
            for y in 0..16 {
                all[y * WIDTH + 32..(y + 1) * WIDTH].fill([0; 4]);
            }
        }
        // Each side of a limb as a mirror: the outer one is now the inner one.
        for (from, to) in [((0, 16), (16, 48)), ((40, 16), (32, 48))] {
            for (x, y, width, height, new_x) in [
                (4, 0, 4, 4, 4),
                (8, 0, 4, 4, 8),
                (0, 4, 4, 12, 8),
                (4, 4, 4, 12, 4),
                (8, 4, 4, 12, 0),
                (12, 4, 4, 12, 12),
            ] {
                for row in 0..height {
                    for column in 0..width {
                        let source = old.at(from.0 + x + width - 1 - column, from.1 + y + row);
                        all[(to.1 + y + row) * WIDTH + to.0 + new_x + column] = source;
                    }
                }
            }
        }
    }
    // The body cannot be transparent.
    for [x, y, width, height] in INNER {
        for row in y..y + height {
            for pixel in &mut all[row * WIDTH + x..row * WIDTH + x + width] {
                pixel[3] = 255;
            }
        }
    }
    Ok(Texture {
        png: encode(&all, WIDTH)?,
        variant: if slim {
            SkinVariant::Slim
        } else {
            SkinVariant::Classic
        },
    })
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

fn encode(pixels: &[Rgba], width: usize) -> Result<Vec<u8>, AppError> {
    let mut png = Vec::new();
    let side = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let mut encoder = Encoder::new(&mut png, side(width), side(pixels.len() / width));
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(pixels.as_flattened()))
        .map_err(|e| AppError::Internal(format!("cannot write the picture: {e}")))?;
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
    encode(&face, SIDE).unwrap_or_default()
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
        for length in [62, 63, 64] {
            let name = "a".repeat(length);
            let good = format!("http://textures.minecraft.net/texture/{name}");
            assert_eq!(texture_name(&good).unwrap(), name);
        }
        for bad in [
            format!("http://evil.example/texture/{}", "a".repeat(64)),
            format!("http://textures.minecraft.net/texture/{}", "a".repeat(65)),
            "http://textures.minecraft.net/texture/".into(),
            "http://textures.minecraft.net/texture/../x".into(),
            "file:///etc/passwd".into(),
        ] {
            assert!(texture_name(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn slim_arms_are_recognized() {
        let slim = skin(64, |x, y| {
            if (54..56).contains(&x) && (20..32).contains(&y) {
                [0; 4]
            } else {
                RED
            }
        });
        assert_eq!(read_skin(&slim).unwrap().variant, SkinVariant::Slim);
        let wide = read_skin(&skin(64, |_, _| RED)).unwrap();
        assert_eq!(wide.variant, SkinVariant::Classic);
    }

    #[test]
    fn old_skins_get_the_other_limbs_as_a_mirror() {
        // Each pixel says where it was.
        let mark = |x: usize, y: usize| {
            let byte = |n| u8::try_from(n).unwrap();
            [byte(x), byte(y), 0, 255]
        };
        let new = read_skin(&skin(32, mark)).unwrap();
        let new = Pixels::read(&new.png).unwrap();
        assert_eq!(new.height, 64);
        // Front, outer side and back of the leg, and front of the arm.
        assert_eq!(new.at(20, 52), mark(7, 20));
        assert_eq!(new.at(24, 52), mark(3, 20));
        assert_eq!(new.at(16, 52), mark(11, 20));
        assert_eq!(new.at(28, 63), mark(15, 31));
        assert_eq!(new.at(36, 52), mark(47, 20));
        // An opaque hat was never drawn.
        assert_eq!(new.at(40, 8)[3], 0);
    }

    #[test]
    fn the_body_is_never_transparent() {
        let new = read_skin(&skin(64, |_, _| [1, 2, 3, 0])).unwrap();
        let new = Pixels::read(&new.png).unwrap();
        assert_eq!((new.at(8, 8)[3], new.at(20, 52)[3]), (255, 255));
        assert_eq!((new.at(40, 8)[3], new.at(20, 36)[3]), (0, 0));
    }
}
