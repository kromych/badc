//! Declarations that name one another: aliases and interface parents. A
//! declaration met again while it is being resolved is reported, as in
//! c3c, with "Recursive definition of '<name>'." at that declaration.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{Analyzer, has_attr};
use crate::c3::ast::{AliasDecl, AliasTarget, TypeExpr};
use crate::c3::span::Span;
use crate::c3::types::{InterfaceLayout, TypeId};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    New,
    Running,
    Done,
}

/// An interface and the parent types it inherits from.
pub(super) struct PendingParents {
    pub mname: String,
    pub uidx: usize,
    pub tid: TypeId,
    pub name: String,
    pub span: Span,
    pub parents: Vec<TypeExpr>,
}

/// A walk over declarations in dependency order.
struct Walk {
    state: Vec<Visit>,
    stack: Vec<usize>,
    on_cycle: Vec<bool>,
}

impl Walk {
    fn new(n: usize) -> Self {
        Walk {
            state: vec![Visit::New; n],
            stack: Vec::new(),
            on_cycle: vec![false; n],
        }
    }
}

impl Analyzer {
    /// Reports each cycle among the aliases left unresolved, and resolves
    /// the aliases on a cycle to `int` so that their uses report nothing
    /// more.
    pub(super) fn report_alias_cycles(&mut self, rem: &mut Vec<(String, usize, AliasDecl)>) {
        let on_cycle = self.alias_cycles(rem);
        let mut kept = Vec::with_capacity(rem.len());
        for ((mname, uidx, al), cyclic) in rem.drain(..).zip(on_cycle) {
            if cyclic {
                let is_builtin = has_attr(&al.attrs, "builtin");
                self.install_type_alias(&mname, al.name, TypeId::INT, is_builtin);
            } else {
                kept.push((mname, uidx, al));
            }
        }
        *rem = kept;
    }

    /// Reports each cycle among the aliases `decls` and returns which of
    /// them are on one.
    pub(super) fn alias_cycles(&mut self, decls: &[(String, usize, AliasDecl)]) -> Vec<bool> {
        let edges: Vec<Vec<usize>> = (decls.iter())
            .map(|(m, _, al)| alias_deps(decls, m, al))
            .collect();
        let mut walk = Walk::new(decls.len());
        for root in 0..decls.len() {
            self.visit_alias(root, &edges, &mut walk, decls);
        }
        walk.on_cycle
    }

    fn visit_alias(
        &mut self,
        i: usize,
        edges: &[Vec<usize>],
        walk: &mut Walk,
        rem: &[(String, usize, AliasDecl)],
    ) {
        if walk.state[i] != Visit::New {
            return;
        }
        walk.state[i] = Visit::Running;
        walk.stack.push(i);
        for &j in &edges[i] {
            match walk.state[j] {
                Visit::New => self.visit_alias(j, edges, walk, rem),
                Visit::Running => {
                    let (mname, uidx, al) = &rem[j];
                    self.recursive_definition(mname, *uidx, &al.name, al.span);
                    let from = (walk.stack.iter().position(|&k| k == j))
                        .expect("a running alias is on the walk's stack");
                    for &k in &walk.stack[from..] {
                        walk.on_cycle[k] = true;
                    }
                }
                Visit::Done => {}
            }
        }
        walk.stack.pop();
        walk.state[i] = Visit::Done;
    }

    /// Merges each interface's parents into it, parents first.
    pub(super) fn inherit_interface_parents(&mut self, pending: &[PendingParents]) {
        let index: BTreeMap<TypeId, usize> = (pending.iter().enumerate())
            .map(|(i, p)| (p.tid, i))
            .collect();
        let mut walk = Walk::new(pending.len());
        for i in 0..pending.len() {
            self.inherit_interface(i, pending, &index, &mut walk);
        }
    }

    fn inherit_interface(
        &mut self,
        i: usize,
        pending: &[PendingParents],
        index: &BTreeMap<TypeId, usize>,
        walk: &mut Walk,
    ) {
        if walk.state[i] != Visit::New {
            return;
        }
        walk.state[i] = Visit::Running;
        let p = &pending[i];
        let mut parents = Vec::with_capacity(p.parents.len());
        for pte in &p.parents {
            self.cur_mod = p.mname.clone();
            self.cur_unit_idx = p.uidx;
            let ptid = self.resolve_type(pte);
            let up = self.types.underlying_repr(ptid);
            if let Some(&j) = index.get(&up) {
                match walk.state[j] {
                    Visit::New => self.inherit_interface(j, pending, index, walk),
                    Visit::Running => {
                        let q = &pending[j];
                        self.recursive_definition(&q.mname, q.uidx, &q.name, q.span);
                        continue;
                    }
                    Visit::Done => {}
                }
            }
            parents.push(up);
        }
        self.merge_interface_parents(p.tid, &parents);
        walk.state[i] = Visit::Done;
    }

    /// Adds the parents, their ancestors, and the methods the interface
    /// does not declare itself to interface `tid`.
    fn merge_interface_parents(&mut self, tid: TypeId, parents: &[TypeId]) {
        let mut parent_ids = Vec::new();
        let mut parent_methods = Vec::new();
        for &up in parents {
            parent_ids.push(up);
            if let Some(pl) = self.types.interface_layout(up) {
                for &anc in &pl.parents {
                    if !parent_ids.contains(&anc) {
                        parent_ids.push(anc);
                    }
                }
                for pm in &pl.methods {
                    parent_methods.push((up, pm.clone()));
                }
            }
        }
        let Some(il) = self.types.interface_layout(tid).cloned() else {
            return;
        };
        let mut combined_parents = il.parents;
        for pid in parent_ids {
            if !combined_parents.contains(&pid) {
                combined_parents.push(pid);
            }
        }
        let mut combined = il.methods;
        for (ptid, pm) in parent_methods {
            if combined.iter().any(|m| m.name == pm.name) {
                continue;
            }
            if let Some(pinfo) = self
                .iface_method_params
                .get(&(ptid, pm.name.clone()))
                .cloned()
            {
                self.iface_method_params
                    .insert((tid, pm.name.clone()), pinfo);
            }
            combined.push(pm);
        }
        self.types.finish_interface(
            tid,
            InterfaceLayout {
                name: il.name,
                parents: combined_parents,
                methods: combined,
            },
        );
    }

    fn recursive_definition(&mut self, mname: &str, uidx: usize, name: &str, span: Span) {
        self.cur_mod = String::from(mname);
        self.cur_unit_idx = uidx;
        self.err(span, format!("Recursive definition of '{name}'."));
    }
}

/// The aliases of `rem` that alias `al` of module `mname` names, by an
/// unqualified name in its own module or by a qualified name.
fn alias_deps(rem: &[(String, usize, AliasDecl)], mname: &str, al: &AliasDecl) -> Vec<usize> {
    let mut out = Vec::new();
    let mut add = |path: &[String]| {
        let Some((name, prefix)) = path.split_last() else {
            return;
        };
        let prefix = prefix.join("::");
        let suffix = format!("::{prefix}");
        out.extend((rem.iter().enumerate()).filter_map(|(j, (m, _, a))| {
            let in_module = if prefix.is_empty() {
                m == mname
            } else {
                *m == prefix || m.ends_with(&suffix)
            };
            (a.name == *name && in_module).then_some(j)
        }));
    };
    match &al.target {
        AliasTarget::Path { path, .. } => add(path),
        AliasTarget::Type(te) => te.for_each_named(&mut add),
        AliasTarget::CondType {
            then_ty, else_ty, ..
        } => {
            then_ty.for_each_named(&mut add);
            else_ty.for_each_named(&mut add);
        }
        _ => {}
    }
    out
}
