//! Off-UI-thread Git repository status & branch detection for developer folders.
//!
//! Only runs when a local folder has an ancestor `.git` directory or file. Never spawns `git` for
//! non-repository folders, network shares, virtual locations, or archives.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Subtle indicator shown beside modified/untracked files or folders inside a Git repository.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum GitBadge {
    /// Ignored / excluded or clean.
    Untracked = 1,
    /// Staged / added (`A`).
    Added = 2,
    /// Modified or renamed (`M` / `R`).
    Modified = 3,
    /// Merge conflict (`U` / `DD` / `AA`).
    Conflict = 4,
}

impl GitBadge {
    /// Compact pill letter displayed next to the item name.
    #[must_use]
    pub(crate) const fn symbol(self) -> &'static str {
        match self {
            Self::Untracked => "?",
            Self::Added => "+",
            Self::Modified => "M",
            Self::Conflict => "!",
        }
    }
}

/// Git repository metadata for a single listed directory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DirGitStatus {
    /// Current branch name or detached short SHA, if available.
    pub(crate) branch: Option<String>,
    /// Status per direct child name inside the listed directory (lowercase key on Windows).
    pub(crate) entries: HashMap<String, GitBadge>,
}

impl DirGitStatus {
    /// Looks up the badge for an entry's file name in this folder.
    #[must_use]
    pub(crate) fn badge_for(&self, name: &str) -> Option<GitBadge> {
        #[cfg(windows)]
        let key = name.to_lowercase();
        #[cfg(not(windows))]
        let key = name;
        self.entries.get(&key).copied()
    }
}

/// Walks up ancestors of `dir` to see if it resides inside a Git repository (`root` containing `.git`).
#[must_use]
pub(crate) fn find_repo_root(dir: &Path) -> Option<PathBuf> {
    let mut cur = Some(dir);
    while let Some(path) = cur {
        if path.join(".git").exists() {
            return Some(path.to_path_buf());
        }
        cur = path.parent();
    }
    None
}

/// Fetches Git branch + direct child status markers for `dir`. Must run OFF the UI thread.
pub(crate) fn fetch_dir_status(dir: &Path) -> Option<DirGitStatus> {
    debug_assert!(
        !arke_core::fs::is_ui_thread(),
        "fetch_dir_status must not run on the UI thread"
    );
    let _root = find_repo_root(dir)?;

    let mut status_cmd = Command::new("git");
    status_cmd.args([
        "-C",
        &dir.to_string_lossy(),
        "status",
        "--porcelain=v1",
        "-z",
        "--relative",
        "--untracked-files=normal",
    ]);
    hide_console(&mut status_cmd);
    let out = status_cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }

    let mut entries: HashMap<String, GitBadge> = HashMap::new();
    for record in out.stdout.split(|&b| b == 0) {
        if record.len() < 4 {
            continue;
        }
        let code = &record[..2];
        let badge = classify_porcelain(code[0], code[1]);
        let Some(badge) = badge else {
            continue;
        };
        let path_bytes = &record[3..];
        let Ok(rel) = std::str::from_utf8(path_bytes) else {
            continue;
        };
        // `--relative` uses `../` for changes outside `dir`; skip those.
        if rel.starts_with("../") || rel.starts_with("..\\") || rel.is_empty() {
            continue;
        }
        let first_segment = rel
            .trim_end_matches('/')
            .split(['/', '\\'])
            .next()
            .unwrap_or("");
        if first_segment.is_empty() {
            continue;
        }
        #[cfg(windows)]
        let key = first_segment.to_lowercase();
        #[cfg(not(windows))]
        let key = first_segment.to_owned();
        entries
            .entry(key)
            .and_modify(|prev| {
                if badge > *prev {
                    *prev = badge;
                }
            })
            .or_insert(badge);
    }

    let mut branch_cmd = Command::new("git");
    branch_cmd.args([
        "-C",
        &dir.to_string_lossy(),
        "rev-parse",
        "--abbrev-ref",
        "HEAD",
    ]);
    hide_console(&mut branch_cmd);
    let branch = branch_cmd
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());

    Some(DirGitStatus { branch, entries })
}

const fn classify_porcelain(x: u8, y: u8) -> Option<GitBadge> {
    if x == b'U' || y == b'U' || (x == b'A' && y == b'A') || (x == b'D' && y == b'D') {
        Some(GitBadge::Conflict)
    } else if x == b'?' && y == b'?' {
        Some(GitBadge::Untracked)
    } else if matches!(x, b'M' | b'R' | b'C' | b'D' | b'T') || matches!(y, b'M' | b'D' | b'T') {
        Some(GitBadge::Modified)
    } else if x == b'A' {
        Some(GitBadge::Added)
    } else {
        None
    }
}

fn hide_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn porcelain_codes_map_to_expected_badges() {
        assert_eq!(classify_porcelain(b' ', b'M'), Some(GitBadge::Modified));
        assert_eq!(classify_porcelain(b'M', b' '), Some(GitBadge::Modified));
        assert_eq!(classify_porcelain(b'A', b' '), Some(GitBadge::Added));
        assert_eq!(classify_porcelain(b'?', b'?'), Some(GitBadge::Untracked));
        assert_eq!(classify_porcelain(b'U', b'U'), Some(GitBadge::Conflict));
        assert_eq!(classify_porcelain(b'!', b'!'), None);
    }

    #[test]
    fn find_repo_root_detects_dot_git() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        let nested = dir.path().join("src/nested");
        std::fs::create_dir_all(&nested).unwrap();
        assert_eq!(find_repo_root(&nested).as_deref(), Some(dir.path()));
    }
}
