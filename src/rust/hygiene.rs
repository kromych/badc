//! Hygiene of local variables and labels in macro bodies.
//!
//! A token knows the expansions that made it, the outermost last. The name of a local that
//! comes from the body of a macro is distinct from the same name at the invocation. It is
//! looked up outward from its place; at the definition of the macro that made it, it becomes
//! what it is in that definition. Items, fields, and types are not affected.

use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

/// The expansions that a token comes from; none by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Context(u32);

/// A definition of a macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroId(u32);

impl MacroId {
    pub fn fresh() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// The contexts of a crate: the last expansion of each, by its macro, and the rest.
#[derive(Debug, Default)]
pub struct Contexts(Vec<(MacroId, Context)>);

impl Contexts {
    /// The context of a token in the body of `mac` with the context `inner` after a new
    /// expansion.
    fn mark(&mut self, inner: Context, mac: MacroId) -> Context {
        self.0.push((mac, inner));
        Context(self.0.len() as u32)
    }

    /// The macro of the last expansion of `context`, and the context in its definition.
    pub fn definition(&self, context: Context) -> Option<(MacroId, Context)> {
        let index = context.0.checked_sub(1)?;
        Some(self.0[index as usize])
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
    pub fn new(contexts: &'a mut Contexts, mac: MacroId) -> Self {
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
