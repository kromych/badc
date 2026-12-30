use super::*;
use crate::rust::library::arch_name;
use crate::rust::{LibrarySources, library_image};

const KEYS: [(Target, bool, bool); 7] = [
    (Target::LinuxX64, true, true),
    (Target::LinuxAarch64, false, true),
    (Target::MacOSAarch64, true, false),
    (Target::WindowsX64, false, false),
    (Target::WindowsAarch64, true, true),
    (Target::Wasm32Wasi, true, false),
    (Target::Wasm64, false, false),
];

fn keys() -> impl Iterator<Item = Key> {
    KEYS.into_iter().map(|(target, checks, unwinds)| Key {
        target,
        checks,
        unwinds,
    })
}

#[test]
fn an_image_holds_all_of_the_library() {
    let texts = LibrarySources::default();
    for key in keys() {
        let bytes = library_image(&texts, key).unwrap();
        let image = Image::new(bytes.clone(), key).unwrap();
        // Without another text, all numbers are those of the image.
        let sources = SourceMap::default();
        sources.add_library(&texts, key.target).unwrap();
        if let Some(name) = arch_name(key.target) {
            sources.want_all_arch();
            sources.add_whole_arch(name).unwrap();
        }
        let library = Library::read(image, &sources);
        assert!(library.write(&sources, key) == bytes, "{key:?}");
    }
}

#[test]
fn damaged_bytes_and_those_for_another_target_are_no_image() {
    let mut all = keys();
    let (key, other) = (all.next().unwrap(), all.next().unwrap());
    let bytes = library_image(&LibrarySources::default(), key).unwrap();
    assert!(Image::new(bytes.clone(), key).is_some());
    assert!(Image::new(bytes.clone(), other).is_none());
    assert!(Image::new(Vec::new(), key).is_none());
    for at in [0, 9, 20, HEADER, bytes.len() / 2, bytes.len() - 1] {
        let mut damaged = bytes.clone();
        damaged[at] ^= 0x10;
        assert!(Image::new(damaged, key).is_none(), "byte {at}");
        assert!(
            Image::new(bytes[..at].to_vec(), key).is_none(),
            "length {at}"
        );
    }
}
