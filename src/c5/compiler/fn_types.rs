//! The function type of an expression, beside its `i64` tag, which records
//! only the return type: what a call through the expression converts its
//! arguments to (C99 6.5.2.2p7), whatever form the callee takes.

use alloc::boxed::Box;

use super::super::ast::{Expr, ExprId, UnOp};
use super::super::token::Token;
use super::Compiler;
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::BinOp;
use crate::badc_codegen::symbol::{FnParams, FnType};
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{
    is_bool_ty, is_integer_scalar_ty, is_pointer_ty, is_struct_ty, is_void_ty, ptr_depth_of,
    strip_unsigned, struct_id_of, struct_ptr_depth,
};

impl Compiler {
    /// `tag` of a value leading to `f` at `depth`, each return type along the
    /// chain unqualified: a function returns the unqualified version of its
    /// declared type (C17 6.7.6.3p5), in every language mode.
    fn unqualified_returns(&self, tag: i64, f: &FnType, depth: i64) -> i64 {
        let mut level = ptr_depth_of(tag) - depth.max(1);
        let mut tag = self.quals.unqualified_at_level(tag, level);
        let mut next = f.ret.as_ref();
        while let Some((r, d)) = next {
            level -= d;
            tag = self.quals.unqualified_at_level(tag, level);
            next = r.ret.as_ref();
        }
        tag
    }
}
/// True when the default argument promotions (C99 6.5.2.2p6) leave `ty`
/// unchanged: integer types of rank below `int` promote to `int` and
/// `float` promotes to `double`, so only those four scalars are altered.
fn promotes_unchanged(ty: i64) -> bool {
    let ty = strip_unsigned(ty);
    ![Ty::Char, Ty::Short, Ty::Bool, Ty::Float]
        .iter()
        .any(|&t| ty == t as i64)
}

impl Compiler {
    /// The function type symbol `idx` names, or a function pointer
    /// object's pointee has.
    pub(super) fn symbol_fn_type(&self, idx: usize) -> FnType {
        self.symbols[idx].fn_type.clone()
    }

    /// The function type object `idx` leads to and its depth, when it is a
    /// pointer to a function or to one; `None` for an array of them.
    pub(super) fn object_fn_type(&self, idx: usize) -> Option<(FnType, i64)> {
        let s = &self.symbols[idx];
        let depth = self
            .symbol_fn_depth(idx)
            .filter(|&d| d >= 1 && s.array_size == 0)?;
        Some((self.symbol_fn_type(idx), depth))
    }

    /// The function type expression `id` leads to as a conversion compares
    /// it: a designator's as the pointer it converts to (C99 6.3.2.1p4),
    /// and none when a libc binding supplies it, since its declaration
    /// approximates the platform's.
    pub(super) fn value_fn_type(&self, id: Option<ExprId>) -> Option<(FnType, i64)> {
        let id = id?;
        if self.fn_type_from_binding(id) {
            return None;
        }
        self.expr_fn(id).map(|(f, d)| (f, d.max(1)))
    }

    /// Whether the function type expression `id` leads to is a libc
    /// binding's, reached through `&`, `*`, a comma, a conditional arm or a
    /// call's result.
    pub(super) fn fn_type_from_binding(&self, id: ExprId) -> bool {
        match self.ast.expr(id) {
            Expr::Ident { class, .. } => *class == Token::Sys as i64,
            Expr::Unary {
                op: UnOp::AddrOf | UnOp::Deref,
                child,
                ..
            } => self.fn_type_from_binding(*child),
            Expr::Comma { rhs, .. } => self.fn_type_from_binding(*rhs),
            Expr::Ternary { then_e, else_e, .. } => {
                self.fn_type_from_binding(*then_e) || self.fn_type_from_binding(*else_e)
            }
            Expr::Call { callee, .. } => self.fn_type_from_binding(*callee),
            _ => false,
        }
    }

    /// C99 6.5.16.1p1: a pointer to a function converts as if by assignment
    /// only to a pointer to a compatible function type (6.7.5.3p15). `to`
    /// and `from` are a tag and the function type it leads to; a value
    /// with none recorded, one through `void *` or an integer, is not
    /// compared. `what` names the conversion and its two sides.
    pub(super) fn check_fn_pointer_conversion(
        &mut self,
        to: (i64, &Option<(FnType, i64)>),
        from: (i64, &Option<(FnType, i64)>),
        at: crate::badc_codegen::diag::Site,
        what: (&str, &str, &str),
    ) -> Result<(), C5Error> {
        let ((to_ty, Some((tf, td))), (from_ty, Some((ff, fd)))) = (to, from) else {
            return Ok(());
        };
        // TODO: a pointer to an array of function pointers is not compared;
        // `fn_type_text` does not spell its array levels.
        if self.ptr_array_id(to_ty).is_some() || self.ptr_array_id(from_ty).is_some() {
            return Ok(());
        }
        let to_q = self.unqualified_returns(to_ty, tf, *td);
        let from_q = self.unqualified_returns(from_ty, ff, *fd);
        // The levels from the return value outward are its own and the
        // pointers to the function, whose qualifiers the conversion below
        // judges; those within the return type must match (C17 6.7.6.3p15).
        let returned = |tag: i64, depth: i64| {
            let object = ptr_depth_of(tag);
            let inner = crate::badc_codegen::types::without_object_markers(tag);
            ((object - depth.max(1))..=object)
                .fold(inner, |t, l| self.quals.unqualified_at_level(t, l))
        };
        let tags = self.tags_compatible(returned(to_q, *td), returned(from_q, *fd));
        let compatible = tags && self.value_fn_types_compatible(Some((tf, *td)), Some((ff, *fd)));
        let discarded = self.discarded_qualifiers(to_q, from_q);
        if compatible && discarded.is_none() {
            return Ok(());
        }
        let (context, to_name, from_name) = what;
        let to_s = self.fn_type_text(to_ty, tf, *td);
        let from_s = self.fn_type_text(from_ty, ff, *fd);
        let sides = alloc::format!("({to_name}=`{to_s}`, {from_name}=`{from_s}`)");
        match discarded.filter(|_| compatible) {
            Some(m) => {
                self.warn_at(
                    m.code,
                    self.value_site(at),
                    alloc::format!("{} in {context} {sides}", m.reason),
                );
                Ok(())
            }
            None => {
                let text =
                    alloc::format!("incompatible function pointer types in {context} {sides}");
                self.report_at(Code::INCOMPATIBLE_POINTER_TYPES, self.value_site(at), text)
            }
        }
    }

    /// A conversion as if by assignment (C99 6.5.16.1p1) where a side is a
    /// function or a pointer to one, which the `i64` tags spell as the
    /// return type: two function types compare as such, and a pointer to
    /// a function and `void *` convert either way (C99 J.5.7) with no
    /// qualifier check. A declared target that leads to no function,
    /// `to_declared`, makes any other pointer to one incompatible; an
    /// expression target or a value with none recorded (a libc binding, a
    /// constant) is left to the tags. Returns whether the case was decided
    /// here.
    pub(super) fn check_function_conversion(
        &mut self,
        to: (i64, &Option<(FnType, i64)>),
        from: (i64, &Option<(FnType, i64)>),
        to_declared: bool,
        at: crate::badc_codegen::diag::Site,
        what: (&str, &str, &str),
    ) -> Result<bool, C5Error> {
        use crate::badc_codegen::types::is_void_ptr_ty;
        let (fn_side, other) = match (to.1, from.1) {
            (None, None) => return Ok(false),
            (Some(_), Some(_)) => {
                self.check_fn_pointer_conversion(to, from, at, what)?;
                return Ok(true);
            }
            (Some(_), None) => (to, from),
            (None, Some(_)) => (from, to),
        };
        let Some((_, depth)) = fn_side.1 else {
            return Ok(false);
        };
        let decides_mismatch = to.1.is_none() && to_declared;
        if !is_pointer_ty(other.0) || (!decides_mismatch && !is_void_ptr_ty(other.0)) {
            return Ok(false);
        }
        let (context, to_name, from_name) = what;
        let sides = alloc::format!(
            "({to_name}=`{}`, {from_name}=`{}`)",
            self.typed_text(to.0, to.1),
            self.typed_text(from.0, from.1)
        );
        if is_void_ptr_ty(other.0) {
            // A pointer to a function pointer is an object pointer, which
            // may lose a qualifier of what it points to.
            if *depth > 1
                && let Some(m) = self.discarded_qualifiers(to.0, from.0)
            {
                let text = alloc::format!("{} in {context} {sides}", m.reason);
                self.warn_at(m.code, self.value_site(at), text);
            }
            return Ok(true);
        }
        let text = alloc::format!("incompatible pointer types in {context} {sides}");
        self.report_at(Code::INCOMPATIBLE_POINTER_TYPES, self.value_site(at), text)?;
        Ok(true)
    }

    /// The function type a member leads to and its depth, each array
    /// dimension a level its value decays through.
    pub(super) fn field_fn_type(
        &self,
        field: &crate::badc_codegen::types::StructField,
    ) -> Option<(FnType, i64)> {
        if field.fn_ptr_indirection <= 0 && field.fn_type.params.types.is_empty() {
            return None;
        }
        let f = field.fn_type.clone();
        let dims = if field.array_size == 0 {
            0
        } else {
            field.array_dims.len().max(1) as i64
        };
        let levels = field.fn_ptr_indirection.max(1);
        let arrays = self.pointee_array_levels(field.ty, levels);
        Some((f, levels + dims + arrays))
    }

    /// The function type an element of array object `idx` leads to, and
    /// its depth.
    pub(super) fn elem_fn_type(&self, idx: usize) -> Option<(FnType, i64)> {
        let depth = self.symbols[idx].fn_ptr_indirection;
        (depth > 0).then(|| (self.symbol_fn_type(idx), depth))
    }

    /// The function type an element of array member `field` leads to, and
    /// its depth.
    pub(super) fn field_elem_fn_type(
        &self,
        field: &crate::badc_codegen::types::StructField,
    ) -> Option<(FnType, i64)> {
        let depth = field.fn_ptr_indirection;
        let (f, _) = self.field_fn_type(field)?;
        (depth > 0).then_some((f, depth))
    }

    /// The spelling of a value's type: the declarator of the function type
    /// it leads to, else its tag's.
    pub(super) fn typed_text(&self, ty: i64, f: &Option<(FnType, i64)>) -> alloc::string::String {
        match f {
            Some((f, depth)) => self.fn_type_text(ty, f, *depth),
            None => self.quals.format_type(ty, &self.structs),
        }
    }

    /// Record that expression `id` has function type `f`, `depth` pointer
    /// levels above it: 0 for a function, 1 for a pointer to one.
    pub(super) fn set_expr_fn(&mut self, id: ExprId, f: FnType, depth: i64) {
        self.expr_fns.insert(id, (f, depth));
    }

    /// Whether the value in hand is a function designator: its recorded depth is 0.
    pub(super) fn value_is_fn_designator(&self) -> bool {
        (self.ast_acc.and_then(|id| self.expr_fn(id))).is_some_and(|(_, d)| d == 0)
    }

    /// Re-record the value in hand at the depth `to` gives: `*` and `&`
    /// between a function and a pointer to it, between an array and its
    /// address and between an array of arrays and its first row add no
    /// node.
    pub(super) fn retag_expr_fn_depth(&mut self, to: impl Fn(i64) -> i64) {
        if let Some(id) = self.ast_acc
            && let Some((f, d)) = self.expr_fn(id)
        {
            self.set_expr_fn(id, f, to(d));
        }
    }

    /// A row a subscript selects from an array of arrays, built as an
    /// addition, is one level below `array`.
    pub(super) fn record_row_fn(&mut self, array: Option<ExprId>) {
        if let (Some(row), Some(array)) = (self.ast_acc, array)
            && let Some((f, d)) = self.expr_fn(array).filter(|&(_, d)| d >= 2)
        {
            self.set_expr_fn(row, f, d - 1);
        }
    }

    /// The dimensions of the array a pointer-to-array tag points to, each a
    /// level between the pointer and a function-pointer element: only when
    /// the array lies above the function, `fn_levels` pointer levels down,
    /// and not in its result (`A *(*pf)(void)`).
    pub(super) fn pointee_array_levels(&self, tag: i64, fn_levels: i64) -> i64 {
        let depth = struct_ptr_depth(tag);
        if !is_struct_ty(tag) || depth == 0 || depth >= fn_levels {
            return 0;
        }
        let s = &self.structs[struct_id_of(tag)];
        match s.fields.first().filter(|_| s.is_array) {
            Some(f) => f.array_dims.len().max(1) as i64,
            None => 0,
        }
    }

    /// The levels between symbol `idx`'s value and the function type it
    /// leads to: 0 for a function, the pointer levels of a function
    /// pointer object, and one more per dimension of an array of them.
    fn symbol_fn_depth(&self, idx: usize) -> Option<i64> {
        let s = &self.symbols[idx];
        if s.class == Token::Fun as i64 || s.class == Token::Sys as i64 {
            return Some(0);
        }
        // An array object's bounds are on the symbol; a pointer to an
        // array, an adjusted array parameter included, keeps them in its tag.
        let dims = if s.array_size == 0 {
            0
        } else {
            s.array_dims.len().max(1)
        };
        (s.fn_ptr_indirection >= 1).then(|| {
            let arrays = self.pointee_array_levels(s.type_, s.fn_ptr_indirection);
            s.fn_ptr_indirection + dims as i64 + arrays
        })
    }

    /// Record an identifier's function type: a function's, a function
    /// pointer object's, or an array's of them, whose value decays one
    /// level further per dimension.
    pub(super) fn record_ident_fn(&mut self, id: ExprId, idx: usize) {
        if let Some((f, depth)) = self.symbol_fn(idx) {
            self.set_expr_fn(id, f, depth);
        }
    }

    /// The function type symbol `idx` leads to and its depth, if any.
    pub(super) fn symbol_fn(&self, idx: usize) -> Option<(FnType, i64)> {
        let depth = self.symbol_fn_depth(idx)?;
        Some((self.symbol_fn_type(idx), depth))
    }

    /// The function type of expression `id` and its depth, through the
    /// operators that pass a function or a pointer to one along.
    pub(super) fn expr_fn(&self, id: ExprId) -> Option<(FnType, i64)> {
        if let Some(r) = self.expr_fns.get(&id) {
            return Some(r.clone());
        }
        match self.ast.expr(id) {
            // C99 6.3.2.1p4: a function designator decays to a pointer
            // first, so `*` of one is the function again.
            Expr::Unary {
                op: UnOp::Deref,
                child,
                ..
            } => self.expr_fn(*child).map(|(f, d)| (f, (d - 1).max(0))),
            Expr::Unary {
                op: UnOp::AddrOf,
                child,
                ..
            } => self.expr_fn(*child).map(|(f, d)| (f, d + 1)),
            Expr::Index { array, .. } => self
                .expr_fn(*array)
                .filter(|&(_, d)| d >= 2)
                .map(|(f, d)| (f, d - 1)),
            // GNU C steps a pointer to a function by bytes; the result
            // keeps its type. A pointer difference is an integer.
            Expr::Binary {
                op: BinOp::Add | BinOp::Sub,
                lhs,
                rhs,
                ty,
            } if is_pointer_ty(*ty) => self
                .expr_fn(*lhs)
                .or_else(|| self.expr_fn(*rhs))
                .map(|(f, d)| (f, d.max(1))),
            Expr::CompoundAssign {
                op: BinOp::Add | BinOp::Sub,
                lhs,
                ty,
                ..
            } if is_pointer_ty(*ty) => self.expr_fn(*lhs),
            Expr::Assign { lhs, .. }
            | Expr::PreInc { lvalue: lhs, .. }
            | Expr::PostInc { lvalue: lhs, .. } => self.expr_fn(*lhs),
            // The operands of these decay (C99 6.3.2.1p4).
            Expr::Comma { rhs, .. } => self.expr_fn(*rhs).map(|(f, d)| (f, d.max(1))),
            Expr::StmtExpr {
                block, value_item, ..
            } => self
                .stmt_expr_value(*block, *value_item)
                .and_then(|e| self.expr_fn(e))
                .map(|(f, d)| (f, d.max(1))),
            Expr::Call { callee, .. } => {
                let (f, d) = self.expr_fn(*callee)?;
                if d > 1 {
                    return None;
                }
                f.ret.map(|(r, rd)| (*r, rd))
            }
            _ => None,
        }
    }

    /// The spelling of a pointer to `f`, `depth` levels above it, for a
    /// value tagged `tag`: the tag holds the return type plus a pointer
    /// level for each pointer in the chain, one for a designator.
    pub(super) fn fn_type_text(&self, tag: i64, f: &FnType, depth: i64) -> alloc::string::String {
        self.quals.fn_type_spelling(tag, f, depth, &self.structs)
    }

    /// The function type a call through `callee` has: the callee's, when
    /// it is a function or a pointer to one.
    pub(super) fn callee_fn(&self, callee: Option<ExprId>) -> Option<FnType> {
        let (f, d) = self.expr_fn(callee?)?;
        (d <= 1).then_some(f)
    }

    /// C99 6.7.5.3p15: two function types agree in their parameter
    /// information and in the function types their results point to, at
    /// equal depths, and in their calling conventions. The return types
    /// themselves ride the tags the callers compare.
    pub(super) fn fn_types_compatible(&self, a: &FnType, b: &FnType) -> bool {
        a.conv == b.conv
            && self.fn_params_compatible(&a.params, &b.params)
            && match (&a.ret, &b.ret) {
                (None, None) => true,
                (Some((ra, da)), Some((rb, db))) => da == db && self.fn_types_compatible(ra, rb),
                _ => false,
            }
    }

    /// Two prototypes agree in arity, variadic-ness and the compatibility of
    /// their parameters' unqualified types. A type without one agrees with
    /// another without one, and with a non-variadic prototype whose
    /// parameters the default argument promotions leave unchanged; an
    /// old-style definition's parameter types take no part.
    fn fn_params_compatible(&self, a: &FnParams, b: &FnParams) -> bool {
        let unpromoted =
            |p: &FnParams| !p.variadic && p.types.iter().all(|&t| promotes_unchanged(t));
        match (a.prototyped, b.prototyped) {
            (true, true) => {
                a.variadic == b.variadic
                    && a.types.len() == b.types.len()
                    && a.types.iter().zip(&b.types).all(|(&x, &y)| {
                        self.tags_compatible(
                            self.quals.unqualified_version_ty(x),
                            self.quals.unqualified_version_ty(y),
                        )
                    })
                    && (0..a.types.len())
                        .all(|i| self.value_fn_types_compatible(a.fn_type(i), b.fn_type(i)))
            }
            (true, false) => unpromoted(a),
            (false, true) => unpromoted(b),
            (false, false) => true,
        }
    }

    /// gcc's `-Wcast-function-type` (c-typeck.c `c_safe_function_type_p`),
    /// for targets that promote no prototype argument: the returns and the
    /// common leading parameters agree as pointers, as integers of one
    /// precision, or as compatible types; `void (*)(void)` matches all.
    pub(super) fn check_function_cast(
        &mut self,
        (to_ty, to): (i64, &FnType),
        (from_ty, from): (i64, &FnType),
        at: crate::badc_codegen::diag::Site,
    ) {
        let void = crate::badc_codegen::types::void_ty();
        let generic = |ret: i64, f: &FnType| {
            is_void_ty(ret)
                && f.params.prototyped
                && f.params.types.is_empty()
                && !f.params.variadic
        };
        let equiv = |a: i64, b: i64| {
            let (a, b) = (
                self.quals.unqualified_version_ty(a),
                self.quals.unqualified_version_ty(b),
            );
            let precision = |t: i64| {
                if is_bool_ty(t) {
                    1
                } else {
                    self.size_of_type(t) * 8
                }
            };
            (is_pointer_ty(a) && is_pointer_ty(b))
                || (is_integer_scalar_ty(a)
                    && is_integer_scalar_ty(b)
                    && precision(a) == precision(b))
                || self.tags_compatible(a, b)
        };
        // As the warning defines it, a non-variadic prototype's list ends in `void`.
        let list = |p: &FnParams| -> alloc::vec::Vec<i64> {
            let end = (p.prototyped && !p.variadic).then_some(void);
            p.types
                .iter()
                .copied()
                .filter(|_| p.prototyped)
                .chain(end)
                .collect()
        };
        let (to_ret, from_ret) = (self.quals.pointee_ty(to_ty), self.quals.pointee_ty(from_ty));
        if generic(to_ret, to)
            || generic(from_ret, from)
            || (equiv(to_ret, from_ret)
                && list(&to.params)
                    .iter()
                    .zip(&list(&from.params))
                    .all(|(&a, &b)| equiv(a, b)))
        {
            return;
        }
        let text = alloc::format!(
            "cast between incompatible function types from `{}` to `{}`",
            self.typed_text(from_ty, &Some((from.clone(), 1))),
            self.typed_text(to_ty, &Some((to.clone(), 1))),
        );
        self.warn_at(Code::CAST_FUNCTION_TYPE, at, text);
    }

    /// Whether two values, each with the function type it leads to at its
    /// depth, agree in it: neither has one, or both do at equal depths and
    /// the types agree.
    pub(super) fn value_fn_types_compatible(
        &self,
        a: Option<(&FnType, i64)>,
        b: Option<(&FnType, i64)>,
    ) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some((fa, da)), Some((fb, db))) => da == db && self.fn_types_compatible(fa, fb),
            _ => false,
        }
    }

    /// The function type the base-type carriers describe, and its depth,
    /// when the base is a function or a pointer to one.
    pub(super) fn carriers_fn_type(&self) -> Option<(FnType, i64)> {
        let p = &self.pending;
        let depth = p.fn_ptr_indirection?;
        Some((p.fn_ptr_type.clone().unwrap_or_default(), depth))
    }

    /// `FnType::ret` of the entity a declarator just declared, taking the
    /// carriers. Past the entity's own signature (`own`, or one the
    /// declarator spelled) come the signatures it spelled next, innermost
    /// first, then the base type's function type; without its own, the
    /// entity takes the base's `ret`.
    pub(super) fn take_decl_ret_fn(&mut self, own: bool) -> Option<(Box<FnType>, i64)> {
        let chain = core::mem::take(&mut self.pending.fn_ret_chain);
        let base = self.pending.fn_decl_base.take();
        self.pending.fn_chain_levels = 0;
        let levels = core::mem::take(&mut self.pending.fn_base_levels)
            + core::mem::take(&mut self.pending.fn_chain_array_levels);
        if !core::mem::take(&mut self.pending.fn_own_sig) && !own {
            return self
                .pending
                .fn_ptr_type
                .as_ref()
                .and_then(|f| f.ret.clone());
        }
        let mut ret = base.map(|(f, d)| (Box::new(f), d + levels));
        for (f, depth) in chain.into_iter().rev() {
            ret = Some((Box::new(FnType { ret, ..f }), depth));
        }
        ret
    }

    /// The function type the entity a declarator just declared leads to,
    /// taking the carriers, on the convention the declaration's attributes
    /// name if any (GNU attribute syntax).
    pub(super) fn take_decl_fn_type(&mut self) -> Result<Option<FnType>, C5Error> {
        let ret = self.take_decl_ret_fn(false);
        let Some(f) = self.pending.fn_ptr_type.take() else {
            return Ok(None);
        };
        let named = self.add_conv(f.named_conv(), self.pending.attrs.call_conv)?;
        Ok(Some(FnType {
            conv: named.unwrap_or_default(),
            conv_named: named.is_some(),
            ret,
            ..f
        }))
    }

    /// The convention a function type names once an attribute names `new`
    /// where `prev` was named; a type naming two is an error.
    pub(super) fn add_conv(
        &self,
        prev: Option<CallConv>,
        new: Option<CallConv>,
    ) -> Result<Option<CallConv>, C5Error> {
        match (prev, new) {
            (Some(p), Some(n)) if p != n => {
                // The target's own convention is what the attribute naming it became.
                let name = |c: CallConv| match c {
                    CallConv::Ms => "ms_abi",
                    CallConv::Target if matches!(self.target, crate::Target::PeX64(_)) => "ms_abi",
                    CallConv::SysV | CallConv::Target => "sysv_abi",
                    CallConv::Sve => "aarch64_sve_pcs",
                };
                let (a, b) = if name(p) < name(n) {
                    (name(p), name(n))
                } else {
                    (name(n), name(p))
                };
                Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    alloc::format!("`{a}` and `{b}` attributes are not compatible"),
                ))
            }
            _ => Ok(new.or(prev)),
        }
    }
}
