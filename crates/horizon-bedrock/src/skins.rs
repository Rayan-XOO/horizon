//! Players' skins for Bedrock clients. The server's player list carries each signed-in Java
//! player's `textures` property, which names a PNG on Mojang's texture server; the bridge fetches
//! it once per URL and hands the client the pixels (as Geyser's `SkinProvider` does). A Bedrock
//! player on the bridge brought their own skin in their login: the other Bedrock players get it
//! whole.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A skin as Bedrock takes it: 64x64 RGBA and the arm model, or a Bedrock player's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub image: Arc<Vec<u8>>,
    pub slim: bool,
    /// A Bedrock player's skin as their client sent it (persona skins included).
    pub bedrock: Option<Arc<BedrockSkin>>,
}

/// An image: width, height, RGBA.
pub type Image = (u32, u32, Vec<u8>);

/// A Bedrock client's skin, from its login's client data, as the client sends it again in a
/// player list entry.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct BedrockSkin {
    pub resource_patch: String,
    pub image: Image,
    /// Image, texture type, frames, expression type.
    pub animations: Vec<(Image, u32, f32, u32)>,
    pub cape: Image,
    pub geometry: String,
    pub geometry_engine: String,
    pub animation_data: String,
    pub cape_id: String,
    pub slim: bool,
    pub color: u32,
    /// Piece id, piece type, pack UUID, default, product id.
    pub pieces: Vec<(String, u32, u128, bool, String)>,
    /// Piece type and its four colours.
    pub tints: Vec<(String, [u32; 4])>,
    pub premium: bool,
    pub persona: bool,
    pub cape_on_classic: bool,
}

/// Persona piece types in the protocol's order (PersonaPieceType).
const PIECE_TYPES: [&str; 30] = [
    "unknown", "skeleton", "body", "skin", "bottom", "feet", "dress", "top", "high_pants", "hand", "outerwear", "facial_hair", "mouth", "eyes", "hair", "hood", "back",
    "face_accessory", "head", "legs", "left_leg", "right_leg", "arms", "left_arm", "right_arm", "capes", "classic_skin", "emote", "coco", "unsupported",
];

/// Reads the skin out of a Bedrock login's client data. None: no skin, or one that does not
/// add up (an image of the wrong size).
pub fn from_client_data(v: &serde_json::Value) -> Option<BedrockSkin> {
    use base64::Engine;
    let b64 = |key: &str| -> Option<Vec<u8>> { base64::engine::general_purpose::STANDARD.decode(v.get(key)?.as_str()?.trim()).ok() };
    let text = |key: &str| -> String { b64(key).and_then(|b| String::from_utf8(b).ok()).unwrap_or_default() };
    let plain = |key: &str| -> String { v.get(key).and_then(|s| s.as_str()).unwrap_or_default().to_owned() };
    let flag = |key: &str| v.get(key).and_then(|b| b.as_bool()).unwrap_or(false);
    let num = |o: &serde_json::Value, key: &str| o.get(key).and_then(|n| n.as_u64()).unwrap_or(0) as u32;
    let image = |w: u32, h: u32, data: Vec<u8>| -> Option<Image> { (w <= 1024 && h <= 1024 && data.len() == (w * h * 4) as usize).then_some((w, h, data)) };
    let colour = |s: &str| u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    let skin = image(num(v, "SkinImageWidth"), num(v, "SkinImageHeight"), b64("SkinData")?)?;
    if skin.2.is_empty() {
        return None;
    }
    let cape = image(num(v, "CapeImageWidth"), num(v, "CapeImageHeight"), b64("CapeData").unwrap_or_default()).unwrap_or_default();
    let animations = v
        .get("AnimatedImageData")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .filter_map(|a| {
            use base64::Engine;
            let data = base64::engine::general_purpose::STANDARD.decode(a.get("Image")?.as_str()?).ok()?;
            let frames = a.get("Frames").and_then(|f| f.as_f64()).unwrap_or(1.0) as f32;
            Some((image(num(a, "ImageWidth"), num(a, "ImageHeight"), data)?, num(a, "Type"), frames, num(a, "AnimationExpression")))
        })
        .collect();
    let pieces = v
        .get("PersonaPieces")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .map(|p| {
            let s = |k: &str| p.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_owned();
            let kind = s("PieceType");
            let kind = kind.strip_prefix("persona_").unwrap_or(&kind).to_owned();
            let kind = PIECE_TYPES.iter().position(|t| *t == kind || t.replace('_', "") == kind).unwrap_or(0) as u32;
            let pack = u128::from_str_radix(&s("PackId").replace('-', ""), 16).unwrap_or(0);
            (s("PieceId"), kind, pack, p.get("IsDefault").and_then(|b| b.as_bool()).unwrap_or(false), s("ProductId"))
        })
        .collect();
    let tints = v
        .get("PieceTintColors")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let colours: Vec<u32> = t.get("Colors")?.as_array()?.iter().map(|c| colour(c.as_str().unwrap_or("0"))).collect();
            Some((t.get("PieceType")?.as_str()?.to_owned(), colours.try_into().ok()?))
        })
        .collect();
    Some(BedrockSkin {
        resource_patch: text("SkinResourcePatch"),
        image: skin,
        animations,
        cape,
        geometry: text("SkinGeometryData"),
        geometry_engine: text("SkinGeometryDataEngineVersion"),
        animation_data: plain("SkinAnimationData"),
        cape_id: plain("CapeId"),
        slim: plain("ArmSize") == "slim",
        color: colour(&plain("SkinColor")),
        pieces,
        tints,
        premium: flag("PremiumSkin"),
        persona: flag("PersonaSkin"),
        cape_on_classic: flag("CapeOnClassicSkin"),
    })
}

/// The skins of the Bedrock players on this bridge, by the name Java knows them by.
static BEDROCK: Mutex<Option<HashMap<String, Skin>>> = Mutex::new(None);

/// A Bedrock player joined with this skin (None: left).
pub fn set_bedrock(name: &str, skin: Option<BedrockSkin>) {
    let mut all = BEDROCK.lock().unwrap_or_else(|e| e.into_inner());
    let all = all.get_or_insert_with(HashMap::new);
    match skin {
        Some(b) => {
            all.insert(name.to_owned(), Skin { image: Arc::new(Vec::new()), slim: b.slim, bedrock: Some(Arc::new(b)) });
        }
        None => {
            all.remove(name);
        }
    }
}

/// The skin of the Bedrock player on this bridge Java knows by `name`.
pub fn bedrock(name: &str) -> Option<Skin> {
    BEDROCK.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(name).cloned()
}

const TEXTURES: &str = "textures.minecraft.net/texture/";

/// The skin URL and arm model (`slim`: Alex's) a `textures` property value names. Only Mojang's
/// texture server: a profile property never makes the host fetch from anywhere else.
pub fn texture_url(value: &str) -> Option<(String, bool)> {
    use base64::Engine;
    let json = base64::engine::general_purpose::STANDARD.decode(value.trim()).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&json).ok()?;
    let skin = v.get("textures")?.get("SKIN")?;
    let url = skin.get("url")?.as_str()?;
    let slim = skin.get("metadata").and_then(|m| m.get("model")).and_then(|m| m.as_str()) == Some("slim");
    let hash = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://"))?.strip_prefix(TEXTURES)?;
    if hash.is_empty() || hash.len() > 128 || !hash.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    Some((format!("https://{TEXTURES}{hash}"), slim))
}

/// A skin PNG as 64x64 RGBA. A legacy 64x32 skin gets its left arm and leg from the right ones
/// and the base layer is made opaque, as Java's `SkinTextureDownloader.processLegacySkin` does.
pub fn decode_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    if w != 64 || (h != 64 && h != 32) {
        return None;
    }
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => return None, // EXPAND turns these into RGB(A)
    };
    let mut img = vec![0u8; 64 * 64 * 4];
    for y in 0..h {
        let line = &buf[y * info.line_size..][..w * channels];
        for x in 0..w {
            let p = &line[x * channels..][..channels];
            let rgba = match channels {
                4 => [p[0], p[1], p[2], p[3]],
                3 => [p[0], p[1], p[2], 255],
                2 => [p[0], p[0], p[0], p[1]],
                _ => [p[0], p[0], p[0], 255],
            };
            img[(y * 64 + x) * 4..][..4].copy_from_slice(&rgba);
        }
    }
    let legacy = h == 32;
    if legacy {
        // NativeImage.copyRect(x, y, dx, dy, w, h, mirror x, no mirror y).
        for (x, y, dx, dy, cw, ch) in [
            (4, 16, 16, 32, 4, 4),
            (8, 16, 16, 32, 4, 4),
            (0, 20, 24, 32, 4, 12),
            (4, 20, 16, 32, 4, 12),
            (8, 20, 8, 32, 4, 12),
            (12, 20, 16, 32, 4, 12),
            (44, 16, -8, 32, 4, 4),
            (48, 16, -8, 32, 4, 4),
            (40, 20, 0, 32, 4, 12),
            (44, 20, -8, 32, 4, 12),
            (48, 20, -16, 32, 4, 12),
            (52, 20, -8, 32, 4, 12),
        ] {
            for j in 0..ch {
                for i in 0..cw {
                    let from = ((y + j) * 64 + x + i) as usize * 4;
                    let to = ((y + dy + j) * 64 + x + dx + cw - 1 - i) as usize * 4;
                    let px: [u8; 4] = img[from..from + 4].try_into().expect("four bytes");
                    img[to..to + 4].copy_from_slice(&px);
                }
            }
        }
    }
    let opaque = |img: &mut Vec<u8>, x0: usize, y0: usize, x1: usize, y1: usize| {
        for y in y0..y1 {
            for x in x0..x1 {
                img[(y * 64 + x) * 4 + 3] = 255;
            }
        }
    };
    opaque(&mut img, 0, 0, 32, 16);
    if legacy {
        // doNotchTransparencyHack: a hat layer drawn all opaque is no hat at all.
        let hat_opaque = (0..32).all(|y| (32..64).all(|x| img[(y * 64 + x) * 4 + 3] >= 128));
        if hat_opaque {
            for y in 0..32 {
                for x in 32..64 {
                    img[(y * 64 + x) * 4..][..4].fill(0);
                }
            }
        }
    }
    opaque(&mut img, 0, 16, 64, 32);
    opaque(&mut img, 16, 48, 48, 64);
    Some(img)
}

/// The skin at `url` (from [`texture_url`]), fetched once and kept: every Bedrock player sees the
/// same skins, and a player coming back into view needs it again.
#[cfg(feature = "game")]
pub fn fetch(url: &str) -> Option<Arc<Vec<u8>>> {
    use std::{collections::HashMap, io::Read, sync::Mutex};
    static CACHE: Mutex<Option<HashMap<String, Arc<Vec<u8>>>>> = Mutex::new(None);
    if let Some(hit) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).get(url) {
        return Some(hit.clone());
    }
    let response = ureq::get(url).timeout(std::time::Duration::from_secs(15)).call().ok()?;
    let mut bytes = Vec::new();
    response.into_reader().take(1 << 20).read_to_end(&mut bytes).ok()?;
    let image = Arc::new(decode_png(&bytes)?);
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(url.to_owned(), image.clone());
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    fn property(json: &str) -> String {
        base64::engine::general_purpose::STANDARD.encode(json)
    }

    #[test]
    fn only_mojangs_texture_server_is_fetched() {
        let wide = property(r#"{"textures":{"SKIN":{"url":"http://textures.minecraft.net/texture/abc123"}}}"#);
        assert_eq!(texture_url(&wide), Some(("https://textures.minecraft.net/texture/abc123".into(), false)));
        let slim = property(r#"{"textures":{"SKIN":{"url":"https://textures.minecraft.net/texture/ff","metadata":{"model":"slim"}}}}"#);
        assert_eq!(texture_url(&slim), Some(("https://textures.minecraft.net/texture/ff".into(), true)));
        for bad in [
            r#"{"textures":{"SKIN":{"url":"https://example.com/texture/abc"}}}"#,
            r#"{"textures":{"SKIN":{"url":"https://textures.minecraft.net/texture/../x"}}}"#,
            r#"{"textures":{"SKIN":{"url":"https://textures.minecraft.net.evil.com/texture/abc"}}}"#,
            r#"{"textures":{"CAPE":{"url":"https://textures.minecraft.net/texture/abc"}}}"#,
        ] {
            assert_eq!(texture_url(&property(bad)), None, "{bad}");
        }
        assert_eq!(texture_url("not base64"), None);
    }

    fn encode(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(rgba).unwrap();
        out
    }

    /// A public profile's skin, fetched from Mojang (network: run by hand).
    #[cfg(feature = "game")]
    #[test]
    #[ignore]
    fn fetches_a_real_skin() {
        let profile: serde_json::Value = ureq::get("https://sessionserver.mojang.com/session/minecraft/profile/069a79f444e94726a5befca90e38aaf5")
            .call()
            .unwrap()
            .into_string()
            .map(|body| serde_json::from_str(&body).unwrap())
            .unwrap();
        let value = profile["properties"].as_array().unwrap().iter().find(|p| p["name"] == "textures").unwrap()["value"].as_str().unwrap().to_owned();
        let (url, slim) = texture_url(&value).expect("a texture URL");
        println!("{url} slim {slim}");
        let image = fetch(&url).expect("a decoded skin");
        assert_eq!(image.len(), 64 * 64 * 4);
        assert!(Arc::ptr_eq(&image, &fetch(&url).unwrap()), "fetched once");
    }

    #[test]
    fn modern_skins_pass_through_and_legacy_ones_get_left_limbs() {
        let mut modern = vec![0u8; 64 * 64 * 4];
        modern[(10 * 64 + 12) * 4..][..4].copy_from_slice(&[1, 2, 3, 255]);
        let img = decode_png(&encode(64, 64, &modern)).unwrap();
        assert_eq!(&img[(10 * 64 + 12) * 4..][..4], &[1, 2, 3, 255]);
        // Legacy: the right leg's front (x 4..8, y 20..32) is mirrored into the left leg's
        // front (x 20..24, y 52..64).
        let mut legacy = vec![0u8; 64 * 32 * 4];
        legacy[(20 * 64 + 4) * 4..][..4].copy_from_slice(&[9, 8, 7, 255]);
        let img = decode_png(&encode(64, 32, &legacy)).unwrap();
        assert_eq!(img.len(), 64 * 64 * 4);
        assert_eq!(&img[(52 * 64 + 23) * 4..][..4], &[9, 8, 7, 255]);
        // Other sizes are not skins.
        assert!(decode_png(&encode(32, 32, &vec![0; 32 * 32 * 4])).is_none());
        assert!(decode_png(b"not a png").is_none());
    }
}
