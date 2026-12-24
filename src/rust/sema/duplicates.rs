//! Definitions that repeat a name in one namespace of a module, impl, trait, or enum
//! (E0428, E0592, E0201).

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
        ItemKind::Struct(s) => match s.kind {
            StructKind::Named(_) => vec![(Type, &s.name)],
            // The constructor of a tuple or unit struct is a value.
            StructKind::Tuple(_) | StructKind::Unit => vec![(Type, &s.name), (Value, &s.name)],
        },
        ItemKind::Enum(e) => vec![(Type, &e.name)],
        ItemKind::Union(u) => vec![(Type, &u.name)],
        ItemKind::TypeAlias(a) => vec![(Type, &a.name)],
        ItemKind::Trait(t) => vec![(Type, &t.name)],
        ItemKind::Mod(m) => vec![(Type, &m.name)],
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
            ItemKind::Mod(m) => check(m.items.as_deref().unwrap_or_default(), errors),
            ItemKind::Impl(imp) => check(&imp.items, errors),
            ItemKind::Enum(e) => {
                let mut variants = BTreeSet::new();
                for v in e.variants.iter().filter(|v| !variants.insert(&v.name)) {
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
    use crate::c5::Target;
    use crate::rust::parser::{CfgContext, parse_with_cfg};

    #[test]
    fn the_bundled_library_defines_each_name_once() {
        let library = SemaConfig::default().library;
        for target in [
            Target::MacOSAarch64,
            Target::LinuxX64,
            Target::LinuxAarch64,
            Target::WindowsX64,
            Target::WindowsAarch64,
        ] {
            let cfg = CfgContext::for_target(target);
            for (path, text) in [("<core>", &library.core), ("<std>", &library.std)] {
                let mut errors = Vec::new();
                check(
                    &parse_with_cfg(text, path, &cfg).unwrap().items,
                    &mut errors,
                );
                let line = |e: &RustError| text[..e.span.start as usize].matches('\n').count();
                let repeated: Vec<_> = errors.iter().map(|e| (&e.message, line(e) + 1)).collect();
                assert!(repeated.is_empty(), "{target:?} {path}: {repeated:#?}");
            }
        }
    }
}
