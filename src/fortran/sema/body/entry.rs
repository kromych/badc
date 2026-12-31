//! The master and the thunks of a subprogram with ENTRY statements (F2018 15.6.2.6).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::fortran::ast::*;
use crate::fortran::diag::{FortranError, Phase};
use crate::fortran::hir::*;
use crate::fortran::kinds::Kinds;
use crate::fortran::parser::entry::SELECTOR;
use crate::fortran::span::Span;
use crate::fortran::types::*;

use super::{ProcAnalyzer, implicit_type_of};

/// The label of the statement where the procedure with selector `k` starts; user
/// labels have at most five digits.
const ENTRY_LABEL_BASE: u32 = 100_000;

/// The result variables of a master, and whether they share the subprogram's result.
pub(super) struct EntryResults {
    pub(super) local: LocalId,
    pub(super) ty: FType,
}

impl ProcAnalyzer<'_, '_, '_> {
    /// The name diagnostics show for the procedure: a master's is its subprogram's.
    pub(super) fn shown_name(&self) -> &str {
        self.master_names()
            .map_or(&self.proc_name, |(names, _)| &names[0])
    }

    fn master_names(&self) -> Option<(&[String], &[String])> {
        match &self.entry {
            Some(EntryRole::Master { names, results }) => Some((names, results)),
            _ => None,
        }
    }

    /// A master's dummies other than the selector may be absent: each procedure passes
    /// only its own.
    pub(super) fn mark_entry_dummies_optional(
        &self,
        dummies: &[DummyParam],
        params: &mut [HirParam],
    ) {
        if self.master_names().is_none() {
            return;
        }
        for (d, p) in dummies.iter().zip(params) {
            if matches!(d, DummyParam::Name(n) if n != SELECTOR) {
                p.is_optional = true;
            }
        }
    }

    /// Bind the other result variables of a master to its result `main` (15.6.2.6p3):
    /// with the same characteristics they name it; otherwise each is a scalar of a type
    /// the clause lists, storage associated with the others through an 8-byte result.
    pub(super) fn bind_entry_results(
        &mut self,
        main: LocalId,
        declared: &BTreeMap<String, FType>,
        attrs: (&BTreeSet<String>, &BTreeSet<String>),
        decl_spans: &BTreeMap<String, Span>,
        span: Span,
    ) -> Option<EntryResults> {
        let (_, results) = self.master_names()?;
        // The thunk of a result that has no type reports it at its ENTRY statement.
        let results: Vec<String> = (results.iter().skip(1))
            .filter(|r| !self.local_map.contains_key(*r))
            .filter(|r| declared.contains_key(*r) || implicit_type_of(&self.implicit, r).is_some())
            .cloned()
            .collect();
        let main_loc = &self.locals[main.0 as usize];
        let shape = |ty: &FType, a: bool, p: bool| (ty.clone(), a, p);
        let main_shape = shape(&main_loc.ty, main_loc.is_allocatable, main_loc.is_pointer);
        let mut others = Vec::new();
        for r in &results {
            let ty = self.resolve_local_type(r, declared, attrs.0, attrs.1, span);
            others.push((
                r.clone(),
                shape(&ty, attrs.0.contains(r), attrs.1.contains(r)),
            ));
        }
        if others.iter().all(|(_, s)| *s == main_shape) {
            for (r, _) in others {
                self.local_map.insert(r.clone(), main);
                self.var_types.insert(r, main_shape.0.clone());
            }
            return None;
        }
        let kinds = self.ctx.opts.kinds;
        let mut members = alloc::vec![(String::new(), main_shape)];
        members.extend(others);
        let mut ids = alloc::vec![main];
        for (r, (ty, a, p)) in &members {
            if *a || *p || !associable(ty, kinds) {
                let shown = if r.is_empty() {
                    &self.locals[main.0 as usize].name
                } else {
                    r
                };
                self.ctx.errors.push(FortranError::new(
                    Phase::Sema,
                    decl_spans.get(shown).copied().unwrap_or(span),
                    format!(
                        "result `{shown}` differs from the other results of the subprogram, so it \
                         has to be a scalar default INTEGER, REAL, COMPLEX, or LOGICAL, or DOUBLE PRECISION"
                    ),
                ));
                return None;
            }
            if !r.is_empty() {
                let lid =
                    self.alloc_local(r.clone(), ty.clone(), LocalStorage::Stack, false, false);
                self.var_types.insert(r.clone(), ty.clone());
                ids.push(lid);
            }
        }
        let ty = FType::scalar(BaseType::INT8);
        let local = self.alloc_local(
            String::from("__entry_res"),
            ty.clone(),
            LocalStorage::Stack,
            false,
            false,
        );
        ids.push(local);
        self.shared_lids.extend(&ids);
        self.equiv_groups.push(HirEquivGroup {
            size: 8,
            align: 8,
            members: ids.into_iter().map(|id| (id, 0)).collect(),
        });
        self.result_local = Some(local);
        Some(EntryResults { local, ty })
    }

    /// The label an ENTRY statement of a master takes.
    pub(super) fn entry_label(&self, name: &str) -> Option<u32> {
        let (names, _) = self.master_names()?;
        let k = names.iter().position(|n| n == name)?;
        Some(ENTRY_LABEL_BASE + k as u32)
    }

    /// A master starts by going to the statement of the procedure its selector names;
    /// the subprogram's own, selector 0, follows.
    pub(super) fn entry_dispatch(&self) -> Option<HirStmt> {
        let (names, _) = self.master_names()?;
        let sel = *self.local_map.get(SELECTOR)?;
        let ty = self.locals[sel.0 as usize].ty.clone();
        Some(HirStmt {
            label: None,
            kind: HirStmtKind::ComputedGoto {
                labels: (1..names.len() as u32)
                    .map(|k| ENTRY_LABEL_BASE + k)
                    .collect(),
                expr: HirExpr::new(ty, HirExprKind::Local(sel), Span::DUMMY),
            },
            span: Span::DUMMY,
        })
    }

    /// The role of the procedure being analyzed in HIR, with a thunk's master resolved.
    pub(super) fn hir_entry(&mut self, span: Span) -> Option<HirEntry> {
        match self.entry.as_ref()? {
            EntryRole::Master { .. } => Some(HirEntry::Master),
            EntryRole::Thunk { master, selector } => {
                let pid = (self.visible_procs.get(master))
                    .or_else(|| self.ctx.defined_ext_procs.get(master))
                    .and_then(|s| s.proc_id);
                if pid.is_none() {
                    let msg = format!(
                        "the procedure that holds ENTRY `{}` is not visible",
                        self.proc_name
                    );
                    self.ctx
                        .errors
                        .push(FortranError::new(Phase::Sema, span, msg));
                }
                Some(HirEntry::Thunk {
                    master: pid?,
                    selector: *selector,
                })
            }
        }
    }
}

/// The types 15.6.2.6p3 lets results with other characteristics have, up to 8 bytes.
fn associable(ty: &FType, kinds: Kinds) -> bool {
    if ty.array.is_some() {
        return false;
    }
    let (k, size) = match ty.base {
        BaseType::Integer(k) | BaseType::Logical(k) => (k == kinds.int, k),
        BaseType::Real(k) => (k == kinds.real || k == Kinds::DOUBLE, k),
        BaseType::Complex(k) => (k == kinds.real, 2 * k),
        _ => return false,
    };
    k && size <= 8
}
