//! Definitions that repeat a name in one namespace of a module, impl, trait, or enum
//! (E0428, E0592, E0201, E0259, E0260).

use super::*;
use alloc::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Namespace {
    Type,
    Value,
}

fn defined_names(item: &Item) -> Vec<(Namespace, &str)> {
    use Namespace::{Type, Value};
    match &item.kind {
        ItemKind::Fn(f) => vec![(Value, &f.name)],
        ItemKind::Const(c) if c.name != "_" => vec![(Value, &c.name)],
        ItemKind::Static(s) => vec![(Value, &s.name)],
        // The constructor of a tuple or unit struct is a value.
        ItemKind::Adt(d)
            if matches!(
                d.body,
                AdtBody::Struct(StructKind::Tuple(_) | StructKind::Unit)
            ) =>
        {
            vec![(Type, &d.name), (Value, &d.name)]
        }
        ItemKind::Adt(d) => vec![(Type, &d.name)],
        ItemKind::TypeAlias(a) => vec![(Type, &a.name)],
        ItemKind::Trait(t) => vec![(Type, &t.name)],
        ItemKind::Mod(m) => vec![(Type, &m.name)],
        ItemKind::ExternCrate(c) if c.binds() != "_" => vec![(Type, c.binds())],
        ItemKind::ExternBlock(b) => b.items.iter().flat_map(defined_names).collect(),
        _ => Vec::new(),
    }
}

/// Append one error for each repeated definition in `items` and the modules, impls, enums, and
/// blocks they contain.
pub(super) fn check(items: &[Item], errors: &mut Vec<RustError>) {
    let mut seen = BTreeSet::new();
    for item in items {
        if let Some((_, name)) = defined_names(item)
            .into_iter()
            .filter(|name| !seen.insert(*name))
            .last()
        {
            errors.push(repeated(name, item.span));
        }
        match &item.kind {
            ItemKind::Mod(m) => check(&m.items, errors),
            ItemKind::Impl(imp) => check(&imp.items, errors),
            ItemKind::Trait(t) => {
                let mut seen = BTreeSet::new();
                for item in &t.items {
                    let (name, span) = match item {
                        TraitItem::Fn(f) => ((Namespace::Value, &f.name), f.span),
                        TraitItem::Const { name, span, .. } => ((Namespace::Value, name), *span),
                        TraitItem::Type { name, span, .. } => ((Namespace::Type, name), *span),
                    };
                    if !seen.insert(name) {
                        errors.push(repeated(name.1, span));
                    }
                }
            }
            ItemKind::Adt(d) if let AdtBody::Enum(variants) = &d.body => {
                let mut seen = BTreeSet::new();
                for v in variants.iter().filter(|v| !seen.insert(&v.name)) {
                    errors.push(repeated(&v.name, item.span));
                }
            }
            _ => {}
        }
        BlockItems::visit(&item.blocks, &mut |inner| check(inner, errors));
    }
}

fn repeated(name: &str, span: Span) -> RustError {
    let message = format!("the name `{name}` is defined multiple times");
    RustError::new(Phase::Sema, span, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::target::Target;
    use crate::rust::sema::parse_library;
    use crate::rust::{CfgContext, LibrarySources, SourceMap};

    #[test]
    fn the_bundled_library_defines_each_name_once() {
        for target in [
            Target::MacOSAarch64,
            Target::LinuxX64,
            Target::LinuxAarch64,
            Target::WindowsX64,
            Target::WindowsAarch64,
        ] {
            let sources = SourceMap::default();
            sources.add_library(&LibrarySources::default()).unwrap();
            let cfg = CfgContext::for_target(target);
            for text in parse_library(&sources, &cfg).unwrap().0 {
                let mut errors = Vec::new();
                check(&text.items, &mut errors);
                let repeated: Vec<_> = errors.iter().map(|e| e.render(&sources)).collect();
                assert!(repeated.is_empty(), "{target:?}: {repeated:#?}");
            }
        }
    }
}
