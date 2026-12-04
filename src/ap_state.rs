//! Hot-reloading reader for `ap_state.json` written by the Python Archipelago client.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;
use std::time::SystemTime;

use serde::Deserialize;

#[allow(dead_code)]
#[derive(Debug, Default, Deserialize)]
pub struct ApStateFile {
    #[serde(default)]
    pub goal: i32,
    #[serde(default)]
    pub puzzle_shuffle: i32,
    #[serde(default)]
    pub received_stars: i32,
    #[serde(default)]
    pub unlocked_puzzles: HashSet<String>,
    #[serde(default)]
    pub solved_levels: HashSet<String>,
    #[serde(default)]
    pub completed_towers: HashSet<String>,
    #[serde(default)]
    pub portal_to_level: HashMap<String, String>,
    /// Optional toggle: when true, entering a puzzle not in `unlocked_puzzles` is blocked.
    #[serde(default)]
    pub enforce_locks: bool,
}

struct CachedState {
    path: Option<PathBuf>,
    last_mtime: Option<SystemTime>,
    state: ApStateFile,
}

static STATE_CACHE: RwLock<Option<CachedState>> = RwLock::new(None);

fn find_latest_ap_state_file() -> Option<PathBuf> {
    let user_profile = std::env::var_os("USERPROFILE")?;
    let saves_root = PathBuf::from(user_profile)
        .join("Saved Games")
        .join("Order of the Sinking Star");

    let entries = fs::read_dir(saves_root).ok()?;
    let mut best: Option<(SystemTime, PathBuf)> = None;

    for entry in entries.flatten() {
        let candidate = entry.path().join("ap_state.json");
        if let Ok(meta) = fs::metadata(&candidate) {
            if let Ok(mtime) = meta.modified() {
                if best.as_ref().map_or(true, |(t, _)| mtime > *t) {
                    best = Some((mtime, candidate));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

/// Reload `ap_state.json` if modified and run `f` with a shared reference to it.
pub fn with_state<R>(f: impl FnOnce(&ApStateFile) -> R) -> R {
    let latest_path = find_latest_ap_state_file();

    let needs_reload = {
        let guard = STATE_CACHE.read().unwrap();
        match (&*guard, &latest_path) {
            (None, _) => true,
            (Some(c), Some(p)) => {
                if c.path.as_ref() != Some(p) {
                    true
                } else {
                    let cur_mtime = fs::metadata(p).and_then(|m| m.modified()).ok();
                    cur_mtime != c.last_mtime
                }
            }
            (Some(c), None) => c.path.is_some(),
        }
    };

    if needs_reload {
        let mut guard = STATE_CACHE.write().unwrap();
        if let Some(path) = latest_path {
            let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(parsed) = serde_json::from_str::<ApStateFile>(&text) {
                    *guard = Some(CachedState {
                        path: Some(path),
                        last_mtime: mtime,
                        state: parsed,
                    });
                }
            }
        } else {
            *guard = Some(CachedState {
                path: None,
                last_mtime: None,
                state: ApStateFile::default(),
            });
        }
    }

    let guard = STATE_CACHE.read().unwrap();
    if let Some(c) = &*guard {
        f(&c.state)
    } else {
        f(&ApStateFile::default())
    }
}
