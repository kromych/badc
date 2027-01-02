//! Elementwise array expressions. One loop nest computes such an expression for one element at a
//! time, from operands that are evaluated ahead of it.

use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, LoadKind, ValueId};

use crate::fortran::ast::BinaryOp;
use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::super::intrinsics::is_intrinsic_optional_pos;
use super::super::stmt::FuncIrGen;
use super::storage::Overlap;
use super::{RVal, is_null_intrinsic_expr};

/// The descriptor of a mask and the load of its elements.
pub(crate) type Mask = Option<(ValueId, LoadKind)>;

/// An array that a loop reads or fills.
#[derive(Clone, Copy)]
pub(crate) struct Elements {
    pub desc: ValueId,
    pub base: BaseType,
    /// The bytes of an element.
    pub size: ValueId,
}

enum Operand {
    Scalar(RVal),
    /// The variable of the assignment, element for element.
    Assigned,
    /// An index into `Operands::arrays`.
    Array(usize),
}

/// The evaluated operands of an elementwise expression, in the order in which it names them.
pub(crate) struct Operands {
    operands: Vec<(Operand, BaseType)>,
    arrays: Vec<Elements>,
    temporaries: Vec<(ValueId, ValueId, FType)>,
    scalars: Vec<RVal>,
    /// The size of an element follows from the operands.
    is_sized: bool,
    has_characters: bool,
    /// A store to the variable may change what the loop reads later.
    pub reads_assigned: bool,
}

impl Operands {
    /// An array with the shape of the expression, other than the variable that is assigned to.
    pub fn shape(&self) -> Option<ValueId> {
        self.arrays.first().map(|a| a.desc)
    }
}

#[derive(Default)]
struct OperandList<'e> {
    exprs: Vec<&'e HirExpr>,
    has_calls: bool,
    has_characters: bool,
}

/// The addresses of the current elements.
struct Cursor<'p> {
    assigned: ValueId,
    arrays: &'p [ValueId],
    next: usize,
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    /// The loop over the elements of `e`, of rank `rank`, computes `e` from parts that it has for
    /// one element; else `e` is an operand. With `is_sized`, the bytes of an element have to
    /// follow from the operands.
    pub(crate) fn is_elementwise(&self, e: &HirExpr, rank: usize, is_sized: bool) -> bool {
        if e.ty.is_scalar() || e.ty.rank() != rank {
            return false;
        }
        let has_varying_length = matches!(
            e.ty.base,
            BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
        );
        match &e.kind {
            HirExprKind::Cast { .. } | HirExprKind::Unary { .. } | HirExprKind::Binary { .. } => {
                true
            }
            HirExprKind::IntrinsicCall { kind, args, .. } => {
                !(is_sized && has_varying_length)
                    && is_elemental_intrinsic(*kind)
                    && args.iter().enumerate().all(|(i, arg)| {
                        arg.as_ref().is_none_or(|arg| {
                            (arg.ty.is_scalar() || arg.ty.rank() == rank)
                                && !(is_intrinsic_optional_pos(*kind, i)
                                    && self.expr_may_be_absent(arg))
                        })
                    })
            }
            HirExprKind::Call {
                is_elemental: true,
                args,
                ..
            } => !has_varying_length && args.iter().all(|arg| self.is_element_argument(arg, rank)),
            _ => false,
        }
    }

    /// An elemental function takes the argument as the value of one element.
    fn is_element_argument(&self, arg: &HirCallArg, rank: usize) -> bool {
        let HirCallArg::Expr {
            expr,
            is_value,
            may_write,
            force_copy,
            pass_as_descriptor,
            is_proc_arg,
            formal_is_opt_non_ap,
            ..
        } = arg
        else {
            return true;
        };
        let actual = match &expr.kind {
            HirExprKind::Cast { expr: inner, .. } if *formal_is_opt_non_ap && *is_value => inner,
            _ => expr,
        };
        let is_optional = matches!(
            &actual.kind,
            HirExprKind::Local(local) if self.is_optional_param_local(*local)
        );
        !(*may_write || *force_copy || *pass_as_descriptor || *is_proc_arg || is_optional)
            && !self.is_allocatable_or_pointer_expr(actual)
            && !is_null_intrinsic_expr(actual)
            && (expr.ty.is_scalar() || expr.ty.rank() == rank)
    }

    fn list_operands<'e>(
        &self,
        e: &'e HirExpr,
        rank: usize,
        is_sized: bool,
        list: &mut OperandList<'e>,
    ) {
        list.has_characters |= e.ty.base.is_character();
        if !self.is_elementwise(e, rank, is_sized) {
            list.exprs.push(e);
            return;
        }
        let mut add = |e: &'e HirExpr| self.list_operands(e, rank, is_sized, list);
        match &e.kind {
            HirExprKind::Cast { expr, .. } | HirExprKind::Unary { expr, .. } => add(expr),
            HirExprKind::Binary { lhs, rhs, .. } => {
                add(lhs);
                add(rhs);
            }
            HirExprKind::IntrinsicCall { args, .. } => args.iter().flatten().for_each(add),
            HirExprKind::Call { args, .. } => {
                for arg in args {
                    if let HirCallArg::Expr { expr, .. } = arg {
                        add(expr);
                    }
                }
                list.has_calls = true;
            }
            _ => unreachable!("an operand"),
        }
    }

    /// Evaluates the operands of the array expression `e`, whose value goes to the variable
    /// `assigned` if there is one.
    pub(crate) fn eval_operands(
        &mut self,
        e: &HirExpr,
        mask: Mask,
        assigned: Option<&HirExpr>,
        is_sized: bool,
    ) -> Operands {
        let mut list = OperandList::default();
        self.list_operands(e, e.ty.rank(), is_sized, &mut list);
        let mut ops = Operands {
            operands: Vec::with_capacity(list.exprs.len()),
            arrays: Vec::new(),
            temporaries: Vec::new(),
            scalars: Vec::new(),
            is_sized,
            has_characters: list.has_characters,
            reads_assigned: list.has_calls
                && assigned.is_some_and(|a| self.is_visible_to_procedures(a)),
        };
        let mut variables: Vec<(&HirExpr, usize)> = Vec::new();
        for e in list.exprs {
            let base = e.ty.base;
            let has_value = !matches!(base, BaseType::Character(_) | BaseType::Derived(_));
            let overlap = assigned.map(|a| self.overlap(a, e).unwrap_or(Overlap::Unknown));
            let operand = if e.ty.is_scalar() {
                let value = self.eval_expr(e);
                ops.reads_assigned |=
                    !has_value && overlap.is_some_and(|overlap| overlap != Overlap::None);
                Operand::Scalar(match value {
                    RVal::Aggregate {
                        ptr, derived_id, ..
                    } => {
                        ops.scalars.push(value);
                        RVal::Aggregate {
                            ptr,
                            derived_id,
                            owned: false,
                        }
                    }
                    value => value,
                })
            } else if overlap == Some(Overlap::Same) && has_value {
                Operand::Assigned
            } else if let Some(&(_, index)) =
                (variables.iter()).find(|(other, _)| self.overlap(other, e) == Some(Overlap::Same))
            {
                Operand::Array(index)
            } else if let RVal::Array {
                desc_ptr: desc,
                owned_buf,
            } = self.eval_where_expr(e, mask)
            {
                let size = self.load_desc_elem_size(desc);
                if let Some(buffer) = owned_buf {
                    ops.temporaries.push((desc, buffer, e.ty.clone()));
                } else {
                    ops.reads_assigned |= overlap.is_some_and(|overlap| overlap != Overlap::None);
                    variables.push((e, ops.arrays.len()));
                }
                ops.arrays.push(Elements { desc, base, size });
                Operand::Array(ops.arrays.len() - 1)
            } else {
                Operand::Scalar(RVal::Scalar(self.b.imm(0)))
            };
            ops.operands.push((operand, base));
        }
        ops
    }

    pub(crate) fn free_operands(&mut self, ops: Operands) {
        for (desc, buffer, ty) in ops.temporaries {
            self.emit_free_array_temp(desc, buffer, &ty);
        }
        for value in ops.scalars {
            self.emit_cleanup_scalar_rval(&value);
        }
    }

    /// Computes the elements of `e` from `ops` and stores them in `to`, those that `mask` selects.
    /// `assigned` is the variable of the assignment if it is not `to`.
    pub(crate) fn fill_elements(
        &mut self,
        to: Elements,
        e: &HirExpr,
        ops: &Operands,
        assigned: Option<ValueId>,
        mask: Mask,
    ) {
        let rank = e.ty.rank();
        let mut arrays = alloc::vec![to.desc];
        arrays.extend(assigned);
        let first = arrays.len();
        arrays.extend(ops.arrays.iter().map(|a| a.desc));
        let end = arrays.len();
        arrays.extend(mask.map(|(desc, _)| desc));
        self.emit_array_zip(&arrays, rank, |this, ptrs| {
            let selected = mask.map(|(_, kind)| this.b.load(ptrs[end], kind));
            this.emit_if_present(selected, |this| {
                let stack = ops.has_characters.then(|| this.save_alloca_stack());
                let mut cursor = Cursor {
                    assigned: ptrs[first - 1],
                    arrays: &ptrs[first..end],
                    next: 0,
                };
                let value = this.eval_element(e, rank, ops, &mut cursor);
                let value = this.coerce_rval_base(value, e.ty.base, to.base);
                this.store_rval_to_ptr(ptrs[0], &value, to.base, Some(to.size));
                this.emit_cleanup_scalar_rval(&value);
                if let Some(stack) = stack {
                    this.restore_alloca_stack(stack);
                }
            });
        });
    }

    fn eval_element(
        &mut self,
        e: &HirExpr,
        rank: usize,
        ops: &Operands,
        cursor: &mut Cursor<'_>,
    ) -> RVal {
        if !self.is_elementwise(e, rank, ops.is_sized) {
            let (operand, base) = &ops.operands[cursor.next];
            cursor.next += 1;
            return match operand {
                Operand::Scalar(value) => value.clone(),
                Operand::Assigned => self.load_rval_from_ptr(cursor.assigned, *base, None),
                Operand::Array(i) => {
                    let size = Some(ops.arrays[*i].size);
                    self.load_rval_from_ptr(cursor.arrays[*i], *base, size)
                }
            };
        }
        match &e.kind {
            HirExprKind::Cast { expr, target_base } => {
                let value = self.eval_element(expr, rank, ops, cursor);
                self.coerce_rval_base(value, expr.ty.base, *target_base)
            }
            HirExprKind::Unary { op, expr } => {
                let value = self.eval_element(expr, rank, ops, cursor);
                self.eval_scalar_unary(op, value, expr.ty.base)
            }
            HirExprKind::Binary { op, lhs, rhs } => {
                let left = self.eval_element(lhs, rank, ops, cursor);
                let right = self.eval_element(rhs, rank, ops, cursor);
                self.apply_scalar_binary(op, left, lhs.ty.base, right, rhs.ty.base, e.ty.base)
            }
            HirExprKind::IntrinsicCall { kind, args } => {
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    let value = (arg.as_ref())
                        .map(|arg| (self.eval_element(arg, rank, ops, cursor), arg.ty.base));
                    values.push(value);
                }
                self.apply_scalar_intrinsic(*kind, &values, e.ty.base)
            }
            HirExprKind::Call {
                callee,
                args,
                ret_is_pointer,
                ..
            } => {
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    let value = match arg {
                        HirCallArg::Absent { .. } => None,
                        HirCallArg::Expr { expr, .. } => {
                            Some(self.eval_element(expr, rank, ops, cursor))
                        }
                    };
                    values.push((value, arg));
                }
                let result =
                    self.emit_scalar_rval_call(callee, &values, e.ty.base, *ret_is_pointer);
                for value in values.iter().filter_map(|(value, _)| value.as_ref()) {
                    self.emit_cleanup_scalar_rval(value);
                }
                result
            }
            _ => unreachable!("an operand"),
        }
    }

    /// The bytes of an element of `e`. Its operands start with number `next`.
    fn element_size(
        &mut self,
        e: &HirExpr,
        rank: usize,
        ops: &Operands,
        next: &mut usize,
    ) -> ValueId {
        if !self.is_elementwise(e, rank, ops.is_sized) {
            let operand = &ops.operands[*next].0;
            *next += 1;
            return match operand {
                Operand::Array(i) => ops.arrays[*i].size,
                Operand::Scalar(RVal::Char { len, .. }) => self.clamp_min_i64(*len, 0),
                _ => self.b.imm(self.elem_size_bytes(e.ty.base)),
            };
        }
        let varies = matches!(
            e.ty.base,
            BaseType::Character(CharLen::Dynamic | CharLen::Assumed | CharLen::Deferred)
        );
        match &e.kind {
            HirExprKind::Binary {
                op: BinaryOp::Concat,
                lhs,
                rhs,
            } if varies => {
                let left = self.element_size(lhs, rank, ops, next);
                let right = self.element_size(rhs, rank, ops, next);
                self.b.binop(BinOp::Add, left, right)
            }
            HirExprKind::Cast { expr, .. } | HirExprKind::Unary { expr, .. } if varies => {
                self.element_size(expr, rank, ops, next)
            }
            _ => {
                let mut list = OperandList::default();
                self.list_operands(e, rank, ops.is_sized, &mut list);
                *next += list.exprs.len();
                self.b.imm(self.elem_size_bytes(e.ty.base))
            }
        }
    }

    /// The bytes of an element of `e`, whose operands are `ops` with `is_sized`.
    pub(crate) fn expression_size(&mut self, e: &HirExpr, ops: &Operands) -> ValueId {
        self.element_size(e, e.ty.rank(), ops, &mut 0)
    }

    /// The elementwise expression `e` as a temporary array.
    pub(crate) fn eval_elementwise(&mut self, e: &HirExpr, mask: Mask) -> RVal {
        let ops = self.eval_operands(e, mask, None, true);
        let Some(shape) = mask.map(|(desc, _)| desc).or(ops.shape()) else {
            return RVal::Scalar(self.b.imm(0));
        };
        let size = self.expression_size(e, &ops);
        let has_allocatable = self.m.hir.types.type_has_allocatable(&e.ty);
        let (desc, buffer) =
            self.alloc_temp_array_like_esz(shape, e.ty.rank(), size, has_allocatable);
        let base = e.ty.base;
        self.fill_elements(Elements { desc, base, size }, e, &ops, None, mask);
        self.free_operands(ops);
        RVal::Array {
            desc_ptr: desc,
            owned_buf: Some(buffer),
        }
    }

    /// Computes the array `e` in `to`, whose storage no operand of `e` has.
    pub(crate) fn eval_elements_into(&mut self, to: Elements, e: &HirExpr, mask: Mask) {
        let ops = self.eval_operands(e, mask, None, false);
        self.fill_elements(to, e, &ops, None, mask);
        self.free_operands(ops);
    }

    /// Assigns the array `rhs` to the elements of the variable `lhs` that `mask` selects, as if
    /// `rhs` were evaluated before the first store (F2018 10.2.1.3).
    pub(crate) fn assign_elements(&mut self, lhs: &HirExpr, rhs: &HirExpr, mask: Mask) {
        let ops = self.eval_operands(rhs, mask, Some(lhs), false);
        let RVal::Array {
            desc_ptr: desc,
            owned_buf,
        } = self.eval_expr(lhs)
        else {
            return;
        };
        let base = lhs.ty.base;
        let size = self.load_desc_elem_size(desc);
        let to = Elements { desc, base, size };
        if ops.reads_assigned {
            let has_allocatable = self.m.hir.types.type_has_allocatable(&lhs.ty);
            let rank = lhs.ty.rank();
            let (copy, buffer) = self.alloc_temp_array_like_esz(desc, rank, size, has_allocatable);
            let temporary = Elements { desc: copy, ..to };
            self.fill_elements(temporary, rhs, &ops, Some(desc), mask);
            self.copy_elements(to, temporary, rank, mask);
            self.emit_free_array_temp(copy, buffer, &lhs.ty);
        } else {
            self.fill_elements(to, rhs, &ops, None, mask);
        }
        self.free_operands(ops);
        if let Some(buffer) = owned_buf {
            self.emit_free_array_temp(desc, buffer, &lhs.ty);
        }
    }

    fn copy_elements(&mut self, to: Elements, from: Elements, rank: usize, mask: Mask) {
        let mut arrays = alloc::vec![to.desc, from.desc];
        arrays.extend(mask.map(|(desc, _)| desc));
        self.emit_array_zip(&arrays, rank, |this, ptrs| {
            let selected = mask.map(|(_, kind)| this.b.load(ptrs[2], kind));
            this.emit_if_present(selected, |this| {
                let value = this.load_rval_from_ptr(ptrs[1], from.base, Some(from.size));
                this.store_rval_to_ptr(ptrs[0], &value, to.base, Some(to.size));
            });
        });
    }
}

/// An intrinsic with an array result that has one element of it for one of each argument.
pub(crate) fn is_elemental_intrinsic(kind: IntrinsicFnKind) -> bool {
    use IntrinsicFnKind::*;
    !matches!(
        kind,
        Sum | Product
            | Maxval
            | Minval
            | Maxloc
            | Minloc
            | All
            | Any
            | Count
            | DotProduct
            | Matmul
            | Transpose
            | Pack
            | Unpack
            | Spread
            | Reshape
            | Cshift
            | Eoshift
            | Transfer
            | Size
            | Shape
            | Lbound
            | Ubound
            | Allocated
            | Associated
            | Present
            | Len
            | Trim
            | Repeat
            | Null
            | CLoc
            | CAssociated
            | CommandArgumentCount
            | Etime
    )
}
