//! How CurseForge recognizes a file: Murmur2 of its bytes, without the ones that are blanks.

use std::{fs, io, path::Path};

const MULTIPLY: u32 = 0x5bd1_e995;
const SEED: u32 = 1;

fn matters(byte: u8) -> bool {
    !matches!(byte, 9 | 10 | 13 | 32)
}

fn murmur2(bytes: &[u8]) -> u32 {
    // The algorithm works with the length modulo 2^32.
    #[allow(clippy::cast_possible_truncation)]
    let mut hash = SEED ^ bytes.len() as u32;
    let (blocks, rest) = bytes.as_chunks::<4>();
    for block in blocks {
        let mut k = u32::from_le_bytes(*block).wrapping_mul(MULTIPLY);
        k = (k ^ (k >> 24)).wrapping_mul(MULTIPLY);
        hash = hash.wrapping_mul(MULTIPLY) ^ k;
    }
    if !rest.is_empty() {
        let mut last = [0; 4];
        last[..rest.len()].copy_from_slice(rest);
        hash = (hash ^ u32::from_le_bytes(last)).wrapping_mul(MULTIPLY);
    }
    hash = (hash ^ (hash >> 13)).wrapping_mul(MULTIPLY);
    hash ^ (hash >> 15)
}

/// # Errors
/// I/O errors.
pub fn fingerprint(file: &Path) -> io::Result<u32> {
    // The length goes first in the algorithm, so the file is read before starting.
    let mut bytes = fs::read(file)?;
    bytes.retain(|&byte| matters(byte));
    Ok(murmur2(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_blanks() {
        let file = |text: &str| {
            let file = tempfile::NamedTempFile::new().unwrap();
            fs::write(file.path(), text).unwrap();
            fingerprint(file.path()).unwrap()
        };
        assert_eq!(file("a b\tc\r\nd e"), file("abcde"));
        assert_ne!(file("abcde"), file("abcdf"));
        assert_ne!(file("abcd"), file("abcde"));
    }

    #[test]
    fn follows_the_steps_of_murmur2() {
        // Calculated by hand with the steps of the reference implementation.
        assert_eq!(murmur2(b""), {
            let h = (SEED ^ (SEED >> 13)).wrapping_mul(MULTIPLY);
            h ^ (h >> 15)
        });
        assert_eq!(murmur2(b""), 0x5bd1_5e36);
    }
}
