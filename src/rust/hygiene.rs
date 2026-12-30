//! Hygiene of local variables and labels in macro bodies.
//!
//! A token knows the expansions that made it, the outermost last. The name of a local that
//! comes from the body of a macro is distinct from the same name at the invocation. It is
//! looked up outward from its place; at the definition of the macro that made it, it becomes
//! what it is in that definition. Items, fields, and types are not affected.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use super::macro_names::ModId;

/// The expansions that a token comes from; none by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MacroId(u32);

impl MacroId {
    pub fn fresh() -> Self {
        Self::fresh_ones(1)
    }

    /// The first one of `count` new ones, which follow each other.
    pub(super) fn fresh_ones(count: u32) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        Self(NEXT.fetch_add(count, Ordering::Relaxed))
    }

    pub(super) fn nth_after(self, n: u32) -> Self {
        Self(self.0 + n)
    }

    /// The number of it among the `count` ones from `first` on.
    pub(super) fn within(self, first: Self, count: u32) -> Option<u32> {
        let n = self.0.checked_sub(first.0)?;
        (n < count).then_some(n)
    }
}

/// A crate of the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrateId {
    /// The one that is compiled. Another one can have the same name.
    Own,
    /// The one that the options call so.
    Other(Rc<str>),
}

/// The contexts of all tokens of the program: the last expansion of each, by its macro, and the
/// rest.
#[derive(Debug, Default)]
pub struct Contexts {
    expansions: Vec<(MacroId, Context)>,
    /// The crates of the macros.
    crates: BTreeMap<MacroId, CrateId>,
    /// The modules of `macro` items, where the names in their bodies are looked up.
    sites: BTreeMap<MacroId, ModId>,
}

impl Contexts {
    pub(super) fn count(&self) -> usize {
        self.expansions.len()
    }

    /// Removes the contexts behind the first `count` ones, with what is known of macros that no
    /// other one refers to.
    pub(super) fn truncate(&mut self, count: usize) {
        let mut removed: BTreeSet<_> = self.expansions.drain(count..).map(|e| e.0).collect();
        for (mac, _) in &self.expansions {
            removed.remove(mac);
        }
        self.crates.retain(|mac, _| !removed.contains(mac));
        self.sites.retain(|mac, _| !removed.contains(mac));
    }

    pub(super) fn set_crate(&mut self, mac: MacroId, krate: CrateId) {
        self.crates.insert(mac, krate);
    }

    pub(super) fn set_site(&mut self, mac: MacroId, site: ModId) {
        self.sites.insert(mac, site);
    }

    /// The module in which the names in the body of `mac` are looked up, if that is not the one
    /// with the invocation.
    pub(super) fn site(&self, mac: MacroId) -> Option<ModId> {
        self.sites.get(&mac).copied()
    }

    /// The context of a token in the body of `mac` with the context `inner` after a new
    /// expansion.
    pub(super) fn mark(&mut self, inner: Context, mac: MacroId) -> Context {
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

    /// The crate of the macro whose body has introduced a token with this context.
    pub fn crate_of(&self, context: Context) -> Option<&CrateId> {
        self.crates.get(&self.origin(context)?)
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
    /// `krate` is the crate of `mac`, and `site` the module of a `macro` item.
    pub fn new(
        contexts: &'a mut Contexts,
        mac: MacroId,
        krate: &CrateId,
        site: Option<ModId>,
    ) -> Self {
        let crates = &mut contexts.crates;
        crates.entry(mac).or_insert_with(|| krate.clone());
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
