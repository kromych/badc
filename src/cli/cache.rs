//! Files that badc makes once and reads again, in the directory that a variable names or in the
//! user's own (`own`).

use std::fs::{File, OpenOptions};
use std::io::Result;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[cfg(feature = "rust")]
mod own;
#[cfg(feature = "rust")]
pub(super) use own::{directory, remove_old};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

pub(super) fn named_by(variable: &str) -> Option<PathBuf> {
    let dir = std::env::var_os(variable).filter(|dir| !dir.is_empty());
    dir.map(PathBuf::from)
}

/// What `read` makes of the file `path`. If it is not there, `make` gives its contents.
/// Processes that need the same file wait for the one that makes it. A directory that refuses
/// the lock or the file still serves this one.
pub(super) fn read_or_make<T>(
    path: &Path,
    read: impl Fn(Vec<u8>) -> Option<T>,
    make: impl FnOnce() -> Option<Vec<u8>>,
) -> Option<T> {
    let stored = || read(std::fs::read(path).ok()?);
    if let Some(found) = stored() {
        note_use(path);
        return Some(found);
    }
    let lock = (std::fs::create_dir_all(path.parent()?).ok())
        .and_then(|()| std::fs::File::create(path.with_extension("lock")).ok())
        .filter(|f| f.lock().is_ok());
    if lock.is_some()
        && let Some(found) = stored()
    {
        return Some(found);
    }
    let bytes = make()?;
    let _ = write(path, &bytes);
    drop(lock);
    read(bytes)
}

/// Writes `bytes` to `path` through a file of this process's own, renamed into place, so that
/// another process reads either no file or a whole one.
pub(super) fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = path.with_extension(format!("{}.part", std::process::id()));
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

fn age(path: &Path) -> Option<Duration> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    SystemTime::now().duration_since(modified).ok()
}

/// Opens a file to change its date alone, which also a program that runs allows.
fn open_for_date(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
        std::os::windows::fs::OpenOptionsExt::access_mode(&mut options, FILE_WRITE_ATTRIBUTES);
    }
    options.open(path)
}

/// Notes that `path` is in use, once a day.
pub(super) fn note_use(path: &Path) {
    if age(path).is_some_and(|age| age > DAY)
        && let Ok(file) = open_for_date(path)
    {
        // Without the note the file is made again in a month.
        let _ = file.set_modified(SystemTime::now());
    }
}
