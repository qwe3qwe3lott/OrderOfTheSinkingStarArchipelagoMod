//! Rotating session logger: writes to `archipelago/{1..=20}.log`.
//! Picks the first unused slot `1..=20`; if all 20 exist, overwrites the oldest one.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

const MAX_LOG_FILES: usize = 20;

static LOG_FILE: OnceLock<Mutex<Option<File>>> = OnceLock::new();

pub fn select_log_path(dir: &Path) -> PathBuf {
    let mut oldest: Option<(SystemTime, PathBuf)> = None;

    for n in 1..=MAX_LOG_FILES {
        let candidate = dir.join(format!("{n}.log"));
        match fs::metadata(&candidate) {
            Err(_) => return candidate,
            Ok(meta) => {
                let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                if oldest.as_ref().map_or(true, |(t, _)| mtime < *t) {
                    oldest = Some((mtime, candidate));
                }
            }
        }
    }

    oldest
        .map(|(_, p)| p)
        .unwrap_or_else(|| dir.join("1.log"))
}

fn open_session_log() -> Option<File> {
    let dir = Path::new("archipelago");
    fs::create_dir_all(dir).ok()?;
    let path = select_log_path(dir);
    OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)
        .ok()
}

pub fn log_line(msg: &str) {
    let lock = LOG_FILE.get_or_init(|| Mutex::new(open_session_log()));
    if let Ok(mut guard) = lock.lock() {
        if let Some(file) = guard.as_mut() {
            let _ = writeln!(file, "[SinkingStarAP] {msg}");
            let _ = file.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_select_log_path_creates_1_to_20_then_overwrites_oldest() {
        let tmp = std::env::temp_dir().join(format!(
            "sinking_star_log_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        // First 20 calls pick 1.log ..= 20.log in order
        for n in 1..=MAX_LOG_FILES {
            let p = select_log_path(&tmp);
            assert_eq!(p, tmp.join(format!("{n}.log")));
            fs::write(&p, format!("session {n}")).unwrap();
            // Ensure distinct timestamps for slots 1 and 2
            if n <= 2 {
                thread::sleep(Duration::from_millis(20));
            }
        }

        // All 20 exist: oldest is 1.log
        let next = select_log_path(&tmp);
        assert_eq!(next, tmp.join("1.log"));

        // Overwrite 1.log so 2.log becomes the oldest
        thread::sleep(Duration::from_millis(20));
        fs::write(&next, "overwritten").unwrap();
        let next2 = select_log_path(&tmp);
        assert_eq!(next2, tmp.join("2.log"));

        let _ = fs::remove_dir_all(&tmp);
    }
}
