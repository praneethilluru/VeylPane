//! Local color-coded tags / labels assigned to files and folders.
//!
//! Stored exclusively in `%APPDATA%\VeylPane\tags.json` (or the portable data directory next to
//! `settings.json`) so files on disk are never modified. All disk reads and writes run on
//! background threads; the UI reads an in-memory GPUI global (`TagState`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui::{App, BorrowAppContext as _, Global, Task};
use serde::{Deserialize, Serialize};

/// Debounce interval before flushing tag edits to disk.
const SAVE_DELAY: Duration = Duration::from_millis(250);
const TAGS_FILE: &str = "tags.json";
const FILE_VERSION: u32 = 1;

/// Supported color tags for files and folders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ColorTag {
    #[default]
    None,
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Purple,
    Gray,
}

impl ColorTag {
    /// All selectable color tags in display order (excluding [`ColorTag::None`]).
    pub(crate) const ALL: [Self; 7] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Purple,
        Self::Gray,
    ];

    /// Canonical lowercase key (`"red"`, `"orange"`, etc.).
    #[must_use]
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Gray => "gray",
        }
    }

    /// Locale key for displaying this tag name.
    #[must_use]
    pub(crate) const fn locale_key(self) -> &'static str {
        match self {
            Self::None => "tag.clear",
            Self::Red => "tag.red",
            Self::Orange => "tag.orange",
            Self::Yellow => "tag.yellow",
            Self::Green => "tag.green",
            Self::Blue => "tag.blue",
            Self::Purple => "tag.purple",
            Self::Gray => "tag.gray",
        }
    }

    /// Parses a tag name from a filter token (case-insensitive).
    #[must_use]
    pub(crate) fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "red" => Some(Self::Red),
            "orange" => Some(Self::Orange),
            "yellow" => Some(Self::Yellow),
            "green" => Some(Self::Green),
            "blue" => Some(Self::Blue),
            "purple" | "violet" => Some(Self::Purple),
            "gray" | "grey" => Some(Self::Gray),
            _ => None,
        }
    }
}

/// Tag filter parsed from search/filter queries (`tag:red`, `tag:any`, etc.).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TagFilter {
    /// Any assigned non-empty tag (`tag:any`, `tag:tagged`, `tag:*`).
    Any,
    /// A specific color tag.
    Color(ColorTag),
}

impl TagFilter {
    /// Checks whether `tag` matches this filter.
    #[must_use]
    pub(crate) fn matches(self, tag: ColorTag) -> bool {
        match self {
            Self::Any => tag != ColorTag::None,
            Self::Color(wanted) => tag == wanted,
        }
    }
}

/// Extracts `tag:<value>` predicates from a query string and returns `(remaining_query, tag_filters)`.
#[must_use]
pub(crate) fn split_tag_terms(query: &str) -> (String, Vec<TagFilter>) {
    let mut kept = Vec::new();
    let mut tags = Vec::new();
    for token in query.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("tag:") {
            match rest {
                "any" | "tagged" | "*" => tags.push(TagFilter::Any),
                _ => {
                    if let Some(color) = ColorTag::parse(rest) {
                        tags.push(TagFilter::Color(color));
                    } else {
                        kept.push(token);
                    }
                }
            }
        } else {
            kept.push(token);
        }
    }
    (kept.join(" "), tags)
}

#[derive(Default, Serialize, Deserialize)]
struct PersistedTags {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    entries: HashMap<String, ColorTag>,
}

/// Normalizes a path into a canonical lookup key (lowercase forward/native separators on Windows).
#[must_use]
pub(crate) fn normalize_key(path: &Path) -> String {
    let s = path.to_string_lossy();
    let trimmed = s.trim_end_matches(['\\', '/']);
    let base = if trimmed.len() == 2 && trimmed.ends_with(':') {
        // Keep drive roots as `C:\`.
        format!("{trimmed}\\")
    } else if trimmed.is_empty() {
        s.into_owned()
    } else {
        trimmed.to_owned()
    };
    #[cfg(windows)]
    {
        base.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        base
    }
}

/// App-wide tag state held in a GPUI global so all views follow updates cleanly.
#[derive(Default)]
pub(crate) struct TagState {
    map: Arc<HashMap<String, ColorTag>>,
    path: Option<PathBuf>,
    load_started: bool,
    save_task: Option<Task<()>>,
}

impl Global for TagState {}

impl TagState {
    /// Initializes background loading from disk once per app session.
    pub(crate) fn init(cx: &mut App) {
        if let Some(existing) = cx.try_global::<Self>()
            && existing.load_started
        {
            return;
        }
        let path = crate::paths::roaming_file(TAGS_FILE);
        let state = Self {
            map: Arc::new(HashMap::new()),
            path: path.clone(),
            load_started: true,
            save_task: None,
        };
        cx.set_global(state);
        let Some(path) = path else {
            return;
        };
        let (tx, rx) = flume::bounded::<HashMap<String, ColorTag>>(1);
        crate::explorer::spawn_thread("load-tags", move || {
            let map = match std::fs::read_to_string(&path) {
                Ok(raw) => serde_json::from_str::<PersistedTags>(&raw).map_or_default(|p| {
                    p.entries
                        .into_iter()
                        .filter(|(_, tag)| *tag != ColorTag::None)
                        .collect()
                }),
                Err(_) => HashMap::new(),
            };
            let _ = tx.send(map);
        });
        cx.spawn(async move |cx| {
            let Ok(loaded) = rx.recv_async().await else {
                return;
            };
            cx.update(|cx| {
                cx.update_global::<Self, _>(|state, _| {
                    // Preserve any tags modified while the initial load was in flight.
                    let mut merged = loaded;
                    for (k, v) in state.map.iter() {
                        merged.insert(k.clone(), *v);
                    }
                    state.map = Arc::new(merged);
                });
            });
        })
        .detach();
    }

    /// Snapshot map for off-thread filtering.
    #[must_use]
    pub(crate) fn snapshot(cx: &App) -> Arc<HashMap<String, ColorTag>> {
        cx.try_global::<Self>()
            .map_or_default(|s| Arc::clone(&s.map))
    }

    /// Reads the assigned color tag for `path` (fast in-memory lookup).
    #[must_use]
    pub(crate) fn get(path: &Path, cx: &App) -> ColorTag {
        let Some(state) = cx.try_global::<Self>() else {
            return ColorTag::None;
        };
        if state.map.is_empty() {
            return ColorTag::None;
        }
        state
            .map
            .get(&normalize_key(path))
            .copied()
            .unwrap_or(ColorTag::None)
    }

    /// Assigns `tag` to all `paths` and persists off the UI thread.
    pub(crate) fn set_many(paths: &[PathBuf], tag: ColorTag, cx: &mut App) {
        if paths.is_empty() {
            return;
        }
        Self::init(cx);
        let next_map = cx.update_global::<Self, _>(|state, _| {
            let mut next = (*state.map).clone();
            for path in paths {
                let key = normalize_key(path);
                if tag == ColorTag::None {
                    next.remove(&key);
                } else {
                    next.insert(key, tag);
                }
            }
            state.map = Arc::new(next);
            Arc::clone(&state.map)
        });
        let file = cx.try_global::<Self>().and_then(|s| s.path.clone());
        let Some(file) = file else {
            return;
        };
        let task = cx.spawn(async move |cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            crate::explorer::spawn_thread("save-tags", move || {
                write_tags_file(&file, &next_map);
            });
        });
        cx.update_global::<Self, _>(|state, _| {
            state.save_task = Some(task);
        });
    }
}

fn write_tags_file(path: &Path, entries: &HashMap<String, ColorTag>) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let payload = PersistedTags {
        version: FILE_VERSION,
        entries: entries.clone(),
    };
    let Ok(bytes) = serde_json::to_vec_pretty(&payload) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if let Err(err) = std::fs::write(&tmp, bytes) {
        log::warn!(
            "failed to write temporary tags file {}: {err}",
            tmp.display()
        );
        return;
    }
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::copy(&tmp, path);
        let _ = std::fs::remove_file(&tmp);
        log::warn!("failed to rename tags file {}: {err}", path.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_tag_terms_extracts_known_tags_only() {
        let (rest, tags) = split_tag_terms("report tag:red quarterly tag:unknown tag:any");
        assert_eq!(rest, "report quarterly tag:unknown");
        assert_eq!(tags, vec![TagFilter::Color(ColorTag::Red), TagFilter::Any]);
    }

    #[test]
    fn tag_persistence_roundtrip_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tags.json");
        let mut map = HashMap::new();
        map.insert(normalize_key(&dir.path().join("Docs")), ColorTag::Blue);
        write_tags_file(&file, &map);
        let raw = std::fs::read_to_string(&file).unwrap();
        let parsed: PersistedTags = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed.version, FILE_VERSION);
        assert_eq!(
            parsed.entries.get(&normalize_key(&dir.path().join("docs"))),
            Some(&ColorTag::Blue)
        );
    }
}
