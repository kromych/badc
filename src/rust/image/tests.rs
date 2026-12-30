use super::*;
use crate::rust::library::arch_name;
use crate::rust::span::{CrateText, SourceText};
use crate::rust::{CfgContext, CrateEnv, LibrarySources, Origin, ParseEnv, library_image};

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

/// Parses the crate `name` as a thread does that knows others.
fn parse(crates: &mut Crates, name: &str, text: &str) -> CrateImage {
    let mark = crates.mark();
    let of = CrateText {
        origin: Origin::Extern,
        edition: Edition::E2021,
    };
    let text = SourceText::new(alloc::format!("{name}.rs"), text, of);
    let source = crates.sources.add_text(text).unwrap();
    let cfg = CfgContext::for_target(Target::host());
    let mut env = CrateEnv::new(&crates.sources, &crates.names, cfg);
    (env.part, env.leaves_parts) = (of, true);
    env.crate_name = Some(name.into());
    env.root = crates.names.borrow_mut().crate_root(name);
    let parsed = ParseEnv::new(env, None).parse(&source);
    let image = crates.take(mark, parsed);
    crates.add(name, &image).unwrap();
    image
}

const LOW: &str = "#[macro_export] macro_rules! number { () => { $crate::part::N } }
macro_rules! define {
    ($name:ident) => {
        #[macro_export] macro_rules! $name { ($e:expr) => {{ let n = $e; n + $crate::number!() }} }
    };
}
define!(more);
pub mod part { pub const N: u32 = 1; }
pub fn low() -> u32 { let n = 2; more!(n) + n }";

const HIGH: &str = "pub use low::more;
mod inner { macro_rules! own { () => { 3 } } pub(crate) use own; }
pub fn high() -> u32 { let n = inner::own!(); more!(n) }
pub const TEXT: &str = concat!(\"high\", 1, 2, 3, 4, 5, 6, 7, 8, 9);";

fn new_thread() -> Crates {
    Crates::new(&LibrarySources::default(), Target::host(), false).unwrap()
}

#[test]
fn the_image_of_a_crate_does_not_depend_on_what_else_the_thread_knows() {
    let mut first = new_thread();
    let low = parse(&mut first, "low", LOW);
    let high = parse(&mut first, "high", HIGH);
    let mut second = new_thread();
    parse(
        &mut second,
        "other",
        "#[macro_export] macro_rules! number { () => { 5 } }",
    );
    second.add("low", &low).unwrap();
    parse(
        &mut second,
        "another",
        "low::define!(x); fn f() { low::more!(1); }",
    );
    assert!(parse(&mut second, "high", HIGH).bytes() == high.bytes());
    assert!(parse(&mut new_thread(), "low", LOW).bytes() == low.bytes());
}

#[test]
fn the_names_of_a_crate_do_not_depend_on_bodies() {
    let sum = |text: &str| parse(&mut new_thread(), "low", text).sum_of_names();
    let known = sum(LOW);
    let other_body = LOW.replace("more!(n) + n", "let m = [n; 5]; more!(n) * m[2]");
    assert_eq!(sum(&other_body), known);
    for (from, to) in [
        ("n + $crate", "n * $crate"),
        ("$crate::part", "$crate::other"),
    ] {
        assert_ne!(sum(&LOW.replace(from, to)), known, "{to}");
    }
    assert_ne!(sum(&LOW.replace("pub fn low", "pub fn lower")), known);
}

#[test]
fn an_error_in_a_body_is_kept_for_its_use() {
    let mut crates = Crates::new(&LibrarySources::default(), Target::host(), true).unwrap();
    parse(
        &mut crates,
        "low",
        "pub fn a() -> u8 { 1 } pub fn b() { let = 1; }",
    );
    let (krate, _) = crates.read("low").unwrap();
    let bodies = krate.items.iter().map(|item| match &item.kind {
        crate::rust::ast::ItemKind::Fn(f) => match &f.body {
            Some(crate::rust::ast::FnBody::Block(body)) => body.get().is_ok(),
            _ => panic!("a function without a body"),
        },
        _ => panic!("another item"),
    });
    assert_eq!(bodies.collect::<Vec<_>>(), [true, false]);
    parse(&mut crates, "wrong", "pub fn (");
    assert_eq!(crates.read("wrong").unwrap_err().len(), 1);
}
