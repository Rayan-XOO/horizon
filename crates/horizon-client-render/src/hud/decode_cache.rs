//! Decoded resource PNGs kept in the game folder's `.horizon-cache/images`, so a later start
//! reads the pixels instead of inflating the PNG again (the title panorama's six faces, the GUI
//! sprites, the fonts' pages).
//!
//! An entry is named by the SHA-256 of the PNG's bytes, so a changed resource or resource pack
//! reads as a different key and can never answer for the old one; nothing needs invalidating.
//! The file holds the size and the LZ4-packed pixels behind a checksum, and any file that does
//! not check out is decoded from the PNG as without a cache. Entries not written for
//! [`MAX_AGE`] go on the next start.
use super::decode_bytes;
use crate::Result;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        OnceLock,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, SystemTime},
};

const MAGIC: &[u8; 8] = b"HZIMG002";
/// 8 magic, 4 width, 4 height, 32 checksum of the dimensions and packed pixels.
const HEADER: usize = 48;
/// PNGs smaller than this inflate faster than a cache file reads.
const MIN_PNG_BYTES: usize = 16 * 1024;
const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);
static DIR: OnceLock<PathBuf> = OnceLock::new();
static NEXT_TEMP: AtomicU32 = AtomicU32::new(0);

/// Keep decoded images in `<dir>/images` (the client passes `<game folder>/.horizon-cache`).
/// Without it (tests, tools), every image is decoded from its PNG.
pub fn set_cache_dir(dir: &Path) {
    let images = dir.join("images");
    if DIR.set(images.clone()).is_ok() {
        let _ = std::thread::Builder::new()
            .name("image-cache-prune".into())
            .spawn(move || prune(&images, SystemTime::now()));
    }
}

/// A PNG in memory as RGBA pixels, from the cache when this exact file was decoded before.
pub fn decode_cached(png: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    let Some(dir) = DIR.get().filter(|_| png.len() >= MIN_PNG_BYTES) else {
        return decode_bytes(png);
    };
    decode_in(dir, png)
}

fn decode_in(dir: &Path, png: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    let path = dir.join(format!("{}.bin", hex(&Sha256::digest(png))));
    if let Some(image) = fs::read(&path).ok().and_then(|bytes| unpack(&bytes)) {
        return Ok(image);
    }
    let image = decode_bytes(png)?;
    let _ = store(dir, &path, &image);
    Ok(image)
}

fn hex(digest: &[u8]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The entry checksum covers the dimensions as well as the packed pixels,
/// so an entry whose header was altered (even to another size with the same
/// pixel count) does not check out.
fn checksum(dimensions: &[u8], body: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(dimensions);
    hasher.update(body);
    hasher.finalize().into()
}

fn unpack(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let (header, body) = bytes.split_at_checked(HEADER)?;
    if &header[..8] != MAGIC || checksum(&header[8..16], body)[..] != header[16..] {
        return None;
    }
    let width = u32::from_le_bytes(header[8..12].try_into().ok()?);
    let height = u32::from_le_bytes(header[12..16].try_into().ok()?);
    let rgba = lz4_flex::decompress_size_prepended(body).ok()?;
    (rgba.len() as u64 == u64::from(width) * u64::from(height) * 4).then_some((width, height, rgba))
}

fn store(
    dir: &Path,
    path: &Path,
    (width, height, rgba): &(u32, u32, Vec<u8>),
) -> std::io::Result<()> {
    let body = lz4_flex::compress_prepend_size(rgba);
    let mut bytes = Vec::with_capacity(HEADER + body.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&width.to_le_bytes());
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.extend_from_slice(&checksum(
        &[width.to_le_bytes(), height.to_le_bytes()].concat(),
        &body,
    ));
    bytes.extend_from_slice(&body);
    fs::create_dir_all(dir)?;
    let tmp = path.with_extension(format!(
        "tmp-{}-{}",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        file.write_all(&bytes)?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn prune(dir: &Path, now: SystemTime) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|time| now.duration_since(time).is_ok_and(|age| age > MAX_AGE));
        if old {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, seed: u8) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        let pixels: Vec<u8> = (0..width * height * 4)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8 ^ seed)
            .collect();
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        out
    }

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("hz-decode-cache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_second_read_returns_the_same_pixels_from_the_cache_and_other_bytes_miss() {
        let dir = scratch("hit");
        let first = png(128, 128, 1);
        let decoded = decode_bytes(&first).unwrap();
        assert_eq!(decode_in(&dir, &first).unwrap(), decoded);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        // A second lookup answers from the entry, not from decoding the PNG
        // again: replace the entry's pixels and the same key now yields them.
        let key = dir.join(format!("{}.bin", hex(&Sha256::digest(&first))));
        let other = (128, 128, vec![7u8; 128 * 128 * 4]);
        store(&dir, &key, &other).unwrap();
        assert_eq!(decode_in(&dir, &first).unwrap(), other);
        assert_ne!(decode_in(&dir, &first).unwrap(), decoded);
        // Different bytes are a different entry, with their own pixels.
        let second = png(128, 128, 2);
        assert_ne!(decode_in(&dir, &second).unwrap().2, decoded.2);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_entry_is_decoded_again_and_replaced() {
        let dir = scratch("damaged");
        let file = png(128, 128, 3);
        let decoded = decode_bytes(&file).unwrap();
        decode_in(&dir, &file).unwrap();
        let key = dir.join(format!("{}.bin", hex(&Sha256::digest(&file))));
        let mut bytes = fs::read(&key).unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        fs::write(&key, &bytes).unwrap();
        assert!(unpack(&bytes).is_none());
        assert_eq!(decode_in(&dir, &file).unwrap(), decoded);
        assert_eq!(unpack(&fs::read(&key).unwrap()).unwrap(), decoded);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_entry_whose_dimensions_were_altered_is_decoded_again() {
        let dir = scratch("dimensions");
        let file = png(128, 128, 4);
        let decoded = decode_bytes(&file).unwrap();
        decode_in(&dir, &file).unwrap();
        let key = dir.join(format!("{}.bin", hex(&Sha256::digest(&file))));
        let mut bytes = fs::read(&key).unwrap();
        // 128x128 becomes 256x64: the pixel count is unchanged, so only the
        // dimension checksum can tell the entry is not the decoded image.
        bytes[8..12].copy_from_slice(&256u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&64u32.to_le_bytes());
        fs::write(&key, &bytes).unwrap();
        assert!(unpack(&bytes).is_none());
        assert_eq!(decode_in(&dir, &file).unwrap(), decoded);
        assert_eq!(unpack(&fs::read(&key).unwrap()).unwrap(), decoded);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn entries_unused_for_a_month_are_pruned() {
        let dir = scratch("prune");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.bin"), b"x").unwrap();
        prune(&dir, SystemTime::now());
        assert!(dir.join("a.bin").exists());
        prune(&dir, SystemTime::now() + MAX_AGE + Duration::from_secs(60));
        assert!(!dir.join("a.bin").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
