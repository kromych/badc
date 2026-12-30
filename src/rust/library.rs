//! The bundled library as a syntax tree: parsed from its texts, or read from an image of them.

use alloc::rc::Rc;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::cell::RefCell;

use super::ast::{Item, ItemKind};
use super::diag::RustError;
use super::image::{Image, Key, Library};
use super::macro_names::MacroNames;
use super::parser::{CfgContext, CrateEnv, ParseEnv, has_descriptors, has_std};
use super::sema::strip_informational_attrs;
use super::span::{Origin, SourceMap};
use super::{Errors, LibrarySources};
use crate::badc_codegen::target::Target;

/// What the attributes in the library can ask for.
fn cfg_of(key: Key) -> CfgContext {
    let mut cfg = CfgContext {
        debug_assertions: key.checks,
        unwinds: key.unwinds,
        ..CfgContext::for_target(key.target)
    };
    // A program cannot ask for these.
    for (flag, is_set) in [
        ("has_std", has_std(key.target)),
        ("has_descriptors", has_descriptors(key.target)),
    ] {
        if is_set {
            cfg.flags.insert(flag.into());
        }
    }
    cfg
}

/// The name of the module of `core::arch` that is a text of its own.
pub(super) fn arch_name(target: Target) -> Option<&'static str> {
    match target {
        _ if target.is_aarch64() => Some("aarch64"),
        _ if target.is_x86_64() => Some("x86_64"),
        _ => None,
    }
}

/// The items of the module of `core` with this path.
fn module<'a>(items: &'a mut Vec<Item>, path: &[&str]) -> Option<&'a mut Vec<Item>> {
    let [first, rest @ ..] = path else {
        return Some(items);
    };
    let inner = items.iter_mut().find_map(|item| match &mut item.kind {
        ItemKind::Mod(m) if m.name == *first => Some(&mut m.items),
        _ => None,
    });
    module(inner?, rest)
}

impl Library {
    /// The library in the texts `sources`, to which the text of `core::arch` is added if the
    /// program names it. The image, if there is one, is of these texts and for `key`.
    pub(super) fn load(
        sources: &Rc<SourceMap>,
        key: Key,
        image: Option<&Arc<Image>>,
    ) -> Result<Self, Vec<RustError>> {
        let Some(image) = image else {
            return Self::parse(sources, key);
        };
        let name = arch_name(key.target);
        if let Some(name) = name {
            sources.add_whole_arch(name)?;
        }
        let mut library = Self::read(Arc::clone(image), sources);
        let arch = core::mem::take(&mut library.arch);
        if let Some(name) = name
            && let Some(items) = module(&mut library.core, &["arch", name])
        {
            *items = arch;
        }
        Ok(library)
    }

    pub(super) fn parse(sources: &Rc<SourceMap>, key: Key) -> Result<Self, Vec<RustError>> {
        let cfg = cfg_of(key);
        let names = Rc::new(RefCell::new(MacroNames::new(sources)?));
        let parse = |name: &str| {
            let Some(source) = sources.named(name) else {
                return Ok(Vec::new());
            };
            let mut env = CrateEnv::new(sources, &names, cfg.clone());
            env.part = Origin::Library.into();
            names.borrow_mut().set_std(env.root);
            let mut items = ParseEnv::new(env, None).parse(&source)?.items;
            strip_informational_attrs(&mut items);
            Ok::<_, Vec<RustError>>(items)
        };
        let (core, std) = (parse(SourceMap::CORE)?, parse(SourceMap::STD)?);
        let imports = names.borrow().macro_imports(&sources.expansions);
        Ok(Self {
            core,
            std,
            arch: Vec::new(),
            imports,
        })
    }
}

/// The images in the binary, by the names of their files: the compressed bytes, and those that
/// are others in this image, by their places.
type Embedded = (&'static str, &'static [u8], &'static [(usize, u8)]);

const EMBEDDED: &[Embedded] = include!(concat!(env!("OUT_DIR"), "/rust_images.rs"));

/// The image of the bundled library for `key`, if the binary has it.
pub fn embedded_image(key: Key) -> Option<Arc<Image>> {
    Image::new(embedded_bytes(key)?, key)
}

pub fn embedded_bytes(key: Key) -> Option<Vec<u8>> {
    let name = key.file_name();
    let (_, packed, changes) = EMBEDDED.iter().find(|(known, ..)| *known == name)?;
    let mut bytes = crate::badc_backend::lz::decompress(packed)?;
    for &(at, byte) in *changes {
        *bytes.get_mut(at)? = byte;
    }
    Some(bytes)
}

/// The image of the library `texts` for `key`.
pub fn library_image(texts: &LibrarySources, key: Key) -> Result<Vec<u8>, Errors> {
    let sources = Rc::new(SourceMap::default());
    let parse = || {
        sources.add_library(texts, key.target)?;
        sources.want_all_arch();
        let mut library = Library::parse(&sources, key)?;
        if let Some(name) = arch_name(key.target)
            && let Some(items) = module(&mut library.core, &["arch", name])
        {
            library.arch = core::mem::take(items);
        }
        Ok(library.write(&sources, key))
    };
    parse().map_err(|list| Errors { list, sources })
}
