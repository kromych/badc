//! Operands and lowering of built-in calls and target intrinsics.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::badc_codegen::diag::Site;
use crate::badc_codegen::target::{CallConv, VaListX64};
use crate::c5::compiler::type_layout::va_list_name;

use super::{
    BuiltinCall, C5Error, Code, Compiler, FnType, MAX_MEM_TRANSFER_ALIGN, MemOrder, Token, Ty,
    add_ptr_level, is_floating_scalar, is_pointer_ty, is_struct_ty, is_struct_value_ty,
    is_unsigned_ty, is_vector_ty, is_void_ty, mem_transfer_fits, mem_transfer_lib_name,
    struct_id_of, struct_ptr_depth, unsigned_ty, void_ty,
};

/// What the intrinsic-operand parse hands the node build: the operands,
/// the type `__builtin_va_arg` yields with the function type it leads to,
/// and the frame-walk level of the frame builtins.
struct IntrinsicOperands {
    args: alloc::vec::Vec<crate::c5::ast::ExprId>,
    va_arg_result_ty: Option<(i64, Option<(FnType, i64)>)>,
    frame_walk_levels: i64,
    walked_return_slot: bool,
}

impl Compiler {
    /// An atomic builtin's value operand, converted to the type of the
    /// object it is stored into or combined with (C11 7.17.7).
    fn gcc_atomic_value(
        &mut self,
        a: Option<crate::c5::ast::ExprId>,
        name: &str,
        elem_ty: i64,
    ) -> Result<crate::c5::ast::ExprId, C5Error> {
        let a = self.require_gcc_arg(a, name)?;
        Ok(self.convert_operand(a, elem_ty))
    }

    /// The operand of `__c11_atomic_fetch_add` / `_sub`: for an atomic
    /// pointer, a count of pointees scaled to bytes as `+` and `-` scale it
    /// (C17 7.17.7.5p3 with 6.5.6p8); otherwise as [`Self::gcc_atomic_value`].
    fn c11_atomic_operand(
        &mut self,
        a: Option<crate::c5::ast::ExprId>,
        name: &str,
        elem_ty: i64,
    ) -> Result<crate::c5::ast::ExprId, C5Error> {
        use crate::c5::ast::Expr;
        if !is_pointer_ty(elem_ty) {
            return self.gcc_atomic_value(a, name, elem_ty);
        }
        let a = self.require_gcc_arg(a, name)?;
        let diff_ty = self.ptrdiff_t_ty();
        let count = self.convert_operand(a, diff_ty);
        let pos = self.ast_src_pos();
        let val = self.pointee_size(elem_ty).max(1);
        let size = self.ast.push_expr(Expr::IntLit { val, ty: diff_ty }, pos);
        let bytes = self.ast.push_expr(
            Expr::Binary {
                op: crate::badc_codegen::ir::BinOp::Mul,
                lhs: count,
                rhs: size,
                ty: diff_ty,
            },
            pos,
        );
        Ok(self.convert_operand(bytes, elem_ty))
    }

    /// `*ptr` as an operand of type `ty`.
    fn deref_node(
        &mut self,
        ptr: crate::c5::ast::ExprId,
        ty: i64,
        pos: crate::c5::ast::SrcPos,
    ) -> crate::c5::ast::ExprId {
        use crate::c5::ast::{Expr, UnOp};
        self.ast.push_expr(
            Expr::Unary {
                op: UnOp::Deref,
                child: ptr,
                ty,
            },
            pos,
        )
    }

    /// Fetch a required builtin operand or report an arity error.
    fn require_gcc_arg(
        &self,
        a: Option<crate::c5::ast::ExprId>,
        name: &str,
    ) -> Result<crate::c5::ast::ExprId, C5Error> {
        a.ok_or_else(|| {
            self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("`{name}` -- too few arguments"),
            )
        })
    }

    /// A GCC checked-arithmetic builtin
    /// `__builtin_{add,sub,mul}_overflow(a, b, dst)`, the `(` consumed. The
    /// pointee type of the result pointer sets the operation's width and
    /// signedness; the value is the `int` overflow flag.
    pub(super) fn parse_overflow_builtin(&mut self, name: &str) -> Result<(), C5Error> {
        use crate::c5::ast::{Expr, ExprId};
        let typed = typed_overflow_builtin(name);
        let op = match typed {
            Some((op, _, _)) => op,
            None => match name {
                "__builtin_add_overflow" => 0i64,
                "__builtin_sub_overflow" => 1,
                _ => 2,
            },
        };
        let mut args: Vec<ExprId> = Vec::new();
        let mut dst_ty = 0i64;
        if self.lex.tk != ')' {
            loop {
                self.expr(Token::Assign as i64)?;
                if let Some(a) = self.ast_acc {
                    args.push(a);
                }
                dst_ty = self.ty;
                if self.lex.tk == ',' {
                    self.next()?;
                    continue;
                }
                break;
            }
        }
        if self.lex.tk != ')' || args.len() != 3 {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("`{name}` expects (a, b, result pointer)"),
            ));
        }
        self.next()?; // consume ')'
        if !is_pointer_ty(dst_ty) {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("`{name}` third argument must be a result pointer"),
            ));
        }
        let elem_ty = self.quals.pointee_ty(dst_ty);
        // A type-specific form names the operand and result type, so the
        // pointee must be that type rather than any integer type.
        if let Some((_, unsigned, rank)) = typed {
            let want = self.overflow_rank_width(rank);
            if self.size_of_type(elem_ty) != want || is_unsigned_ty(elem_ty) != unsigned {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!(
                        "`{name}` result pointer must be `{}{} *`",
                        if unsigned { "unsigned " } else { "" },
                        match rank {
                            b'l' => "long",
                            b'q' => "long long",
                            _ => "int",
                        }
                    ),
                ));
            }
        }
        self.mark_emit_other();
        let ty = Ty::Int as i64;
        let pos = self.ast_src_pos();
        let id = self.ast.push_expr(
            Expr::CheckedArith {
                op,
                a: args[0],
                b: args[1],
                dst: args[2],
                elem_ty,
                ty,
            },
            pos,
        );
        self.ty = ty;
        self.ast_acc = Some(id);
        Ok(())
    }

    /// Byte width of the integer rank a type-specific checked-arithmetic
    /// builtin names.
    fn overflow_rank_width(&self, rank: u8) -> usize {
        match rank {
            b'l' => self.target.long_width_bytes(),
            b'q' => 8,
            _ => 4,
        }
    }

    /// Parse an x86 SIMD builtin call (`__builtin_ia32_*`), the opening
    /// `(` already consumed. Operand count and kinds come from the table
    /// row; the immediate operand of the forms that take one must be an
    /// integer constant expression.
    pub(super) fn parse_simd_builtin(&mut self, op: u32, name: &str) -> Result<(), C5Error> {
        use crate::badc_codegen::simd;
        use crate::badc_codegen::simd::{Form, Ret, Sem};
        use crate::c5::ast::{Expr, ExprId};
        let row = simd::get(op);
        if !simd::on_target(op, self.target) {
            return Err(self.compile_err(
                Code::UNSUPPORTED,
                format!("`{name}` requires an {} target", simd::arch(op)),
            ));
        }
        if let Form::Sve(form) = row.form {
            return self.parse_sve_builtin(op, form, name);
        }
        let mut args: Vec<ExprId> = Vec::new();
        let mut arg_tys: Vec<i64> = Vec::new();
        if self.lex.tk != ')' {
            loop {
                self.expr(Token::Assign as i64)?;
                if let Some(a) = self.ast_acc {
                    args.push(a);
                    arg_tys.push(self.ty);
                }
                if self.lex.tk == ',' {
                    self.next()?;
                    continue;
                }
                break;
            }
        }
        if self.lex.tk != ')' || args.len() != row.form.arity() {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("`{name}` expects {} arguments", row.form.arity()),
            ));
        }
        self.next()?; // consume ')'
        // Operand kinds: a 128-bit vector where the row wants one, a
        // pointer for the transfer and rdrand forms, an integer otherwise.
        for (i, &ty) in arg_tys.iter().enumerate() {
            let wants_vector = match row.form {
                Form::V
                | Form::VI
                | Form::Shift
                | Form::Extract
                | Form::Insert
                | Form::MoveMask
                | Form::FromInt
                | Form::ToInt => i == 0,
                Form::Vv | Form::VvI | Form::Count | Form::Flag => i < 2,
                Form::Vvv | Form::VvvI => i < 3,
                Form::CmpMask => i < 2,
                Form::MaskBlend => i != 1,
                Form::Store | Form::MaskStore => i == row.form.arity() - 1,
                Form::Narrow | Form::Zext => i == 0,
                Form::Widen => i < 2,
                Form::Load | Form::RdRand | Form::MaskLoad | Form::Sve(_) => false,
            };
            let wants_pointer = matches!(row.form, Form::Load | Form::RdRand)
                || (matches!(row.form, Form::Store | Form::MaskStore) && i == 0)
                || (row.form == Form::MaskLoad && i == 1);
            let bytes = usize::from(row.arg_bytes(i));
            if wants_vector && !(is_vector_ty(&self.structs, ty) && self.size_of_type(ty) == bytes)
            {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("`{name}` argument {} must be a {bytes}-byte vector", i + 1),
                ));
            }
            if wants_pointer && !is_pointer_ty(ty) {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("`{name}` argument {} must be a pointer", i + 1),
                ));
            }
        }
        // The immediate is the last operand; it leaves the argument list
        // and rides the node, as the instruction encodes it in place. A
        // shift count folds the same way when it is a constant that the
        // 8-bit field can hold, and stays an operand otherwise.
        let mut imm = None;
        if row.form.takes_imm() {
            let last = args.len() - 1;
            let Some(n) = self.expr_const_int(args[last]) else {
                return Err(self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    format!("`{name}` last argument must be an integer constant expression"),
                ));
            };
            // The PALIGNR builtin's shift counts bits.
            let n = if row.sem == Sem::AlignR { n / 8 } else { n };
            imm = Some(n as u8);
            args.truncate(last);
        } else if row.form == Form::Shift {
            // The byte-granular shifts encode a byte count while their
            // builtins take bits; they have no register-count form, so the
            // operand must be constant.
            let bits_per_unit = if matches!(row.sem, Sem::ShlBytes | Sem::ShrBytes) {
                8
            } else {
                1
            };
            match self.expr_const_int(args[1]) {
                Some(n) if (0..=255 * bits_per_unit).contains(&n) => {
                    imm = Some((n / bits_per_unit) as u8);
                    args.truncate(1);
                }
                // Any count at or past the lane width yields zero, which
                // the widest encodable immediate also produces.
                Some(_) => {
                    imm = Some(255);
                    args.truncate(1);
                }
                None if bits_per_unit != 1 => {
                    return Err(self.compile_err(
                        Code::CONSTANT_EXPRESSION,
                        format!("`{name}` count must be an integer constant expression"),
                    ));
                }
                None => {}
            }
        }
        self.mark_emit_other();
        let ty = match row.ret.lane_ty() {
            // The headers' `__v16qi` is a vector of plain `char`.
            Some(Ty::Char) => {
                let lane = crate::badc_codegen::types::plain_char_ty(self.lex.char_signed);
                self.make_vector_type(lane, i64::from(row.ret_bytes()))
            }
            Some(lane) => self.make_vector_type(lane as i64, i64::from(row.ret_bytes())),
            None if row.ret == Ret::Void => crate::badc_codegen::types::void_ty(),
            None if row.ret == Ret::Int64 => Ty::LongLong as i64,
            None => Ty::Int as i64,
        };
        let pos = self.ast_src_pos();
        let id = self.ast.push_expr(Expr::Simd { op, args, imm, ty }, pos);
        self.ty = ty;
        self.ast_acc = Some(id);
        Ok(())
    }

    /// An SVE builtin (`__builtin_sve_*`, ACLE), the `(` consumed. A typed
    /// family's first operand is the SVE type that selects its row and
    /// types its result, `svbool_t` its row over predicates; a load's may
    /// be `void`, its pointer's element type then selecting the vector
    /// type, and another's `void`, the type of its first SVE operand after
    /// the governing one then selecting it, as an overloaded intrinsic's
    /// operands do. A scalar where a vector operand stands is that vector
    /// with the scalar in every lane, and a pattern operand an integer
    /// constant expression.
    fn parse_sve_builtin(
        &mut self,
        mut first: u32,
        form: crate::badc_codegen::simd::SveForm,
        name: &str,
    ) -> Result<(), C5Error> {
        use crate::badc_codegen::simd::SveElem;
        use crate::badc_codegen::simd::{self, Form, SveShape};
        use crate::badc_codegen::types::SveType;
        use crate::c5::ast::Expr;
        let pred = self.sve_type_tag(SveType::Predicate);
        let mut shape = form.shape;
        let typed = !matches!(
            shape,
            SveShape::PTrue
                | SveShape::Count
                | SveShape::While { .. }
                | SveShape::Test(_)
                | SveShape::PredPermute
                | SveShape::PredReverse
                | SveShape::PFalse
        );
        let mut vty: Option<i64> = None;
        let mut deferred = false;
        if typed {
            if !self.lex_is_type_start() {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("`{name}` takes an SVE type first"),
                ));
            }
            let t = self.parse_type_name()?.ty;
            let on_predicates = (self.sve_type_of(t) == Some(SveType::Predicate))
                .then(|| simd::select_sve(name, 1, SveElem::Signed, SveShape::on_predicates))
                .flatten();
            if let Some(op) = on_predicates {
                if let Form::Sve(f) = simd::get(op).form {
                    shape = f.shape;
                }
                (first, vty) = (op, Some(t));
            } else if is_void_ty(t) {
                deferred = shape != SveShape::Load;
            } else if shape.on_predicates() {
                let t = self.quals.format_type(t, &self.structs);
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("`{name}` has no form over `{t}`"),
                ));
            } else {
                if !matches!(self.sve_type_of(t), Some(SveType::Vector { .. })) {
                    return Err(self.compile_err(
                        Code::INVALID_ARGUMENTS,
                        format!("`{name}` takes an SVE vector type first"),
                    ));
                }
                vty = Some(t);
            }
            self.consume(b',', "`,` expected after the type")?;
        }
        let mut args = Vec::new();
        // The operands of a deferred type, by index, with their types.
        let mut pending: Vec<(usize, i64)> = Vec::new();
        let mut imm = None;
        // The lane index of an extraction, checked once the type is known.
        let mut index: Option<i64> = None;
        let mut while_kind = (true, 32);
        // A pattern operand rides the row as its immediate.
        let arity = match shape {
            SveShape::PTrue | SveShape::Count => 1,
            SveShape::Extract => 3,
            _ => simd::get(first).form.arity(),
        };
        for i in 0..arity {
            if i > 0 {
                self.consume(b',', "`,` expected between the operands")?;
            }
            let what = format!("operand {} of `{name}`", i + 1);
            let governing = shape.governed() && i == 0;
            let immediate = shape == SveShape::Extract && i == 2;
            if deferred && !governing && !immediate {
                self.expr_or_void(Token::Assign as i64)?;
                let id = (self.ast_acc)
                    .ok_or_else(|| self.compile_err(Code::SYNTAX, "expression expected"))?;
                args.push(id);
                pending.push((i, self.ty));
                continue;
            }
            let id = match shape {
                _ if governing || shape.on_predicates() => self.parse_sve_operand(pred, &what)?,
                SveShape::Select => {
                    let t = vty.ok_or_else(|| self.compile_err(Code::SYNTAX, "type expected"))?;
                    self.parse_sve_operand(t, &what)?
                }
                SveShape::Load | SveShape::Store if i == 1 => {
                    self.expr(Token::Assign as i64)?;
                    let (t, id) = self.sve_pointer_arg(vty, name, &what)?;
                    vty = Some(t);
                    id
                }
                SveShape::While { .. } => {
                    self.expr(Token::Assign as i64)?;
                    if !crate::badc_codegen::types::is_integer_scalar_ty(self.ty) {
                        return Err(self.compile_err(
                            Code::INVALID_ARGUMENTS,
                            format!("{what} must be an integer"),
                        ));
                    }
                    let wide = self.size_of_type(self.ty) == 8;
                    let signed = !crate::badc_codegen::types::is_unsigned_ty(self.ty)
                        || !wide && self.size_of_type(self.ty) < 4;
                    if i == 0 {
                        while_kind = (signed, if wide { 64 } else { 32 });
                    }
                    let to = if wide {
                        Ty::LongLong as i64
                    } else {
                        Ty::Int as i64
                    };
                    let to = if signed { to } else { unsigned_ty(to) };
                    self.convert_assign_rhs(to);
                    self.ast_acc
                        .ok_or_else(|| self.compile_err(Code::SYNTAX, "expression expected"))?
                }
                SveShape::Extract if immediate => {
                    index = Some(self.parse_constant_int()?);
                    continue;
                }
                SveShape::Reinterpret => {
                    self.expr_or_void(Token::Assign as i64)?;
                    self.sve_any_vector(&what)?
                }
                SveShape::DupLane if i == 1 => {
                    self.expr(Token::Assign as i64)?;
                    self.sve_index(&what)?
                }
                SveShape::PTrue | SveShape::Count => {
                    self.expr(Token::Assign as i64)?;
                    let id = self
                        .ast_acc
                        .ok_or_else(|| self.compile_err(Code::SYNTAX, "expression expected"))?;
                    match self.expr_const_int(id) {
                        Some(p @ 0..=31) => imm = Some(p as u8),
                        _ => {
                            return Err(self.compile_err(
                                Code::CONSTANT_EXPRESSION,
                                format!("{what} must be a pattern, a constant from 0 to 31"),
                            ));
                        }
                    }
                    continue;
                }
                _ => {
                    let t = vty.ok_or_else(|| self.compile_err(Code::SYNTAX, "type expected"))?;
                    let t = self.sve_operand_ty(first, i, t);
                    self.expr_or_void(Token::Assign as i64)?;
                    if matches!(shape, SveShape::Dup | SveShape::Index) {
                        self.sve_scalar(t, &what)?
                    } else {
                        self.sve_vector_arg(t, &what)?
                    }
                }
            };
            args.push(id);
        }
        self.consume(b')', "`)` expected after the operands")?;
        if deferred {
            // A family whose result is of another type takes the type of
            // its last operand, a merging form's first being of the result's.
            let last = simd::sve_result_elems(first).is_some();
            let mut types = pending.iter().map(|p| p.1);
            let t = match last {
                true => types.rev().find(|&t| self.sve_type_of(t).is_some()),
                false => types.find(|&t| self.sve_type_of(t).is_some()),
            };
            let Some(t) = t else {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("`{name}` takes an SVE vector or predicate operand"),
                ));
            };
            if self.sve_type_of(t) == Some(SveType::Predicate) {
                let rows = simd::select_sve(name, 1, SveElem::Signed, SveShape::on_predicates);
                let Some(op) = rows.filter(|&op| simd::get(op).form.arity() == args.len()) else {
                    return Err(self.compile_err(
                        Code::INVALID_ARGUMENTS,
                        format!("`{name}` has no form over `svbool_t`"),
                    ));
                };
                if let Form::Sve(f) = simd::get(op).form {
                    shape = f.shape;
                }
                first = op;
            }
            vty = Some(t);
            for (i, ty) in pending {
                let what = format!("operand {} of `{name}`", i + 1);
                (self.ast_acc, self.ty) = (Some(args[i]), ty);
                args[i] = match shape {
                    _ if shape.on_predicates() => self.check_sve_operand(pred, &what)?,
                    SveShape::Select => self.check_sve_operand(t, &what)?,
                    SveShape::Store if i == 1 => self.sve_pointer_arg(Some(t), name, &what)?.1,
                    SveShape::DupLane if i == 1 => self.sve_index(&what)?,
                    _ => {
                        let t = self.sve_operand_ty(first, i, t);
                        self.sve_vector_arg(t, &what)?
                    }
                };
            }
        }
        let row = match (shape, vty.and_then(|t| self.sve_lane(t))) {
            (SveShape::While { .. }, _) => {
                let lane = simd::get(first).int_width;
                let (signed, bits) = while_kind;
                simd::select_sve(name, lane, SveElem::Signed, |s| {
                    s == SveShape::While { signed, bits }
                })
            }
            (SveShape::PTrue | SveShape::Count | SveShape::PFalse, _) => Some(first),
            _ if shape.on_predicates() => Some(first),
            (_, Some((size, kind))) => simd::select_sve(name, 1 << size, kind, |s| s == shape),
            _ => None,
        };
        let Some(op) = row else {
            let t = vty
                .map(|t| self.quals.format_type(t, &self.structs))
                .unwrap_or_default();
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("`{name}` has no form over `{t}`"),
            ));
        };
        let lane = |t: i64| self.sve_lane(t).unwrap_or((0, SveElem::Signed));
        // An extraction's index counts lanes, of which the bytes of the
        // longest vector, 256, hold at most 256 >> size.
        if shape == SveShape::Extract {
            let last = (256i64 >> vty.map_or(0, |t| lane(t).0)) - 1;
            match index {
                Some(k) if (0..=last).contains(&k) => imm = Some(k as u8),
                _ => {
                    return Err(self.compile_err(
                        Code::CONSTANT_EXPRESSION,
                        format!("operand 3 of `{name}` must be a constant from 0 to {last}"),
                    ));
                }
            }
        }
        let ty = match shape {
            SveShape::Unary(_) => vty.map_or(pred, |t| self.sve_result_ty(op, t)),
            SveShape::Binary(_)
            | SveShape::Load
            | SveShape::Dup
            | SveShape::Select
            | SveShape::DupLane
            | SveShape::Reinterpret
            | SveShape::Permute
            | SveShape::Reverse
            | SveShape::Extract
            | SveShape::Lanewise
            | SveShape::Index
            | SveShape::Ternary(..) => vty.unwrap_or(pred),
            SveShape::Compare
            | SveShape::PTrue
            | SveShape::PFalse
            | SveShape::PredPermute
            | SveShape::PredReverse
            | SveShape::While { .. }
            | SveShape::PredSelect
            | SveShape::PredLogic
            | SveShape::PredNot => pred,
            SveShape::Test(_) => Ty::Bool as i64,
            SveShape::Count => self.size_t_ty(),
            SveShape::Store => crate::badc_codegen::types::void_ty(),
            SveShape::Reduce => match vty.map(lane) {
                Some((2, SveElem::Float)) => Ty::Float as i64,
                Some((3, SveElem::Float)) => Ty::Double as i64,
                Some((size, kind)) if size < 3 && !simd::sve_widening_sum(op) => {
                    let t = [Ty::Char, Ty::Short, Ty::Int][usize::from(size)] as i64;
                    if kind == SveElem::Unsigned {
                        unsigned_ty(t)
                    } else {
                        t
                    }
                }
                Some((_, SveElem::Unsigned)) => self.size_t_ty(),
                _ => self.ptrdiff_t_ty(),
            },
        };
        self.mark_emit_other();
        let pos = self.ast_src_pos();
        let id = self.ast.push_expr(Expr::Simd { op, args, imm, ty }, pos);
        self.ty = ty;
        self.ast_acc = Some(id);
        Ok(())
    }

    /// The vector operand just parsed, of any SVE vector type.
    fn sve_any_vector(&mut self, what: &str) -> Result<crate::c5::ast::ExprId, C5Error> {
        if self.sve_lane(self.ty).is_none() {
            return Err(
                self.compile_err(Code::INVALID_ARGUMENTS, format!("{what}: vector expected"))
            );
        }
        let ty = self.ty;
        self.check_sve_operand(ty, what)
    }

    /// The lane index just parsed, an integer converted to 64 bits, whose
    /// low bits as wide as the lane select it.
    fn sve_index(&mut self, what: &str) -> Result<crate::c5::ast::ExprId, C5Error> {
        if !crate::badc_codegen::types::is_integer_scalar_ty(self.ty) {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("{what} must be an integer"),
            ));
        }
        self.convert_assign_rhs(unsigned_ty(Ty::LongLong as i64));
        self.ast_acc
            .ok_or_else(|| self.compile_err(Code::SYNTAX, "expression expected"))
    }

    /// The type of vector operand `i` of the family of row `first` whose
    /// type is `ty`: a shift's count is the unsigned vector of its width
    /// (ACLE, svlsl), and a merging form's inactive operand is of its
    /// result's type.
    fn sve_operand_ty(&mut self, first: u32, i: usize, ty: i64) -> i64 {
        use crate::badc_codegen::simd::{self, Sem, SvePred, SveShape};
        let row = simd::get(first);
        let count = matches!(row.sem, Sem::ShlVar(_) | Sem::ShrVar(_) | Sem::SarVar(_));
        let inactive =
            matches!(row.form, simd::Form::Sve(f) if f.shape == SveShape::Unary(SvePred::Merge));
        match self.sve_lane(ty) {
            Some((size, _)) if count && i == 2 => {
                self.sve_type_tag(crate::badc_codegen::types::SveType::Vector {
                    size,
                    kind: crate::badc_codegen::simd::SveElem::Unsigned,
                })
            }
            Some(_) if inactive && i == 1 => self.sve_result_ty(first, ty),
            _ => ty,
        }
    }

    /// The vector type row `op` over vectors of type `ty` gives: `ty`, or
    /// the vector of its width of the row's result kind
    /// ([`simd::sve_result_elems`](crate::badc_codegen::simd::sve_result_elems)).
    fn sve_result_ty(&mut self, op: u32, ty: i64) -> i64 {
        match (
            crate::badc_codegen::simd::sve_result_elems(op),
            self.sve_lane(ty),
        ) {
            (Some(kind), Some((size, _))) => {
                self.sve_type_tag(crate::badc_codegen::types::SveType::Vector { size, kind })
            }
            _ => ty,
        }
    }

    /// The pointer operand of a load or store just parsed, and the vector
    /// type `vty` it accesses, or its elements' when `None`.
    fn sve_pointer_arg(
        &mut self,
        vty: Option<i64>,
        name: &str,
        what: &str,
    ) -> Result<(i64, crate::c5::ast::ExprId), C5Error> {
        use crate::badc_codegen::types::SveType;
        let (size, kind) = self.sve_pointer_element(name)?;
        let elems = SveType::Vector { size, kind };
        let t = vty.unwrap_or_else(|| self.sve_type_tag(elems));
        if self.sve_type_of(t) != Some(elems) && self.sve_lane(t).map(|l| l.0) != Some(size) {
            return Err(self.compile_err(
                Code::INCOMPATIBLE_TYPES,
                format!("{what} points to elements of another width"),
            ));
        }
        let id =
            (self.ast_acc).ok_or_else(|| self.compile_err(Code::SYNTAX, "expression expected"))?;
        Ok((t, id))
    }

    /// The lane size (log2) and element kind of SVE vector type `t`.
    fn sve_lane(&self, t: i64) -> Option<(u8, crate::badc_codegen::simd::SveElem)> {
        match self.sve_type_of(t)? {
            crate::badc_codegen::types::SveType::Vector { size, kind } => Some((size, kind)),
            crate::badc_codegen::types::SveType::Predicate => None,
        }
    }

    /// The element of the pointer operand just parsed, as an SVE vector
    /// type's lane: its size (log2) and kind.
    fn sve_pointer_element(
        &self,
        name: &str,
    ) -> Result<(u8, crate::badc_codegen::simd::SveElem), C5Error> {
        use crate::badc_codegen::simd::SveElem;
        let elem = self.quals.pointee_ty(self.ty);
        let size = self.size_of_type(elem);
        let kind = if crate::badc_codegen::types::is_float_ty(elem)
            || crate::badc_codegen::types::is_double_ty(elem)
        {
            SveElem::Float
        } else if crate::badc_codegen::types::is_unsigned_ty(elem) {
            SveElem::Unsigned
        } else {
            SveElem::Signed
        };
        let integer =
            crate::badc_codegen::types::is_integer_scalar_ty(elem) || kind == SveElem::Float;
        if !is_pointer_ty(self.ty) || !integer || !matches!(size, 1 | 2 | 4 | 8) {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("`{name}` takes a pointer to integer or floating elements"),
            ));
        }
        Ok((size.trailing_zeros() as u8, kind))
    }

    /// The vector operand of type `ty` just parsed: an SVE value of it, or a
    /// scalar, the vector with it in every lane (the ACLE's `_n` forms),
    /// which the row `dup` of `ty` builds.
    fn sve_vector_arg(&mut self, ty: i64, what: &str) -> Result<crate::c5::ast::ExprId, C5Error> {
        use crate::c5::ast::Expr;
        if self.sve_type_of(self.ty).is_some() {
            return self.check_sve_operand(ty, what);
        }
        let id = self.sve_scalar(ty, what)?;
        let Some((size, kind)) = self.sve_lane(ty) else {
            return Err(
                self.compile_err(Code::INVALID_ARGUMENTS, format!("{what}: vector expected"))
            );
        };
        let dup =
            crate::badc_codegen::simd::select_sve("__builtin_sve_dup", 1 << size, kind, |_| true);
        let Some(op) = dup else {
            return Err(
                self.compile_err(Code::INVALID_ARGUMENTS, format!("{what}: no scalar form"))
            );
        };
        let pos = self.ast_src_pos();
        Ok(self.ast.push_expr(
            Expr::Simd {
                op,
                args: alloc::vec![id],
                imm: None,
                ty,
            },
            pos,
        ))
    }

    /// The scalar operand just parsed, converted for a lane of vector type
    /// `ty`: a floating one to the lane's type, an integer one to 64 bits,
    /// whose low bits the lane takes.
    fn sve_scalar(&mut self, ty: i64, what: &str) -> Result<crate::c5::ast::ExprId, C5Error> {
        use crate::badc_codegen::simd::SveElem;
        let Some((size, kind)) = self.sve_lane(ty) else {
            return Err(
                self.compile_err(Code::INVALID_ARGUMENTS, format!("{what}: vector expected"))
            );
        };
        if !crate::badc_codegen::types::is_integer_scalar_ty(self.ty)
            && !crate::badc_codegen::types::is_floating_scalar(self.ty)
        {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("{what} must be an SVE vector or a scalar"),
            ));
        }
        let elem = match (kind, size) {
            (SveElem::Float, 2) => Ty::Float as i64,
            (SveElem::Float, _) => Ty::Double as i64,
            (SveElem::Unsigned, _) => unsigned_ty(Ty::LongLong as i64),
            _ => Ty::LongLong as i64,
        };
        self.convert_assign_rhs(elem);
        self.ast_acc
            .ok_or_else(|| self.compile_err(Code::SYNTAX, "expression expected"))
    }

    /// `__builtin_shufflevector(a, b, idx...)` with the `(` consumed: two
    /// vectors of one type, then an integer constant per result lane, a
    /// lane of `a` followed by `b` or -1 for an undefined one. The result
    /// has `a`'s element type and one lane per index, which counts a power
    /// of two.
    pub(super) fn parse_shufflevector_builtin(&mut self) -> Result<(), C5Error> {
        use crate::c5::ast::Expr;
        const NAME: &str = "__builtin_shufflevector";
        let mut ops = Vec::with_capacity(2);
        for _ in 0..2 {
            self.expr(Token::Assign as i64)?;
            let (Some(e), ty) = (self.ast_acc, self.ty) else {
                return Err(self.compile_err(Code::SYNTAX, "expression expected"));
            };
            if !is_vector_ty(&self.structs, ty) {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("`{NAME}` operands must be vectors"),
                ));
            }
            ops.push((e, ty));
            if self.lex.tk != ',' {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("`{NAME}` expects two vectors and the lanes to take"),
                ));
            }
            self.next()?;
        }
        let ((a, aty), (b, bty)) = (ops[0], ops[1]);
        let lanes_of = |c: &Self, ty: i64| {
            let f = &c.structs[struct_id_of(ty)].fields[0];
            (self.quals.unqualified_version_ty(f.ty), f.array_size.max(1))
        };
        let (elem, lanes) = lanes_of(self, aty);
        if lanes_of(self, bty) != (elem, lanes) {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("`{NAME}` operands must have the same vector type"),
            ));
        }
        let mut idx = Vec::new();
        loop {
            let i = self.parse_constant_int()?;
            if !(-1..2 * lanes).contains(&i) {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("`{NAME}` index {i} is outside -1 to {}", 2 * lanes - 1),
                ));
            }
            idx.push(i as i32);
            match self.lex.tk {
                t if t == ',' as i64 => self.next()?,
                t if t == ')' as i64 => break,
                _ => return Err(self.compile_err(Code::SYNTAX, "`)` expected")),
            }
        }
        self.next()?; // consume ')'
        if !idx.len().is_power_of_two() {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!(
                    "`{NAME}` takes a power-of-two count of indices, not {}",
                    idx.len()
                ),
            ));
        }
        let elem_size = self.size_of_type(elem) as i64;
        let ty = self.make_vector_type(elem, elem_size * idx.len() as i64);
        self.mark_emit_other();
        let pos = self.ast_src_pos();
        let id = self
            .ast
            .push_expr(Expr::ShuffleVector { a, b, idx, ty }, pos);
        self.ty = ty;
        self.ast_acc = Some(id);
        Ok(())
    }

    /// Parse a memory-transfer builtin (`__builtin_memcpy`,
    /// `__builtin_memmove`, `__builtin_memset`) with the opening `(`
    /// already consumed. A byte count that is an integer constant
    /// expression within the expansion cap builds the inline-expansion
    /// node; any other count builds a call to the library function of
    /// the same name. The decision is per call site, so one declined
    /// count in a translation unit does not withdraw the expansion from
    /// the rest.
    pub(super) fn parse_mem_transfer_builtin(
        &mut self,
        string_op: crate::c5::ast::StringOp,
        name: &str,
    ) -> Result<(), C5Error> {
        use crate::c5::ast::{Expr, ExprId, MemTransferOp, StringOp};
        // The operands convert to the library function's parameters, with
        // the diagnostics of a call to it.
        let params = self.library_param_types(string_op.name());
        let mut args: Vec<ExprId> = Vec::new();
        let mut ptr_align = MAX_MEM_TRANSFER_ALIGN;
        if self.lex.tk != ')' {
            loop {
                let Some(&want) = params.get(args.len()) else {
                    return Err(self.compile_err(
                        Code::INVALID_ARGUMENTS,
                        format!("too many arguments to `{name}` (expected 3)"),
                    ));
                };
                let at = self.site();
                self.expr(Token::Assign as i64)?;
                self.reject_void_value(self.ty)?;
                // The pointer operands guarantee their pointee type's
                // alignment (C99 6.3.2.3p7); the fill byte contributes
                // nothing. `void *` is `unsigned char *` here, so an
                // untyped endpoint yields 1.
                if args.len() < 2 && !(string_op == StringOp::Set && args.len() == 1) {
                    let a = if is_pointer_ty(self.ty) {
                        self.align_of_type(self.quals.pointee_ty(self.ty)) as u32
                    } else {
                        1
                    };
                    ptr_align = ptr_align.min(a.max(1));
                }
                args.push(self.convert_builtin_value(name, args.len(), want, at)?);
                if !self.list_separator(')', "argument")? {
                    break;
                }
            }
        }
        if args.len() < params.len() {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!(
                    "too few arguments to `{name}` (expected 3, got {})",
                    args.len()
                ),
            ));
        }
        self.next()?;
        // The transfers yield the destination address (C99 7.21.2.1p2),
        // `memcmp` an `int`.
        let ty = match string_op {
            StringOp::Compare => Ty::Int as i64,
            _ => crate::badc_codegen::types::void_ptr_ty(),
        };
        let op = match string_op {
            StringOp::Copy => Some(MemTransferOp::Copy),
            StringOp::Move => Some(MemTransferOp::Move),
            StringOp::Set => Some(MemTransferOp::Fill),
            StringOp::Compare => None,
        };
        let (op, size) = match (op, self.expr_const_int(args[2])) {
            (Some(op), Some(n)) if mem_transfer_fits(op, n, ptr_align) => (op, n),
            // `-finline-stringops` loops over a count no expansion takes.
            _ if self.inline_stringops.has(string_op.name()) => {
                self.mark_emit_other();
                let pos = self.ast_src_pos();
                let (a, b, len) = (args[0], args[1], args[2]);
                let id = self.ast.push_expr(
                    Expr::MemLoop {
                        op: string_op,
                        a,
                        b,
                        len,
                        ty,
                    },
                    pos,
                );
                self.ty = ty;
                self.ast_acc = Some(id);
                return Ok(());
            }
            // An instruction of WebAssembly takes any count.
            (Some(op), _) if self.target.is_wasm() => {
                use crate::badc_codegen::op::Intrinsic;
                let kind = match op {
                    MemTransferOp::Fill => Intrinsic::WasmMemoryFill,
                    _ => Intrinsic::WasmMemoryCopy,
                } as i64;
                self.mark_emit_other();
                let pos = self.ast_src_pos();
                let id = (self.ast).push_expr(Expr::Intrinsic { kind, args, ty }, pos);
                self.ty = ty;
                self.ast_acc = Some(id);
                return Ok(());
            }
            _ => return self.emit_builtin_libcall(string_op.name(), &args, ty),
        };
        self.mark_emit_other();
        let pos = self.ast_src_pos();
        let id = self.ast.push_expr(
            Expr::MemTransfer {
                op,
                dst: args[0],
                src: args[1],
                size,
                align: ptr_align,
                ty,
            },
            pos,
        );
        self.ty = ty;
        self.ast_acc = Some(id);
        Ok(())
    }

    /// The symbol-table index of `name` when the unit declared it as
    /// something callable.
    pub(in crate::c5::compiler) fn callable_symbol(&self, name: &str) -> Option<usize> {
        crate::c5::lexer::find_symbol(&self.symbols, &self.symbol_index, name).filter(|&i| {
            self.symbols[i].class == Token::Fun as i64 || self.symbols[i].class == Token::Sys as i64
        })
    }

    /// Symbol of the library function a synthesized transfer calls.
    /// `None` where the name may not be assumed to be the library's
    /// (`-fno-builtin` / `-ffreestanding`), where `-finline-stringops`
    /// names it, where the unit declared no such function, or inside that
    /// function's own definition, where the call would be recursion.
    pub(in crate::c5::compiler) fn mem_transfer_lib_symbol(
        &self,
        op: crate::c5::ast::MemTransferOp,
    ) -> Option<usize> {
        let name = mem_transfer_lib_name(op);
        if self.library_name_is_opaque(name)
            || self.current_function_name == name
            || self.inline_stringops.has(name)
        {
            return None;
        }
        self.callable_symbol(name)
    }

    /// The symbol-table index of `name`, creating an unbound entry when
    /// the translation unit has not mentioned it. Reaching a name this
    /// way bypasses the preprocessor, so no macro of that name applies.
    pub(in crate::c5::compiler) fn resolve_symbol_named(&mut self, name: &str) -> usize {
        let bytes = name.as_bytes();
        let hash = crate::c5::lexer::hash_name(bytes);
        crate::c5::lexer::resolve_symbol(&mut self.symbols, &mut self.symbol_index, bytes, hash)
    }

    /// Redirect a builtin's library-function binding away from a
    /// unit-local inline definition of the same name.
    ///
    /// `__builtin_<fn>` denotes the library function, which has
    /// external linkage. An inline definition provides no external
    /// definition (C99 6.7.4p6), so it is not what the builtin names,
    /// and the body badc emits for it calls the builtin in turn --
    /// binding there leaves the body calling itself. A fortified header
    /// defining `memcmp` as a wrapper over `__builtin_memcmp` is the
    /// shape that reaches.
    ///
    /// The reference goes to the external name through a slot carrying
    /// only that reference. `.` cannot occur in a C identifier, so the
    /// slot collides with nothing the source can declare and ordinary
    /// lookups still find the inline definition; its assembler name is
    /// the library name, so the call relocates against the one external
    /// definition the program links.
    pub(super) fn builtin_library_symbol(&mut self, idx: usize) -> usize {
        let sym = &self.symbols[idx];
        if sym.class != Token::Fun as i64
            || sym.saw_static_decl
            || !crate::badc_codegen::symbol::inline_definition(sym, self.inline_model)
        {
            return idx;
        }
        let link_name = sym.link_name().to_string();
        let (type_, enum_tag, params) = (sym.type_, sym.incomplete_enum_tag, sym.fn_params());
        let slot = self.resolve_symbol_named(&alloc::format!("{link_name}.builtin"));
        let sym = &mut self.symbols[slot];
        if sym.class == 0 {
            sym.class = Token::Fun as i64;
            sym.type_ = type_;
            sym.incomplete_enum_tag = enum_tag;
            sym.set_fn_params(params);
            sym.asm_name = Some(link_name);
            sym.linkage = crate::badc_codegen::symbol::Linkage::External;
            sym.defined_here = false;
        }
        slot
    }

    /// Build the call a builtin falls back to where it declines to expand:
    /// the library function `name`, with the arguments already parsed. An
    /// undeclared library name reports the same "unknown function" the
    /// ordinary call path does, so the auto-include retry brings its header
    /// in.
    pub(in crate::c5::compiler) fn emit_builtin_libcall(
        &mut self,
        name: &str,
        args: &[crate::c5::ast::ExprId],
        ty: i64,
    ) -> Result<(), C5Error> {
        let callable = self.callable_symbol(name);
        let idx = match callable {
            Some(i) => i,
            // The `__builtin_` spelling stays callable in every mode.
            // Where the auto-include retry cannot declare the name, it is
            // declared here with the builtin's prototype and the
            // environment defines it at link time; otherwise the error
            // stands so the retry installs the header's own binding.
            None if self.auto_include_unavailable(name) => {
                let Some(i) = self.library_function_slot(name) else {
                    return Err(self.compile_err(
                        Code::UNDECLARED_IDENTIFIER,
                        format!("unknown function `{name}`"),
                    ));
                };
                i
            }
            None => {
                let suggestion = self.include_hint(name);
                return Err(self.compile_err(
                    Code::UNDECLARED_IDENTIFIER,
                    format!("unknown function `{name}`{suggestion}"),
                ));
            }
        };
        let idx = self.builtin_library_symbol(idx);
        self.symbols[idx].binding.was_referenced = true;
        self.flush_pending_stores();
        self.pending.last_emit_was_indirect_call = false;
        self.mark_emit_other();
        let callee_ty = self.symbols[idx].type_;
        let callee = self.ast_synthesize_callee(idx as u32, callee_ty);
        self.ast_acc = None;
        self.ast_emit_call(callee, args.iter().map(|a| Some(*a)).collect(), ty);
        self.ty = ty;
        Ok(())
    }

    /// GCC's fetch forms and the matching legacy __sync names. The
    /// operator position selects whether the old or the new value is used.
    fn atomic_fetch_kind(name: &str) -> Option<crate::c5::ast::AtomicKind> {
        use crate::c5::ast::AtomicKind::*;
        Some(match name {
            "__atomic_fetch_add" | "__sync_fetch_and_add" | "__c11_atomic_fetch_add" => FetchAdd,
            "__atomic_fetch_sub" | "__sync_fetch_and_sub" | "__c11_atomic_fetch_sub" => FetchSub,
            "__atomic_fetch_and" | "__sync_fetch_and_and" => FetchAnd,
            "__atomic_fetch_or" | "__sync_fetch_and_or" => FetchOr,
            "__atomic_fetch_xor" | "__sync_fetch_and_xor" => FetchXor,
            "__atomic_fetch_nand" | "__sync_fetch_and_nand" => FetchNand,
            "__atomic_fetch_min" | "__atomic_fetch_umin" => FetchMin,
            "__atomic_fetch_max" | "__atomic_fetch_umax" => FetchMax,
            "__atomic_add_fetch" | "__sync_add_and_fetch" => AddFetch,
            "__atomic_sub_fetch" | "__sync_sub_and_fetch" => SubFetch,
            "__atomic_and_fetch" | "__sync_and_and_fetch" => AndFetch,
            "__atomic_or_fetch" | "__sync_or_and_fetch" => OrFetch,
            "__atomic_xor_fetch" | "__sync_xor_and_fetch" => XorFetch,
            "__atomic_nand_fetch" | "__sync_nand_and_fetch" => NandFetch,
            "__atomic_min_fetch" | "__atomic_umin_fetch" => MinFetch,
            "__atomic_max_fetch" | "__atomic_umax_fetch" => MaxFetch,
            _ => return None,
        })
    }

    /// Parse an atomic builtin after its opening parenthesis. A dynamic
    /// memory order uses seq_cst. Compare-exchange combines the two orders
    /// and implements even a weak request with a strong exchange.
    pub(super) fn parse_gcc_atomic_builtin(
        &mut self,
        name: &str,
        id_idx: usize,
    ) -> Result<(), C5Error> {
        use crate::c5::ast::{AtomicKind, Expr, ExprId};
        let _ = id_idx;
        let mut args: Vec<ExprId> = Vec::new();
        let mut first_ty = 0i64;
        if self.lex.tk != ')' {
            loop {
                self.expr(Token::Assign as i64)?;
                if args.is_empty() {
                    first_ty = self.ty;
                }
                if let Some(a) = self.ast_acc {
                    args.push(a);
                }
                if self.lex.tk == ',' {
                    self.next()?;
                    continue;
                }
                break;
            }
        }
        if self.lex.tk != ')' {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("`{name}` -- malformed argument list"),
            ));
        }
        self.next()?;
        self.mark_emit_other();
        let int_ty = Ty::Int as i64;
        // The memory-order operand at `idx`, seq_cst when absent or not
        // a constant naming an order.
        let order_at = |this: &Self, idx: usize| {
            args.get(idx)
                .and_then(|a| this.expr_const_int(*a))
                .and_then(MemOrder::from_c11)
                .unwrap_or(MemOrder::SeqCst)
        };

        let c11 = name.starts_with("__c11_atomic_");
        let mut order_effects = Vec::new();
        if c11 || name.starts_with("__atomic_") {
            // Even a strong implementation must evaluate a weak flag with
            // side effects, along with all nonconstant memory orders.
            let (arity, trailing) = match name {
                "__atomic_is_lock_free" | "__atomic_always_lock_free" => (2, 0),
                "__atomic_thread_fence" | "__atomic_signal_fence" => (1, 1),
                "__atomic_load_n" | "__atomic_clear" | "__atomic_test_and_set" => (2, 1),
                "__atomic_exchange" => (4, 1),
                "__atomic_compare_exchange" | "__atomic_compare_exchange_n" => (6, 3),
                "__c11_atomic_init" => (2, 0),
                "__c11_atomic_is_lock_free" => (1, 0),
                "__c11_atomic_thread_fence" | "__c11_atomic_signal_fence" => (1, 1),
                "__c11_atomic_load" => (2, 1),
                "__c11_atomic_compare_exchange_strong" | "__c11_atomic_compare_exchange_weak" => {
                    (5, 2)
                }
                _ => (3, 1),
            };
            if args.len() != arity {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("`{name}` expects {arity} arguments"),
                ));
            }
            for &arg in &args[arity - trailing..] {
                if self.expr_const_int(arg).is_none() {
                    order_effects.push(arg);
                }
            }
        }
        // Clang's C11 operations take values. The compare-exchange
        // spellings omit GCC's weak argument. A strong exchange implements
        // both forms, with the success and failure orders left intact.
        let name = match name {
            "__c11_atomic_load" => "__atomic_load_n",
            "__c11_atomic_store" => "__atomic_store_n",
            "__c11_atomic_exchange" => "__atomic_exchange_n",
            "__c11_atomic_fetch_and" => "__atomic_fetch_and",
            "__c11_atomic_fetch_or" => "__atomic_fetch_or",
            "__c11_atomic_fetch_xor" => "__atomic_fetch_xor",
            "__c11_atomic_fetch_nand" => "__atomic_fetch_nand",
            "__c11_atomic_fetch_min" => "__atomic_fetch_min",
            "__c11_atomic_fetch_max" => "__atomic_fetch_max",
            "__c11_atomic_thread_fence" => "__atomic_thread_fence",
            "__c11_atomic_signal_fence" => "__atomic_signal_fence",
            "__c11_atomic_is_lock_free" => "__atomic_is_lock_free",
            _ => name,
        };

        // Fences (C11 7.17.4), no pointer operand. A relaxed fence has
        // no effect (7.17.4.1p4, 7.17.4.2p2) and lowers to nothing.
        if matches!(
            name,
            "__sync_synchronize" | "__atomic_thread_fence" | "__atomic_signal_fence"
        ) {
            use crate::badc_codegen::op::Intrinsic;
            let order = if name == "__sync_synchronize" {
                MemOrder::SeqCst
            } else {
                order_at(self, 0)
            };
            let kind = match (name == "__atomic_signal_fence", order) {
                (_, MemOrder::Relaxed) => None,
                (true, _) => Some(Intrinsic::AtomicSignalFence),
                (false, MemOrder::Acquire) => Some(Intrinsic::AtomicAcquireFence),
                (false, MemOrder::Release | MemOrder::AcqRel) => {
                    Some(Intrinsic::AtomicReleaseFence)
                }
                (false, MemOrder::SeqCst) => Some(Intrinsic::AtomicThreadFence),
            };
            let pos = self.ast_src_pos();
            let id = match kind {
                Some(kind) => self.ast.push_expr(
                    Expr::Intrinsic {
                        kind: kind as i64,
                        args: Vec::new(),
                        ty: int_ty,
                    },
                    pos,
                ),
                None => self.ast.push_expr(Expr::IntLit { val: 0, ty: int_ty }, pos),
            };
            self.ty = if c11 { void_ty() } else { int_ty };
            self.ast_acc = Some(id);
            for effect in order_effects {
                self.ast_emit_comma(effect, id, self.ty);
            }
            return Ok(());
        }

        // `__atomic_is_lock_free(size, ptr)` / `__atomic_always_lock_free`
        // (C11 7.17.5): a compile-time predicate, true for the widths that
        // lower to a lock-free instruction, 16 through the paired
        // compare-exchange. A size that is not a
        // constant, or one with no such form, reports false -- the caller
        // then takes its locked path, which is correct for every width.
        if matches!(name, "__atomic_is_lock_free" | "__atomic_always_lock_free") {
            let size = args.first().and_then(|a| self.expr_const_int(*a));
            if size.is_none() && c11 {
                let size = self.convert_operand(args[0], self.size_t_ty());
                let pos = self.ast_src_pos();
                self.ty = Ty::Bool as i64;
                self.ast_acc = Some(self.ast.push_expr(
                    Expr::Atomic {
                        kind: AtomicKind::IsLockFree,
                        args: alloc::vec![size],
                        elem_ty: int_ty,
                        ty: self.ty,
                        order: MemOrder::Relaxed,
                    },
                    pos,
                ));
                return Ok(());
            }
            let val = matches!(size, Some(1 | 2 | 4 | 8 | 16)) as i64;
            let pos = self.ast_src_pos();
            self.ty = if c11 { Ty::Bool as i64 } else { int_ty };
            let id = self.ast.push_expr(Expr::IntLit { val, ty: self.ty }, pos);
            self.ast_acc = Some(id);
            return Ok(());
        }

        // Every remaining form takes the atomic-object pointer first; its
        // pointee type drives the load / store / RMW width.
        if args.is_empty() || !is_pointer_ty(first_ty) {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("`{name}` first argument must be a pointer to the atomic object"),
            ));
        }
        let elem_ty = self.quals.pointee_ty(first_ty);
        // A generic operation on an ordinary object cannot assume the
        // padding or extra alignment of a corresponding _Atomic type.
        if matches!(
            name,
            "__atomic_load" | "__atomic_store" | "__atomic_exchange" | "__atomic_compare_exchange"
        ) && !self.quals.is_atomic_object_ty(elem_ty)
        {
            let size = self.size_of_type(elem_ty);
            if !matches!(size, 1 | 2 | 4 | 8 | 16) || self.align_of_type(elem_ty) < size {
                if !self.target.has_atomic_libcalls() {
                    return Err(self.compile_err(Code::UNSUPPORTED, format!(
                        "`{name}` requires a generic atomic runtime for this object on this target"
                    )));
                }
                self.atomic_generic_libcalls = true;
            }
        }
        let ptr = args[0];
        let val1 = args.get(1).copied();
        let val2 = args.get(2).copied();
        let pos = self.ast_src_pos();
        // The atomic object every form but a load writes is a modifiable
        // lvalue (C17 6.5.16p2); the generic load's result and the expected
        // value a compare-exchange writes back are `T *` parameters, so a
        // pointer to const discards its qualifier (6.5.16.1p1).
        if !matches!(name, "__atomic_load_n" | "__atomic_load") {
            self.require_modifiable(elem_ty, &format!("`{name}` write"))?;
        }
        let out_arg = match name {
            "__atomic_load" => Some(1),
            "__atomic_compare_exchange_n"
            | "__atomic_compare_exchange"
            | "__c11_atomic_compare_exchange_strong"
            | "__c11_atomic_compare_exchange_weak" => Some(1),
            "__atomic_exchange" => Some(2),
            _ => None,
        };
        let out_ty = out_arg
            .and_then(|i| args.get(i))
            .and_then(|a| crate::c5::ast::expr_ty(self.ast.expr(*a)));
        if let (Some(i), Some(ty)) = (out_arg, out_ty)
            && is_pointer_ty(ty)
            && self.quals.is_const_object_ty(self.quals.pointee_ty(ty))
        {
            let text = format!(
                "discards `const` qualifier from pointer target type in argument {} of `{name}`",
                i + 1
            );
            self.warn_at(Code::DISCARDED_QUALIFIERS, self.site(), text);
        }

        let seq = MemOrder::SeqCst;
        let rmw_order = |this: &Self| {
            if name.starts_with("__sync_") {
                seq
            } else {
                order_at(this, 2)
            }
        };
        let (kind, op_args, result_ty, order): (AtomicKind, Vec<ExprId>, i64, MemOrder) = match name
        {
            "__atomic_load_n" => (
                AtomicKind::Load,
                alloc::vec![ptr],
                elem_ty,
                order_at(self, 1).for_load(),
            ),
            "__atomic_store_n" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::Store,
                    alloc::vec![ptr, v],
                    int_ty,
                    order_at(self, 2).for_store(),
                )
            }
            "__c11_atomic_init" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::Init,
                    alloc::vec![ptr, v],
                    int_ty,
                    MemOrder::Relaxed,
                )
            }
            // Generic forms: the value moves through a pointer rather than
            // by value, so they work for any-size objects.
            "__atomic_load" => {
                let ret = self.require_gcc_arg(val1, name)?;
                (
                    AtomicKind::LoadInto,
                    alloc::vec![ptr, ret],
                    int_ty,
                    order_at(self, 2).for_load(),
                )
            }
            "__atomic_store" => {
                let v = self.require_gcc_arg(val1, name)?;
                (
                    AtomicKind::StoreFrom,
                    alloc::vec![ptr, v],
                    int_ty,
                    order_at(self, 2).for_store(),
                )
            }
            // A read-modify-write carries the order its `__atomic_*` form
            // names (any of the six, C11 7.17.7.2-7.17.7.5); a `__sync_*`
            // form is a full barrier, `__sync_lock_test_and_set` an
            // acquire barrier (gcc's documentation of the family).
            "__atomic_exchange_n" | "__sync_lock_test_and_set" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                let order = if name == "__atomic_exchange_n" {
                    order_at(self, 2)
                } else {
                    MemOrder::Acquire
                };
                (AtomicKind::Exchange, alloc::vec![ptr, v], elem_ty, order)
            }
            // `(p, expected, desired, weak, success, failure)`; a weak
            // exchange is lowered as a strong one, which C11 7.17.7.4p4
            // permits.
            // The generic forms pass the value through a pointer and
            // otherwise act as the `_n` forms do.
            "__atomic_compare_exchange" => {
                let exp = self.require_gcc_arg(val1, name)?;
                let des = self.require_gcc_arg(val2, name)?;
                let des = self.deref_node(des, elem_ty, pos);
                (
                    AtomicKind::CompareExchangeStrong,
                    alloc::vec![ptr, exp, des],
                    int_ty,
                    order_at(self, 4).with_failure(order_at(self, 5)),
                )
            }
            "__atomic_exchange" => {
                let v = self.require_gcc_arg(val1, name)?;
                let v = self.deref_node(v, elem_ty, pos);
                (
                    AtomicKind::Exchange,
                    alloc::vec![ptr, v],
                    elem_ty,
                    order_at(self, 3),
                )
            }
            "__atomic_compare_exchange_n"
            | "__c11_atomic_compare_exchange_strong"
            | "__c11_atomic_compare_exchange_weak" => {
                let success = if name == "__atomic_compare_exchange_n" {
                    4
                } else {
                    3
                };
                let exp = self.require_gcc_arg(val1, name)?;
                let des = self.gcc_atomic_value(val2, name, elem_ty)?;
                (
                    AtomicKind::CompareExchangeStrong,
                    alloc::vec![ptr, exp, des],
                    int_ty,
                    order_at(self, success).with_failure(order_at(self, success + 1)),
                )
            }
            "__sync_val_compare_and_swap" => {
                let old = self.gcc_atomic_value(val1, name, elem_ty)?;
                let new = self.gcc_atomic_value(val2, name, elem_ty)?;
                (
                    AtomicKind::SyncCasVal,
                    alloc::vec![ptr, old, new],
                    elem_ty,
                    seq,
                )
            }
            "__sync_bool_compare_and_swap" => {
                let old = self.gcc_atomic_value(val1, name, elem_ty)?;
                let new = self.gcc_atomic_value(val2, name, elem_ty)?;
                (
                    AtomicKind::SyncCasBool,
                    alloc::vec![ptr, old, new],
                    int_ty,
                    seq,
                )
            }
            // `__atomic_test_and_set(ptr, mo)` -- set the byte to 1 and
            // yield the prior contents (callers test for non-zero).
            "__atomic_test_and_set" => {
                let one = self.ast.push_expr(Expr::IntLit { val: 1, ty: int_ty }, pos);
                (
                    AtomicKind::Exchange,
                    alloc::vec![ptr, one],
                    elem_ty,
                    order_at(self, 1),
                )
            }
            // `__atomic_clear(ptr, mo)` / `__sync_lock_release(ptr)` --
            // store 0 to the object; the `__sync` form is a release.
            "__atomic_clear" | "__sync_lock_release" => {
                let order = if name == "__atomic_clear" {
                    order_at(self, 1).for_store()
                } else {
                    MemOrder::Release
                };
                let zero = self.ast.push_expr(Expr::IntLit { val: 0, ty: int_ty }, pos);
                (AtomicKind::Store, alloc::vec![ptr, zero], int_ty, order)
            }
            _ => {
                let Some(kind) = Self::atomic_fetch_kind(name) else {
                    return Err(self.compile_err(
                        Code::UNSUPPORTED,
                        format!("`{name}` -- unsupported atomic builtin"),
                    ));
                };
                let arithmetic = matches!(
                    kind,
                    AtomicKind::FetchAdd
                        | AtomicKind::FetchSub
                        | AtomicKind::AddFetch
                        | AtomicKind::SubFetch
                );
                let extrema = matches!(
                    kind,
                    AtomicKind::FetchMax
                        | AtomicKind::FetchMin
                        | AtomicKind::MaxFetch
                        | AtomicKind::MinFetch
                );
                if (is_floating_scalar(elem_ty) && !(arithmetic || extrema))
                    || (is_struct_value_ty(elem_ty) && !self.is_int128_ty(elem_ty))
                {
                    return Err(self.compile_err(
                        Code::INVALID_ARGUMENTS,
                        format!("invalid operand type for `{name}`"),
                    ));
                }
                let v = if c11 && arithmetic {
                    self.c11_atomic_operand(val1, name, elem_ty)?
                } else {
                    self.gcc_atomic_value(val1, name, elem_ty)?
                };
                (kind, alloc::vec![ptr, v], elem_ty, rmw_order(self))
            }
        };

        let result_ty = match kind {
            AtomicKind::CompareExchangeStrong if c11 => Ty::Bool as i64,
            AtomicKind::Init | AtomicKind::Store if c11 => void_ty(),
            _ => result_ty,
        };
        self.ty = result_ty;
        // Explicit unsigned extrema compare the object's bit pattern.
        let op_ty = if name.contains("_umin") || name.contains("_umax") {
            unsigned_ty(elem_ty)
        } else {
            elem_ty
        };
        let id = self.ast.push_expr(
            Expr::Atomic {
                kind,
                args: op_args,
                elem_ty: op_ty,
                ty: if op_ty == elem_ty { result_ty } else { op_ty },
                order,
            },
            pos,
        );
        let id = if op_ty == elem_ty {
            id
        } else {
            // The signedness override selects only the comparison. The
            // builtin returns the original object's type, even for a byte.
            self.ast.push_expr(
                Expr::Cast {
                    child: id,
                    to_ty: elem_ty,
                },
                pos,
            )
        };
        // The generic exchange writes the old value through its third
        // pointer and yields nothing.
        let id = if name == "__atomic_exchange" {
            let ret = self.require_gcc_arg(args.get(2).copied(), name)?;
            let lhs = self.deref_node(ret, elem_ty, pos);
            self.ty = void_ty();
            self.ast.push_expr(
                Expr::Assign {
                    lhs,
                    rhs: id,
                    ty: elem_ty,
                },
                pos,
            )
        } else {
            id
        };
        self.ast_acc = Some(id);
        for effect in order_effects.into_iter().rev() {
            self.ast_emit_comma(effect, self.ast_acc.unwrap(), self.ty);
        }
        Ok(())
    }

    /// The SVE value of type `ty` an assignment, initializer, argument or
    /// return reads, including a selection or sequence of SVE values.
    pub(in crate::c5::compiler) fn parse_sve_operand(
        &mut self,
        ty: i64,
        what: &str,
    ) -> Result<crate::c5::ast::ExprId, C5Error> {
        self.expr_or_void(Token::Assign as i64)?;
        self.check_sve_operand(ty, what)
    }

    /// [`Self::parse_sve_operand`] of the expression just parsed.
    fn check_sve_operand(
        &mut self,
        ty: i64,
        what: &str,
    ) -> Result<crate::c5::ast::ExprId, C5Error> {
        use crate::c5::ast::{Expr, UnOp};
        self.reject_void_value(self.ty)?;
        if crate::badc_codegen::types::strip_unsigned(self.ty)
            != crate::badc_codegen::types::strip_unsigned(ty)
        {
            let (l, r) = (
                self.quals.format_type(ty, &self.structs),
                self.quals.format_type(self.ty, &self.structs),
            );
            return Err(self.compile_err(
                Code::INCOMPATIBLE_TYPES,
                format!("types differ in the {what} (lhs={l}, rhs={r})"),
            ));
        }
        let id = self
            .ast_acc
            .ok_or_else(|| self.compile_err(Code::SYNTAX, "expression expected"))?;
        match self.ast.exprs[id as usize] {
            Expr::VlaBase { .. }
            | Expr::Assign { .. }
            | Expr::Ternary { .. }
            | Expr::Comma { .. }
            | Expr::Call { .. }
            | Expr::Simd { .. }
            | Expr::Unary {
                op: UnOp::Deref, ..
            } => Ok(id),
            _ => Err(self.compile_err(
                Code::INVALID_OPERANDS,
                format!(
                    "an SVE value of this form, which badc does not compile yet, in the {what}"
                ),
            )),
        }
    }

    /// The builtin a call on `id_idx` lowers to, or `None` for a call to
    /// a declared function. A name bound to a real function is not a
    /// builtin, except that a registered intrinsic or a value builtin is
    /// lowered whatever the name is bound to.
    pub(super) fn builtin_call(&self, id_idx: usize) -> Option<BuiltinCall> {
        let name = self.symbols[id_idx].name.as_str();
        if let Some(kind) = crate::c5::compiler::value_builtin::ValueBuiltin::of(name) {
            return Some(BuiltinCall::Value(kind));
        }
        if self.is_call_site_intrinsic(name) {
            return Some(BuiltinCall::Ms);
        }
        let class = self.symbols[id_idx].class;
        let intrinsic_id = self.pp_intrinsics.get(name).copied();
        let not_real_fn = class != Token::Fun as i64 && class != Token::Sys as i64;
        // The library `memcpy`, `memmove` and `memset` lower as their
        // builtins unless `-fno-builtin`; a definition in the unit, a
        // fortified wrapper among them, is called.
        let library = |name| {
            !not_real_fn
                && !self.library_name_is_opaque(name)
                && !self.symbols[id_idx].defined_here
                && self.current_function_name != name
                && self.symbols[id_idx].params().len() == 3
        };
        if let Some(op) = library_mem_transfer_op(name)
            && library(name)
        {
            return Some(BuiltinCall::MemTransfer(op));
        }
        // `memcmp` expands only where `-finline-stringops` names it.
        if self.inline_stringops.has("memcmp")
            && (name == "__builtin_memcmp" || (name == "memcmp" && library(name)))
        {
            return Some(BuiltinCall::MemCompare);
        }
        if not_real_fn {
            if let Some(op) = crate::badc_codegen::simd::lookup(name) {
                return Some(BuiltinCall::Simd(op));
            }
            if let Some(op) = mem_transfer_op(name) {
                return Some(BuiltinCall::MemTransfer(op));
            }
            match name {
                "__builtin_choose_expr" => return Some(BuiltinCall::ChooseExpr),
                "__builtin_shufflevector" => return Some(BuiltinCall::ShuffleVector),
                "__builtin_constant_p" => return Some(BuiltinCall::ConstantP),
                "__builtin_has_attribute" => return Some(BuiltinCall::HasAttribute),
                "__builtin_os_log_format" => return Some(BuiltinCall::OsLog(false)),
                "__builtin_os_log_format_buffer_size" => return Some(BuiltinCall::OsLog(true)),
                // GCC lets the dynamic form's value vary at run time; the
                // translation-time answer is one such value.
                "__builtin_object_size" | "__builtin_dynamic_object_size" => {
                    return Some(BuiltinCall::ObjectSize);
                }
                "__builtin_add_overflow" | "__builtin_sub_overflow" | "__builtin_mul_overflow" => {
                    return Some(BuiltinCall::Overflow);
                }
                _ => {}
            }
            if typed_overflow_builtin(name).is_some() {
                return Some(BuiltinCall::Overflow);
            }
            if name.starts_with("__atomic_")
                || name.starts_with("__sync_")
                || name.starts_with("__c11_atomic_")
            {
                return Some(BuiltinCall::GccAtomic);
            }
        }
        intrinsic_id.map(BuiltinCall::Intrinsic)
    }

    pub(super) fn parse_intrinsic_call(
        &mut self,
        id_idx: usize,
        intrinsic_id: i64,
    ) -> Result<(), C5Error> {
        use crate::badc_codegen::op::Intrinsic;
        let is = |k: Intrinsic| intrinsic_id == k as i64;
        let fn_name = self.symbols[id_idx].name.clone();
        let call_at = self.lvalue_at;
        // `__builtin_trap()` and `__c5_establisher_frame()` are the
        // nullary intrinsics; every other one needs at least one argument.
        let nullary = is(Intrinsic::Trap)
            || is(Intrinsic::EstablisherFrame)
            || is(Intrinsic::SpEntry)
            || is(Intrinsic::VaArgPack)
            || is(Intrinsic::VaArgPackLen);
        if self.lex.tk == ')' && !nullary {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("too few arguments to `{fn_name}` (expected at least 1, got 0)"),
            ));
        }
        let IntrinsicOperands {
            args: ast_intrinsic_args,
            va_arg_result_ty,
            frame_walk_levels,
            walked_return_slot,
        } = self.parse_intrinsic_operands(intrinsic_id, &fn_name)?;
        if self.lex.tk != ')' {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("too many arguments to `{fn_name}`"),
            ));
        }
        self.next()?;
        self.mark_emit_other();
        // The alloca arena is placed at function end, below every local
        // declared after this point.
        if is(Intrinsic::Alloca) {
            self.uses_alloca_in_current_fn = true;
        }
        self.ty = self.intrinsic_result_ty(intrinsic_id);
        let intr_ty = self.ty;
        let pos = self.ast_src_pos();
        // A walked return address starts from the frame address.
        let node_kind = if walked_return_slot {
            Intrinsic::FrameAddress as i64
        } else {
            intrinsic_id
        };
        let id = self.ast.push_expr(
            crate::c5::ast::Expr::Intrinsic {
                kind: node_kind,
                args: ast_intrinsic_args,
                ty: intr_ty,
            },
            pos,
        );
        self.ast_acc = Some(id);
        if is(Intrinsic::VaArgPack) || is(Intrinsic::VaArgPackLen) {
            self.require_variadic_function(&fn_name)?;
        }
        if is(Intrinsic::VaArgPack) {
            self.pending_arg_pack = Some((id, self.lex.line));
        }
        if is(Intrinsic::Trap) && fn_name == "__builtin_unreachable" {
            self.sanitize_unreachable(id, call_at);
        }
        // `__builtin_va_arg` yields the argument as a value of `T`: the slot
        // address the intrinsic returns is read through a pointer to the type
        // the caller passed, then converted to `T`.
        if let Some((res_ty, res_fn)) = va_arg_result_ty {
            if let Some(child) = self.ast_acc {
                self.ast_emit_cast(child, self.ptr_level(res_ty));
            }
            if !(is_struct_value_ty(res_ty)) {
                self.mark_emit_scalar_load();
            }
            self.ty = res_ty;
            self.ast_apply_unary(crate::c5::ast::UnOp::Deref);
            // The value has the type the call names, its function type
            // included (C99 7.15.1.1p2).
            if let (Some((f, depth)), Some(id)) = (res_fn, self.ast_acc) {
                self.set_expr_fn(id, f, depth);
            }
        }
        // A frame record holds the caller's frame pointer at offset 0, so
        // each level above 0 is one load through the level below; the
        // return-address form then reads the return slot of the record
        // reached, as the level-0 intrinsic does.
        let void_ptr_ty = crate::badc_codegen::types::void_ptr_ty();
        for _ in 0..frame_walk_levels {
            if let Some(child) = self.ast_acc {
                self.ast_emit_cast(child, self.ptr_level(void_ptr_ty));
            }
            self.mark_emit_scalar_load();
            self.ty = void_ptr_ty;
            self.ast_apply_unary(crate::c5::ast::UnOp::Deref);
        }
        if walked_return_slot && let Some(walked) = self.ast_acc {
            let pos = self.ast_src_pos();
            let id = self.ast.push_expr(
                crate::c5::ast::Expr::Intrinsic {
                    kind: Intrinsic::ReturnAddress as i64,
                    args: alloc::vec![walked],
                    ty: void_ptr_ty,
                },
                pos,
            );
            self.ast_acc = Some(id);
            self.ty = void_ptr_ty;
        }
        Ok(())
    }

    /// The operands of an intrinsic call, parsed in source order with the
    /// conversions the intrinsic's operand types call for.
    fn parse_intrinsic_operands(
        &mut self,
        intrinsic_id: i64,
        fn_name: &str,
    ) -> Result<IntrinsicOperands, C5Error> {
        use crate::badc_codegen::op::Intrinsic;
        let is = |k: Intrinsic| intrinsic_id == k as i64;
        let intr_kind = crate::badc_codegen::op::Intrinsic::from_i64(intrinsic_id);
        let is_fp_unary = intr_kind.is_some_and(|i| i.is_fp_unary());
        let is_int_bit_unary = intr_kind.is_some_and(|i| i.is_int_bit_unary());
        let is_bit_unary_64 = intr_kind.is_some_and(|i| i.is_bit_unary_64());
        let is_bswap = intr_kind.is_some_and(|i| i.is_bswap());
        let mut va_arg_result_ty: Option<(i64, Option<(FnType, i64)>)> = None;
        let mut frame_walk_levels: i64 = 0;
        let mut walked_return_slot = false;
        let mut ast_intrinsic_args: alloc::vec::Vec<crate::c5::ast::ExprId> =
            alloc::vec::Vec::new();
        if is(Intrinsic::Trap)
            || is(Intrinsic::EstablisherFrame)
            || is(Intrinsic::SpEntry)
            || is(Intrinsic::VaArgPack)
            || is(Intrinsic::VaArgPackLen)
        {
            // No arguments.
        } else if is(Intrinsic::Fma) || is(Intrinsic::Fmaf) {
            // C99 7.12.13.1 `fma` / `fmaf`: three operands in the result
            // precision, lowered to one `Inst::Fma`.
            let elem_ty = if is(Intrinsic::Fmaf) {
                Ty::Float as i64
            } else {
                Ty::Double as i64
            };
            let mut count = 0;
            loop {
                self.parse_converted_operand(elem_ty, &mut ast_intrinsic_args, fn_name, count)?;
                count += 1;
                if self.lex.tk == ',' {
                    self.next()?;
                    continue;
                }
                break;
            }
            if count != 3 {
                let few = if count < 3 { "few" } else { "many" };
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("too {few} arguments to `{fn_name}` (expected 3, got {count})"),
                ));
            }
        } else if is_fp_unary {
            // One floating operand in the result precision, lowered to the
            // hardware instruction.
            let elem_ty = if intr_kind.is_some_and(|i| i.is_single_precision()) {
                Ty::Float as i64
            } else {
                Ty::Double as i64
            };
            self.parse_converted_operand(elem_ty, &mut ast_intrinsic_args, fn_name, 0)?;
        } else if is_int_bit_unary || is_bswap {
            // `__builtin_clz` / `ctz` / `popcount` and `__builtin_bswap*`: one
            // integer operand, zero-extended to the operation width so the count
            // or byte reversal covers exactly that width.
            let is_clrsb = intr_kind.is_some_and(|i| i.is_clrsb());
            let elem_ty = if is_bswap {
                let base = match intr_kind {
                    Some(crate::badc_codegen::op::Intrinsic::Bswap16) => Ty::Short as i64,
                    Some(crate::badc_codegen::op::Intrinsic::Bswap64) => Ty::LongLong as i64,
                    _ => Ty::Int as i64,
                };
                unsigned_ty(base)
            } else if is_clrsb {
                // clrsb counts sign bits: the operand is signed,
                // so sign-extend into the register.
                if is_bit_unary_64 {
                    Ty::LongLong as i64
                } else {
                    Ty::Int as i64
                }
            } else if is_bit_unary_64 {
                unsigned_ty(Ty::LongLong as i64)
            } else {
                unsigned_ty(Ty::Int as i64)
            };
            let (start, before) = (self.lex.position(), self.operator_at);
            self.parse_converted_operand(elem_ty, &mut ast_intrinsic_args, fn_name, 0)?;
            let clz = match intr_kind {
                Some(Intrinsic::Clz | Intrinsic::Clzll) => Some(true),
                Some(Intrinsic::Ctz | Intrinsic::Ctzll) => Some(false),
                _ => None,
            };
            if let (Some(clz), Some(&arg)) = (clz, ast_intrinsic_args.last()) {
                // The operand's location: an operator's for an
                // operation, else where it begins.
                let operation = match self.ast.expr(arg) {
                    crate::c5::ast::Expr::Cast { child, .. } => matches!(
                        self.ast.expr(*child),
                        crate::c5::ast::Expr::Binary { .. }
                            | crate::c5::ast::Expr::CheckedArith { .. }
                            | crate::c5::ast::Expr::CompoundAssign { .. }
                    ),
                    _ => false,
                };
                let at = if operation && self.operator_at != before {
                    self.operator_at
                } else {
                    start
                };
                self.sanitize_builtin(arg, clz, at);
            }
        } else if is(Intrinsic::VaArg) {
            va_arg_result_ty = Some(self.parse_va_arg_operands(fn_name, &mut ast_intrinsic_args)?);
        } else if is(Intrinsic::VaStart) || is(Intrinsic::VaCopy) {
            if is(Intrinsic::VaStart) {
                self.require_variadic_function("va_start")?;
            }
            // The `va_list`, then the rightmost fixed parameter (`va_start`, C99
            // 7.15.1.4) or the source `va_list` (`va_copy`), both as addresses.
            // Both macros write the first (C17 6.5.16p2).
            let at = self.site();
            self.expr(Token::Assign as i64)?;
            // An array `va_list` (System V x86-64) decays to its element's address.
            let va_ty = if is_struct_ty(self.ty) && struct_ptr_depth(self.ty) > 0 {
                self.quals.pointee_ty(self.ty)
            } else {
                self.ty
            };
            self.require_modifiable(va_ty, &format!("`{fn_name}` operand"))?;
            let list = self.va_list_operand(fn_name, at)?;
            if is(Intrinsic::VaStart) {
                self.require_own_va_list(fn_name, list, at)?;
            }
            if let Some(a) = self.ast_acc {
                ast_intrinsic_args.push(a);
            }
            self.ast_psh();
            if self.lex.tk != ',' {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("intrinsic `{fn_name}` takes two operands"),
                ));
            }
            self.next()?;
            let at = self.site();
            self.expr(Token::Assign as i64)?;
            let mut copied = None;
            if is(Intrinsic::VaCopy) {
                let from = self.va_list_operand(fn_name, at)?;
                if from != list {
                    return Err(self.compile_err_at(
                        Code::INCOMPATIBLE_TYPES,
                        at.line,
                        format!("the operands of `{fn_name}` are lists of two calling conventions"),
                    ));
                }
                copied = self.foreign_va_list(list).map(|form| match form {
                    VaListX64::SysV => 24,
                    VaListX64::Ms => 8,
                });
            } else {
                self.check_va_start_operand(self.ast_acc, at);
                self.va_operand_take_address();
            }
            if let Some(a) = self.ast_acc {
                ast_intrinsic_args.push(a);
            }
            if let Some(size) = copied {
                ast_intrinsic_args.push(self.ast_emit_int_lit(size, Ty::Int as i64));
            }
        } else if is(Intrinsic::VaEnd) {
            let at = self.site();
            self.expr(Token::Assign as i64)?;
            self.va_list_operand(fn_name, at)?;
            if let Some(a) = self.ast_acc {
                ast_intrinsic_args.push(a);
            }
        } else if is(Intrinsic::LongjmpAArch64) {
            // `env` is pushed and `val` left in the accumulator for the AArch64
            // lowering.
            self.expr(Token::Assign as i64)?;
            if let Some(a) = self.ast_acc {
                ast_intrinsic_args.push(a);
            }
            self.ast_psh();
            if self.lex.tk != ',' {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("intrinsic `{fn_name}` takes (env, val)"),
                ));
            }
            self.next()?;
            self.expr(Token::Assign as i64)?;
            // C99 7.13.2.1: `val` is an `int`.
            self.convert_assign_rhs(Ty::Int as i64);
            if let Some(a) = self.ast_acc {
                ast_intrinsic_args.push(a);
            }
        } else if is(Intrinsic::FrameAddress) || is(Intrinsic::ReturnAddress) {
            // The operand is the number of frames to walk up: level 0 reads
            // this function's own frame record.
            let level = self.parse_frame_level(fn_name)?;
            if level > 0 {
                frame_walk_levels = level;
                walked_return_slot = is(Intrinsic::ReturnAddress);
            }
        } else if is(Intrinsic::WasmMemorySize) {
            self.parse_converted_operand(Ty::Int as i64, &mut ast_intrinsic_args, fn_name, 0)?;
        } else if is(Intrinsic::WasmMemoryGrow) {
            self.parse_converted_operand(Ty::Int as i64, &mut ast_intrinsic_args, fn_name, 0)?;
            if self.lex.tk != ',' {
                return Err(self.compile_err(
                    Code::INVALID_ARGUMENTS,
                    format!("intrinsic `{fn_name}` takes two operands"),
                ));
            }
            self.next()?;
            let size_ty = self.size_t_ty();
            self.parse_converted_operand(size_ty, &mut ast_intrinsic_args, fn_name, 1)?;
        } else {
            self.expr(Token::Assign as i64)?;
            // The remaining intrinsics take an integer or pointer operand: a
            // floating or 128-bit one converts to a 64-bit integer.
            if is_floating_scalar(self.ty) || self.is_int128_ty(self.ty) {
                self.convert_assign_rhs(Ty::LongLong as i64);
            }
            if let Some(a) = self.ast_acc {
                ast_intrinsic_args.push(a);
            }
        }
        Ok(IntrinsicOperands {
            args: ast_intrinsic_args,
            va_arg_result_ty,
            frame_walk_levels,
            walked_return_slot,
        })
    }

    /// One operand converted to `to_ty` (C99 6.3.1.4 / 6.3.1.5), so the
    /// node sees operands of the width it computes in.
    fn parse_converted_operand(
        &mut self,
        to_ty: i64,
        args: &mut alloc::vec::Vec<crate::c5::ast::ExprId>,
        fn_name: &str,
        index: usize,
    ) -> Result<(), C5Error> {
        let at = self.site();
        self.expr(Token::Assign as i64)?;
        // C99 6.5.2.2p7: the operand converts as if by assignment to the
        // builtin's parameter type.
        let zero = self.value_is_null_pointer_constant();
        let lax = self.lax_vectors;
        if let Some(m) = self.type_warning_with_flags(to_ty, self.ty, zero, false, lax) {
            let want = self.quals.format_type(to_ty, &self.structs);
            let got = self.quals.format_type(self.ty, &self.structs);
            let (reason, n) = (m.reason, index + 1);
            let text = format!("{reason} in argument {n} of `{fn_name}` (param={want}, arg={got})");
            if m.no_conversion {
                return Err(self.compile_err_at(Code::INCOMPATIBLE_TYPES, at.line, text));
            }
            self.report_mismatch(&m, at, text)?;
        }
        if let Some(child) = self.ast_acc {
            let pos = self.ast_src_pos();
            let cast_id = self
                .ast
                .push_expr(crate::c5::ast::Expr::Cast { child, to_ty }, pos);
            args.push(cast_id);
        }
        Ok(())
    }

    /// The `va_arg` class of a `long double` passed as its image, by its
    /// classification: memory on System V, a vector register on AAPCS64.
    fn long_double_va_kind(&self, conv: CallConv, ty: i64) -> Option<u8> {
        use crate::badc_codegen::abi_classify::{AggClass, RegClass, classify_aggregate};
        use crate::badc_codegen::aggregate::{LongDoubleAbi, long_double_abi};
        if !crate::badc_codegen::types::is_long_double_scalar(ty) {
            return None;
        }
        let LongDoubleAbi::Bytes(desc) = long_double_abi(self.target, conv) else {
            return None;
        };
        let abi = self.target.abi_for(conv);
        match classify_aggregate(&desc, abi, false) {
            AggClass::ByStack => Some(crate::badc_codegen::op::VaArgDesc::MEMORY),
            AggClass::Regs(c) if c == [RegClass::Vector] => {
                Some(crate::badc_codegen::op::VaArgDesc::VECTOR)
            }
            _ => None,
        }
    }

    /// The `va_arg` class of an aggregate `ty` on a System V `va_list`
    /// (3.5.7): MEMORY for one passed in memory, FLOAT or VECTOR for one in a
    /// single SSE or whole vector register, which its save slot holds as it
    /// lies, EIGHTBYTES with the class of each eightbyte for any other in
    /// registers whose eightbytes are not all INTEGER, `None` otherwise --
    /// whole INTEGER eightbytes lie in order in the general-register area.
    fn sysv_va_arg_eightbytes(&self, conv: CallConv, ty: i64) -> Option<(u8, u8)> {
        use crate::badc_codegen::abi_classify::{
            AggClass, RegClass, classify_aggregate, register_slots,
        };
        use crate::badc_codegen::op::VaArgDesc;
        let abi = self.target.abi_for(conv);
        if !abi.sysv_host_variadic() || !is_struct_value_ty(ty) || is_vector_ty(&self.structs, ty) {
            return None;
        }
        let desc =
            crate::c5::compiler::host_abi_agg_desc_conv(&self.structs, self.target, conv, ty)?;
        let AggClass::Regs(classes) = classify_aggregate(&desc, abi, false) else {
            return Some((VaArgDesc::MEMORY, 0));
        };
        match classes.as_slice() {
            [RegClass::Sse] => return Some((VaArgDesc::FLOAT, 0)),
            [RegClass::Vector] => return Some((VaArgDesc::VECTOR, 0)),
            // A ymm register takes a named argument only.
            [RegClass::Vector256] => return Some((VaArgDesc::MEMORY, 0)),
            c if c.iter().all(|c| *c == RegClass::Integer)
                && c.len() == desc.size.div_ceil(8) as usize =>
            {
                return None;
            }
            _ => {}
        }
        let codes = register_slots(&classes).fold(0u8, |codes, (class, off)| {
            let k = 2 * (off / 8);
            codes
                | match class {
                    RegClass::Integer => VaArgDesc::EB_INTEGER << k,
                    RegClass::Sse => VaArgDesc::EB_SSE << k,
                    RegClass::Vector => VaArgDesc::EB_SSE << k | VaArgDesc::EB_SSEUP << (k + 2),
                    _ => 0,
                }
        });
        Some((VaArgDesc::EIGHTBYTES, codes))
    }

    /// Reduces the `va_list` operand of `fn_name` just parsed to the address of
    /// its storage. Returns its form where the target has two.
    fn va_list_operand(&mut self, fn_name: &str, at: Site) -> Result<Option<VaListX64>, C5Error> {
        let form = self.va_list_form(self.ty);
        if let Some(takes) = crate::c5::preprocessor::builtins::va_list_form(fn_name)
            && form != Some(takes)
        {
            let ty = self.quals.format_type(self.ty, &self.structs);
            let text = format!("`{fn_name}` takes a `{}`, not `{ty}`", va_list_name(takes));
            return Err(self.compile_err_at(Code::INCOMPATIBLE_TYPES, at.line, text));
        }
        self.va_list_operand_address();
        Ok(form)
    }

    /// `form` where it is not the one of the current function's convention.
    fn foreign_va_list(&self, form: Option<VaListX64>) -> Option<VaListX64> {
        form.filter(|_| form != VaListX64::of(self.target, self.current_func_conv))
    }

    /// `va_start` initializes the list of the function it appears in, whose
    /// form on x86-64 is the one of its convention.
    pub(in crate::c5::compiler) fn require_own_va_list(
        &self,
        fn_name: &str,
        form: Option<VaListX64>,
        at: Site,
    ) -> Result<(), C5Error> {
        let own = VaListX64::of(self.target, self.current_func_conv);
        let (Some(foreign), Some(own)) = (self.foreign_va_list(form), own) else {
            return Ok(());
        };
        let native = VaListX64::of(self.target, CallConv::Target) == Some(own);
        let name = if native { "va_list" } else { va_list_name(own) };
        let convention = |form| match form {
            VaListX64::SysV => "System V",
            VaListX64::Ms => "Microsoft x64",
        };
        Err(self.compile_err_at(
            Code::INVALID_ARGUMENTS,
            at.line,
            format!(
                "`{fn_name}` of a {} list in a function with the {} convention, \
                 which takes a `{name}`",
                convention(foreign),
                convention(own)
            ),
        ))
    }

    /// C99 7.15.1.4p1: `va_start` reaches the variable arguments of the
    /// function it appears in, so that function's parameter list ends in
    /// `...`. It is rejected anywhere else, in every spelling.
    pub(in crate::c5::compiler) fn require_variadic_function(
        &self,
        what: &str,
    ) -> Result<(), C5Error> {
        if self.current_func_variadic {
            return Ok(());
        }
        Err(self.compile_err(
            Code::INVALID_ARGUMENTS,
            format!("`{what}` used in function with fixed arguments"),
        ))
    }

    /// GCC: `__builtin_va_arg_pack()` is the last argument of a call, past a
    /// variadic prototype's named parameters (`tail`), and is not converted.
    pub(super) fn take_arg_pack(&mut self, tail: bool) -> Result<bool, C5Error> {
        let Some((pack, line)) = self.pending_arg_pack.take() else {
            return Ok(false);
        };
        if self.ast_acc == Some(pack) && self.lex.tk == ')' && tail {
            return Ok(true);
        }
        Err(self.compile_err_at(
            Code::INVALID_ARGUMENTS,
            line,
            "`__builtin_va_arg_pack()` is valid only as the last argument of a call, \
             past the named parameters of a variadic prototype",
        ))
    }

    /// `-Wvarargs` on `va_start`'s second operand, read through casts and
    /// parentheses: C99 7.15.1.4p4 makes it undefined
    /// unless the operand is the last named parameter, neither `register`
    /// nor of a type the default argument promotions change.
    pub(in crate::c5::compiler) fn check_va_start_operand(
        &mut self,
        operand: Option<crate::c5::ast::ExprId>,
        at: crate::badc_codegen::diag::Site,
    ) {
        use crate::c5::ast::Expr;
        let mut node = operand;
        while let Some(&Expr::Cast { child, .. }) = node.map(|id| self.ast.expr(id)) {
            node = Some(child);
        }
        let named = node.and_then(|id| match *self.ast.expr(id) {
            Expr::Ident {
                sym, class, val, ..
            } if class == Token::Loc as i64 => Some((sym as usize, val)),
            _ => None,
        });
        let text = match (named, self.current_func_last_param) {
            (Some(at), Some((sym, slot, register))) if at == (sym, slot) => {
                let name = &self.symbols[sym].name;
                let ty = self.symbols[sym].type_;
                if register {
                    format!("`va_start` on `{name}`, declared `register`, is undefined")
                } else if crate::badc_codegen::types::argument_promotion(ty).is_some() {
                    let t = self.quals.format_type(ty, &self.structs);
                    format!(
                        "`va_start` on `{name}` of type `{t}`, which the default argument \
                         promotions change, is undefined"
                    )
                } else {
                    return;
                }
            }
            _ => String::from("second operand of `va_start` is not the last named parameter"),
        };
        self.warn_at(Code::VARARGS, at, text);
    }

    /// The operands of `__builtin_va_arg(ap, T)`: the `va_list` address
    /// and the packed descriptor of `T`. Returns `T`.
    fn parse_va_arg_operands(
        &mut self,
        fn_name: &str,
        args: &mut alloc::vec::Vec<crate::c5::ast::ExprId>,
    ) -> Result<(i64, Option<(FnType, i64)>), C5Error> {
        // The first operand is reduced to the `va_list`'s storage address;
        // the second is the packed `VaArgDesc`.
        let at = self.site();
        self.expr(Token::Assign as i64)?;
        let form = self.va_list_operand(fn_name, at)?;
        if let Some(a) = self.ast_acc {
            args.push(a);
        }
        if self.lex.tk != ',' {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("intrinsic `{fn_name}` takes (ap, type)"),
            ));
        }
        self.next()?;
        if !self.lex_is_type_start() {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("intrinsic `{fn_name}` second operand must be a type name"),
            ));
        }
        let at = self.site();
        let type_name = self.parse_type_name()?;
        let arg_ty = type_name.ty;
        let is_pointer = type_name.ptr_levels > 0;
        // C99 7.15.1.1p2: the next argument arrived promoted, so a type the
        // promotions change never matches it (`-Wvarargs`).
        if let Some(promoted) =
            crate::badc_codegen::types::argument_promotion(arg_ty).filter(|_| !is_pointer)
        {
            let t = self.quals.format_type(arg_ty, &self.structs);
            let p = self.quals.format_type(promoted, &self.structs);
            let text = format!(
                "`va_arg` of type `{t}` is undefined: the argument arrives promoted to `{p}`"
            );
            self.warn_at(Code::VARARGS, at, text);
        }
        let arg_fn = self.type_name_fn(type_name);
        // C99 7.15.1.1p2: the type is an object type a pointer to which is
        // spelled by adding `*`.
        self.require_complete_value(arg_ty, Code::INVALID_ARGUMENTS, |t| {
            format!("second operand of `{fn_name}` has incomplete type `{t}`")
        })?;
        let size = self.size_of_type(arg_ty) as i64;
        // C99 6.5.2.2p6: a floating argument past the promotions is `double`
        // and rides the fp save area; a pointer or integer the gp save area.
        // A 64- or 128-bit vector rides the fp save area too, one whole
        // register per argument (System V AMD64 psABI 3.2.3, AAPCS64 6.4.2
        // C.1), which the third class selects.
        use crate::badc_codegen::aggregate::va_arg_align;
        use crate::badc_codegen::op::VaArgDesc;
        // The arguments of a list arrived by the convention it belongs to.
        let conv = form.map_or(CallConv::Target, VaListX64::conv);
        let by_ref = !is_pointer
            && crate::badc_codegen::aggregate::passes_by_reference(
                &self.structs,
                self.target,
                conv,
                arg_ty,
                true,
            );
        // AAPCS64 B.4 saves a homogeneous aggregate's elements one per
        // 16-byte slot of the `__va_list` vector area; a read composes them in
        // a temporary. A lone vector is read in place.
        let homogeneous = if !is_pointer
            && is_struct_value_ty(arg_ty)
            && !is_vector_ty(&self.structs, arg_ty)
            && self.target.abi().aarch64_host_variadic()
        {
            crate::badc_codegen::aggregate::homogeneous_aggregate(
                &self.structs,
                self.target,
                arg_ty,
            )
        } else {
            None
        };
        let sysv = if is_pointer || by_ref {
            None
        } else {
            self.sysv_va_arg_eightbytes(conv, arg_ty)
        };
        let in_nothing = !is_pointer
            && crate::c5::compiler::host_abi_agg_desc_conv(
                &self.structs,
                self.target,
                conv,
                arg_ty,
            )
            .is_some_and(|d| d.size == 0);
        let ptr_align = self.target.ptr_width_bytes() as u32;
        let (kind, align) = if in_nothing {
            (VaArgDesc::NONE, ptr_align)
        } else if is_pointer || by_ref {
            (VaArgDesc::INT, ptr_align)
        } else if homogeneous.is_some() {
            (
                VaArgDesc::HOMOGENEOUS,
                va_arg_align(&self.structs, self.target, conv, arg_ty),
            )
        } else if let Some((kind, _)) = sysv {
            (kind, va_arg_align(&self.structs, self.target, conv, arg_ty))
        } else if let Some(kind) = self.long_double_va_kind(conv, arg_ty) {
            (kind, 16)
        } else if is_vector_ty(&self.structs, arg_ty) && matches!(size, 8 | 16) {
            (
                VaArgDesc::VECTOR,
                va_arg_align(&self.structs, self.target, conv, arg_ty),
            )
        } else if is_floating_scalar(arg_ty) {
            let align = if crate::badc_codegen::types::is_long_double_scalar(arg_ty)
                && self.target.long_double().computes_wide()
            {
                16
            } else {
                8
            };
            (VaArgDesc::FLOAT, align)
        } else {
            (
                VaArgDesc::INT,
                va_arg_align(&self.structs, self.target, conv, arg_ty),
            )
        };
        let descriptor = VaArgDesc {
            size: size as u32,
            kind,
            align,
            by_ref,
            elements: homogeneous.map_or(0, |h| h.count() as u8),
            eightbytes: sysv.map_or(0, |(_, e)| e),
            list: self.foreign_va_list(form),
        }
        .pack();
        let desc_id = self.ast_emit_int_lit(descriptor, Ty::LongLong as i64);
        args.push(desc_id);
        if homogeneous.is_some() || kind == VaArgDesc::EIGHTBYTES {
            let slots = self.slots_of_type(arg_ty);
            let slot = self.reserve_object_slots(arg_ty, slots)?;
            self.record_multi_cell_temp(slot, slots, arg_ty);
            self.commit_block_slot(slot);
            let pos = self.ast_src_pos();
            args.push(self.ast.push_expr(
                crate::c5::ast::Expr::CompoundLiteral {
                    slot_off: slot,
                    ty: arg_ty,
                    array_size: 0,
                    init: crate::c5::ast::LocalInit::None,
                },
                pos,
            ));
        }
        Ok((arg_ty, arg_fn))
    }

    /// The level operand of `__builtin_frame_address` /
    /// `__builtin_return_address`: a non-negative integer constant,
    /// consumed at parse time.
    fn parse_frame_level(&mut self, fn_name: &str) -> Result<i64, C5Error> {
        self.expr(Token::Assign as i64)?;
        let level = self.ast_acc.and_then(|a| self.expr_const_int(a));
        self.ast_acc = None;
        match level {
            Some(n) if n >= 0 => Ok(n),
            Some(n) => Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("invalid argument to `{fn_name}`: the level must not be negative, got {n}"),
            )),
            None => Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                format!("invalid argument to `{fn_name}`: the level must be an integer constant"),
            )),
        }
    }

    /// The type of an intrinsic call's value.
    fn intrinsic_result_ty(&self, intrinsic_id: i64) -> i64 {
        use crate::badc_codegen::op::Intrinsic;
        let is = |k: Intrinsic| intrinsic_id == k as i64;
        let intr_kind = crate::badc_codegen::op::Intrinsic::from_i64(intrinsic_id);
        let is_fp_unary = intr_kind.is_some_and(|i| i.is_fp_unary());
        let is_int_bit_unary = intr_kind.is_some_and(|i| i.is_int_bit_unary());
        let is_bswap = intr_kind.is_some_and(|i| i.is_bswap());
        // The setjmp / longjmp / `va_*` forms are `int` so a
        // statement-context call typechecks.
        if is(Intrinsic::Trap) {
            // `__builtin_trap` and `__builtin_unreachable` are `void`, so
            // `return __builtin_unreachable();` is the 6.8.6.4p1 void form.
            crate::badc_codegen::types::void_ty()
        } else if is(Intrinsic::SetjmpAArch64)
            || is(Intrinsic::LongjmpAArch64)
            || is(Intrinsic::VaStart)
            || is(Intrinsic::VaEnd)
            || is(Intrinsic::VaCopy)
            || is(Intrinsic::VaArgPack)
            || is(Intrinsic::VaArgPackLen)
        {
            Ty::Int as i64
        } else if is(Intrinsic::VaArg) {
            // The address of the just-vacated slot; the `<stdarg.h>` macro
            // dereferences it as the requested type.
            add_ptr_level(Ty::Char as i64)
        } else if is(Intrinsic::Fma) {
            Ty::Double as i64
        } else if is(Intrinsic::Fmaf) {
            Ty::Float as i64
        } else if is_fp_unary {
            if intr_kind.is_some_and(|i| i.is_single_precision()) {
                Ty::Float as i64
            } else {
                Ty::Double as i64
            }
        } else if is_int_bit_unary {
            // C99 has no such builtin; the result type is `int`
            // for every form.
            Ty::Int as i64
        } else if is_bswap {
            // The result is the unsigned type of the operand
            // width: uint16_t / uint32_t / uint64_t.
            unsigned_ty(match intr_kind {
                Some(crate::badc_codegen::op::Intrinsic::Bswap16) => Ty::Short as i64,
                Some(crate::badc_codegen::op::Intrinsic::Bswap64) => Ty::LongLong as i64,
                _ => Ty::Int as i64,
            })
        } else if is(Intrinsic::WasmMemorySize) || is(Intrinsic::WasmMemoryGrow) {
            self.size_t_ty()
        } else {
            // `alloca`, `__builtin_frame_address` and
            // `__builtin_return_address` are `void *` in GNU C.
            crate::badc_codegen::types::void_ptr_ty()
        }
    }
}

/// A type-specific checked-arithmetic builtin
/// (`__builtin_{s,u}{add,sub,mul}{,l,ll}_overflow`), as
/// `(op, unsigned, rank)`; `op` matches [`Expr::CheckedArith`](crate::c5::ast::Expr::CheckedArith) and `rank`
/// is `i` / `l` / `q` for int / long / long long. The generic three take
/// any integer type instead.
fn typed_overflow_builtin(name: &str) -> Option<(i64, bool, u8)> {
    let rest = name.strip_prefix("__builtin_")?;
    let (unsigned, rest) = match rest.strip_prefix('s') {
        Some(r) => (false, r),
        None => (true, rest.strip_prefix('u')?),
    };
    let (op, rest) = if let Some(r) = rest.strip_prefix("add") {
        (0i64, r)
    } else if let Some(r) = rest.strip_prefix("sub") {
        (1, r)
    } else {
        (2, rest.strip_prefix("mul")?)
    };
    let rank = match rest {
        "_overflow" => b'i',
        "l_overflow" => b'l',
        "ll_overflow" => b'q',
        _ => return None,
    };
    Some((op, unsigned, rank))
}

/// The transfer a library function of `name` performs.
fn library_mem_transfer_op(name: &str) -> Option<crate::c5::ast::MemTransferOp> {
    use crate::c5::ast::MemTransferOp;
    Some(match name {
        "memcpy" => MemTransferOp::Copy,
        "memmove" => MemTransferOp::Move,
        "memset" => MemTransferOp::Fill,
        _ => return None,
    })
}

/// The transfer kind of a memory-transfer builtin name.
fn mem_transfer_op(name: &str) -> Option<crate::c5::ast::MemTransferOp> {
    use crate::c5::ast::MemTransferOp;
    Some(match name {
        "__builtin_memcpy" => MemTransferOp::Copy,
        "__builtin_memmove" => MemTransferOp::Move,
        "__builtin_memset" => MemTransferOp::Fill,
        _ => return None,
    })
}
