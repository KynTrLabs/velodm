use crate::models::Category;
use std::path::{Path, PathBuf};

/// Detect category automatically from file extension.
pub fn categorize_filename(filename: &str) -> Category {
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match ext.as_str() {
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "flv" | "wmv" | "m4v" | "ts" | "m3u8" | "mpd" => {
            Category::Videos
        }
        "mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "opus" | "wma" => Category::Music,
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "iso" | "cab" => {
            Category::Archives
        }
        "exe" | "msi" | "msix" | "appx" | "bat" | "ps1" | "apk" | "dmg" | "deb" | "rpm" => {
            Category::Programs
        }
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "md"
        | "epub" | "rtf" | "odt" => Category::Documents,
        _ => Category::Downloads,
    }
}

/// Sanitize filename for Windows filesystem.
pub fn sanitize_filename(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
    let base = trimmed
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("download.bin");
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches('.');
    if cleaned.is_empty() {
        "download.bin".to_string()
    } else {
        cleaned.to_string()
    }
}

/// Resolve destination folder taking auto-categorize into account.
pub fn resolve_target_dir(base_dir: &str, category: Category, auto_categorize: bool) -> PathBuf {
    let base = PathBuf::from(base_dir);
    if !auto_categorize {
        return base;
    }
    let sub = category.subfolder_name();
    if sub.is_empty() {
        base
    } else {
        base.join(sub)
    }
}

/// Resolve unique filename in `dir`: if `file.zip` exists (or `file.zip.velodm` exists),
/// produce `file (1).zip`, `file (2).zip`, etc.
pub fn resolve_unique_path(dir: &Path, filename: &str) -> (String, PathBuf) {
    let safe = sanitize_filename(filename);
    let candidate = dir.join(&safe);
    let temp_candidate = temp_part_path(&candidate);
    if !candidate.exists() && !temp_candidate.exists() {
        return (safe, candidate);
    }

    let path = Path::new(&safe);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = path.extension().and_then(|e| e.to_str());

    for idx in 1..=9999u32 {
        let new_name = match ext {
            Some(e) if !e.is_empty() => format!("{} ({}).{}", stem, idx, e),
            _ => format!("{} ({})", stem, idx),
        };
        let p = dir.join(&new_name);
        if !p.exists() && !temp_part_path(&p).exists() {
            return (new_name, p);
        }
    }

    let fallback = format!("{}_{}", uuid::Uuid::new_v4(), safe);
    (fallback.clone(), dir.join(fallback))
}

/// Path of the temporary staging file while downloading.
pub fn temp_part_path(final_path: &Path) -> PathBuf {
    let mut os = final_path.as_os_str().to_os_string();
    os.push(".velodm");
    PathBuf::from(os)
}
