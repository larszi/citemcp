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

/// What the store already knows about a document.
#[derive(Clone, Debug)]
pub struct KnownDoc {
    /// Root-relative path with `/` separators.
    pub path: String,
    pub hash: String,
}

/// Walk `root` (no symlinks, no hidden entries, nothing under `index_dir`) and
/// diff supported files against `known` (doc_id -> known doc).
///
/// Only an unreadable `root` is an error. Unreadable subdirectories and files are
/// skipped with a warning; known documents under them are not reported as deleted.
pub fn scan(
    root: &Path,
    index_dir: &Path,
    known: &HashMap<String, KnownDoc>,
) -> io::Result<ScanDiff> {
    let index_dir = index_dir
        .canonicalize()
        .unwrap_or_else(|_| index_dir.to_path_buf());
    let mut diff = ScanDiff::default();
    // Doc ids seen on disk, including files that could not be hashed.
    let mut seen = HashSet::new();
    // Rel paths (with trailing `/`) of directories that could not be fully read.
    let mut unreadable_dirs: Vec<String> = Vec::new();
    let root_entries = std::fs::read_dir(root)?;
    let mut stack = vec![(root.to_path_buf(), String::new(), Some(root_entries))];
    while let Some((dir, rel_dir, entries)) = stack.pop() {
        if dir.canonicalize().is_ok_and(|d| d.starts_with(&index_dir)) {
            continue;
        }
        let mark_unreadable = |dirs: &mut Vec<String>, e: io::Error| {
            let msg = e.to_string();
            let prefix = unreadable_prefix(&rel_dir, e)?;
            tracing::warn!("skipping unreadable directory {}: {msg}", dir.display());
            dirs.push(prefix);
            io::Result::Ok(())
        };
        let entries = match entries.map_or_else(|| std::fs::read_dir(&dir), Ok) {
            Ok(it) => it,
            Err(e) => {
                mark_unreadable(&mut unreadable_dirs, e)?;
                continue;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(en) => en,
                Err(e) => {
                    mark_unreadable(&mut unreadable_dirs, e)?;
                    continue;
                }
            };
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
            let path = entry.path();
            let ft = match entry.file_type() {
                Ok(ft) => ft,
                Err(e) => {
                    tracing::warn!("skipping {}: {e}", path.display());
                    // Unknown kind: protect both a file and a directory at this path.
                    seen.insert(doc_id_for(&rel));
                    unreadable_dirs.push(format!("{rel}/"));
                    continue;
                }
            };
            if ft.is_dir() {
                stack.push((path, rel, None));
            } else if ft.is_file() && is_supported(&path) {
                let doc_id = doc_id_for(&rel);
                seen.insert(doc_id.clone());
                let hash = match hash_file(&path) {
                    Ok(h) => h,
                    Err(e) => {
                        tracing::warn!("skipping unreadable file {}: {e}", path.display());
                        continue;
                    }
                };
                if known.get(&doc_id).map(|k| &k.hash) != Some(&hash) {
                    diff.new_or_changed.push(FoundFile {
                        rel_path: rel,
                        abs_path: path,
                        hash,
                    });
                }
            }
        }
    }
    diff.deleted = deleted_ids(known, &seen, &unreadable_dirs);
    diff.new_or_changed
        .sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(diff)
}

/// Prefix protecting everything under an unreadable directory. An error while
/// reading the root itself (`rel_dir == ""`) is a hard error.
fn unreadable_prefix(rel_dir: &str, e: io::Error) -> io::Result<String> {
    if rel_dir.is_empty() {
        return Err(e);
    }
    Ok(format!("{rel_dir}/"))
}

/// Known doc ids neither seen on disk nor under an unreadable directory, sorted.
fn deleted_ids(
    known: &HashMap<String, KnownDoc>,
    seen: &HashSet<String>,
    unreadable_dirs: &[String],
) -> Vec<String> {
    let mut out: Vec<String> = known
        .iter()
        .filter(|(id, k)| {
            !seen.contains(*id) && !unreadable_dirs.iter().any(|d| k.path.starts_with(d))
        })
        .map(|(id, _)| id.clone())
        .collect();
    out.sort();
    out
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

    fn known(paths: &[&str]) -> HashMap<String, KnownDoc> {
        paths
            .iter()
            .map(|p| {
                (
                    doc_id_for(p),
                    KnownDoc {
                        path: p.to_string(),
                        hash: "h".into(),
                    },
                )
            })
            .collect()
    }

    #[test]
    fn root_read_error_is_hard_error() {
        let e = unreadable_prefix("", io::Error::other("boom")).unwrap_err();
        assert_eq!(e.to_string(), "boom");
        assert_eq!(
            unreadable_prefix("a/b", io::Error::other("x")).unwrap(),
            "a/b/"
        );
    }

    #[test]
    fn unreadable_prefix_protects_only_its_subtree() {
        let k = known(&["closed/x.txt", "closedness.txt", "seen.txt"]);
        let seen = HashSet::from([doc_id_for("seen.txt")]);
        let deleted = deleted_ids(&k, &seen, &["closed/".to_string()]);
        assert_eq!(deleted, vec![doc_id_for("closedness.txt")]);
    }

    #[test]
    fn extension_check_is_case_insensitive() {
        assert!(is_supported(Path::new("a.PDF")));
        assert!(is_supported(Path::new("a.md")));
        assert!(!is_supported(Path::new("a.docx")));
        assert!(!is_supported(Path::new("pdf")));
    }
}
