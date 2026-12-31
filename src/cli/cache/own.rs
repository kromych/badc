//! The user's own directory for files that badc keeps. Nobody else can write to it: badc runs
//! programs from there.

use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{DAY, age, named_by};

const MAX_AGE: Duration = DAY.saturating_mul(30);

/// The directory that `variable` names, or else the directory `name` in the user's cache. It
/// exists.
pub(in crate::cli) fn directory(variable: &str, name: &str) -> Result<PathBuf> {
    if let Some(dir) = named_by(variable) {
        std::fs::create_dir_all(&dir)?;
        return Ok(dir);
    }
    let mut result = Err(Error::from(ErrorKind::NotFound));
    for root in roots() {
        result = make_own(&root).and_then(|()| {
            let dir = root.join(name);
            make_own(&dir).map(|()| dir)
        });
        if result.is_ok() {
            break;
        }
    }
    result
}

/// Where the user's cache can be, the usual place of the system first.
fn roots() -> Vec<PathBuf> {
    let absolute = |variable: &str| named_by(variable).filter(|dir| dir.is_absolute());
    let usual = if cfg!(windows) {
        absolute("LOCALAPPDATA").map(|dir| dir.join("badc").join("cache"))
    } else if cfg!(target_os = "macos") {
        absolute("HOME").map(|home| home.join("Library/Caches/badc"))
    } else {
        let home = || Some(absolute("HOME")?.join(".cache"));
        absolute("XDG_CACHE_HOME")
            .or_else(home)
            .map(|dir| dir.join("badc"))
    };
    let shared = std::env::temp_dir().join(format!("badc-{}", user::number()));
    usual.into_iter().chain([shared]).collect()
}

/// Makes the directory `dir`, unless it is there. Another user can neither own it nor write to
/// it.
fn make_own(dir: &Path) -> Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)?;
    match user::owns(&std::fs::symlink_metadata(dir)?) {
        true => Ok(()),
        false => Err(Error::from(ErrorKind::PermissionDenied)),
    }
}

#[cfg(unix)]
mod user {
    use std::os::unix::fs::MetadataExt;

    unsafe extern "C" {
        safe fn geteuid() -> u32;
    }

    pub(super) fn number() -> u32 {
        geteuid()
    }

    pub(super) fn owns(dir: &std::fs::Metadata) -> bool {
        dir.is_dir() && dir.uid() == geteuid() && dir.mode() & 0o022 == 0
    }
}

/// The folders for the data of applications and for temporary files belong to one user here.
#[cfg(not(unix))]
mod user {
    pub(super) fn number() -> u32 {
        0
    }

    pub(super) fn owns(dir: &std::fs::Metadata) -> bool {
        dir.is_dir()
    }
}

/// Removes the files in `dir` that nothing has used for a month.
pub(in crate::cli) fn remove_old(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if age(&path).is_some_and(|age| age > MAX_AGE) {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{open_for_date, read_or_make};
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("badc-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[cfg(unix)]
    #[test]
    fn a_directory_that_others_can_write_to_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("own");
        make_own(&dir).unwrap();
        let mode = |mode| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode));
        assert_eq!(
            std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        make_own(&dir).unwrap();
        mode(0o777).unwrap();
        assert_eq!(
            make_own(&dir).unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
        mode(0o755).unwrap();
        make_own(&dir).unwrap();
        // One that leads elsewhere can lead somewhere else later.
        let link = dir.join("link");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert_eq!(
            make_own(&link).unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_is_made_once_and_removed_after_a_month_without_use() {
        let dir = scratch("once");
        let path = dir.join("a").join("file");
        let get = |made: Option<&[u8]>| read_or_make(&path, Some, || made.map(<[u8]>::to_vec));
        assert_eq!(get(None), None);
        assert_eq!(get(Some(b"1")).unwrap(), b"1");
        assert_eq!(get(Some(b"2")).unwrap(), b"1");
        let set_age = |days: u32| {
            let file = open_for_date(&path).unwrap();
            file.set_modified(std::time::SystemTime::now() - DAY * days)
                .unwrap();
        };
        let is_there = || {
            remove_old(path.parent().unwrap());
            path.is_file()
        };
        set_age(29);
        assert!(is_there());
        assert_eq!(get(None).unwrap(), b"1");
        assert!(age(&path).unwrap() < DAY);
        set_age(31);
        assert!(!is_there());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
