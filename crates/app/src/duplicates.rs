//! Off-UI-thread hash-based duplicate file scanner.
//!
//! Pipeline avoids unnecessary disk I/O:
//! 1. Walk `roots` collecting non-empty regular files grouped by byte length.
//! 2. Retain only size buckets with 2+ files; compute a fast partial SHA-256 (first 4 KB + last
//!    4 KB) to discard non-matching files without reading gigabytes of data.
//! 3. Stream full 64 KB chunks for remaining candidates to verify exact SHA-256 matches.
//!
//! Deletions go through `Shell::trash` (Recycle Bin) — never silent permanent deletion.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest as _, Sha256};

const PARTIAL_WINDOW: usize = 4096;
const FULL_CHUNK: usize = 64 * 1024;

/// A group of byte-identical files sharing the same size and SHA-256 digest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DuplicateGroup {
    pub(crate) file_size: u64,
    pub(crate) hash_hex: String,
    pub(crate) paths: Vec<PathBuf>,
}

impl DuplicateGroup {
    /// Bytes recoverable by keeping one copy and moving the rest to the Recycle Bin.
    #[must_use]
    pub(crate) fn reclaimable_bytes(&self) -> u64 {
        self.file_size
            .saturating_mul(u64::try_from(self.paths.len().saturating_sub(1)).unwrap_or(0))
    }
}

/// Progress / result events streamed from the duplicate scanner thread.
#[derive(Clone, Debug)]
pub(crate) enum ScanUpdate {
    /// Running progress during directory walk and hashing.
    Progress {
        scanned_files: usize,
        hashed_candidates: usize,
    },
    /// Completed (or cancelled cleanly) with duplicate groups sorted largest wasted space first.
    Finished {
        groups: Vec<DuplicateGroup>,
        scanned_files: usize,
        cancelled: bool,
    },
}

/// Runs the 3-stage duplicate scan off the UI thread and streams [`ScanUpdate`]s over `tx`.
pub(crate) fn run_scan(
    roots: &[PathBuf],
    cancel: &Arc<AtomicBool>,
    tx: &flume::Sender<ScanUpdate>,
) {
    debug_assert!(
        !arke_core::fs::is_ui_thread(),
        "duplicate scan must not run on the UI thread"
    );
    let Some((scanned, by_size)) = collect_by_size(roots, cancel, tx) else {
        return;
    };
    let Some(by_partial) = collect_partial_hashes(by_size, scanned, cancel, tx) else {
        return;
    };
    let Some(mut groups) = verify_full_hashes(by_partial, scanned, cancel, tx) else {
        return;
    };
    groups.sort_by_key(|a| std::cmp::Reverse(a.reclaimable_bytes()));
    let _ = tx.send(ScanUpdate::Finished {
        groups,
        scanned_files: scanned,
        cancelled: cancel.load(Ordering::Relaxed),
    });
}

fn cancelled_finish(
    cancel: &Arc<AtomicBool>,
    scanned_files: usize,
    tx: &flume::Sender<ScanUpdate>,
) -> bool {
    if !cancel.load(Ordering::Relaxed) {
        return false;
    }
    let _ = tx.send(ScanUpdate::Finished {
        groups: Vec::new(),
        scanned_files,
        cancelled: true,
    });
    true
}

fn collect_by_size(
    roots: &[PathBuf],
    cancel: &Arc<AtomicBool>,
    tx: &flume::Sender<ScanUpdate>,
) -> Option<(usize, HashMap<u64, Vec<PathBuf>>)> {
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut scanned = 0_usize;
    let mut stack = roots.to_vec();
    while let Some(dir) = stack.pop() {
        if cancelled_finish(cancel, scanned, tx) {
            return None;
        }
        let Ok(read_dir) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read_dir.flatten() {
            if cancelled_finish(cancel, scanned, tx) {
                return None;
            }
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            // Skip reparse points / symlinks so junctions don't loop or double-count.
            if ft.is_symlink() {
                continue;
            }
            let path = entry.path();
            if ft.is_dir() {
                stack.push(path);
            } else if ft.is_file() {
                if let Ok(meta) = entry.metadata()
                    && meta.len() > 0
                {
                    by_size.entry(meta.len()).or_default().push(path);
                }
                scanned += 1;
                if scanned.is_multiple_of(250) {
                    let _ = tx.send(ScanUpdate::Progress {
                        scanned_files: scanned,
                        hashed_candidates: 0,
                    });
                }
            }
        }
    }
    Some((scanned, by_size))
}

type PartialBuckets = HashMap<(u64, [u8; 32]), Vec<PathBuf>>;

fn collect_partial_hashes(
    by_size: HashMap<u64, Vec<PathBuf>>,
    scanned: usize,
    cancel: &Arc<AtomicBool>,
    tx: &flume::Sender<ScanUpdate>,
) -> Option<PartialBuckets> {
    let mut by_partial: PartialBuckets = HashMap::new();
    let mut hashed = 0_usize;
    for (size, paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        for path in paths {
            if cancelled_finish(cancel, scanned, tx) {
                return None;
            }
            if let Some(digest) = partial_hash(&path, size) {
                by_partial.entry((size, digest)).or_default().push(path);
            }
            hashed += 1;
            if hashed.is_multiple_of(64) {
                let _ = tx.send(ScanUpdate::Progress {
                    scanned_files: scanned,
                    hashed_candidates: hashed,
                });
            }
        }
    }
    Some(by_partial)
}

fn verify_full_hashes(
    by_partial: PartialBuckets,
    scanned: usize,
    cancel: &Arc<AtomicBool>,
    tx: &flume::Sender<ScanUpdate>,
) -> Option<Vec<DuplicateGroup>> {
    let mut groups = Vec::new();
    for ((file_size, _), candidates) in by_partial {
        if candidates.len() < 2 {
            continue;
        }
        let mut by_full: HashMap<[u8; 32], Vec<PathBuf>> = HashMap::new();
        for path in candidates {
            if cancelled_finish(cancel, scanned, tx) {
                return None;
            }
            if let Some(digest) = full_hash(&path, cancel) {
                by_full.entry(digest).or_default().push(path);
            }
        }
        for (digest, mut paths) in by_full {
            if paths.len() >= 2 {
                paths.sort();
                groups.push(DuplicateGroup {
                    file_size,
                    hash_hex: hex_digest(&digest),
                    paths,
                });
            }
        }
    }
    Some(groups)
}

fn partial_hash(path: &Path, len: u64) -> Option<[u8; 32]> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; PARTIAL_WINDOW];
    let n = file.read(&mut buf).ok()?;
    hasher.update(&buf[..n]);
    if len > u64::try_from(PARTIAL_WINDOW).unwrap_or(u64::MAX) {
        let tail_start = len.saturating_sub(u64::try_from(PARTIAL_WINDOW).unwrap_or(0));
        file.seek(SeekFrom::Start(tail_start)).ok()?;
        let m = file.read(&mut buf).ok()?;
        hasher.update(&buf[..m]);
    }
    Some(hasher.finalize().into())
}

fn full_hash(path: &Path, cancel: &AtomicBool) -> Option<[u8; 32]> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; FULL_CHUNK];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().into())
}

fn hex_digest(bytes: &[u8; 32]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(64);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_scanner_groups_exact_matches_only() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.bin");
        let b = dir.path().join("sub").join("b.bin");
        let c = dir.path().join("unique_same_size.bin");
        std::fs::create_dir_all(b.parent().unwrap()).unwrap();
        std::fs::write(&a, b"identical payload 123456").unwrap();
        std::fs::write(&b, b"identical payload 123456").unwrap();
        std::fs::write(&c, b"different payload 123456").unwrap();

        let (tx, rx) = flume::unbounded();
        let cancel = Arc::new(AtomicBool::new(false));
        run_scan(&[dir.path().to_path_buf()], &cancel, &tx);
        let groups = rx
            .try_iter()
            .find_map(|msg| match msg {
                ScanUpdate::Finished { groups, .. } => Some(groups),
                ScanUpdate::Progress { .. } => None,
            })
            .unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].paths, vec![a, b]);
        assert_eq!(groups[0].file_size, 24);
        assert_eq!(groups[0].reclaimable_bytes(), 24);
    }
}
