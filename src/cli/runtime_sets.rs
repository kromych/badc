//! The runtime's own build a link takes instead of compiling the runtime's
//! sources: a set in the directory `BADC_RUNTIME_SETS_DIR` names, generated
//! there on first use. `BADC_RUNTIME_SOURCE` makes every link compile the
//! sources.

use std::path::{Path, PathBuf};

const DIR_VAR: &str = "BADC_RUNTIME_SETS_DIR";

/// The runtime set of `target` at `optimize`, or `None` when no set is
/// provided or one cannot be generated; the sources then report why.
pub(crate) fn runtime_set(target: badc::Target, optimize: bool) -> Option<badc::RuntimeSet> {
    if std::env::var_os("BADC_RUNTIME_SOURCE").is_some() {
        return None;
    }
    let dir = std::env::var_os(DIR_VAR).filter(|d| !d.is_empty())?;
    let path = set_path(Path::new(&dir), target, optimize);
    let read = || {
        let bytes = std::fs::read(&path).ok()?;
        badc::RuntimeSet::read(&bytes, target, optimize).ok()
    };
    if let Some(set) = read() {
        return Some(set);
    }
    // Concurrent links wait for the one generating the set; a directory
    // that refuses the lock or the write still serves this link.
    let lock = (std::fs::create_dir_all(path.parent()?).ok())
        .and_then(|()| std::fs::File::create(path.with_extension("lock")).ok())
        .filter(|f| f.lock().is_ok());
    if lock.is_some()
        && let Some(set) = read()
    {
        return Some(set);
    }
    let bytes = badc::generate_runtime_set(target, optimize).ok()?;
    let _ = write_set(&path, &bytes);
    drop(lock);
    badc::RuntimeSet::read(&bytes, target, optimize).ok()
}

/// `<dir>/<source fingerprint>/<target>-O0.a` or `-O.a`.
fn set_path(dir: &Path, target: badc::Target, optimize: bool) -> PathBuf {
    let level = if optimize { "O" } else { "O0" };
    (dir.join(badc::SOURCE_FINGERPRINT)).join(format!("{}-{level}.a", target.id_str()))
}

/// Write `bytes` to `path` through a file of this process's own, renamed
/// into place, so a concurrent link reads either no set or a whole one.
fn write_set(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().expect("a set path has a directory"))?;
    let part = path.with_extension(format!("{}.part", std::process::id()));
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

/// `--emit-runtime-sets <dir>`: write the sets of every target at both
/// levels under `dir`, as `BADC_RUNTIME_SETS_DIR` lays them out.
pub(crate) fn emit_runtime_sets(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    for target in badc::Target::ALL {
        for optimize in [false, true] {
            let path = set_path(dir, target, optimize);
            let bytes = badc::generate_runtime_set(target, optimize)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            write_set(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            written.push(path);
        }
    }
    Ok(written)
}
