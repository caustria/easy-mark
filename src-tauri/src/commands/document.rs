use std::io::Write;
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use crate::documents::{looks_binary, DEGRADED_DOCUMENT_BYTES, MAX_DOCUMENT_BYTES};
use crate::models::{EditorConfig, IndentStyle, LineEnding, OpenDocument};
use crate::state::recover_lock;
use crate::workspace::WorkspaceRegistry;
use base64::Engine;

const MAX_PREVIEW_ASSET_BYTES: u64 = 20 * 1024 * 1024;
const MAX_PREVIEW_TARGET_BYTES: usize = 4096;

#[tauri::command(rename_all = "camelCase")]
pub fn read_document(
    root_id: String,
    relative_path: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<OpenDocument, String> {
    read_document_impl(root_id, relative_path, false, registry)
}

#[tauri::command(rename_all = "camelCase")]
pub fn read_document_as_text(
    root_id: String,
    relative_path: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<OpenDocument, String> {
    read_document_impl(root_id, relative_path, true, registry)
}

#[tauri::command(rename_all = "camelCase")]
pub fn read_workspace_asset(
    root_id: String,
    relative_path: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<String, String> {
    let registry = recover_lock(registry.inner());
    let path = registry.resolve_existing(&root_id, &relative_path)?;
    if !path.is_file() {
        return Err("Requested asset is not a file".into());
    }
    let mime = asset_mime(&path).ok_or("Unsupported preview asset type")?;
    let size = path
        .metadata()
        .map(|metadata| metadata.len())
        .unwrap_or_default();
    if size > MAX_PREVIEW_ASSET_BYTES {
        return Err("Asset exceeds the 20 MiB preview limit".into());
    }
    let bytes = std::fs::read(&path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    if mime.starts_with("image/") && !validate_image_content(&path, &bytes) {
        return Err("Preview image content does not match its file type".into());
    }
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// Load a local image that may live **outside** the workspace root.
///
/// Per the §29 decision, preview images are allowed to resolve outside the
/// registered root. To keep that allowance narrow, this command only serves
/// recognized image types, applies the same size cap, and is the single path
/// permitted to read files that `read_workspace_asset` would reject for
/// containment. Non-image files outside the root remain inaccessible.
#[tauri::command(rename_all = "camelCase")]
pub fn read_preview_image(
    root_id: String,
    document_relative_path: String,
    target: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<String, String> {
    let registry = recover_lock(registry.inner());
    let root = registry.root(&root_id)?;
    if target.is_empty()
        || target.len() > MAX_PREVIEW_TARGET_BYTES
        || target.contains('\0')
        || target.starts_with("//")
        || has_disallowed_preview_scheme(&target)
    {
        return Err("Invalid local preview image path".into());
    }
    let document = registry.resolve_existing(&root_id, &document_relative_path)?;
    if !document.is_file() {
        return Err("Preview document is not a file".into());
    }
    let candidate = resolve_preview_image_path(root, &document, &target);
    let path = candidate
        .canonicalize()
        .map_err(|error| format!("Could not access {}: {error}", candidate.display()))?;
    if !path.is_file() {
        return Err("Requested image is not a file".into());
    }
    let Some(mime) = image_mime(&path) else {
        return Err("Only raster image files can be loaded from outside the workspace".into());
    };
    let size = path
        .metadata()
        .map(|metadata| metadata.len())
        .unwrap_or_default();
    if size > MAX_PREVIEW_ASSET_BYTES {
        return Err("Image exceeds the 20 MiB preview limit".into());
    }
    let bytes = std::fs::read(&path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    if !validate_image_content(&path, &bytes) {
        return Err("Preview image content does not match its file type".into());
    }
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

fn has_disallowed_preview_scheme(target: &str) -> bool {
    let Some((scheme, _)) = target.split_once(':') else {
        return false;
    };
    if scheme.eq_ignore_ascii_case("file") {
        return false;
    }
    !(cfg!(windows) && scheme.len() == 1 && scheme.as_bytes()[0].is_ascii_alphabetic())
}

/// Resolve a preview image target against the document directory, allowing
/// absolute and parent-escaping paths. Containment is intentionally not
/// enforced here; `read_preview_image` restricts the result to image files.
fn resolve_preview_image_path(
    root: &std::path::Path,
    document: &std::path::Path,
    target: &str,
) -> std::path::PathBuf {
    let mut cleaned = target.strip_prefix("file://").unwrap_or(target).to_string();
    // `file:///C:/x.png` decodes to `/C:/x.png`; drop the leading slash so the
    // Windows drive path parses correctly.
    if cfg!(windows) {
        let bytes = cleaned.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[2] == b':' {
            cleaned.remove(0);
        }
    }
    let candidate = std::path::Path::new(&cleaned);
    if candidate.is_absolute() {
        return candidate.to_path_buf();
    }
    let base = document.parent().unwrap_or(root);
    base.join(cleaned.replace('/', std::path::MAIN_SEPARATOR_STR))
}

fn image_mime(path: &std::path::Path) -> Option<&'static str> {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => Some("image/png"),
        Some("jpg" | "jpeg") => Some("image/jpeg"),
        Some("gif") => Some("image/gif"),
        Some("webp") => Some("image/webp"),
        Some("bmp") => Some("image/bmp"),
        Some("ico") => Some("image/x-icon"),
        Some("avif") => Some("image/avif"),
        _ => None,
    }
}

fn asset_mime(path: &std::path::Path) -> Option<&'static str> {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => Some("image/png"),
        Some("jpg" | "jpeg") => Some("image/jpeg"),
        Some("gif") => Some("image/gif"),
        Some("webp") => Some("image/webp"),
        Some("svg") => Some("image/svg+xml"),
        Some("bmp") => Some("image/bmp"),
        Some("ico") => Some("image/x-icon"),
        Some("avif") => Some("image/avif"),
        Some("css") => Some("text/css"),
        Some("woff") => Some("font/woff"),
        Some("woff2") => Some("font/woff2"),
        _ => None,
    }
}

fn validate_image_content(path: &std::path::Path, bytes: &[u8]) -> bool {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        Some("jpg" | "jpeg") => bytes.starts_with(b"\xff\xd8\xff"),
        Some("gif") => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        Some("webp") => bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP",
        Some("bmp") => bytes.starts_with(b"BM"),
        Some("ico") => bytes.starts_with(b"\x00\x00\x01\x00"),
        Some("avif") => {
            bytes.len() >= 12
                && &bytes[4..8] == b"ftyp"
                && matches!(&bytes[8..12], b"avif" | b"avis")
        }
        Some("svg") => {
            let Ok(text) = std::str::from_utf8(bytes) else {
                return false;
            };
            let lowercase = text.to_ascii_lowercase();
            (lowercase.trim_start().starts_with("<svg")
                || lowercase.trim_start().starts_with("<?xml"))
                && !lowercase.contains("<script")
                && !lowercase.contains("javascript:")
                && !lowercase.contains("onload=")
                && !lowercase.contains("onerror=")
        }
        _ => false,
    }
}

#[tauri::command(rename_all = "camelCase")]
pub fn open_document_external(
    root_id: String,
    relative_path: String,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<(), String> {
    let path = recover_lock(registry.inner()).resolve_existing(&root_id, &relative_path)?;
    if !path.is_file() {
        return Err("Requested document is not a file".into());
    }
    #[cfg(target_os = "windows")]
    let result = std::process::Command::new("explorer.exe")
        .arg(&path)
        .spawn();
    #[cfg(target_os = "macos")]
    let result = std::process::Command::new("open").arg(&path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let result = std::process::Command::new("xdg-open").arg(&path).spawn();
    result
        .map(|_| ())
        .map_err(|error| format!("Could not open {}: {error}", path.display()))
}

fn read_document_impl(
    root_id: String,
    relative_path: String,
    allow_unsupported: bool,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<OpenDocument, String> {
    let registry = recover_lock(registry.inner());
    let path = registry.resolve_existing(&root_id, &relative_path)?;
    if !path.is_file() {
        return Err("Requested document is not a file".into());
    }

    let document_size = path
        .metadata()
        .map(|metadata| metadata.len())
        .unwrap_or_default();
    if document_size > 0 {
        if document_size > MAX_DOCUMENT_BYTES {
            return Err(format!(
                "File is too large to open as text ({} MiB); the limit is {} MiB",
                document_size / (1024 * 1024),
                MAX_DOCUMENT_BYTES / (1024 * 1024)
            ));
        }
    }

    let raw = std::fs::read(&path)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    if looks_binary(&raw) {
        return Err("File appears to be binary and cannot be opened as text".into());
    }
    let decoded = crate::documents::decode(&raw);
    let revision = disk_revision(&path, &raw)?;
    let classified = crate::documents::classify(&path);
    if !allow_unsupported && !classified.is_supported() {
        return Err("Requested file is not a supported document format".into());
    }
    let format = if allow_unsupported && !classified.is_supported() {
        crate::models::DocumentFormat::Text
    } else {
        classified
    };
    let editor_config = load_editor_config(registry.root(&root_id)?, &path);

    Ok(OpenDocument {
        id: document_id(&root_id, &relative_path),
        root_id,
        relative_path,
        format,
        text: decoded.text,
        encoding: decoded.encoding,
        had_bom: decoded.had_bom,
        line_ending: decoded.line_ending,
        editor_config,
        degraded_mode: document_size >= DEGRADED_DOCUMENT_BYTES,
        disk_revision: revision,
        dirty: false,
        externally_modified: false,
    })
}

#[tauri::command(rename_all = "camelCase")]
pub fn write_document(
    root_id: String,
    relative_path: String,
    text: String,
    line_ending: Option<LineEnding>,
    encoding: String,
    had_bom: bool,
    insert_final_newline: Option<bool>,
    expected_revision: Option<String>,
    registry: tauri::State<Mutex<WorkspaceRegistry>>,
) -> Result<String, String> {
    let registry = recover_lock(registry.inner());
    let path = registry.resolve_for_write(&root_id, &relative_path)?;

    if path.exists() {
        let current_bytes = std::fs::read(&path)
            .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
        let current = disk_revision(&path, &current_bytes)?;
        if expected_revision
            .as_deref()
            .is_some_and(|expected| expected != current)
        {
            return Err(
                "Document changed on disk; reload or resolve the conflict before saving".into(),
            );
        }
    }

    // The editor buffer is always LF-normalized; restore the document's original
    // line-ending style on disk so external tooling sees no spurious changes.
    let encoded = prepare_write_bytes(
        text,
        line_ending.unwrap_or_default(),
        &encoding,
        had_bom,
        insert_final_newline,
    )?;

    let temporary = path.with_extension(format!(
        "{}.easy-mark-tmp-{}",
        path.extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("document"),
        std::process::id()
    ));
    let mut file = std::fs::File::create(&temporary)
        .map_err(|error| format!("Could not create temporary document: {error}"))?;
    file.write_all(&encoded)
        .map_err(|error| format!("Could not write temporary document: {error}"))?;
    file.sync_all()
        .map_err(|error| format!("Could not sync temporary document: {error}"))?;
    crate::state::replace_file(&temporary, &path)
        .map_err(|error| format!("Could not replace {}: {error}", path.display()))?;

    disk_revision(&path, &encoded)
}

fn prepare_write_bytes(
    mut text: String,
    line_ending: LineEnding,
    encoding: &str,
    had_bom: bool,
    insert_final_newline: Option<bool>,
) -> Result<Vec<u8>, String> {
    if insert_final_newline == Some(true) && !text.ends_with('\n') {
        text.push('\n');
    } else if insert_final_newline == Some(false) {
        while text.ends_with('\n') {
            text.pop();
        }
    }
    let payload = match line_ending {
        LineEnding::Lf => text,
        LineEnding::Crlf => text.replace('\n', "\r\n"),
    };
    crate::documents::encode(&payload, encoding, had_bom)
}

fn load_editor_config(root: &std::path::Path, document: &std::path::Path) -> EditorConfig {
    let mut directories = Vec::new();
    let mut current = document.parent();
    while let Some(directory) = current {
        if !directory.starts_with(root) {
            break;
        }
        directories.push(directory.to_path_buf());
        if directory == root {
            break;
        }
        current = directory.parent();
    }
    directories.reverse();

    let mut result = EditorConfig::default();
    for directory in directories {
        let path = directory.join(".editorconfig");
        let Ok(content) = std::fs::read_to_string(path) else {
            continue;
        };
        let relative = document
            .strip_prefix(&directory)
            .unwrap_or(document)
            .to_string_lossy()
            .replace('\\', "/");
        apply_editor_config(&content, &relative, &mut result);
    }
    result
}

fn apply_editor_config(content: &str, relative_path: &str, result: &mut EditorConfig) {
    let mut section_matches = false;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let pattern = &line[1..line.len() - 1];
            section_matches = editorconfig_pattern_matches(pattern, relative_path);
            continue;
        }
        if !section_matches {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim().to_ascii_lowercase();
        match key.as_str() {
            "indent_style" => {
                result.indent_style = match value.as_str() {
                    "space" => Some(IndentStyle::Space),
                    "tab" => Some(IndentStyle::Tab),
                    _ => result.indent_style,
                }
            }
            "indent_size" => {
                if value != "tab" {
                    result.indent_size = value.parse().ok();
                }
            }
            "tab_width" => result.tab_width = value.parse().ok(),
            "end_of_line" => {
                result.end_of_line = match value.as_str() {
                    "lf" => Some(LineEnding::Lf),
                    "crlf" => Some(LineEnding::Crlf),
                    _ => result.end_of_line,
                }
            }
            "insert_final_newline" => {
                result.insert_final_newline = match value.as_str() {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => result.insert_final_newline,
                }
            }
            _ => {}
        }
    }
}

fn editorconfig_pattern_matches(pattern: &str, relative_path: &str) -> bool {
    let file_name = relative_path.rsplit('/').next().unwrap_or(relative_path);
    let pattern = pattern.trim_start_matches('/');
    let Ok(glob) = globset::GlobBuilder::new(pattern)
        .literal_separator(true)
        .build()
    else {
        return false;
    };
    let matcher = glob.compile_matcher();
    matcher.is_match(if pattern.contains('/') {
        relative_path
    } else {
        file_name
    })
}

fn disk_revision(path: &std::path::Path, content: &[u8]) -> Result<String, String> {
    let metadata = path
        .metadata()
        .map_err(|error| format!("Could not inspect {}: {error}", path.display()))?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    Ok(format!(
        "v1-{}-{modified}-{}",
        metadata.len(),
        content_hash(content)
    ))
}

fn content_hash(content: &[u8]) -> String {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in content {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn document_id(root_id: &str, relative_path: &str) -> String {
    let normalized = relative_path.replace('\\', "/");
    let comparison_key = if cfg!(windows) {
        normalized.to_lowercase()
    } else {
        normalized
    };
    format!(
        "{root_id}:document:{}",
        content_hash(comparison_key.as_bytes())
    )
}

#[cfg(test)]
mod tests {
    use super::{
        apply_editor_config, content_hash, document_id, has_disallowed_preview_scheme, image_mime,
        prepare_write_bytes, resolve_preview_image_path, validate_image_content,
    };
    use crate::models::{EditorConfig, IndentStyle, LineEnding};
    use std::path::Path;

    #[test]
    fn preview_images_only_accept_image_extensions() {
        assert_eq!(image_mime(Path::new("photo.PNG")), Some("image/png"));
        assert!(image_mime(Path::new("art.svg")).is_none());
        assert!(image_mime(Path::new("secrets.env")).is_none());
        assert!(image_mime(Path::new("notes.md")).is_none());
    }

    #[test]
    fn preview_image_paths_resolve_outside_the_root() {
        let root = std::env::temp_dir();
        let document = root.join("docs").join("guide.md");
        // A parent-escaping relative target resolves against the document
        // directory and is allowed to climb above the root.
        let resolved = resolve_preview_image_path(&root, &document, "../../shared/logo.png");
        assert!(resolved.to_string_lossy().contains("shared"));
        assert!(resolved
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir)));
        // Absolute targets are taken verbatim.
        let absolute = if cfg!(windows) {
            "C:/pics/x.png"
        } else {
            "/pics/x.png"
        };
        assert!(resolve_preview_image_path(&root, &document, absolute).is_absolute());
    }

    #[test]
    fn preview_images_reject_extension_spoofing() {
        assert!(validate_image_content(
            Path::new("image.png"),
            b"\x89PNG\r\n\x1a\npayload"
        ));
        assert!(!validate_image_content(
            Path::new("image.png"),
            b"<script>alert(1)</script>"
        ));
        assert!(!validate_image_content(
            Path::new("image.svg"),
            b"<svg onload=\"alert(1)\"></svg>"
        ));
    }

    #[test]
    fn preview_image_scheme_filter_allows_local_paths_only() {
        assert!(!has_disallowed_preview_scheme("../shared/image.png"));
        assert!(!has_disallowed_preview_scheme("file:///tmp/image.png"));
        if cfg!(windows) {
            assert!(!has_disallowed_preview_scheme("C:/images/photo.png"));
        }
        assert!(has_disallowed_preview_scheme(
            "https://example.com/image.png"
        ));
        assert!(has_disallowed_preview_scheme("javascript:alert(1)"));
    }

    #[test]
    fn revisions_detect_same_length_content_changes() {
        assert_ne!(content_hash(b"left"), content_hash(b"right"));
    }

    #[test]
    fn document_ids_normalize_path_separators() {
        assert_eq!(
            document_id("root", "docs\\guide.md"),
            document_id("root", "docs/guide.md")
        );
    }

    #[test]
    fn editorconfig_applies_matching_editor_keys() {
        let mut config = EditorConfig::default();
        apply_editor_config(
            "[*.md]\nindent_style = space\nindent_size = 2\nend_of_line = crlf\ninsert_final_newline = true",
            "docs/readme.md",
            &mut config,
        );
        assert!(matches!(config.indent_style, Some(IndentStyle::Space)));
        assert_eq!(config.indent_size, Some(2));
        assert_eq!(config.end_of_line, Some(LineEnding::Crlf));
        assert_eq!(config.insert_final_newline, Some(true));
    }

    #[test]
    fn write_preparation_applies_line_endings_and_final_newline() {
        assert_eq!(
            prepare_write_bytes(
                "one\ntwo".into(),
                LineEnding::Crlf,
                "UTF-8",
                false,
                Some(true)
            )
            .unwrap(),
            b"one\r\ntwo\r\n"
        );
        assert_eq!(
            prepare_write_bytes("one\n".into(), LineEnding::Lf, "UTF-8", false, Some(false))
                .unwrap(),
            b"one"
        );
    }
}
