//! The parsed form of Rust's bundled library, which takes the place of parsing its sources: the
//! one in the binary, or else one in the directory `BADC_RUNTIME_SETS_DIR` or in the user's
//! cache, made there at the first use. `BADC_RUNTIME_SOURCE` makes badc parse the sources.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;

use badc::rust::{CompileOptions, Image, Key, LibrarySources, embedded_image, library_image};

use super::{cache, runtime_sets};

/// The parsed form of the library in `options`, or `None` if it cannot be made. The sources
/// then say why. `is_bundled` tells whether they are those of the binary.
pub(super) fn image(options: &CompileOptions, is_bundled: bool) -> Option<Arc<Image>> {
    if std::env::var_os("BADC_RUNTIME_SOURCE").is_some() {
        return None;
    }
    let key = options.image_key();
    let read = |bytes: Vec<u8>| Image::new(bytes, key);
    if is_bundled && let Some(image) = embedded_image(key) {
        return Some(image);
    }
    let name = match is_bundled {
        true => key.file_name(),
        false => format!("{:016x}-{}", digest(&options.library), key.file_name()),
    };
    let make = || library_image(&options.library, key).ok();
    cache::read_or_make(&path(&name)?, read, make)
}

fn path(name: &str) -> Option<PathBuf> {
    if let Some(dir) = cache::named_by(runtime_sets::DIR_VAR) {
        return Some(runtime_sets::in_sets(&dir, name));
    }
    let dir = cache::directory(runtime_sets::DIR_VAR, "library").ok()?;
    let path = dir.join(format!("{}-{name}", badc::SOURCE_FINGERPRINT));
    if !path.is_file() {
        cache::remove_old(&dir);
    }
    Some(path)
}

fn digest(texts: &LibrarySources) -> u64 {
    let mut all = DefaultHasher::new();
    let LibrarySources {
        macros,
        core,
        aarch64,
        x86_64,
        std,
    } = texts;
    for part in [macros, core, aarch64, x86_64, std] {
        part.text.hash(&mut all);
        part.files.hash(&mut all);
    }
    all.finish()
}

/// The images of the bundled library that a binary for `targets` has: with and without the checks
/// of a debug build.
pub(super) fn embedded_keys(targets: &[badc::Target]) -> impl Iterator<Item = Key> {
    let of = |target| {
        let options = CompileOptions {
            target,
            ..CompileOptions::default()
        };
        let key = options.image_key();
        [true, false].map(|checks| Key { checks, ..key })
    };
    targets.iter().copied().flat_map(of)
}

/// The bytes of the image of the bundled library for `key`.
pub(super) fn fresh(key: Key) -> Result<Vec<u8>, String> {
    let made = library_image(&LibrarySources::default(), key);
    made.map_err(|errors| {
        let first = errors.list.first().map(|e| e.render(&errors.sources));
        format!("{}: {}", key.file_name(), first.unwrap_or_default())
    })
}
