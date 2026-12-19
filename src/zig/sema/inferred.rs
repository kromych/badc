//! Inferred error sets. The error set of a function declared `!T` is a type
//! of its own per instance, holding the errors its body returns: those of
//! the error sets coerced into it while the body is analyzed, and the
//! members of the inferred sets it takes errors from, merged when a use
//! needs its members.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::zig::ast::DeclKind;
use crate::zig::hir::FnId;
use crate::zig::span::Span;
use crate::zig::types::{FileId, TypeId, TypeKind};

use super::comptime_val::TypedComptime;
use super::{CallSite, FnMemoKey, FnTemplateKey, Sema};

pub struct InferredSet {
    key: FnTemplateKey,
    args: Vec<(TypeId, Option<TypedComptime>)>,
    pub fn_id: Option<FnId>,
    state: State,
    names: BTreeSet<String>,
    any: bool,
    deps: BTreeSet<TypeId>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    /// The body has not been analyzed.
    Pending,
    Analyzing,
    /// The body has been analyzed; the sets it depends on are not merged.
    Collected,
    Resolving,
    Resolved,
}

impl Sema {
    /// The inferred error set of the instance `memo`, which a call with
    /// `args` instantiates.
    pub(crate) fn inferred_error_set(
        &mut self,
        memo: &FnMemoKey,
        args: &[(TypeId, Option<TypedComptime>)],
    ) -> TypeId {
        if let Some(&t) = self.inferred_by_key.get(memo) {
            return t;
        }
        let t = self.new_inferred_set(&memo.0, args, State::Pending);
        self.inferred_by_key.insert(memo.clone(), t);
        t
    }

    /// The inferred error set of one inline call of `key`, which takes the
    /// errors of the body as it is analyzed in the caller, as Zig's ad hoc
    /// inferred error set.
    pub(crate) fn inline_error_set(&mut self, key: &FnTemplateKey) -> TypeId {
        self.new_inferred_set(key, &[], State::Analyzing)
    }

    fn new_inferred_set(
        &mut self,
        key: &FnTemplateKey,
        args: &[(TypeId, Option<TypedComptime>)],
        state: State,
    ) -> TypeId {
        let ns = self
            .types
            .type_name(self.containers[key.container.0 as usize].ty);
        let fname = match &self.files[key.file.0 as usize].ast.decl(key.decl).kind {
            DeclKind::Fn(f) => f.proto.name.clone().unwrap_or_default(),
            _ => String::new(),
        };
        let name = format!(
            "@typeInfo(@typeInfo(@TypeOf({ns}.{fname})).@\"fn\".return_type.?).error_union.error_set"
        );
        let t = self.types.new_inferred_error_set(name);
        let set = InferredSet {
            key: key.clone(),
            args: args.to_vec(),
            fn_id: None,
            state,
            names: BTreeSet::new(),
            any: false,
            deps: BTreeSet::new(),
        };
        self.inferred_sets.insert(t, set);
        t
    }

    /// The error set of `ty`, an error set or an error union.
    pub(crate) fn error_set_of(&self, ty: TypeId) -> Option<TypeId> {
        match self.types.get(ty) {
            TypeKind::ErrorUnion { err, .. } => Some(*err),
            TypeKind::ErrorSet(_) | TypeKind::AnyError => Some(ty),
            _ => None,
        }
    }

    /// Records that the errors of `src` reach `dst`: the inferred error set
    /// of the function being analyzed takes them.
    pub(crate) fn note_error_flow(&mut self, src: TypeId, dst: TypeId) {
        let Some(open) = self.open_inferred else {
            return;
        };
        let (Some(from), Some(to)) = (self.error_set_of(src), self.error_set_of(dst)) else {
            return;
        };
        if to != open || from == open {
            return;
        }
        let names = match self.types.get(from) {
            TypeKind::ErrorSet(n) if !self.types.is_inferred_error_set(from) => n.clone(),
            _ => Vec::new(),
        };
        let inferred = self.types.is_inferred_error_set(from);
        let Some(set) = self.inferred_sets.get_mut(&open) else {
            return;
        };
        match () {
            _ if from == TypeId::ANYERROR => set.any = true,
            _ if inferred => _ = set.deps.insert(from),
            _ => set.names.extend(names),
        }
    }

    /// The members of the error set `ty`, or `None` for `anyerror` and an
    /// inferred set that holds any error.
    pub(crate) fn error_set_members(&mut self, ty: TypeId) -> Option<Vec<String>> {
        match self.types.get(ty) {
            TypeKind::ErrorSet(_) if self.types.is_inferred_error_set(ty) => {
                self.resolve_inferred(ty)
            }
            TypeKind::ErrorSet(names) => Some(names.clone()),
            _ => None,
        }
    }

    /// The peer type of the error sets `a` and `b`: the one that holds the
    /// other's members, else their union.
    pub(crate) fn merge_error_sets(&mut self, a: TypeId, b: TypeId) -> TypeId {
        if a == b {
            return a;
        }
        // A set being collected takes the other's errors as they reach it.
        if let Some(open) = [a, b].into_iter().find(|t| self.collecting(*t)) {
            return open;
        }
        let (Some(na), Some(nb)) = (self.error_set_members(a), self.error_set_members(b)) else {
            return TypeId::ANYERROR;
        };
        match (
            nb.iter().all(|n| na.contains(n)),
            na.iter().all(|n| nb.contains(n)),
        ) {
            (true, _) => a,
            (_, true) => b,
            _ => self.types.intern_error_set([na, nb].concat()),
        }
    }

    /// Whether the error set `ty` has no member, so that a value of an error
    /// union with it is never an error. An inferred set still being
    /// collected is not resolved for it, as Zig does not resolve its own.
    pub(crate) fn error_set_empty(&mut self, ty: TypeId) -> bool {
        !self.collecting(ty) && self.error_set_members(ty).is_some_and(|n| n.is_empty())
    }

    /// The code of every value of the error set `ty` when it has at most
    /// one member: 0 for an empty set.
    pub(crate) fn sole_error_code(&mut self, ty: TypeId) -> Option<i128> {
        if self.collecting(ty) {
            return None;
        }
        match self.error_set_members(ty)?.as_slice() {
            [] => Some(0),
            [name] => Some(i128::from(self.intern_error(name))),
            _ => None,
        }
    }

    /// The error sets of `@errorCast` from `src` to `dst`, error sets or
    /// error unions with one payload type, or `None` after reporting why the
    /// cast is invalid. An inferred set being collected takes `src`'s errors.
    pub(crate) fn error_cast_sets(
        &mut self,
        file: FileId,
        span: Span,
        src: TypeId,
        dst: TypeId,
    ) -> Option<(TypeId, TypeId)> {
        let parts = |s: &Self, t: TypeId| match s.types.get(t) {
            TypeKind::ErrorSet(_) | TypeKind::AnyError => Some((t, None)),
            TypeKind::ErrorUnion { err, payload } => Some((*err, Some(*payload))),
            _ => None,
        };
        let msg = match (parts(self, src), parts(self, dst)) {
            (Some((_, Some(_))), Some((_, None))) => {
                String::from("cannot cast an error union type to error set")
            }
            (Some((_, Some(a))), Some((_, Some(b)))) if a != b => {
                String::from("payload types of error unions must match")
            }
            (Some((s, sp)), Some((d, dp))) => {
                self.note_error_flow(s, d);
                let known = |me: &mut Self, t| match me.collecting(t) {
                    true => None,
                    false => me.error_set_members(t),
                };
                if let (Some(sn), Some(dn)) = (known(self, s), known(self, d))
                    && !(sp.is_some() && dp.is_some())
                    && !sn.iter().any(|n| dn.contains(n))
                {
                    let (sn, dn) = (self.types.type_name(s), self.types.type_name(d));
                    format!("error sets `{sn}` and `{dn}` have no common errors")
                } else {
                    return Some((s, d));
                }
            }
            (None, _) | (_, None) => {
                let bad = if parts(self, dst).is_none() { dst } else { src };
                let name = self.types.type_name(bad);
                format!("expected error set or error union type, found `{name}`")
            }
        };
        self.err(file, span, msg);
        None
    }

    /// Whether the error `code` is a value of the error set `set`, or `set`
    /// is not resolved yet.
    pub(crate) fn error_set_holds(&mut self, set: TypeId, code: u16) -> bool {
        let name = (self.types.error_names)
            .get(usize::from(code).wrapping_sub(1))
            .cloned();
        match (self.collecting(set), self.error_set_members(set), name) {
            (false, Some(names), Some(name)) => names.contains(&name),
            _ => true,
        }
    }

    pub(crate) fn collecting(&self, ty: TypeId) -> bool {
        let open = |s: &InferredSet| matches!(s.state, State::Analyzing | State::Resolving);
        self.inferred_sets.get(&ty).is_some_and(open)
    }

    fn resolve_inferred(&mut self, ty: TypeId) -> Option<Vec<String>> {
        let state = self.inferred_sets.get(&ty)?.state;
        match state {
            State::Pending => {
                self.analyze_inferred_body(ty);
                if self.inferred_sets.get(&ty)?.state == State::Pending {
                    return None;
                }
                self.resolve_inferred(ty)
            }
            State::Analyzing | State::Resolving => {
                let (file, span) = self.inferred_site(ty);
                self.err(file, span, "unable to resolve inferred error set");
                None
            }
            State::Collected => {
                self.inferred_sets.get_mut(&ty)?.state = State::Resolving;
                let deps: Vec<TypeId> = self.inferred_sets.get(&ty)?.deps.iter().copied().collect();
                let mut any = false;
                let mut names = BTreeSet::new();
                for d in deps {
                    match self.error_set_members(d) {
                        Some(n) => names.extend(n),
                        None => any = true,
                    }
                }
                let set = self.inferred_sets.get_mut(&ty)?;
                set.names.extend(names);
                set.any |= any;
                set.state = State::Resolved;
                let members: Vec<String> = set.names.iter().cloned().collect();
                self.types.set_inferred_members(ty, members);
                self.resolve_inferred(ty)
            }
            State::Resolved => {
                let set = self.inferred_sets.get(&ty)?;
                (!set.any).then(|| set.names.iter().cloned().collect())
            }
        }
    }

    /// Analyzes the body of the function the inferred set `ty` belongs to,
    /// instantiating it first when no call has.
    fn analyze_inferred_body(&mut self, ty: TypeId) {
        let Some(set) = self.inferred_sets.get(&ty) else {
            return;
        };
        let (key, args) = (set.key.clone(), set.args.clone());
        let (file, span) = self.inferred_site(ty);
        let site = CallSite::at(file, span);
        let fn_id = match set.fn_id {
            Some(f) => Some(f),
            None => self.instantiate_fn(&key, &args, site),
        };
        if let Some(f) = fn_id {
            self.nested(site, |s| {
                s.ensure_body_analyzed(f);
                Some(())
            });
        }
    }

    fn inferred_site(&self, ty: TypeId) -> (super::FileId, crate::zig::span::Span) {
        let key = &self.inferred_sets[&ty].key;
        (
            key.file,
            self.files[key.file.0 as usize].ast.decl(key.decl).span,
        )
    }

    /// Marks the inferred set of `fn_id`'s return type as being collected, and
    /// opens it: returns the set that was open.
    pub(crate) fn open_inferred_set(&mut self, fn_id: FnId, ret_ty: TypeId) -> Option<TypeId> {
        let set_ty = self
            .error_set_of(ret_ty)
            .filter(|t| self.inferred_sets.contains_key(t));
        if let Some(t) = set_ty
            && let Some(set) = self.inferred_sets.get_mut(&t)
            && set.fn_id == Some(fn_id)
        {
            set.state = State::Analyzing;
            return self.open_inferred.replace(t);
        }
        self.open_inferred.take()
    }

    /// Opens `set`, the inferred set of an inline call whose body is being
    /// analyzed, or none: returns the set that was open.
    pub(crate) fn open_inline_set(&mut self, set: Option<TypeId>) -> Option<TypeId> {
        if let Some(s) = set.and_then(|t| self.inferred_sets.get_mut(&t)) {
            s.state = State::Analyzing;
        }
        core::mem::replace(&mut self.open_inferred, set)
    }

    /// Closes the open inferred set, whose body has been analyzed, and opens
    /// `outer` again.
    pub(crate) fn close_inferred_set(&mut self, outer: Option<TypeId>) {
        if let Some(t) = self.open_inferred
            && let Some(set) = self.inferred_sets.get_mut(&t)
        {
            set.state = State::Collected;
        }
        self.open_inferred = outer;
    }
}
