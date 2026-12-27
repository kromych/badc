//! The names of local variables and labels in the syntax tree.
//!
//! The syntax tree has names without the context of a macro expansion. The parser knows which
//! local each name refers to, and gives a local another name where the written one would refer
//! to a different local.

use alloc::string::String;
use alloc::vec::Vec;

use super::Parser;
use crate::rust::hygiene::Context;
use crate::rust::macro_names::{FoundLocal, Local, LocalKind};
use crate::rust::names;

impl Parser<'_> {
    pub(super) fn unique_name(&self, name: &str) -> String {
        let number = self.env.aliases.get() + 1;
        self.env.aliases.set(number);
        names::unique(name, number)
    }

    /// The name in the syntax tree of what `name` refers to.
    fn local(&self, kind: LocalKind, name: &str, context: Context) -> String {
        if self.is_dry() {
            return name.into();
        }
        let contexts = self.env.contexts.borrow();
        match self.place.text.local(kind, name, context, &contexts) {
            FoundLocal::Alias(alias) => alias,
            FoundLocal::Hidden => names::item(name),
            FoundLocal::None => name.into(),
        }
    }

    pub(super) fn variable(&self, name: &str, context: Context) -> String {
        self.local(LocalKind::Variable, name, context)
    }

    pub(super) fn label(&self, name: &str, context: Context) -> String {
        self.local(LocalKind::Label, name, context)
    }

    fn new_local(&self, kind: LocalKind, name: &str, context: Context) -> Local {
        let is_other = |local: &Local| local.alias == name;
        let is_free =
            !self.bound.iter().any(is_other) && self.place.text.can_shadow(kind, name, context);
        Local {
            kind,
            name: name.into(),
            context,
            alias: if is_free {
                name.into()
            } else {
                self.unique_name(name)
            },
        }
    }

    /// The name in the syntax tree of a variable that a pattern binds. The alternatives of a
    /// pattern bind the same variables.
    pub(super) fn bind(&mut self, name: &str, context: Context) -> String {
        // The prelude has the variant `None`, so a pattern does not bind it.
        if self.is_dry() || name == "None" {
            return name.into();
        }
        let is_same = |local: &&Local| local.name == name && local.context == context;
        if let Some(local) = self.bound.iter().find(is_same) {
            return local.alias.clone();
        }
        let local = self.new_local(LocalKind::Variable, name, context);
        let alias = local.alias.clone();
        self.bound.push(local);
        alias
    }

    /// Puts `bound`, the variables of a pattern, in scope.
    pub(super) fn declare(&mut self, bound: Vec<Local>) {
        for local in bound {
            self.place.text.add_local(local);
        }
    }

    /// Puts the variables of the patterns parsed so far in scope.
    pub(super) fn declare_bound(&mut self) {
        let bound = core::mem::take(&mut self.bound);
        self.declare(bound);
    }

    /// Puts a label in scope. Returns its name in the syntax tree.
    pub(super) fn declare_label(&mut self, name: &str, context: Context) -> String {
        let local = self.new_local(LocalKind::Label, name, context);
        let alias = local.alias.clone();
        self.place.text.add_local(local);
        alias
    }
}
