//! Types that contain themselves by value, which have no end (E0072, E0733), and `impl Trait`
//! types that stand for a type with themselves in it (E0720).

use crate::hash::{HashMap, HashSet};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::super::Sema;
use super::super::generics::{GenericTypeId, GenericTypeKind};
use super::defs::{AdtInfo, Def, DefId, UnnamedKind};
use super::fields::listed;
use super::ty::{AdtId, Arg, Ty, TyKind};
use crate::rust::ast::{TypeExprKind, TypePart};
use crate::rust::diag::{Phase, RustError};
use crate::rust::span::Span;

/// The names of a circle that a message shows.
const SHOWN: usize = 5;

/// A type that consists of others, whatever its arguments are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Node {
    Adt(AdtId),
    /// A closure or a coroutine.
    Unnamed(u32),
    /// The `impl Trait` type with this index in the result of a function.
    Opaque(DefId, u32),
}

struct Visit<'a> {
    sema: &'a mut Sema,
    /// The types that are being visited, each a part of the one before.
    open: Vec<Node>,
    /// Whether a type that was visited has an end.
    ends: HashMap<Node, bool>,
    /// Which parameters of a type it holds a value of.
    holds: HashMap<Node, Rc<[bool]>>,
    errors: Vec<RustError>,
}

impl Sema {
    /// An error for each circle of types of the primary crate whose declarations say that they
    /// contain one another.
    pub(crate) fn check_recursive_types(&mut self) -> Vec<RustError> {
        let plain = self.plain_types.keys().map(|&ty| AdtId::Plain(ty));
        let generic =
            (0..self.generic_types.len()).map(|i| AdtId::Generic(GenericTypeId(i as u32)));
        let mut own: Vec<AdtId> = plain.chain(generic).filter(|&id| self.is_own(id)).collect();
        own.sort_by_key(|&id| self.position_of(id));
        self.endless_types(own.into_iter().map(Node::Adt))
    }

    /// The same for the coroutines and the `impl Trait` types of the functions `defs`, whose
    /// bodies are checked.
    pub(super) fn check_recursive_results(&mut self, defs: &[DefId]) -> Vec<RustError> {
        let is_own = |def: &Option<DefId>| def.is_some_and(|d| defs.contains(&d));
        let closures = self.defs.closures.iter();
        let own = closures.filter(|(id, c)| {
            let kind = self.defs.unnamed[**id as usize].kind;
            is_own(&c.owner) && !matches!(kind, UnnamedKind::Closure | UnnamedKind::AsyncClosure)
        });
        let mut own: Vec<u32> = own.map(|(id, _)| *id).collect();
        own.sort_unstable();
        let mut errors = self.endless_types(own.into_iter().map(Node::Unnamed));
        for &def in defs {
            let count = self.def_info(def).map_or(0, |info| info.opaques.len());
            for i in 0..count as u32 {
                let of = Node::Opaque(def, i);
                let types = self.types_in(of);
                let seen = HashSet::default();
                let mut names = Names {
                    sema: self,
                    of,
                    seen,
                };
                if types.into_iter().any(|ty| names.is_in(ty)) {
                    let message = String::from("cannot resolve opaque type");
                    let span = self.span_of_opaque(def, i);
                    errors.push(RustError::new(Phase::Sema, span, message));
                }
            }
        }
        errors
    }

    fn endless_types(&mut self, of: impl Iterator<Item = Node>) -> Vec<RustError> {
        let mut visit = Visit {
            sema: self,
            open: Vec::new(),
            ends: HashMap::default(),
            holds: HashMap::default(),
            errors: Vec::new(),
        };
        for node in of {
            visit.node(node);
        }
        visit.errors
    }

    /// The types of which `node` holds values, in its own parameters.
    fn types_in(&mut self, node: Node) -> Vec<Ty> {
        match node {
            // What is wrong with the declaration itself is reported where it is used.
            Node::Adt(id) => match self.adt_info(id) {
                Ok(info) => field_types(&info).collect(),
                Err(_) => Vec::new(),
            },
            Node::Unnamed(id) => {
                let mut types = self.captured_types(id);
                // The parameters of a coroutine of another crate are among its captures.
                if self.is_own_unnamed(id) {
                    types.extend(
                        self.held_by(id)
                            .iter()
                            .flat_map(|held| held.iter().copied()),
                    );
                }
                types
            }
            Node::Opaque(def, i) => match self.def(def) {
                Def::Trait(..) => Vec::new(),
                _ => {
                    let hidden = self.hidden_types(def);
                    hidden.map_or_else(|_| Vec::new(), |types| vec![types[i as usize]])
                }
            },
        }
    }

    fn captured_types(&mut self, id: u32) -> Vec<Ty> {
        let def = self.defs.closures.get(&id).cloned();
        let captures = def.iter().flat_map(|def| def.captures.iter());
        captures.map(|c| c.field_ty(&mut self.tys)).collect()
    }

    fn is_own_unnamed(&self, id: u32) -> bool {
        let owner = self.defs.closures.get(&id).and_then(|c| c.owner);
        let module = owner.and_then(|def| self.module_of_item(self.def(def)));
        module.is_some_and(|mod_id| self.modules[mod_id].crate_root == 0)
    }

    pub(crate) fn is_own(&self, id: AdtId) -> bool {
        let is_alias = |kind: &GenericTypeKind| matches!(kind, GenericTypeKind::Alias { .. });
        let is_own = |mod_id: usize| self.modules[mod_id].crate_root == 0;
        let decl = self.adt_decl(id);
        decl.is_ok_and(|d| is_own(d.mod_id) && !is_alias(&d.kind))
    }

    /// Where the source has the coroutine, and what makes it.
    fn place_of_coroutine(&self, id: u32) -> Option<(Span, &'static str)> {
        let of = &self.defs.unnamed[id as usize];
        Some(match of.kind {
            UnnamedKind::Closure | UnnamedKind::AsyncClosure => return None,
            UnnamedKind::AsyncFn(def) => {
                let decl = def.and_then(|def| self.fn_decl(self.def(def)));
                (decl.map_or(of.span, |f| f.span), "async fn")
            }
            UnnamedKind::AsyncBlock => (of.span, "async block"),
            UnnamedKind::GenBlock => (of.span, "gen block"),
            UnnamedKind::AsyncBody { .. } => (of.span, "async closure"),
        })
    }

    /// The place of the `impl Trait` type `i` in the result of the function `def`.
    pub(super) fn span_of_opaque(&self, def: DefId, i: u32) -> Span {
        let (_, mut found) = self.item_name(self.def(def));
        let mut count = 0;
        if let Some(te) = self.fn_decl(self.def(def)).and_then(|f| f.ret.as_ref()) {
            te.any(&mut |part| {
                let TypePart::Type(te) = part else {
                    return false;
                };
                let is_opaque = matches!(te.kind, TypeExprKind::Impl(_));
                if is_opaque && count == i {
                    found = te.span;
                }
                count += u32::from(is_opaque);
                is_opaque && count > i
            });
        }
        found
    }

    fn position_of(&self, id: AdtId) -> u32 {
        let decl = self.adt_decl(id);
        decl.map_or(0, |d| d.span.start())
    }
}

impl Visit<'_> {
    /// Whether the type has an end.
    fn node(&mut self, node: Node) -> bool {
        if let Some(&ends) = self.ends.get(&node) {
            return ends;
        }
        if let Some(start) = self.open.iter().position(|&open| open == node) {
            let circle = self.open[start..].to_vec();
            self.report(circle);
            return false;
        }
        self.open.push(node);
        let ends = self.sema.types_in(node).into_iter().all(|ty| self.ty(ty));
        self.open.pop();
        self.ends.insert(node, ends);
        ends
    }

    fn ty(&mut self, ty: Ty) -> bool {
        let kind = self.sema.tys.kind(ty).clone();
        let (node, args) = match node_of(&kind) {
            Some(found) => found,
            None => {
                return match kind {
                    TyKind::Array(elem, _) => self.ty(elem),
                    TyKind::Tuple(elems) => elems.iter().all(|&ty| self.ty(ty)),
                    _ => true,
                };
            }
        };
        // A type of another crate can contain one of this crate only as an argument.
        let is_own = match node {
            Node::Adt(id) => self.sema.is_own(id),
            Node::Unnamed(id) => self.sema.is_own_unnamed(id),
            Node::Opaque(..) => true,
        };
        if is_own && !self.node(node) {
            return false;
        }
        let holds = self.holds(node, args.len());
        let mut held = args.iter().zip(holds.iter()).filter(|(_, holds)| **holds);
        held.all(|(arg, _)| arg.ty().is_none_or(|ty| self.ty(ty)))
    }

    /// Of which of its `count` parameters the type holds a value.
    fn holds(&mut self, node: Node, count: usize) -> Rc<[bool]> {
        if let Some(known) = self.holds.get(&node) {
            return Rc::clone(known);
        }
        let mut held = vec![false; count];
        // The answer while the type is visited, if it contains itself.
        self.holds.insert(node, Rc::from(&held[..]));
        for ty in self.sema.types_in(node) {
            self.find_params(ty, &mut held);
        }
        let held: Rc<[bool]> = Rc::from(held);
        self.holds.insert(node, Rc::clone(&held));
        held
    }

    /// Marks the parameters whose values a value of the type holds.
    fn find_params(&mut self, ty: Ty, held: &mut [bool]) {
        let kind = self.sema.tys.kind(ty).clone();
        if let Some((node, args)) = node_of(&kind) {
            let inner = self.holds(node, args.len());
            for (arg, _) in args.iter().zip(inner.iter()).filter(|(_, holds)| **holds) {
                if let Some(ty) = arg.ty() {
                    self.find_params(ty, held);
                }
            }
            return;
        }
        match kind {
            TyKind::Param(i, _) => {
                if let Some(held) = held.get_mut(i as usize) {
                    *held = true;
                }
            }
            TyKind::Array(elem, _) => self.find_params(elem, held),
            TyKind::Tuple(elems) => elems.iter().for_each(|&ty| self.find_params(ty, held)),
            _ => {}
        }
    }

    /// Reports the circle at the type that comes first in the source: at one of its coroutines, or
    /// if all have a declaration. Another one has an `impl Trait` type that names itself.
    fn report(&mut self, circle: Vec<Node>) {
        let coroutines = circle.iter().filter_map(|node| match *node {
            Node::Unnamed(id) => self.sema.place_of_coroutine(id),
            _ => None,
        });
        if let Some((span, what)) = coroutines.min_by_key(|(span, _)| span.start()) {
            let message = format!("recursion in an {what} requires boxing");
            self.errors.push(RustError::new(Phase::Sema, span, message));
            return;
        }
        let circle = circle.into_iter().map(|node| match node {
            Node::Adt(id) => Some(id),
            _ => None,
        });
        if let Some(circle) = circle.collect() {
            self.report_adts(circle);
        }
    }

    fn report_adts(&mut self, mut circle: Vec<AdtId>) {
        let positions = circle.iter().map(|&id| self.sema.position_of(id));
        let first = positions.enumerate().min_by_key(|&(_, at)| at);
        circle.rotate_left(first.map_or(0, |(i, _)| i));
        let Ok(decl) = self.sema.adt_decl(circle[0]) else {
            return;
        };
        let name = |&id: &AdtId| {
            let decl = self.sema.adt_decl(id);
            decl.map_or(String::new(), |d| format!("`{}`", d.name))
        };
        let names: Vec<String> = circle.iter().take(SHOWN).map(name).collect();
        let names = match circle.len() {
            n if n > SHOWN => format!("{} and {} more", names.join(", "), n - SHOWN),
            _ => listed(&names),
        };
        let msg = match circle.len() {
            1 => format!("recursive type {names} has infinite size"),
            _ => format!("recursive types {names} have infinite size"),
        };
        let error = RustError::new(Phase::Sema, decl.span, msg);
        self.errors.push(error);
    }
}

/// Looks for an `impl Trait` type in what it stands for.
struct Names<'a> {
    sema: &'a mut Sema,
    of: Node,
    seen: HashSet<Node>,
}

impl Names<'_> {
    /// Whether the type names it, after all such types in it are replaced by what they stand for.
    fn is_in(&mut self, ty: Ty) -> bool {
        let kind = self.sema.tys.kind(ty).clone();
        let mut parts = Vec::new();
        super::infer::parts(&kind, &mut |ty| parts.push(ty));
        if let Some((node, _)) = node_of(&kind)
            && !matches!(node, Node::Adt(_))
        {
            if node == self.of {
                return true;
            }
            if self.seen.insert(node) {
                parts.extend(match node {
                    // What a coroutine holds while it waits is no part of its type.
                    Node::Unnamed(id) => self.sema.captured_types(id),
                    _ => self.sema.types_in(node),
                });
            }
        }
        parts.into_iter().any(|ty| self.is_in(ty))
    }
}

fn node_of(kind: &TyKind) -> Option<(Node, &[Arg])> {
    Some(match kind {
        TyKind::Adt(id, args) => (Node::Adt(*id), args),
        TyKind::Closure(id, args) | TyKind::Coroutine(id, args) => (Node::Unnamed(*id), args),
        TyKind::Opaque(def, i, args) => (Node::Opaque(*def, *i), args),
        _ => return None,
    })
}

fn field_types(info: &AdtInfo) -> impl Iterator<Item = Ty> + '_ {
    info.variants.iter().flat_map(|v| &v.fields).map(|f| f.ty)
}
