//! The native libraries that `extern` blocks name, and what their items are imported by
//! (Reference, `items.extern.attributes`).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use super::CfgContext;
use super::attr::{Attr, AttrArgs, MetaItem, MetaValue};
use super::diag::{Phase, RustError};
use super::span::Span;
use super::token::Delim;
use crate::badc_codegen::target::{BinaryFormat, Target};

/// A library to link the program with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeLink {
    pub name: String,
    pub kind: LinkKind,
    /// The name is that of a file, without a prefix or suffix to add.
    pub is_verbatim: bool,
    /// The folders of the crate that names it, which come before those of the link.
    pub folders: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    /// A dynamic library, or what else the linker finds under the name.
    Dylib,
    Static {
        /// All members of the archive are linked, also those that nothing refers to.
        is_whole: bool,
    },
    Framework,
    /// A DLL of which only the block itself says what it exports.
    RawDylib,
}

/// A library that an option names for a crate, as what builds the crate says.
#[derive(Debug, Clone)]
pub struct GivenLink {
    /// The name that attributes have for it.
    pub(super) name: String,
    pub(super) library: NativeLink,
    /// Otherwise an attribute with the name says the kind.
    pub(super) has_kind: bool,
}

/// The native libraries of a program.
#[derive(Debug, Default)]
pub struct NativeLinks {
    /// What options name for the crates, by the numbers of these.
    given: BTreeMap<usize, Vec<GivenLink>>,
    /// Where options have the libraries of these crates.
    folders: BTreeMap<usize, Vec<String>>,
    /// The names in the attributes of each of these crates.
    named: BTreeMap<usize, BTreeSet<String>>,
    found: Vec<Arc<NativeLink>>,
    of_std: Vec<Arc<NativeLink>>,
}

impl NativeLinks {
    pub fn give(&mut self, krate: usize, links: Vec<GivenLink>, folders: Vec<String>) {
        if !links.is_empty() {
            self.given.insert(krate, links);
        }
        if !folders.is_empty() {
            self.folders.insert(krate, folders);
        }
    }

    /// The library that an attribute in `std` names by `link`.
    pub fn of_std(&mut self, link: NativeLink) -> Arc<NativeLink> {
        let link = Arc::new(link);
        self.of_std.push(Arc::clone(&link));
        link
    }

    /// The library that an attribute in a crate names by `link`.
    pub fn of_attribute(&mut self, krate: usize, mut link: NativeLink) -> Arc<NativeLink> {
        if let Some(given) = self.given.get(&krate) {
            let names = self.named.entry(krate).or_default();
            names.insert(link.name.clone());
            link = GivenLink::applied(given, link);
        }
        self.add(Some(krate), link)
    }

    fn add(&mut self, krate: Option<usize>, mut link: NativeLink) -> Arc<NativeLink> {
        let folders = krate.and_then(|krate| self.folders.get(&krate));
        link.folders = folders.cloned().unwrap_or_default();
        if let Some(found) = self.found.iter().find(|found| ***found == link) {
            return Arc::clone(found);
        }
        let link = Arc::new(link);
        self.found.push(Arc::clone(&link));
        link
    }

    /// The libraries for the link. Those of `std` are among them if the program has that crate.
    pub fn into_all(mut self, has_std: bool) -> Vec<Arc<NativeLink>> {
        for link in core::mem::take(&mut self.of_std).iter().filter(|_| has_std) {
            self.add(None, NativeLink::clone(link));
        }
        for (krate, given) in core::mem::take(&mut self.given) {
            let names = self.named.remove(&krate).unwrap_or_default();
            for link in given.iter().filter_map(|link| link.unnamed(&names)) {
                self.add(Some(krate), link.clone());
            }
        }
        self.found
    }
}

/// What an attribute `link` names.
#[derive(Debug, Clone)]
pub enum Link {
    Library(NativeLink),
    /// The module from which the host gives a WebAssembly program the items.
    WasmModule(String),
}

/// What a foreign item is imported by.
#[derive(Debug, Clone)]
pub struct Import {
    pub symbol: String,
    /// The library that its block names first.
    pub library: Option<Arc<NativeLink>>,
    /// See [`Link::WasmModule`]. Without one, the link looks for the symbol.
    pub wasm_module: Option<Arc<str>>,
    /// The number by which a DLL exports it, if that is not its name.
    pub ordinal: Option<u16>,
}

fn error(span: Span, message: impl Into<String>) -> RustError {
    RustError::new(Phase::Parse, span, message)
}

fn malformed(span: Span) -> RustError {
    error(span, "malformed `link` attribute input")
}

impl Link {
    /// What the attribute names, or nothing if it is for other targets.
    pub fn parse(attr: &Attr, cfg: &CfgContext) -> Result<Option<Self>, RustError> {
        if !matches!(attr.args, AttrArgs::Group(Delim::Paren, _)) {
            return Err(malformed(attr.span));
        }
        let (mut name, mut kind, mut modifiers) = (None, None, None);
        let (mut name_type, mut wasm_module, mut is_active) = (None, None, true);
        for item in attr.args.items().map_err(malformed)? {
            let MetaItem::Path(meta) = item else {
                return Err(malformed(item.span()));
            };
            let slot = match meta.path.join("::").as_str() {
                "name" => &mut name,
                "kind" => &mut kind,
                "modifiers" => &mut modifiers,
                "import_name_type" => &mut name_type,
                "wasm_import_module" => &mut wasm_module,
                "cfg" => {
                    is_active = match meta.args.items().as_deref() {
                        Ok([predicate]) => cfg.holds(predicate).map_err(|e| error(meta.span, e))?,
                        _ => return Err(malformed(meta.span)),
                    };
                    continue;
                }
                _ => return Err(malformed(meta.span)),
            };
            let Some(text) = meta.args.text() else {
                return Err(malformed(meta.span));
            };
            if slot.replace((String::from(text), meta.span)).is_some() {
                return Err(malformed(meta.span));
            }
        }
        if let Some((module, span)) = wasm_module {
            if name.is_some() || kind.is_some() || modifiers.is_some() {
                let message = "`wasm_import_module` is incompatible with other arguments in \
                               `#[link]` attributes";
                return Err(error(span, message));
            }
            return Ok(cfg.target.is_wasm().then_some(Self::WasmModule(module)));
        }
        let Some((name, at)) = name else {
            let message = "`#[link]` attribute requires a `name = \"string\"` argument";
            return Err(error(attr.span, message));
        };
        if name.is_empty() {
            return Err(error(at, "link name must not be empty"));
        }
        if name.contains('\0') {
            return Err(error(at, "link name must not contain NUL characters"));
        }
        let mut link = NativeLink {
            name,
            kind: LinkKind::Dylib,
            is_verbatim: false,
            folders: Vec::new(),
        };
        if let Some((kind, span)) = kind {
            link.kind =
                LinkKind::parse(&kind, cfg.target).map_err(|message| error(span, message))?;
        }
        if let Some((modifiers, span)) = modifiers {
            let modified = link.modify(&modifiers);
            modified.map_err(|message| error(span, message))?;
        }
        match name_type {
            Some((_, span)) if link.kind != LinkKind::RawDylib => {
                let message = "import name type can only be used with link kind `raw-dylib`";
                Err(error(span, message))
            }
            // The names of functions have decorations on 32-bit x86 only.
            Some((_, span)) => Err(error(span, "import name type is only supported on x86")),
            None => Ok(is_active.then_some(Self::Library(link))),
        }
    }
}

impl GivenLink {
    /// Reads `[<kind>[:<modifiers>]=]<name>[:<other name>]`, the form of rustc's option `-l`.
    pub fn parse(text: &str, target: Target) -> Result<Self, String> {
        let (how, names) = match text.split_once('=') {
            Some((how, names)) => (Some(how), names),
            None => (None, text),
        };
        let (name, own) = names.split_once(':').unwrap_or((names, names));
        if name.is_empty() || own.is_empty() {
            return Err("library name must not be empty".into());
        }
        let mut library = NativeLink {
            name: own.into(),
            kind: LinkKind::Dylib,
            is_verbatim: false,
            folders: Vec::new(),
        };
        if let Some(how) = how {
            let (kind, modifiers) = match how.split_once(':') {
                Some((kind, modifiers)) => (kind, Some(modifiers)),
                None => (how, None),
            };
            if !matches!(kind, "static" | "dylib" | "framework") {
                let known = "expected one of: static, dylib, framework";
                return Err(format!("unknown library kind `{kind}`, {known}"));
            }
            library.kind = LinkKind::parse(kind, target)?;
            modifiers.map_or(Ok(()), |modifiers| library.modify(modifiers))?;
        }
        Ok(Self {
            name: name.into(),
            library,
            has_kind: how.is_some(),
        })
    }

    pub fn library(&self) -> &NativeLink {
        &self.library
    }

    /// What the attribute that names `link` stands for in a crate for which options name `given`.
    fn applied(given: &[Self], link: NativeLink) -> NativeLink {
        match given.iter().find(|g| g.name == link.name) {
            Some(g) if g.has_kind => g.library.clone(),
            Some(g) => NativeLink {
                kind: link.kind,
                ..g.library.clone()
            },
            None => link,
        }
    }

    /// The library, unless an attribute names it. `names` has those of all attributes.
    fn unnamed(&self, names: &BTreeSet<String>) -> Option<&NativeLink> {
        (!names.contains(&self.name)).then_some(&self.library)
    }
}

impl NativeLink {
    /// Applies modifiers like `+whole-archive,-bundle`.
    fn modify(&mut self, modifiers: &str) -> Result<(), String> {
        let mut seen = Vec::new();
        for modifier in modifiers.split(',') {
            let Some(name) = modifier.strip_prefix(['+', '-']) else {
                return Err(
                    "invalid linking modifier syntax, expected '+' or '-' prefix before \
                            one of: bundle, verbatim, whole-archive"
                        .into(),
                );
            };
            if seen.contains(&name) {
                let message = "modifiers in a single `modifiers` argument";
                return Err(format!("multiple `{name}` {message}"));
            }
            seen.push(name);
            let is_on = modifier.starts_with('+');
            match (name, &mut self.kind) {
                ("verbatim", _) => self.is_verbatim = is_on,
                ("whole-archive", LinkKind::Static { is_whole }) => *is_whole = is_on,
                // They tell what becomes part of a library.
                ("bundle" | "export-symbols", LinkKind::Static { .. }) => {}
                ("bundle" | "export-symbols" | "whole-archive", _) => {
                    let message = "is only compatible with `static` linking kind";
                    return Err(format!("linking modifier `{name}` {message}"));
                }
                ("as-needed", _) => return Err("linking modifier `as-needed` is unstable".into()),
                _ => return Err("malformed `link` attribute input".into()),
            }
        }
        Ok(())
    }
}

impl LinkKind {
    fn parse(name: &str, target: Target) -> Result<Self, String> {
        let wanted = match name {
            "dylib" => return Ok(Self::Dylib),
            "static" => return Ok(Self::Static { is_whole: false }),
            "framework" if target.binary_format() == BinaryFormat::MachO => {
                return Ok(Self::Framework);
            }
            "raw-dylib" if target.is_windows() => return Ok(Self::RawDylib),
            "framework" => "Apple",
            "raw-dylib" => "Windows",
            "link-arg" => return Err("link kind `link-arg` is unstable".into()),
            _ => return Err("malformed `link` attribute input".into()),
        };
        Err(format!(
            "link kind `{name}` is only supported on {wanted} targets"
        ))
    }
}

/// The ordinal by which the DLL that `links` names exports the foreign item with `attrs`.
pub fn ordinal_of(attrs: &[Attr], links: &[NativeLink]) -> Result<Option<u16>, RustError> {
    let Some(attr) = attrs.iter().find(|a| a.path == ["link_ordinal"]) else {
        return Ok(None);
    };
    let ordinal = match attr.args.items().as_deref() {
        Ok(&[MetaItem::Literal(MetaValue::Int(ordinal), _)]) => ordinal,
        _ => return Err(error(attr.span, "malformed `link_ordinal` attribute input")),
    };
    let message = match u16::try_from(ordinal) {
        Err(_) => format!("ordinal value in `link_ordinal` is too large: `{ordinal}`"),
        Ok(_) if attrs.iter().any(|a| a.path == ["link_name"]) => {
            "cannot use `#[link_name]` with `#[link_ordinal]`".into()
        }
        Ok(_) if links.iter().any(|link| link.kind != LinkKind::RawDylib) => {
            "`#[link_ordinal]` is only supported if link kind is `raw-dylib`".into()
        }
        Ok(ordinal) => return Ok(Some(ordinal)),
    };
    Err(error(attr.span, message))
}
