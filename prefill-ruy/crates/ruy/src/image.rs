use std::fs;
use std::path::Path;

use crate::types::ContentBlock;

const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Loads a local image file and returns a base64-encoded `ContentBlock::Image`.
pub fn load_image_block(path: &Path) -> Result<ContentBlock, String> {
    let media_type = detect_media_type(path)?;
    let bytes = fs::read(path)
        .map_err(|err| format!("failed to read image '{}': {err}", path.display()))?;
    if bytes.is_empty() {
        return Err(format!("image '{}' is empty", path.display()));
    }
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(format!(
            "image '{}' exceeds {} MiB limit",
            path.display(),
            MAX_IMAGE_BYTES / (1024 * 1024)
        ));
    }
    Ok(ContentBlock::Image {
        media_type: media_type.to_string(),
        data: encode_base64(&bytes),
    })
}

/// Detects an image MIME type from the file extension.
pub fn detect_media_type(path: &Path) -> Result<&'static str, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match ext.as_str() {
        "png" => Ok("image/png"),
        "jpg" | "jpeg" => Ok("image/jpeg"),
        "gif" => Ok("image/gif"),
        "webp" => Ok("image/webp"),
        _ => Err(format!(
            "unsupported image format '{}' (expected png, jpg, jpeg, gif, or webp)",
            path.display()
        )),
    }
}

/// Encodes bytes as standard RFC 4648 base64 with `=` padding.
pub fn encode_base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(B64_TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::fs;
    use tempfile::tempdir;

    use super::{detect_media_type, encode_base64, load_image_block};
    use crate::types::ContentBlock;

    #[test]
    fn encodes_rfc4648_base64_vectors() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn loads_png_image_and_rejects_unknown_ext() {
        let dir = tempdir().unwrap();
        let png = dir.path().join("shot.png");
        fs::write(&png, b"\x89PNG\r\n").unwrap();

        let block = load_image_block(&png).unwrap();
        assert_eq!(
            block,
            ContentBlock::Image {
                media_type: "image/png".to_string(),
                data: encode_base64(b"\x89PNG\r\n"),
            }
        );
        assert!(detect_media_type(&dir.path().join("doc.pdf")).is_err());
    }
}
