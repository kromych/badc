//! Aliases and interface parents can form cycles. Revisiting a declaration
//! during resolution reports `Recursive definition of '<name>'.` there,
//! as in c3c.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::Analyzer;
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

impl Analyzer {
    /// Bind each qualified path where it is declared. Lookup and cycle
    /// detection use the same module even when several imports share a suffix.
    pub(super) fn bind_path_aliases(&mut self, decls: &[(String, usize, AliasDecl)]) {
        let index: BTreeMap<_, _> = decls
            .iter()
            .enumerate()
            .map(|(i, (module, _, alias))| ((module.as_str(), alias.name.as_str()), i))
            .collect();
        let mut edges = vec![None; decls.len()];
        for (i, (module, unit, alias)) in decls.iter().enumerate() {
            let AliasTarget::Path { path, .. } = &alias.target else {
                unreachable!("expected a path alias");
            };
            let Some((leaf, prefix)) = path.split_last() else {
                continue;
            };
            if prefix.is_empty() {
                edges[i] = index.get(&(module.as_str(), leaf.as_str())).copied();
                continue;
            }
            let prefix = prefix.join("::");
            let owner = self.in_decl_context(module, *unit, None, |this| {
                this.path_alias_owner(&prefix, leaf)
            });
            let Some(owner) = owner else { continue };
            edges[i] = index.get(&(owner.as_str(), leaf.as_str())).copied();
            let mut bind = |key: &str| {
                if let Some((stored, _)) = self
                    .modules
                    .get_mut(key)
                    .and_then(|m| m.fn_aliases.get_mut(&alias.name))
                    && stored == path
                {
                    *stored = owner
                        .split("::")
                        .map(String::from)
                        .chain(core::iter::once(leaf.clone()))
                        .collect();
                }
            };
            bind(module);
            if super::has_attr(&alias.attrs, "builtin") {
                bind("__prelude__");
            }
        }
        let mut visits = vec![Visit::New; decls.len()];
        for root in 0..decls.len() {
            let mut next = Some(root);
            while let Some(i) = next {
                match visits[i] {
                    Visit::Done => break,
                    Visit::Running => {
                        let (module, unit, alias) = &decls[i];
                        self.recursive_definition(module, *unit, &alias.name, alias.span);
                        break;
                    }
                    Visit::New => visits[i] = Visit::Running,
                }
                next = edges[i];
            }
            next = Some(root);
            while let Some(i) = next {
                if visits[i] == Visit::Done {
                    break;
                }
                visits[i] = Visit::Done;
                next = edges[i];
            }
        }
    }

    /// Merges each interface's parents into it, parents first.
    pub(super) fn inherit_interface_parents(&mut self, pending: &[PendingParents]) {
        let index: BTreeMap<TypeId, usize> = (pending.iter().enumerate())
            .map(|(i, p)| (p.tid, i))
            .collect();
        let mut walk = vec![Visit::New; pending.len()];
        for i in 0..pending.len() {
            self.inherit_interface(i, pending, &index, &mut walk);
        }
    }

    fn inherit_interface(
        &mut self,
        i: usize,
        pending: &[PendingParents],
        index: &BTreeMap<TypeId, usize>,
        walk: &mut [Visit],
    ) {
        if walk[i] != Visit::New {
            return;
        }
        walk[i] = Visit::Running;
        let p = &pending[i];
        let mut parents = Vec::with_capacity(p.parents.len());
        for pte in &p.parents {
            self.cur_mod = p.mname.clone();
            self.cur_unit_idx = p.uidx;
            let ptid = self.resolve_type(pte);
            let up = self.types.underlying_repr(ptid);
            if let Some(&j) = index.get(&up) {
                match walk[j] {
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
        walk[i] = Visit::Done;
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
