//! Writes to the data folder: whole files written atomically, the
//! one-copy-per-library lock, and the hold on writes while a backup is
//! restored.

use serde_json::{Map, Value};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub type Result<T> = std::result::Result<T, io::Error>;

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, msg.into())
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// JS `new Date(ms).toISOString()`: `2025-12-24T02:15:05.248Z`.
pub fn iso_time(ms: i64) -> String {
    let (secs, millis) = (ms.div_euclid(1000), ms.rem_euclid(1000));
    let (days, sod) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        sod / 3600,
        sod % 3600 / 60,
        sod % 60
    )
}

/// `JSON.stringify(value, null, 2)`.
pub fn to_json(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("a Value always serialises")
}

/// Data folders whose writes are refused: a backup has been restored into
/// them and the app still holds the library as it was before. Any save
/// from that old copy (a timer, a setting) would write it over
/// the restored files.
static HELD: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

fn held_list() -> std::sync::MutexGuard<'static, Vec<PathBuf>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Refuse every `Store::write_file` (and so every JSON save) inside `data`
/// until `release_writes`.
pub fn hold_writes(data: &Path) {
    let mut list = held_list();
    if !list.iter().any(|d| d == data) {
        list.push(data.to_path_buf());
    }
}

pub fn release_writes(data: &Path) {
    held_list().retain(|d| d != data);
}

/// Whether writes to `path` (a data folder or a file in one) are refused.
/// Never on a thread inside `while_held`.
pub fn held(path: &Path) -> bool {
    !EXEMPT.with(|e| e.get().is_some()) && held_list().iter().any(|d| path.starts_with(d))
}

thread_local! {
    /// Some(writes so far) while this thread runs `while_held`.
    static EXEMPT: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Run `f` (the restore) on this thread with its writes let through while
/// every other thread's are refused. Returns `f`'s answer and how many
/// files it wrote, so a failure that wrote nothing can release the hold.
pub fn while_held<R>(f: impl FnOnce() -> R) -> (R, usize) {
    EXEMPT.with(|e| e.set(Some(0)));
    let r = f();
    let wrote = EXEMPT.with(|e| e.take()).unwrap_or(0);
    (r, wrote)
}

pub struct Store {
    pub data: PathBuf,
}

impl Store {
    pub fn new(data: impl Into<PathBuf>) -> Self {
        Store { data: data.into() }
    }

    /// Hold `promptwaffle.lock` in the data folder for as long as the
    /// returned file is kept: `Ok(None)` when another copy of the app holds
    /// it. Two copies on one library each saved over the other's pages. The
    /// name is PromptWaffle's: the first start locks PromptWaffle's folder
    /// with it while copying from there. The system lets go of the lock when the app ends, even
    /// after a crash, so a stale file never blocks.
    pub fn lock(&self) -> Result<Option<fs::File>> {
        fs::create_dir_all(&self.data)?;
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.data.join("promptwaffle.lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(file)),
            Err(fs::TryLockError::WouldBlock) => Ok(None),
            Err(fs::TryLockError::Error(e)) => Err(e),
        }
    }

    /// `snippets/<rel>` (where characters live), refusing anything that
    /// would leave the folder.
    pub fn resolve(&self, rel: &str) -> Result<PathBuf> {
        let rel = rel.replace('\\', "/");
        let rel = rel.trim_matches('/');
        let mut out = self.data.join("snippets");
        for part in rel.split('/').filter(|p| !p.is_empty()) {
            match Path::new(part).components().next() {
                Some(Component::Normal(_)) if !part.contains(':') => out.push(part),
                _ => return Err(invalid(format!("not allowed in a path: {part}"))),
            }
        }
        Ok(out)
    }

    pub(crate) fn write_json(path: &Path, value: &Value) -> Result<()> {
        Self::write_file(path, to_json(value).as_bytes())
    }

    /// Write `<path>.tmp`, flush it to the disk, then rename it over `path`:
    /// a crash or a power cut leaves the old file or the new one, never a
    /// half-written or empty one (without the flush the rename can reach
    /// the disk before the bytes do). Refused inside a data folder that
    /// `hold_writes` holds (a backup restored, the app not yet reloaded).
    pub fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
        if held(path) {
            return Err(io::Error::other(
                "Not saved: a backup was just restored. Reload first.",
            ));
        }
        EXEMPT.with(|e| e.set(e.get().map(|n| n + 1)));
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut name = path.file_name().unwrap_or_default().to_owned();
        name.push(".tmp");
        let tmp = path.with_file_name(name);
        let written = (|| {
            use std::io::Write;
            let mut f = fs::File::create(&tmp)?;
            f.write_all(bytes)?;
            f.sync_all()
        })();
        if let Err(e) = written {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        // An antivirus or indexer that has the old file open makes the
        // rename fail for a moment on Windows: try again before giving up,
        // and never leave the .tmp behind.
        let mut tries = 0;
        loop {
            match fs::rename(&tmp, path) {
                Ok(()) => return Ok(()),
                Err(_) if tries < 3 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(50 * tries));
                }
                Err(e) => {
                    let _ = fs::remove_file(&tmp);
                    return Err(e);
                }
            }
        }
    }

    /// Copies `path` into the folder `into` as `<name> (damaged <time>).txt`,
    /// so a file the app could not read is still there after the app writes
    /// a new one. Not `.json`, so nothing reads the copy as data (the comic's
    /// "cannot be read" list, the backup check); the time (UTC) in the name,
    /// so a later damage never replaces an earlier copy.
    pub fn set_aside(path: &Path, into: &Path) -> Result<PathBuf> {
        let to = Self::damaged_path(path, into)?;
        fs::copy(path, &to)?;
        Ok(to)
    }

    fn damaged_path(path: &Path, into: &Path) -> Result<PathBuf> {
        fs::create_dir_all(into)?;
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let t = iso_time(now_ms());
        let when = format!("{} {}", &t[..10], t[11..19].replace(':', "-"));
        let mut n = 1;
        loop {
            let name = match n {
                1 => format!("{stem} (damaged {when}).txt"),
                _ => format!("{stem} (damaged {when}, {n}).txt"),
            };
            if !into.join(&name).exists() {
                return Ok(into.join(name));
            }
            n += 1;
        }
    }

    pub(crate) fn read_object(path: &Path) -> Result<Map<String, Value>> {
        match serde_json::from_str(&fs::read_to_string(path)?)? {
            Value::Object(map) => Ok(map),
            _ => Err(invalid(format!("{} is not a JSON object", path.display()))),
        }
    }
}
