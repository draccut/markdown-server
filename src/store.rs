use std::fs;
use std::path::{Path, Component};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use crate::conf_warpper::md_files;

#[derive(Clone)]
pub struct FileEntry {
    pub real_path: String,
    pub url_name: String,
    pub text: String,
    pub bytes: Vec<u8>,
    pub image: Option<String>,
    pub is_markdown: bool,
    pub is_image: bool,
    pub mtime: SystemTime,
}

pub type FileStore = Arc<Mutex<Vec<FileEntry>>>;

pub fn is_safe_relative_path(rel: &str) -> bool {
    if rel.is_empty() || rel.contains('\0') {
        return false;
    }
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(s) => {
                if s.is_empty() || s.to_str().map_or(true, |t| t.contains('\0')) {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

pub fn to_url_name(real: &str) -> String {
    let lower = real.to_ascii_lowercase();
    if lower.ends_with(".md") {
        real[..real.len() - 3].to_string()
    } else {
        real.replace('.', "_")
    }
}

pub fn resolve_by_url<'a>(url: &str, files: &'a [FileEntry]) -> Option<&'a FileEntry> {
    files.iter().find(|e| e.url_name == url)
}

pub fn load_all_files() -> std::io::Result<Vec<FileEntry>> {
    let root = Path::new(md_files());
    let mut entries = Vec::new();
    collect_files(root, root, &mut entries)?;
    let image_paths: Vec<String> = entries
        .iter()
        .filter(|e| e.is_image)
        .map(|e| e.real_path.clone())
        .collect();
    for entry in entries.iter_mut() {
        if !entry.is_markdown {
            continue;
        }
        let stem = Path::new(&entry.real_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let dir = Path::new(&entry.real_path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let candidates = [
            if dir.is_empty() { format!("{}.png", stem) } else { format!("{}/{}.png", dir, stem) },
            if dir.is_empty() { format!("{}.jpg", stem) } else { format!("{}/{}.jpg", dir, stem) },
            if dir.is_empty() { format!("{}.jpeg", stem) } else { format!("{}/{}.jpeg", dir, stem) },
        ];
        for cand in &candidates {
            if image_paths.iter().any(|img| img == cand) {
                entry.image = Some(cand.clone());
                break;
            }
        }
    }
    entries.sort_by(|a, b| b.mtime.cmp(&a.mtime));
    Ok(entries)
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<FileEntry>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out)?;
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let rel = match path.strip_prefix(root) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let name = match rel.to_str() {
            Some(s) => s.replace('\\', "/"),
            None => continue,
        };
        if !is_safe_relative_path(&name) {
            eprintln!("Skipping unsafe path: {}", name);
            continue;
        }
        let meta = fs::metadata(&path)?;
        let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let lower = name.to_ascii_lowercase();
        let is_markdown = lower.ends_with(".md");
        let is_image = lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".gif")
            || lower.ends_with(".webp")
            || lower.ends_with(".svg");
        if !(is_markdown || is_image) {
            continue;
        }
        let (text, bytes) = if is_markdown {
            (fs::read_to_string(&path).unwrap_or_default(), Vec::new())
        } else {
            (String::new(), fs::read(&path).unwrap_or_default())
        };
        out.push(FileEntry {
            real_path: name.clone(),
            url_name: to_url_name(&name),
            text,
            bytes,
            image: None,
            is_markdown,
            is_image,
            mtime,
        });
    }
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_url_name_strips_md() {
        assert_eq!(to_url_name("notes/hello.md"), "notes/hello");
        assert_eq!(to_url_name("README.md"), "README");
        assert_eq!(to_url_name("a/b/c.md"), "a/b/c");
    }

    #[test]
    fn to_url_name_replaces_dots() {
        assert_eq!(to_url_name("img/photo.png"), "img/photo_png");
        assert_eq!(to_url_name("file.tar.gz"), "file_tar_gz");
        assert_eq!(to_url_name("a.b.c.d"), "a_b_c_d");
        assert_eq!(to_url_name("noext"), "noext");
    }

    #[test]
    fn rejects_path_traversal() {
        assert!(!is_safe_relative_path("../etc/passwd"));
        assert!(!is_safe_relative_path("foo/../../bar"));
        assert!(!is_safe_relative_path("/absolute/path"));
        assert!(!is_safe_relative_path(""));
        assert!(!is_safe_relative_path("\0null"));
        assert!(!is_safe_relative_path("."));
        assert!(!is_safe_relative_path(".."));
    }

    #[test]
    fn accepts_normal_relative_paths() {
        assert!(is_safe_relative_path("notes/hello.md"));
        assert!(is_safe_relative_path("img/photo.png"));
        assert!(is_safe_relative_path("a/b/c/d"));
        assert!(is_safe_relative_path("simple"));
    }

    fn make_test_entry(real: &str) -> FileEntry {
        FileEntry {
            real_path: real.to_string(),
            url_name: to_url_name(real),
            text: String::new(),
            bytes: Vec::new(),
            image: None,
            is_markdown: real.ends_with(".md"),
            is_image: real.ends_with(".png") || real.ends_with(".jpg") || real.ends_with(".jpeg"),
            mtime: SystemTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn resolve_finds_correct_entry() {
        let files = vec![
            make_test_entry("notes/hello.md"),
            make_test_entry("img/photo.png"),
            make_test_entry("docs/v1.2.md"),
        ];
        let e = resolve_by_url("notes/hello", &files).unwrap();
        assert_eq!(e.real_path, "notes/hello.md");
        assert!(e.is_markdown);
        let e = resolve_by_url("img/photo_png", &files).unwrap();
        assert_eq!(e.real_path, "img/photo.png");
        assert!(e.is_image);
    }

    #[test]
    fn resolve_returns_none_for_unknown() {
        let files = vec![make_test_entry("a.md")];
        assert!(resolve_by_url("does-not-exist", &files).is_none());
        assert!(resolve_by_url("../etc/passwd", &files).is_none());
        assert!(resolve_by_url("a.md", &files).is_none());
    }
}
