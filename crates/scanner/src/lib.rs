//! docintel-scanner: walk the document root and diff it against known hashes.
//! See docs/superpowers/specs/2026-12-11-docintel-design.md section 3.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use docintel_core::doc_id_for;

const EXTENSIONS: &[&str] = &["pdf", "txt", "md"];

#[derive(Clone, Debug)]
pub struct FoundFile {
    /// Root-relative path with `/` separators.
    pub rel_path: String,
    pub abs_path: PathBuf,
    /// blake3 hex hash of the file content.
    pub hash: String,
}

#[derive(Debug, Default)]
pub struct ScanDiff {
    pub new_or_changed: Vec<FoundFile>,
    /// Doc ids present in `known` but no longer on disk.
    pub deleted: Vec<String>,
}

/// Walk `root` (no symlinks, no hidden entries, nothing under `index_dir`) and
/// diff supported files against `known` (doc_id -> hash).
pub fn scan(
    root: &Path,
    index_dir: &Path,
    known: &HashMap<String, String>,
) -> io::Result<ScanDiff> {
    let index_dir = index_dir
        .canonicalize()
        .unwrap_or_else(|_| index_dir.to_path_buf());
    let mut diff = ScanDiff::default();
    let mut seen = HashSet::new();
    let mut stack = vec![(root.to_path_buf(), String::new())];
    while let Some((dir, rel_dir)) = stack.pop() {
        if dir.canonicalize().is_ok_and(|d| d.starts_with(&index_dir)) {
            continue;
        }
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.starts_with('.') {
                continue;
            }
            let rel = if rel_dir.is_empty() {
                name.to_string()
            } else {
                format!("{rel_dir}/{name}")
            };
            let ft = entry.file_type()?;
            let path = entry.path();
            if ft.is_dir() {
                stack.push((path, rel));
            } else if ft.is_file() && is_supported(&path) {
                let doc_id = doc_id_for(&rel);
                let hash = hash_file(&path)?;
                if known.get(&doc_id) != Some(&hash) {
                    diff.new_or_changed.push(FoundFile {
                        rel_path: rel,
                        abs_path: path,
                        hash,
                    });
                }
                seen.insert(doc_id);
            }
        }
    }
    diff.deleted = known
        .keys()
        .filter(|id| !seen.contains(*id))
        .cloned()
        .collect();
    diff.deleted.sort();
    diff.new_or_changed
        .sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(diff)
}

fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn hash_file(path: &Path) -> io::Result<String> {
    let mut hasher = blake3::Hasher::new();
    io::copy(&mut File::open(path)?, &mut hasher)?;
    Ok(hasher.finalize().to_hex().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_check_is_case_insensitive() {
        assert!(is_supported(Path::new("a.PDF")));
        assert!(is_supported(Path::new("a.md")));
        assert!(!is_supported(Path::new("a.docx")));
        assert!(!is_supported(Path::new("pdf")));
    }
}
