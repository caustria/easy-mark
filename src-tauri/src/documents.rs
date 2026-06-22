use chardetng::EncodingDetector;
use std::path::Path;

use crate::models::{DocumentFormat, LineEnding};

/// Documents larger than this are refused as text to keep the editor responsive.
pub const MAX_DOCUMENT_BYTES: u64 = 16 * 1024 * 1024;
pub const DEGRADED_DOCUMENT_BYTES: u64 = 2 * 1024 * 1024;

pub struct DecodedDocument {
    pub text: String,
    pub encoding: String,
    pub had_bom: bool,
    pub line_ending: LineEnding,
}

/// Heuristic binary detection: a NUL byte in the leading window means the file
/// is not safe to load as text. Mirrors the common editor heuristic.
pub fn looks_binary(raw: &[u8]) -> bool {
    let window = &raw[..raw.len().min(8192)];
    window.contains(&0)
}

/// Determine the document's dominant line ending before newline normalization.
fn detect_line_ending(text: &str) -> LineEnding {
    let crlf = text.matches("\r\n").count();
    let lf_total = text.matches('\n').count();
    // `lf_total` counts the `\n` in every `\r\n`, so lone LFs are the remainder.
    if crlf > 0 && crlf >= lf_total - crlf {
        LineEnding::Crlf
    } else {
        LineEnding::Lf
    }
}

pub fn classify(path: &Path) -> DocumentFormat {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("md" | "markdown") => DocumentFormat::Markdown,
        Some("mdx") => DocumentFormat::Mdx,
        Some("html" | "htm") => DocumentFormat::Html,
        Some("txt") => DocumentFormat::Text,
        _ => DocumentFormat::Unsupported,
    }
}

pub fn decode(raw: &[u8]) -> DecodedDocument {
    let (decoded, encoding, had_bom) =
        if let Some((encoding, bom_len)) = encoding_rs::Encoding::for_bom(raw) {
            let (decoded, _) = encoding.decode_without_bom_handling(&raw[bom_len..]);
            (decoded.into_owned(), encoding.name().to_string(), true)
        } else if let Ok(text) = std::str::from_utf8(raw) {
            (text.to_string(), "UTF-8".to_string(), false)
        } else {
            let mut detector = EncodingDetector::new();
            detector.feed(raw, true);
            let encoding = detector.guess(None, true);
            let (decoded, _, _) = encoding.decode(raw);
            (decoded.into_owned(), encoding.name().to_string(), false)
        };

    let line_ending = detect_line_ending(&decoded);
    DecodedDocument {
        text: normalize(decoded),
        encoding,
        had_bom,
        line_ending,
    }
}

pub fn encode(text: &str, encoding_name: &str, had_bom: bool) -> Result<Vec<u8>, String> {
    let encoding = encoding_rs::Encoding::for_label(encoding_name.as_bytes())
        .ok_or_else(|| format!("Unsupported source encoding: {encoding_name}"))?;
    let (encoded, _, had_errors) = encoding.encode(text);
    if had_errors {
        return Err(format!(
            "The document contains characters that cannot be represented in {encoding_name}. Convert the file to UTF-8 before saving."
        ));
    }
    let mut bytes = Vec::new();
    if had_bom {
        match encoding.name() {
            "UTF-8" => bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]),
            "UTF-16LE" => bytes.extend_from_slice(&[0xFF, 0xFE]),
            "UTF-16BE" => bytes.extend_from_slice(&[0xFE, 0xFF]),
            _ => {}
        }
    }
    bytes.extend_from_slice(&encoded);
    Ok(bytes)
}

fn normalize(mut text: String) -> String {
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }
    text.replace("\r\n", "\n").replace('\r', "\n")
}

#[cfg(test)]
mod tests {
    use super::{classify, decode, detect_line_ending, encode, looks_binary};
    use crate::models::{DocumentFormat, LineEnding};
    use std::path::Path;

    #[test]
    fn classifies_supported_document_formats() {
        assert!(matches!(
            classify(Path::new("README.md")),
            DocumentFormat::Markdown
        ));
        assert!(matches!(
            classify(Path::new("page.mdx")),
            DocumentFormat::Mdx
        ));
        assert!(matches!(
            classify(Path::new("index.html")),
            DocumentFormat::Html
        ));
        assert!(matches!(
            classify(Path::new("notes.txt")),
            DocumentFormat::Text
        ));
        assert!(matches!(
            classify(Path::new("archive.epub")),
            DocumentFormat::Unsupported
        ));
    }

    #[test]
    fn decodes_legacy_text_and_normalizes_newlines() {
        let decoded = decode(b"Caf\xe9\r\nNext");
        assert_eq!(decoded.text, "Caf\u{e9}\nNext");
    }

    #[test]
    fn preserves_dominant_line_ending() {
        assert_eq!(decode(b"a\r\nb\r\nc").line_ending, LineEnding::Crlf);
        assert_eq!(decode(b"a\nb\nc").line_ending, LineEnding::Lf);
        // A single-line file with no terminator defaults to LF.
        assert_eq!(decode(b"only line").line_ending, LineEnding::Lf);
    }

    #[test]
    fn line_ending_detection_prefers_majority() {
        assert_eq!(detect_line_ending("a\r\nb\nc\r\n"), LineEnding::Crlf);
        assert_eq!(detect_line_ending("a\r\nb\nc\n"), LineEnding::Lf);
    }

    #[test]
    fn detects_binary_payloads() {
        assert!(looks_binary(b"PK\x03\x04\x00\x00binary"));
        assert!(!looks_binary(b"# Plain markdown\nwith text"));
    }

    #[test]
    fn preserves_legacy_encoding_and_rejects_lossy_writes() {
        assert_eq!(encode("Café", "windows-1252", false).unwrap(), b"Caf\xe9");
        assert!(encode("snowman ☃", "windows-1252", false).is_err());
    }

    #[test]
    fn preserves_utf8_bom() {
        let decoded = decode(b"\xef\xbb\xbfhello");
        assert!(decoded.had_bom);
        assert_eq!(
            encode(&decoded.text, &decoded.encoding, decoded.had_bom).unwrap(),
            b"\xef\xbb\xbfhello"
        );
    }
}
