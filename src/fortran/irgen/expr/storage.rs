//! Whether two designators can name the same storage.

use alloc::vec::Vec;

use crate::fortran::ast::BinaryOp;
use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::stmt::FuncIrGen;

/// How the elements that two designators name meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Overlap {
    None,
    /// Each element of one is the corresponding element of the other.
    Same,
    Unknown,
}

/// A designator as the storage that it names.
struct Place<'e> {
    variable: Variable,
    /// The selections from the variable inward.
    steps: Vec<Step<'e>>,
    /// The number of steps to the last pointer; what it points to may be a part of any target.
    pointer: Option<usize>,
    /// Other names reach the storage.
    is_shared: bool,
    /// The COMMON block of the variable with the bytes that it has there.
    block: Option<(CommonId, u64, u64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Variable {
    Local(ProcId, LocalId),
    Global(GlobalId),
    Constant,
}

enum Step<'e> {
    Field(usize),
    Index(&'e [HirExpr]),
    Section(&'e [HirSubscript]),
    Substring(Option<&'e HirExpr>, Option<&'e HirExpr>),
}

impl<'e> Step<'e> {
    /// The scalar subscript of dimension `dim`.
    fn scalar(&self, dim: usize) -> Option<&'e HirExpr> {
        match self {
            Step::Index(indices) => indices.get(dim),
            Step::Section(subscripts) => match subscripts.get(dim)? {
                HirSubscript::Scalar(e) => Some(e),
                _ => None,
            },
            _ => None,
        }
    }

    fn rank(&self) -> usize {
        match self {
            Step::Index(indices) => indices.len(),
            Step::Section(subscripts) => subscripts.len(),
            _ => 0,
        }
    }

    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Step::Field(a), Step::Field(b)) => a == b,
            (Step::Index(a), Step::Index(b)) => {
                a.len() == b.len() && a.iter().zip(*b).all(|(a, b)| is_same_value(a, b))
            }
            (Step::Section(a), Step::Section(b)) => {
                a.len() == b.len() && a.iter().zip(*b).all(|(a, b)| is_same_subscript(a, b))
            }
            (Step::Substring(a, b), Step::Substring(c, d)) => {
                is_same_option(*a, *c) && is_same_option(*b, *d)
            }
            _ => false,
        }
    }

    /// No element is a part of both selections from one array.
    fn has_other_elements(&self, other: &Self) -> bool {
        (0..self.rank().min(other.rank())).any(|dim| {
            let (Some(a), Some(b)) = (self.scalar(dim), other.scalar(dim)) else {
                return false;
            };
            let ((a, at), (b, bt)) = (split_offset(a), split_offset(b));
            at != bt && is_same_option(a, b)
        })
    }
}

/// No storage is a part of what `a` and `b` select from one object.
fn are_disjoint(mut a: &[Step<'_>], mut b: &[Step<'_>]) -> bool {
    while let ([step, rest @ ..], [other, other_rest @ ..]) = (a, b) {
        match (step, other) {
            (Step::Field(f), Step::Field(g)) if f != g => return true,
            // The other one has the component of all elements.
            (Step::Field(_), Step::Index(_) | Step::Section(_)) => b = other_rest,
            (Step::Index(_) | Step::Section(_), Step::Field(_)) => a = rest,
            _ if step.has_other_elements(other) => return true,
            _ => (a, b) = (rest, other_rest),
        }
    }
    false
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    /// How the elements that `a` and `b` name meet; `None` if one is not a designator.
    pub(super) fn overlap(&self, a: &HirExpr, b: &HirExpr) -> Option<Overlap> {
        let (a, b) = (self.place(a)?, self.place(b)?);
        if a.variable == Variable::Constant {
            return Some(Overlap::None);
        }
        let (steps, other_steps) = (&a.steps, &b.steps);
        let is_same = |(a, b): (&Step<'_>, &Step<'_>)| a.is_same(b);
        let start = a.pointer.unwrap_or(0);
        let meets = if a.variable == b.variable
            && a.pointer == b.pointer
            && steps.iter().zip(other_steps).take(start).all(is_same)
        {
            if steps.len() == other_steps.len() && steps.iter().zip(other_steps).all(is_same) {
                return Some(Overlap::Same);
            }
            !are_disjoint(&steps[start..], &other_steps[start..])
        } else if a.pointer.is_some() || b.pointer.is_some() {
            a.is_shared && b.is_shared
        } else if self.is_one_symbol(a.variable, b.variable) {
            true
        } else {
            let is_one_block = match (a.block, b.block) {
                (Some((a, at, size)), Some((b, bt, other_size))) => {
                    a == b && at < bt + other_size && bt < at + size
                }
                _ => false,
            };
            a.is_shared && b.is_shared || is_one_block
        };
        Some(if meets {
            Overlap::Unknown
        } else {
            Overlap::None
        })
    }

    /// A variable of a module has a `HirGlobal` for each module file that exports it.
    fn is_one_symbol(&self, a: Variable, b: Variable) -> bool {
        let (Variable::Global(a), Variable::Global(b)) = (a, b) else {
            return false;
        };
        let globals = &self.m.hir.globals;
        globals[a.0 as usize].link_name == globals[b.0 as usize].link_name
    }

    /// A procedure that is called can read the storage of `e` by another name.
    pub(super) fn is_visible_to_procedures(&self, e: &HirExpr) -> bool {
        let Some(place) = self.place(e) else {
            return true;
        };
        let Variable::Local(proc, local) = place.variable else {
            return true;
        };
        place.is_shared
            || place.block.is_some()
            || proc != self.proc.id
            || (self.m.hir.procs.iter())
                .any(|p| p.host_proc == Some(proc) && p.host_captures.contains(&local))
    }

    /// The storage that the designator `e` names.
    fn place<'e>(&self, e: &'e HirExpr) -> Option<Place<'e>> {
        match &e.kind {
            HirExprKind::Const(_) => Some(Place {
                variable: Variable::Constant,
                steps: Vec::new(),
                pointer: None,
                is_shared: false,
                block: None,
            }),
            HirExprKind::Local(local) => Some(self.local_place(*local)),
            HirExprKind::Global(global) => Some(self.global_place(*global)),
            HirExprKind::Field {
                base,
                derived_id,
                field_idx,
            } => {
                let mut place = self.place(base)?;
                place.steps.push(Step::Field(*field_idx));
                if self.m.hir.types.get_derived(*derived_id).fields[*field_idx].is_pointer {
                    place.pointer = Some(place.steps.len());
                    place.is_shared = true;
                }
                Some(place)
            }
            HirExprKind::ArrayIndex { base, indices } => {
                let mut place = self.place(base)?;
                place.steps.push(Step::Index(indices));
                Some(place)
            }
            HirExprKind::ArraySection { base, subscripts } => {
                let mut place = self.place(base)?;
                if !subscripts.iter().all(is_whole_dimension) {
                    place.steps.push(Step::Section(subscripts));
                }
                Some(place)
            }
            HirExprKind::Substring { base, start, end } => {
                let mut place = self.place(base)?;
                let step = Step::Substring(start.as_deref(), end.as_deref());
                place.steps.push(step);
                Some(place)
            }
            _ => None,
        }
    }

    fn local_place<'e>(&self, local: LocalId) -> Place<'e> {
        let (mut proc, mut id) = (self.proc, local);
        let mut is_shared = false;
        loop {
            let local = &proc.locals[id.0 as usize];
            is_shared |= local.is_shared || local.is_pointer;
            let pointer = local.is_pointer.then_some(0);
            let place = |variable, block| Place {
                variable,
                steps: Vec::new(),
                pointer,
                is_shared,
                block,
            };
            match local.storage {
                LocalStorage::HostVar { host_capture_idx } => {
                    if let Some(host) = proc.host_proc {
                        id = proc.host_captures[host_capture_idx];
                        proc = &self.m.hir.procs[host.0 as usize];
                        continue;
                    }
                }
                LocalStorage::Global(global) => {
                    let mut place = self.global_place(global);
                    place.is_shared |= is_shared;
                    return place;
                }
                LocalStorage::Common { block, offset } => {
                    let size = self.m.hir.types.storage_size_of(&local.ty, false);
                    let block = Some((block, offset, size));
                    return place(Variable::Local(proc.id, id), block);
                }
                LocalStorage::Stack | LocalStorage::Param { .. } => {}
            }
            return place(Variable::Local(proc.id, id), None);
        }
    }

    fn global_place<'e>(&self, id: GlobalId) -> Place<'e> {
        let global = &self.m.hir.globals[id.0 as usize];
        let size = (self.m.hir.types).storage_size_of(&global.ty, false);
        Place {
            variable: Variable::Global(id),
            steps: Vec::new(),
            pointer: global.is_pointer.then_some(0),
            is_shared: global.is_shared || global.is_pointer,
            block: global.common_alias.map(|(block, at)| (block, at, size)),
        }
    }
}

fn is_whole_dimension(s: &HirSubscript) -> bool {
    let HirSubscript::Triplet { start, end, stride } = s else {
        return false;
    };
    start.is_none() && end.is_none() && stride.is_none()
}

fn is_same_subscript(a: &HirSubscript, b: &HirSubscript) -> bool {
    match (a, b) {
        (HirSubscript::Scalar(a), HirSubscript::Scalar(b)) => is_same_value(a, b),
        (
            HirSubscript::Triplet { start, end, stride },
            HirSubscript::Triplet {
                start: other_start,
                end: other_end,
                stride: other_stride,
            },
        ) => {
            is_same_option(start.as_deref(), other_start.as_deref())
                && is_same_option(end.as_deref(), other_end.as_deref())
                && is_same_option(stride.as_deref(), other_stride.as_deref())
        }
        _ => false,
    }
}

fn is_same_option(a: Option<&HirExpr>, b: Option<&HirExpr>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => is_same_value(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// The scalars `a` and `b` have one value, as far as their form tells. No function is called.
fn is_same_value(a: &HirExpr, b: &HirExpr) -> bool {
    a.ty == b.ty
        && match (&a.kind, &b.kind) {
            (HirExprKind::Const(a), HirExprKind::Const(b)) => a == b,
            (HirExprKind::Local(a), HirExprKind::Local(b)) => a == b,
            (HirExprKind::Global(a), HirExprKind::Global(b)) => a == b,
            (HirExprKind::Cast { expr: a, .. }, HirExprKind::Cast { expr: b, .. }) => {
                is_same_value(a, b)
            }
            (HirExprKind::Unary { op: o, expr: a }, HirExprKind::Unary { op: p, expr: b }) => {
                o == p && is_same_value(a, b)
            }
            (
                HirExprKind::Binary { op, lhs, rhs },
                HirExprKind::Binary {
                    op: other_op,
                    lhs: other_lhs,
                    rhs: other_rhs,
                },
            ) => op == other_op && is_same_value(lhs, other_lhs) && is_same_value(rhs, other_rhs),
            (
                HirExprKind::ArrayIndex { base, indices },
                HirExprKind::ArrayIndex {
                    base: other,
                    indices: other_indices,
                },
            ) => {
                is_same_value(base, other)
                    && indices.len() == other_indices.len()
                    && (indices.iter().zip(other_indices)).all(|(a, b)| is_same_value(a, b))
            }
            (
                HirExprKind::Field {
                    base, field_idx, ..
                },
                HirExprKind::Field {
                    base: other,
                    field_idx: other_idx,
                    ..
                },
            ) => field_idx == other_idx && is_same_value(base, other),
            _ => false,
        }
}

/// An integer as a value and the constant that is added to it.
fn split_offset(e: &HirExpr) -> (Option<&HirExpr>, i64) {
    match &e.kind {
        HirExprKind::Const(ConstVal::Int(n, _)) => (None, *n),
        HirExprKind::Cast { expr, .. } if matches!(expr.ty.base, BaseType::Integer(_)) => {
            split_offset(expr)
        }
        HirExprKind::Binary { op, lhs, rhs } if matches!(op, BinaryOp::Add | BinaryOp::Sub) => {
            let ((l, lt), (r, rt)) = (split_offset(lhs), split_offset(rhs));
            match (op, l, r) {
                (BinaryOp::Add, l, None) => (l, lt.wrapping_add(rt)),
                (BinaryOp::Add, None, r) => (r, lt.wrapping_add(rt)),
                (BinaryOp::Sub, l, None) => (l, lt.wrapping_sub(rt)),
                _ => (Some(e), 0),
            }
        }
        _ => (Some(e), 0),
    }
}
