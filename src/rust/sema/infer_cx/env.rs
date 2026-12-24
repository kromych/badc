//! The local variables in scope while the types of a body are solved.

use alloc::rc::Rc;
use alloc::string::String;

use super::InferTyId;

struct Node {
    name: String,
    ty: InferTyId,
    outer: Env,
}

/// The variables in scope, innermost first. A clone shares them, so that a block, an arm, or
/// a closure extends its own list.
#[derive(Clone, Default)]
pub(super) struct Env(Option<Rc<Node>>);

impl Env {
    pub(super) fn insert(&mut self, name: String, ty: InferTyId) {
        let outer = core::mem::take(self);
        *self = Env(Some(Rc::new(Node { name, ty, outer })));
    }

    fn nodes(&self) -> impl Iterator<Item = &Node> {
        core::iter::successors(self.0.as_deref(), |n| n.outer.0.as_deref())
    }

    pub(super) fn get(&self, name: &str) -> Option<InferTyId> {
        self.nodes().find(|n| n.name == name).map(|n| n.ty)
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// The names and types, with those that inner ones shadow.
    pub(super) fn iter(&self) -> impl Iterator<Item = (&String, InferTyId)> {
        self.nodes().map(|n| (&n.name, n.ty))
    }

    pub(super) fn names(&self) -> impl Iterator<Item = &String> {
        self.nodes().map(|n| &n.name)
    }
}

impl Drop for Env {
    /// Frees a long list without recursion.
    fn drop(&mut self) {
        let mut next = self.0.take();
        while let Some(node) = next {
            next = Rc::into_inner(node).and_then(|mut n| n.outer.0.take());
        }
    }
}
