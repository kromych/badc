//! Hygiene of local variables and labels in macro bodies.
//!
//! A token knows the expansions that made it, the outermost last. The name of a local that
//! comes from the body of a macro is distinct from the same name at the invocation. It is
//! looked up outward from its place; at the definition of the macro that made it, it becomes
//! what it is in that definition. Items, fields, and types are not affected.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use super::macro_names::ModId;

/// The expansions that a token comes from; none by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Context(u32);

/// Where the names in the body of a macro are looked up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hygiene {
    /// All of them at the invocation.
    Transparent,
    /// Variables and labels at the definition, the others at the invocation.
    Mixed,
    /// All of them at the definition, which is in this module.
    Definition(ModId),
}

/// A definition of a macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MacroId(u32);

impl MacroId {
    pub fn fresh() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// The contexts of all tokens of the program: the last expansion of each, by its macro, and the
/// rest.
#[derive(Debug, Default)]
pub struct Contexts {
    expansions: Vec<(MacroId, Context)>,
    /// The crates of the macros that other crates can use.
    crates: BTreeMap<MacroId, String>,
    /// The modules of `macro` items, where the names in their bodies are looked up.
    sites: BTreeMap<MacroId, ModId>,
}

impl Contexts {
    /// The context of a token in the body of `mac` with the context `inner` after a new
    /// expansion.
    fn mark(&mut self, inner: Context, mac: MacroId) -> Context {
        self.expansions.push((mac, inner));
        Context(self.expansions.len() as u32)
    }

    /// The macro of the last expansion of `context`, and the context in its definition.
    pub fn definition(&self, context: Context) -> Option<(MacroId, Context)> {
        let index = context.0.checked_sub(1)?;
        Some(self.expansions[index as usize])
    }

    /// The macro whose body has introduced a token with this context.
    fn origin(&self, mut context: Context) -> Option<MacroId> {
        let mut first = None;
        while let Some((mac, inner)) = self.definition(context) {
            (first, context) = (Some(mac), inner);
        }
        first
    }

    /// The crate of the macro whose body has introduced a token with this context. The crate
    /// that is compiled has no name here.
    pub fn crate_of(&self, context: Context) -> Option<&str> {
        self.crates.get(&self.origin(context)?).map(String::as_str)
    }

    /// The module in which a name with this context is looked up, if that is not the one that
    /// the name is in.
    pub fn site_of(&self, context: Context) -> Option<ModId> {
        self.sites.get(&self.origin(context)?).copied()
    }
}

/// One expansion of a macro, which marks the tokens of its body.
pub struct Expansion<'a> {
    contexts: &'a mut Contexts,
    mac: MacroId,
    /// The contexts in the body so far, and what they become.
    marked: Vec<(Context, Context)>,
}

impl<'a> Expansion<'a> {
    /// `krate` is the crate of `mac`, unless that is the one that is compiled, and `site` the
    /// module of a `macro` item.
    pub fn new(
        contexts: &'a mut Contexts,
        mac: MacroId,
        krate: Option<&str>,
        site: Option<ModId>,
    ) -> Self {
        if let Some(name) = krate {
            contexts.crates.entry(mac).or_insert_with(|| name.into());
        }
        if let Some(site) = site {
            contexts.sites.insert(mac, site);
        }
        let marked = Vec::new();
        Self {
            contexts,
            mac,
            marked,
        }
    }

    pub fn mark(&mut self, inner: Context) -> Context {
        if let Some((_, context)) = self.marked.iter().find(|(known, _)| *known == inner) {
            return *context;
        }
        let context = self.contexts.mark(inner, self.mac);
        self.marked.push((inner, context));
        context
    }
}
