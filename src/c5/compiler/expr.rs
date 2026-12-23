//! Expression parser: C99 6.5 as a primary / unary layer and a
//! precedence-climbing layer over the postfix and binary operators.
//! `expr(lev)` parses an expression whose operators bind at least as
//! tightly as `lev`; the operand's type is left in `self.ty` and its
//! node in `self.ast_acc`.

use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use super::super::token::Token;
use super::CODE_BASE;
use super::Compiler;
use super::declarator::Derivation;
use super::diag::{Category, Operand};
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::diag::Site;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::{LoadKind, MemOrder};
use crate::badc_codegen::symbol::FnType;
use crate::badc_codegen::types::Ty;

/// Largest byte count `__builtin_memcpy` is expanded inline for. The copy
/// rides `Inst::Mcpy`, which streams, so the bound is on bytes rather than
/// accesses.
const MAX_MEM_TRANSFER_BYTES: i64 = 256;
/// Largest number of stores the `__builtin_memset` expansion emits.
const MAX_MEM_FILL_ACCESSES: i64 = crate::badc_codegen::ir::MAX_MEM_FILL_ACCESSES;
/// Same for `__builtin_memmove`, whose expansion holds every loaded
/// unit live at once so the objects may overlap; the bound is on
/// simultaneously live values.
const MAX_MEM_MOVE_ACCESSES: i64 = 8;
/// Alignment ceiling for the derived endpoint alignment: the widest
/// access `Inst::Mcpy` and the inline expansions use.
pub(super) const MAX_MEM_TRANSFER_ALIGN: u32 = 8;

/// Whether a transfer of `size` bytes at `align`-byte endpoint
/// alignment expands inline, or has to be a library call.
pub(super) fn mem_transfer_fits(
    op: super::super::ast::MemTransferOp,
    size: i64,
    align: u32,
) -> bool {
    use super::super::ast::MemTransferOp;
    size >= 0
        && match op {
            MemTransferOp::Copy => size <= MAX_MEM_TRANSFER_BYTES,
            MemTransferOp::Move => {
                super::super::ast::mem_transfer_accesses(size, align) <= MAX_MEM_MOVE_ACCESSES
            }
            MemTransferOp::Fill => {
                super::super::ast::mem_transfer_accesses(size, align) <= MAX_MEM_FILL_ACCESSES
            }
        }
}

/// Library function a declined expansion calls (C99 7.21.2.1,
/// 7.21.2.2, 7.21.6.1).
pub(super) fn mem_transfer_lib_name(op: super::super::ast::MemTransferOp) -> &'static str {
    use super::super::ast::MemTransferOp;
    match op {
        MemTransferOp::Copy => "memcpy",
        MemTransferOp::Move => "memmove",
        MemTransferOp::Fill => "memset",
    }
}
use crate::badc_codegen::types::{
    CONST_BIT, add_ptr_level, apply_qual_bits, format_type, fp_result_ty, integer_promote,
    is_bool_ty, is_const_object_ty, is_float_ty, is_floating_scalar, is_pointer_ty, is_struct_ty,
    is_struct_value_ty, is_unsigned_ty, is_vector_ty, is_void_ptr_ty, is_void_ty, long_double_ty,
    narrow_const_int, object_segment_bits, pointee_qual_bits, pointee_ty, remove_ptr_level,
    segment_of_ty, strip_object_const, struct_id_of, struct_ptr_depth, unqualified_version_ty,
    unsigned_ty, void_ty,
};

impl Compiler {
    /// C99 6.4.4.1p5: the type of an integer constant of value `ival` under
    /// the lexer's `u` / `l` / `ll` suffix: the first of `int`, `long`,
    /// `long long` whose range holds the magnitude, at or above the rank
    /// the suffix names, unsigned where the suffix or a non-decimal base
    /// allows it. A value above INT_MAX must not stay `int`: the post-binop
    /// mask in `convert.rs` would truncate it.
    pub(super) fn literal_auto_promoted_type(&self, ival: i64) -> i64 {
        let suffix_long = self.lex.int_suffix_long;
        let mut is_unsigned = self.lex.int_suffix_unsigned;
        // A Microsoft sized suffix names the type outright; `i8` is plain
        // `char`, as `__int8` is.
        let sized = match self.lex.int_suffix_width {
            8 if !is_unsigned => {
                return crate::badc_codegen::types::plain_char_ty(self.lex.char_signed);
            }
            8 => Some(Ty::Char as i64),
            16 => Some(Ty::Short as i64),
            32 => Some(Ty::Int as i64),
            64 => Some(Ty::LongLong as i64),
            _ => None,
        };
        if let Some(ty) = sized {
            return if is_unsigned { unsigned_ty(ty) } else { ty };
        }
        // C99 6.4.4.1: a hexadecimal, octal, or binary constant may take
        // an unsigned type at a rank when no signed type at that rank
        // fits; a decimal constant with no `u` suffix never does.
        let allow_unsigned_fallback = !self.lex.int_is_decimal;
        let sizes = [
            self.size_of_type(Ty::Int as i64),
            self.size_of_type(Ty::Long as i64),
            self.size_of_type(Ty::LongLong as i64),
        ];
        // A constant is non-negative (a leading `-` is a separate operator),
        // so the magnitude is the unsigned reading of the lexer's value.
        let mag = (ival as u64) as u128;
        let fits = |size_bytes: usize, signed: bool| -> bool {
            let bits = (size_bytes as u32) * 8;
            if signed {
                if bits >= 128 {
                    true
                } else {
                    // Signed max is 2^(bits-1) - 1; 2^31 / 2^63 exactly
                    // must move to the next rank (or unsigned type).
                    mag < (1u128 << (bits - 1))
                }
            } else if bits >= 128 {
                true
            } else if bits == 0 {
                false
            } else {
                mag <= ((1u128 << bits) - 1u128)
            }
        };
        let mut rank: usize = (suffix_long as usize).min(2);
        loop {
            let size = sizes[rank];
            if !is_unsigned && fits(size, true) {
                break;
            }
            if (is_unsigned || allow_unsigned_fallback) && fits(size, false) {
                is_unsigned = true;
                break;
            }
            if rank >= 2 {
                // C99 6.4.4.1p5 lists no unsigned type for a decimal constant; one
                // past the widest signed type takes the unsigned type of that rank.
                is_unsigned = is_unsigned || allow_unsigned_fallback || fits(sizes[rank], false);
                break;
            }
            rank += 1;
        }
        let mut ty = match rank {
            2 => Ty::LongLong as i64,
            1 => Ty::Long as i64,
            _ => Ty::Int as i64,
        };
        if is_unsigned {
            ty = unsigned_ty(ty);
        }
        ty
    }

    /// Type of the `Token::Num` the lexer just produced. C11 6.4.4.4p2-p4
    /// fix a character constant's type by its encoding prefix, so the
    /// value never selects it; only an integer constant takes the
    /// value-driven rank selection of 6.4.4.1p5.
    pub(super) fn num_token_type(&self, val: i64) -> i64 {
        if !self.lex.num_is_char {
            return self.literal_auto_promoted_type(val);
        }
        // Unprefixed is `int` (6.4.4.4p10).
        self.prefixed_char_ty(self.lex.char_prefix)
            .unwrap_or(Ty::Int as i64)
    }

    /// The element type of the string literal at the cursor: plain `char`
    /// without a prefix or with `u8`, else the prefix's character type.
    pub(super) fn string_literal_elem_ty(&self) -> i64 {
        match self.prefixed_char_ty(self.lex.str_prefix) {
            Some(ty) if self.lex.str_is_wide => ty,
            _ => crate::badc_codegen::types::plain_char_ty(self.lex.char_signed),
        }
    }

    /// The type an encoding prefix gives a character constant or a string
    /// literal's elements (C11 6.4.4.4p2-p4, 6.4.5p6); `None` for no prefix
    /// and `u8`.
    pub(super) fn prefixed_char_ty(&self, prefix: crate::c5::lexer::StrPrefix) -> Option<i64> {
        use crate::c5::lexer::StrPrefix;
        match prefix {
            // `char16_t` is `uint_least16_t` and `char32_t` is
            // `uint_least32_t`: unsigned, and the same width on every
            // target. `wchar_t` takes both its width and its signedness
            // from the target ABI, so neither is derived from the other.
            StrPrefix::Char16 => Some(unsigned_ty(Ty::Short as i64)),
            StrPrefix::Char32 => Some(unsigned_ty(Ty::Int as i64)),
            StrPrefix::Wide => {
                let base = if self.lex.wchar_bytes == 2 {
                    Ty::Short as i64
                } else {
                    Ty::Int as i64
                };
                Some(if self.lex.wchar_signed {
                    base
                } else {
                    unsigned_ty(base)
                })
            }
            _ => None,
        }
    }

    /// An atomic builtin's value operand, converted to the type of the
    /// object it is stored into or combined with (C11 7.17.7).
    fn gcc_atomic_value(
        &mut self,
        a: Option<super::super::ast::ExprId>,
        name: &str,
        elem_ty: i64,
    ) -> Result<super::super::ast::ExprId, C5Error> {
        let a = self.require_gcc_arg(a, name)?;
        Ok(self.convert_operand(a, elem_ty))
    }

    /// The operand of `__c11_atomic_fetch_add` / `_sub`: for an atomic
    /// pointer, a count of pointees scaled to bytes as `+` and `-` scale it
    /// (C17 7.17.7.5p3 with 6.5.6p8); otherwise as [`Self::gcc_atomic_value`].
    fn c11_atomic_operand(
        &mut self,
        a: Option<super::super::ast::ExprId>,
        name: &str,
        elem_ty: i64,
    ) -> Result<super::super::ast::ExprId, C5Error> {
        use super::super::ast::Expr;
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
        ptr: super::super::ast::ExprId,
        ty: i64,
        pos: super::super::ast::SrcPos,
    ) -> super::super::ast::ExprId {
        use super::super::ast::{Expr, UnOp};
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
        a: Option<super::super::ast::ExprId>,
        name: &str,
    ) -> Result<super::super::ast::ExprId, C5Error> {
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
    fn parse_overflow_builtin(&mut self, name: &str) -> Result<(), C5Error> {
        use super::super::ast::{Expr, ExprId};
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
        let elem_ty = pointee_ty(dst_ty);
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
    fn parse_simd_builtin(&mut self, op: u32, name: &str) -> Result<(), C5Error> {
        use super::super::ast::{Expr, ExprId};
        use crate::badc_codegen::simd;
        use crate::badc_codegen::simd::{Form, Ret, Sem};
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
                | Form::ToInt => i == 0,
                Form::Vv | Form::VvI => i < 2,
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
        use super::super::ast::Expr;
        use crate::badc_codegen::simd::SveElem;
        use crate::badc_codegen::simd::{self, Form, SveShape};
        use crate::badc_codegen::types::SveType;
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
                let t = crate::badc_codegen::types::format_type(t, &self.structs);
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
                .map(|t| crate::badc_codegen::types::format_type(t, &self.structs))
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
    fn sve_any_vector(&mut self, what: &str) -> Result<super::super::ast::ExprId, C5Error> {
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
    fn sve_index(&mut self, what: &str) -> Result<super::super::ast::ExprId, C5Error> {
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
    ) -> Result<(i64, super::super::ast::ExprId), C5Error> {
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
        let elem = pointee_ty(self.ty);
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
    fn sve_vector_arg(
        &mut self,
        ty: i64,
        what: &str,
    ) -> Result<super::super::ast::ExprId, C5Error> {
        use super::super::ast::Expr;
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
    fn sve_scalar(&mut self, ty: i64, what: &str) -> Result<super::super::ast::ExprId, C5Error> {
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
    fn parse_shufflevector_builtin(&mut self) -> Result<(), C5Error> {
        use super::super::ast::Expr;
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
            (unqualified_version_ty(f.ty), f.array_size.max(1))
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
    fn parse_mem_transfer_builtin(
        &mut self,
        string_op: super::super::ast::StringOp,
        name: &str,
    ) -> Result<(), C5Error> {
        use super::super::ast::{Expr, ExprId, MemTransferOp, StringOp};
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
                        self.align_of_type(pointee_ty(self.ty)) as u32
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
    pub(super) fn callable_symbol(&self, name: &str) -> Option<usize> {
        super::super::lexer::find_symbol(&self.symbols, &self.symbol_index, name).filter(|&i| {
            self.symbols[i].class == Token::Fun as i64 || self.symbols[i].class == Token::Sys as i64
        })
    }

    /// Symbol of the library function a synthesized transfer calls.
    /// `None` where the name may not be assumed to be the library's
    /// (`-fno-builtin` / `-ffreestanding`), where `-finline-stringops`
    /// names it, where the unit declared no such function, or inside that
    /// function's own definition, where the call would be recursion.
    pub(super) fn mem_transfer_lib_symbol(
        &self,
        op: super::super::ast::MemTransferOp,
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
    pub(super) fn resolve_symbol_named(&mut self, name: &str) -> usize {
        let bytes = name.as_bytes();
        let hash = super::super::lexer::hash_name(bytes);
        super::super::lexer::resolve_symbol(&mut self.symbols, &mut self.symbol_index, bytes, hash)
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
    fn builtin_library_symbol(&mut self, idx: usize) -> usize {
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
    pub(super) fn emit_builtin_libcall(
        &mut self,
        name: &str,
        args: &[super::super::ast::ExprId],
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

    /// A GCC `__atomic_*` / `__sync_*` builtin call, the `(` consumed,
    /// lowered onto the C11 7.17 atomic operations. The `memory_order`
    /// operand selects the load, store and fence lowering; an operand
    /// that is not a constant naming an order takes seq_cst. The `weak`
    /// operand and the failure order are parsed and dropped: the
    /// compare-exchange is the strong seq_cst form.
    fn parse_gcc_atomic_builtin(&mut self, name: &str, id_idx: usize) -> Result<(), C5Error> {
        use super::super::ast::{AtomicKind, Expr, ExprId};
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
            self.ty = int_ty;
            self.ast_acc = Some(id);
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
            let val = matches!(size, Some(1 | 2 | 4 | 8 | 16)) as i64;
            let pos = self.ast_src_pos();
            let id = self.ast.push_expr(Expr::IntLit { val, ty: int_ty }, pos);
            self.ty = int_ty;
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
        let elem_ty = pointee_ty(first_ty);
        // The generic forms on an object no instruction covers call the
        // runtime's generic functions, which Windows has none of.
        if matches!(name, "__atomic_load" | "__atomic_store")
            && !matches!(self.size_of_type(elem_ty), 1 | 2 | 4 | 8)
            && !self.target.is_windows()
            && !self.target.is_wasm()
        {
            self.atomic_generic_libcalls = true;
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
            "__atomic_compare_exchange_n" | "__atomic_compare_exchange" => Some(1),
            "__atomic_exchange" => Some(2),
            _ => None,
        };
        let out_ty = out_arg
            .and_then(|i| args.get(i))
            .and_then(|a| super::super::ast::expr_ty(self.ast.expr(*a)));
        if let (Some(i), Some(ty)) = (out_arg, out_ty)
            && is_pointer_ty(ty)
            && crate::badc_codegen::types::is_const_object_ty(pointee_ty(ty))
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
            "__atomic_fetch_add" | "__sync_fetch_and_add" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::FetchAdd,
                    alloc::vec![ptr, v],
                    elem_ty,
                    rmw_order(self),
                )
            }
            "__atomic_fetch_sub" | "__sync_fetch_and_sub" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::FetchSub,
                    alloc::vec![ptr, v],
                    elem_ty,
                    rmw_order(self),
                )
            }
            "__c11_atomic_fetch_add" | "__c11_atomic_fetch_sub" => {
                let v = self.c11_atomic_operand(val1, name, elem_ty)?;
                let kind = if name.ends_with("add") {
                    AtomicKind::FetchAdd
                } else {
                    AtomicKind::FetchSub
                };
                (kind, alloc::vec![ptr, v], elem_ty, rmw_order(self))
            }
            "__atomic_fetch_and" | "__sync_fetch_and_and" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::FetchAnd,
                    alloc::vec![ptr, v],
                    elem_ty,
                    rmw_order(self),
                )
            }
            "__atomic_fetch_or" | "__sync_fetch_and_or" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::FetchOr,
                    alloc::vec![ptr, v],
                    elem_ty,
                    rmw_order(self),
                )
            }
            "__atomic_fetch_xor" | "__sync_fetch_and_xor" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::FetchXor,
                    alloc::vec![ptr, v],
                    elem_ty,
                    rmw_order(self),
                )
            }
            // The C11 `__atomic_*_fetch` forms return the new (post-op)
            // value and take a memory-order argument; the `__sync_*_and_fetch`
            // forms are the older two-argument spelling. Both map to the same
            // read-modify-write returning the updated value.
            "__atomic_add_fetch" | "__sync_add_and_fetch" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::AddFetch,
                    alloc::vec![ptr, v],
                    elem_ty,
                    rmw_order(self),
                )
            }
            "__atomic_sub_fetch" | "__sync_sub_and_fetch" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::SubFetch,
                    alloc::vec![ptr, v],
                    elem_ty,
                    rmw_order(self),
                )
            }
            "__atomic_and_fetch" | "__sync_and_and_fetch" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::AndFetch,
                    alloc::vec![ptr, v],
                    elem_ty,
                    rmw_order(self),
                )
            }
            "__atomic_or_fetch" | "__sync_or_and_fetch" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::OrFetch,
                    alloc::vec![ptr, v],
                    elem_ty,
                    rmw_order(self),
                )
            }
            "__atomic_xor_fetch" | "__sync_xor_and_fetch" => {
                let v = self.gcc_atomic_value(val1, name, elem_ty)?;
                (
                    AtomicKind::XorFetch,
                    alloc::vec![ptr, v],
                    elem_ty,
                    rmw_order(self),
                )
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
            "__atomic_compare_exchange_n" => {
                let exp = self.require_gcc_arg(val1, name)?;
                let des = self.gcc_atomic_value(val2, name, elem_ty)?;
                (
                    AtomicKind::CompareExchangeStrong,
                    alloc::vec![ptr, exp, des],
                    int_ty,
                    order_at(self, 4).with_failure(order_at(self, 5)),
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
                return Err(self.compile_err(
                    Code::UNSUPPORTED,
                    format!("`{name}` -- unsupported atomic builtin"),
                ));
            }
        };

        self.ty = result_ty;
        let id = self.ast.push_expr(
            Expr::Atomic {
                kind,
                args: op_args,
                elem_ty,
                ty: result_ty,
                order,
            },
            pos,
        );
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
        Ok(())
    }

    /// C99 6.5.5-6.5.14; a GNU vector operation or comparison has its own rule.
    fn check_binary_operands(&self, lhs_ty: i64, rhs_ty: i64, op: &str) -> Result<(), C5Error> {
        if self.vector_binop_ty(lhs_ty, rhs_ty, op).is_some() {
            return Ok(());
        }
        if matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=")
            && self.vector_binop_ty(lhs_ty, rhs_ty, "+").is_some()
        {
            return Ok(());
        }
        self.require_operands(op, false, lhs_ty, rhs_ty)
    }

    /// Result type of a GNU C vector-extension binary operation, or `None` when
    /// the operand pair is not one. `+ - * / %`, `& | ^` and the shifts take
    /// two vectors of the same byte width and the same element width and
    /// kind, or a vector against a scalar that broadcasts to every lane.
    /// `% & | ^ << >>` need integer elements, and an integer-element vector
    /// does not take a floating scalar. The comparisons share the operand
    /// rule through [`Self::vector_compare_ty`].
    fn vector_binop_ty(&self, lhs_ty: i64, rhs_ty: i64, op: &str) -> Option<i64> {
        if !matches!(
            op,
            "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "<<" | ">>"
        ) {
            return None;
        }
        let lhs_vec = is_vector_ty(&self.structs, lhs_ty);
        let rhs_vec = is_vector_ty(&self.structs, rhs_ty);
        let vec_ty = if lhs_vec {
            lhs_ty
        } else if rhs_vec {
            rhs_ty
        } else {
            return None;
        };
        let elem_ty = self.structs[struct_id_of(vec_ty)].fields[0].ty;
        let integer_only = matches!(op, "%" | "&" | "|" | "^" | "<<" | ">>");
        if integer_only && is_floating_scalar(elem_ty) {
            return None;
        }
        if lhs_vec && rhs_vec {
            let (l, r) = (struct_id_of(lhs_ty), struct_id_of(rhs_ty));
            let (le, re) = (self.structs[l].fields[0].ty, self.structs[r].fields[0].ty);
            if self.structs[l].size != self.structs[r].size
                || self.size_of_type(le) != self.size_of_type(re)
                || is_floating_scalar(le) != is_floating_scalar(re)
            {
                return None;
            }
            return Some(lhs_ty);
        }
        let scalar_ty = if lhs_vec { rhs_ty } else { lhs_ty };
        if is_struct_value_ty(scalar_ty)
            || is_pointer_ty(scalar_ty)
            || self.is_int128_ty(scalar_ty)
            || (!is_floating_scalar(elem_ty) && is_floating_scalar(scalar_ty))
        {
            return None;
        }
        Some(vec_ty)
    }

    /// Result type of a vector-extension comparison, or `None` when
    /// the operand pair is not one. The operand rule is the arithmetic
    /// one; the result is a vector of the same byte width whose elements
    /// are the signed integer type of the operands' element width, each
    /// lane 0 or -1 (gcc 16, measured).
    fn vector_compare_ty(&mut self, lhs_ty: i64, rhs_ty: i64) -> Option<i64> {
        let vec_ty = self.vector_binop_ty(lhs_ty, rhs_ty, "+")?;
        let elem_ty = self.structs[struct_id_of(vec_ty)].fields[0].ty;
        let signed = match self.size_of_type(elem_ty) {
            1 => Ty::Char as i64,
            2 => Ty::Short as i64,
            4 => Ty::Int as i64,
            _ => Ty::LongLong as i64,
        };
        let bytes = self.structs[struct_id_of(vec_ty)].size as i64;
        Some(self.make_vector_type(signed, bytes))
    }

    /// Comparison opcode flavor for a vector operand pair: floating by
    /// the element type; between two integer vectors unsigned when either
    /// element is (the 6.3.1.8 common type); against a
    /// broadcast scalar the vector's element decides, since the scalar
    /// converts to it first.
    fn vector_compare_op(
        &self,
        lhs_ty: i64,
        rhs_ty: i64,
        signed_op: crate::badc_codegen::ir::BinOp,
        unsigned_op: crate::badc_codegen::ir::BinOp,
        fp_op: crate::badc_codegen::ir::BinOp,
    ) -> crate::badc_codegen::ir::BinOp {
        let lhs_vec = is_vector_ty(&self.structs, lhs_ty);
        let rhs_vec = is_vector_ty(&self.structs, rhs_ty);
        let elem_of = |ty: i64| {
            if is_vector_ty(&self.structs, ty) {
                self.structs[struct_id_of(ty)].fields[0].ty
            } else {
                ty
            }
        };
        let (le, re) = (elem_of(lhs_ty), elem_of(rhs_ty));
        let vec_elem = if lhs_vec { le } else { re };
        if is_floating_scalar(vec_elem) {
            return fp_op;
        }
        let unsigned = if lhs_vec && rhs_vec {
            is_unsigned_ty(le) || is_unsigned_ty(re)
        } else {
            is_unsigned_ty(vec_elem)
        };
        if unsigned { unsigned_op } else { signed_op }
    }

    /// Opcode for `E1 op= E2` given the operand types. C99 6.5.16.2p3:
    /// the operation is `E1 op E2`, so divide / modulo signedness
    /// follows the 6.3.1.8 common type of both operands, not the lvalue
    /// alone (`int x; x /= 2u` divides unsigned). Pointer operands keep
    /// the lvalue's signedness (no arithmetic common type). The shift
    /// operators take the lvalue's signedness alone (6.5.7 promotes the
    /// operands separately).
    fn compound_assign_binop(
        &self,
        binop: i64,
        lhs_ty: i64,
        rhs_ty: i64,
        op_is_fp: bool,
    ) -> Result<crate::badc_codegen::ir::BinOp, C5Error> {
        self.require_operands(vector_binop_name(binop), true, lhs_ty, rhs_ty)?;
        let div_unsigned = if op_is_fp || is_pointer_ty(lhs_ty) || is_pointer_ty(rhs_ty) {
            is_unsigned_ty(lhs_ty)
        } else {
            is_unsigned_ty(self.arith_common_ty(lhs_ty, rhs_ty))
        };
        use crate::badc_codegen::ir::BinOp as B;
        Ok(match binop {
            x if x == Token::AddOp as i64 => {
                if op_is_fp {
                    B::Fadd
                } else {
                    B::Add
                }
            }
            x if x == Token::SubOp as i64 => {
                if op_is_fp {
                    B::Fsub
                } else {
                    B::Sub
                }
            }
            x if x == Token::MulOp as i64 => {
                if op_is_fp {
                    B::Fmul
                } else {
                    B::Mul
                }
            }
            x if x == Token::DivOp as i64 => {
                if op_is_fp {
                    B::Fdiv
                } else if div_unsigned {
                    B::Divu
                } else {
                    B::Div
                }
            }
            x if x == Token::ModOp as i64 => {
                if div_unsigned {
                    B::Modu
                } else {
                    B::Mod
                }
            }
            x if x == Token::AndOp as i64 => B::And,
            x if x == Token::OrOp as i64 => B::Or,
            x if x == Token::XorOp as i64 => B::Xor,
            x if x == Token::ShlOp as i64 => B::Shl,
            x if x == Token::ShrOp as i64 => {
                if is_unsigned_ty(lhs_ty) {
                    B::Shru
                } else {
                    B::Shr
                }
            }
            _ => {
                return Err(
                    self.compile_err(Code::INVALID_OPERANDS, "unknown compound-assign opcode")
                );
            }
        })
    }

    /// The lvalue and type for a `++` / `--` operand that cannot use the
    /// generic trailing-load rewrite and must build `Expr::PreInc` /
    /// `Expr::PostInc` directly: a bitfield member (its load is a
    /// shift-and-mask sequence, not one scalar load) and the 128-bit
    /// integer (its lvalue's value is its address, so there is no
    /// trailing load at all).
    fn direct_inc_lvalue(&self) -> Option<(super::super::ast::ExprId, i64)> {
        let lv = self.object_lvalue()?;
        if let super::super::ast::Expr::Member {
            bitfield: Some(_),
            ty,
            ..
        } = self.ast.expr(lv)
        {
            return Some((lv, *ty));
        }
        if self.is_int128_ty(self.ty) {
            return Some((lv, self.ty));
        }
        None
    }

    /// A value-producing operator (function call, conditional, ...) yields a
    /// fresh rvalue whose type is its own, never an array-decayed operand.
    /// Drop the pending array-decay hints an array / string operand left set
    /// so `sizeof` / `typeof` of the result read the result type, not the
    /// operand's array shape (C99 6.3.2.1p3). Mirrors the cast and binary-
    /// operator sites.
    /// C99 6.5.17: the comma operators continuing an operand parsed at
    /// assignment precedence. Each left operand is evaluated for its side
    /// effects; the result is the right operand's value, whose array type
    /// has decayed (6.5.17p2), so no array shape outlives the operator.
    pub(super) fn parse_comma_operators(&mut self) -> Result<(), C5Error> {
        if self.lex.tk != ',' {
            return Ok(());
        }
        while self.lex.tk == ',' {
            self.reject_incomplete_value(self.ty)?;
            let lhs_ast = self.ast_acc;
            self.discard_value(lhs_ast);
            self.next()?;
            self.drop_operand_array_decay();
            self.pending.indirect_callee_ret_fn_ptr = 0;
            self.expr_or_void(Token::Assign as i64)?;
            if let (Some(lhs), Some(rhs)) = (lhs_ast, self.ast_acc) {
                let pos = self.ast_src_pos();
                let ty = self.ty;
                let id = self
                    .ast
                    .push_expr(super::super::ast::Expr::Comma { lhs, rhs, ty }, pos);
                self.ast_acc = Some(id);
            }
        }
        self.drop_operand_array_decay();
        Ok(())
    }

    /// The SVE value of type `ty` an assignment, initializer, argument or
    /// return reads: an SVE object, `*p`, a call, or another such
    /// assignment.
    pub(super) fn parse_sve_operand(
        &mut self,
        ty: i64,
        what: &str,
    ) -> Result<super::super::ast::ExprId, C5Error> {
        self.expr_or_void(Token::Assign as i64)?;
        self.check_sve_operand(ty, what)
    }

    /// [`Self::parse_sve_operand`] of the expression just parsed.
    fn check_sve_operand(
        &mut self,
        ty: i64,
        what: &str,
    ) -> Result<super::super::ast::ExprId, C5Error> {
        use super::super::ast::{Expr, UnOp};
        self.reject_void_value(self.ty)?;
        if crate::badc_codegen::types::strip_unsigned(self.ty)
            != crate::badc_codegen::types::strip_unsigned(ty)
        {
            let (l, r) = (
                format_type(ty, &self.structs),
                format_type(self.ty, &self.structs),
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
            | Expr::Call { .. }
            | Expr::Simd { .. }
            | Expr::Unary {
                op: UnOp::Deref, ..
            } => Ok(id),
            // TODO: SVE values from conditionals and comma expressions.
            _ => Err(self.compile_err(
                Code::INVALID_OPERANDS,
                format!(
                    "an SVE value of this form, which badc does not compile yet, in the {what}"
                ),
            )),
        }
    }

    pub(super) fn drop_operand_array_decay(&mut self) {
        self.pending.last_array_decay_size = 0;
        self.pending.last_array_decay_bytes = 0;
        self.pending.last_array_decay_dims.clear();
        self.pending.last_array_decay_vla = None;
    }

    pub(super) fn expr(&mut self, lev: i64) -> Result<(), C5Error> {
        self.expr_or_void(lev)?;
        self.reject_void_value(self.ty)?;
        self.reject_incomplete_value(self.ty)
    }

    /// An expression that may be `void`: its value is discarded, unevaluated or passed on.
    pub(super) fn expr_or_void(&mut self, lev: i64) -> Result<(), C5Error> {
        self.with_nesting("expression", |c| c.expr_inner(lev))
    }

    fn expr_inner(&mut self, lev: i64) -> Result<(), C5Error> {
        let start = self.site();
        let outer = core::mem::replace(&mut self.operand_start, self.lex.tok_start());
        let r = self.parse_unary().and_then(|()| {
            while self.lex.tk == '(' || (self.lex.tk >= lev && is_operator(self.lex.tk)) {
                self.parse_operator()?;
            }
            Ok(())
        });
        self.operand_start = outer;
        self.value_start = start;
        r
    }

    /// C99 6.5.1-6.5.3: a primary expression, or a unary operator applied
    /// to one; the postfix operators are read by the precedence-climbing
    /// loop, except a call on a bare identifier, which the identifier arm
    /// takes so it can read the callee's declaration.
    fn parse_unary(&mut self) -> Result<(), C5Error> {
        // A fresh operand designates no object and has no array shape until
        // one of the arms below says so; the arms that pass an operand's
        // designator through are the ones listed here.
        self.pending.object_ref = None;
        self.drop_operand_array_decay();
        let designates = self.lex.tk == '('
            || self.lex.tk == '"'
            || self.lex.tk == Token::Id
            || self.lex.tk == Token::MulOp
            || self.lex.tk == Token::AndOp;
        let parsed = self.parse_unary_operand();
        if !designates {
            self.pending.object_ref = None;
        }
        parsed
    }

    fn parse_unary_operand(&mut self) -> Result<(), C5Error> {
        if self.lex.tk == 0 {
            Err(self.compile_err(Code::SYNTAX, "unexpected eof in expression"))
        } else if self.lex.tk == Token::Num {
            self.parse_int_literal()
        } else if self.lex.tk == Token::FloatNum {
            self.parse_float_literal()
        } else if self.lex.tk == '"' {
            self.parse_string_literal()
        } else if self.lex.tk == Token::Sizeof {
            self.parse_sizeof_expr()
        } else if self.lex.tk == Token::Alignof {
            self.parse_alignof_expr()
        } else if self.lex.tk == Token::Generic {
            self.parse_generic_selection()
        } else if self.lex.tk == Token::BuiltinTypesCompatible {
            self.parse_types_compatible_expr()
        } else if self.lex.tk == Token::BuiltinOffsetof {
            self.parse_offsetof_expr()
        } else if self.is_func_name_ident() {
            self.parse_func_name()
        } else if let Some(v) = self.try_fold_string_compare_builtin()? {
            // A string comparison of two literals is a constant here as
            // well as in a constant expression, which is what makes a
            // comparison against a literal a translation-time selector.
            self.emit_int_constant(v, Ty::Int as i64);
            Ok(())
        } else if let Some(v) = self.try_fold_strlen_builtin()? {
            // Likewise the length of a literal, folded at every optimization
            // level so a `sizeof` over it sees a constant.
            let ty = self.size_t_ty();
            self.emit_int_constant(v.as_int(), ty);
            Ok(())
        } else if self.lex.tk == Token::Id {
            self.parse_identifier()
        } else if self.lex.tk == '(' {
            self.parse_parenthesized()
        } else if self.lex.tk == Token::MulOp {
            self.parse_deref()
        } else if self.lex.tk == Token::Lan {
            self.parse_label_address()
        } else if self.lex.tk == Token::AndOp {
            self.parse_address_of()
        } else if self.lex.tk == '!' {
            self.parse_logical_not()
        } else if self.lex.tk == '~' {
            self.parse_bit_not()
        } else if self.lex.tk == Token::AddOp {
            self.parse_unary_plus()
        } else if self.lex.tk == Token::SubOp {
            self.parse_unary_minus()
        } else if self.lex.tk == Token::Inc || self.lex.tk == Token::Dec {
            self.parse_prefix_inc_dec()
        } else {
            let func = self.current_function_name.clone();
            let id_suffix = if self.lex.tk == Token::Id {
                format!(" `{}`", self.symbols[self.lex.curr_id_idx].name)
            } else {
                String::new()
            };
            Err(self.compile_err(
                Code::SYNTAX,
                format!(
                    "bad expression: got {}{id_suffix} (in {func})",
                    super::super::token::describe(self.lex.tk),
                ),
            ))
        }
    }

    /// An integer constant: the immediate, the type, and the AST literal.
    fn emit_int_constant(&mut self, val: i64, ty: i64) {
        self.emit_imm(val);
        self.ty = ty;
        self.ast_emit_int_lit(val, ty);
    }

    fn parse_int_literal(&mut self) -> Result<(), C5Error> {
        let val = self.lex.ival;
        let ty = self.num_token_type(val);
        self.emit_int_constant(val, ty);
        self.zig_constant(self.ast_acc);
        self.next()
    }

    fn parse_float_literal(&mut self) -> Result<(), C5Error> {
        // C99 6.4.4.2p4: unsuffixed is `double`, `f` is `float`, `l` is
        // `long double`; the lexer stored the bits in `ival`, at binary64
        // for a `long double`, whose image in the target's format it keeps
        // apart.
        let bits = self.lex.ival as u64;
        self.emit_imm(self.lex.ival);
        self.ty = if self.lex.float_suffix_f32 {
            Ty::Float as i64
        } else if self.lex.float_suffix_long {
            long_double_ty()
        } else {
            Ty::Double as i64
        };
        let id = self.ast_emit_float_lit(bits, self.ty);
        self.zig_constant(Some(id));
        if self.lex.float_suffix_long && self.lex.long_double.computes_wide() {
            let fmt = self.lex.long_double.format();
            let v = crate::badc_codegen::softfloat::F128::from_image(self.lex.ld_image, fmt);
            self.ast.long_double_lits.insert(id, v.to_bits());
        }
        self.next()?;
        Ok(())
    }

    fn parse_string_literal(&mut self) -> Result<(), C5Error> {
        // C99 6.4.5p5: the literal is an array of its elements that decays
        // to a pointer to the first here; `sizeof("...")` reads the array
        // size through `last_array_decay_bytes`.
        let start_offset = self.lex.ival;
        // Adjacent literals concatenate (6.4.5p4). The lexer terminates a
        // wide literal itself and leaves a narrow one open, so the NUL is
        // added once the parts are in.
        let is_wide = self.lex.str_is_wide;
        let elem_ty = self.string_literal_elem_ty();
        self.emit_data_imm(start_offset);
        self.next()?;
        while self.lex.tk == '"' {
            self.next()?;
        }
        if !is_wide {
            self.push_literal_nul();
        }
        self.pending.last_array_decay_bytes = (self.data.len() as i64) - start_offset;
        if self.tracks_objects() {
            let bytes = self.pending.last_array_decay_bytes;
            self.pending.object_ref = Some(super::ObjectRef {
                addr: true,
                ..super::ObjectRef::declared(bytes, Some(bytes))
            });
        }
        self.ty = self.ptr_level(elem_ty);
        self.ast_emit_str_lit(start_offset, self.ty);
        let bytes = self.pending.last_array_decay_bytes as u32;
        self.zig_spelling(crate::c5::ast::Spelling::String { bytes });
        Ok(())
    }

    fn parse_sizeof_expr(&mut self) -> Result<(), C5Error> {
        self.next()?;
        let total_bytes = self.sizeof_operand_bytes()?;
        let spelling = self.pending.sizeof_spelling.take();
        self.emit_imm(total_bytes);
        self.ty = self.size_t_ty();
        // C99 6.5.3.4p2: `sizeof` of a VLA is a runtime value, loaded from
        // the VLA's byte-count slot.
        if let Some(size_slot) = self.pending.sizeof_vla_size_slot.take() {
            let size = self.ast_emit_vla_sizeof(size_slot);
            if let Some(store) = self.pending.sizeof_vla_store.take() {
                self.ast_emit_comma(store, size, self.ty);
            }
        } else {
            self.ast_emit_int_lit(total_bytes, self.ty);
            if let Some(spelling) = spelling {
                self.zig_spelling(spelling);
            }
        }
        Ok(())
    }

    fn parse_alignof_expr(&mut self) -> Result<(), C5Error> {
        self.next()?;
        let align = self.alignof_operand_bytes()?;
        self.emit_imm(align);
        self.ty = self.size_t_ty();
        self.ast_emit_int_lit(align, self.ty);
        Ok(())
    }

    fn parse_types_compatible_expr(&mut self) -> Result<(), C5Error> {
        self.next()?;
        let v = self.parse_types_compatible_p()?;
        self.emit_imm(v);
        self.ty = Ty::Int as i64;
        self.ast_emit_int_lit(v, self.ty);
        Ok(())
    }

    fn parse_offsetof_expr(&mut self) -> Result<(), C5Error> {
        // A constant unless a designator subscript is a runtime value (GNU C
        // extension), which the parser emitted onto the accumulator.
        self.next()?;
        match self.parse_builtin_offsetof(true)? {
            Some(v) => {
                self.emit_imm(v);
                self.ty = self.size_t_ty();
                self.ast_emit_int_lit(v, self.ty);
            }
            None => {
                self.ty = self.size_t_ty();
            }
        }
        Ok(())
    }

    fn parse_func_name(&mut self) -> Result<(), C5Error> {
        // C99 6.4.2.2: `__func__` is `static const char[]` in the data
        // segment; `__FUNCTION__` / `__PRETTY_FUNCTION__` are the GNU C aliases.
        let offset = self.intern_func_name();
        self.emit_data_imm(offset);
        self.next()?;
        self.ty = self.func_name_ptr_ty();
        // The array size reaches an enclosing `sizeof` as for any decayed
        // array.
        self.pending.last_array_decay_size = self.current_function_name.len() as i64 + 1;
        self.ast_emit_str_lit(offset, self.ty);
        Ok(())
    }

    fn parse_identifier(&mut self) -> Result<(), C5Error> {
        let id_idx = self.lex.curr_id_idx;
        self.warn_deprecated_use(id_idx);
        self.lvalue_at = self.lex.position();
        self.next()?;
        if self.lex.tk == '(' {
            self.next()?;
            let called = self.parse_call(id_idx);
            // A call's result designates no object; what its arguments
            // designated does not reach the caller.
            self.pending.object_ref = None;
            return called;
        }
        let class = self.symbols[id_idx].class;
        if class == Token::Num as i64 {
            self.parse_enum_constant(id_idx)
        } else if class == Token::Fun as i64 || class == Token::Sys as i64 {
            self.parse_function_designator(id_idx)
        } else if class == Token::Loc as i64
            && (self.symbols[id_idx].is_global_register
                || matches!(
                    self.symbols[id_idx].asm_register,
                    Some(
                        crate::badc_codegen::symbol::AsmRegister::StackPointer
                            | crate::badc_codegen::symbol::AsmRegister::FramePointer
                    )
                ))
        {
            self.parse_register_variable(id_idx)
        } else {
            self.parse_variable(id_idx)
        }
    }

    /// A call on a bare identifier, the `(` consumed: a builtin lowered
    /// at the call site, or a call to the declared function.
    fn parse_call(&mut self, id_idx: usize) -> Result<(), C5Error> {
        // An alias of a library function its header binds to an intrinsic
        // lowers to the intrinsic, whatever the unit declares.
        if self.symbols[id_idx].class == 0
            && let Some(kind) = super::super::preprocessor::builtins::library_alias_intrinsic(
                &self.symbols[id_idx].name,
            )
        {
            return self.parse_intrinsic_call(id_idx, kind as i64);
        }
        // A diagnostic about the call names it as written, `__builtin_strlen`
        // where that binds `strlen`.
        let spelled = self.symbols[id_idx].name.clone();
        let id_idx = self.bind_call_target(id_idx);
        match self.builtin_call(id_idx) {
            Some(BuiltinCall::Simd(op)) => {
                let name = self.symbols[id_idx].name.clone();
                self.parse_simd_builtin(op, &name)
            }
            Some(BuiltinCall::MemTransfer(op)) => {
                let name = self.symbols[id_idx].name.clone();
                self.parse_mem_transfer_builtin(op.into(), &name)
            }
            Some(BuiltinCall::MemCompare) => {
                let name = self.symbols[id_idx].name.clone();
                let compare = super::super::ast::StringOp::Compare;
                self.parse_mem_transfer_builtin(compare, &name)
            }
            Some(BuiltinCall::ChooseExpr) => self.parse_choose_expr_builtin(),
            Some(BuiltinCall::ShuffleVector) => self.parse_shufflevector_builtin(),
            Some(BuiltinCall::ConstantP) => self.parse_constant_p_builtin(),
            Some(BuiltinCall::HasAttribute) => self.parse_has_attribute_builtin(),
            Some(BuiltinCall::OsLog(false)) => {
                let name = self.symbols[id_idx].name.clone();
                self.parse_os_log_format(&name)
            }
            Some(BuiltinCall::OsLog(true)) => {
                let name = self.symbols[id_idx].name.clone();
                let size = self.os_log_buffer_size(&name)?;
                self.emit_imm(size);
                self.ty = self.size_t_ty();
                self.ast_emit_int_lit(size, self.ty);
                Ok(())
            }
            Some(BuiltinCall::ObjectSize) => {
                let name = self.symbols[id_idx].name.clone();
                self.parse_object_size_builtin(&name)
            }
            Some(BuiltinCall::Overflow) => {
                let name = self.symbols[id_idx].name.clone();
                self.parse_overflow_builtin(&name)
            }
            Some(BuiltinCall::GccAtomic) => {
                let name = self.symbols[id_idx].name.clone();
                self.parse_gcc_atomic_builtin(&name, id_idx)
            }
            Some(BuiltinCall::Value(kind)) => {
                let name = self.symbols[id_idx].name.clone();
                self.parse_value_builtin(kind, &name)
            }
            Some(BuiltinCall::Intrinsic(id)) => self.parse_intrinsic_call(id_idx, id),
            Some(BuiltinCall::Ms) => {
                let name = self.symbols[id_idx].name.clone();
                self.parse_ms_intrinsic(&name)
            }
            None => {
                if self.symbols[id_idx].class == 0
                    && self.std.pre_c99()
                    && self.auto_include_unavailable(&spelled)
                {
                    self.declare_implicitly(id_idx)?;
                }
                self.parse_direct_call(id_idx, spelled)
            }
        }
    }

    /// C90 6.3.2.2: a call to an undeclared identifier declares it as if
    /// `extern int identifier();` preceded it. A library function the
    /// auto-include retry can declare keeps the error that starts it.
    fn declare_implicitly(&mut self, idx: usize) -> Result<(), C5Error> {
        use super::redeclaration::{DeclaredType, LinkClaim, Params, Spelled};
        let name = self.symbols[idx].name.clone();
        let at = self.site();
        let text = format!("implicit declaration of function `{name}`");
        self.warn_at(Code::IMPLICIT_FUNCTION_DECLARATION, at, text);
        let int = Spelled::plain(Ty::Int as i64);
        let declared = DeclaredType::Function(int, Params::Unspecified, None, None);
        self.declare_linked(idx, declared, at.line, false, LinkClaim::Prior)?;
        let in_user_source = self.in_user_source();
        let sym = &mut self.symbols[idx];
        sym.class = Token::Fun as i64;
        sym.type_ = Ty::Int as i64;
        sym.set_fn_params(crate::badc_codegen::symbol::FnParams::default());
        sym.linkage = crate::badc_codegen::symbol::Linkage::External;
        sym.defined_here = false;
        sym.is_extern_decl = true;
        sym.saw_extern_decl = true;
        sym.saw_noninline_decl = true;
        sym.binding.set_decl_site(at);
        sym.binding.decl_in_user_source = in_user_source;
        Ok(())
    }

    /// The symbol a call binds to: a `__builtin_*` alias of a library
    /// function binds to that function.
    fn bind_call_target(&mut self, id_idx: usize) -> usize {
        let mut id_idx = id_idx;
        // A `__builtin_*` alias of a library function binds to the function
        // itself, past any macro of the library name.
        if self.symbols[id_idx].class == 0 {
            let alias =
                super::super::preprocessor::builtins::library_alias(&self.symbols[id_idx].name);
            if let Some(fn_name) = alias {
                id_idx = self.resolve_symbol_named(fn_name);
                if self.symbols[id_idx].class == 0
                    && self.auto_include_unavailable(fn_name)
                    && let Some(slot) = self.library_function_slot(fn_name)
                {
                    id_idx = slot;
                }
                id_idx = self.builtin_library_symbol(id_idx);
            }
        }
        id_idx
    }

    /// The builtin a call on `id_idx` lowers to, or `None` for a call to
    /// a declared function. A name bound to a real function is not a
    /// builtin, except that a registered intrinsic or a value builtin is
    /// lowered whatever the name is bound to.
    fn builtin_call(&self, id_idx: usize) -> Option<BuiltinCall> {
        let name = self.symbols[id_idx].name.as_str();
        if let Some(kind) = super::value_builtin::ValueBuiltin::of(name) {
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
                || matches!(
                    name,
                    "__c11_atomic_init" | "__c11_atomic_fetch_add" | "__c11_atomic_fetch_sub"
                )
            {
                return Some(BuiltinCall::GccAtomic);
            }
        }
        intrinsic_id.map(BuiltinCall::Intrinsic)
    }

    fn parse_intrinsic_call(&mut self, id_idx: usize, intrinsic_id: i64) -> Result<(), C5Error> {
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
            super::super::ast::Expr::Intrinsic {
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
            let slot_ty = self.va_arg_slot_ty(res_ty);
            if let Some(child) = self.ast_acc {
                self.ast_emit_cast(child, self.ptr_level(slot_ty));
            }
            if !(is_struct_value_ty(res_ty)) {
                self.mark_emit_scalar_load();
            }
            self.ty = slot_ty;
            self.ast_apply_unary(super::super::ast::UnOp::Deref);
            if slot_ty != res_ty
                && let Some(read) = self.ast_acc
            {
                self.ast_emit_cast(read, res_ty);
                self.ty = res_ty;
            }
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
            self.ast_apply_unary(super::super::ast::UnOp::Deref);
        }
        if walked_return_slot && let Some(walked) = self.ast_acc {
            let pos = self.ast_src_pos();
            let id = self.ast.push_expr(
                super::super::ast::Expr::Intrinsic {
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
        let mut ast_intrinsic_args: alloc::vec::Vec<super::super::ast::ExprId> =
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
                    super::super::ast::Expr::Cast { child, .. } => matches!(
                        self.ast.expr(*child),
                        super::super::ast::Expr::Binary { .. }
                            | super::super::ast::Expr::CheckedArith { .. }
                            | super::super::ast::Expr::CompoundAssign { .. }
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
            self.expr(Token::Assign as i64)?;
            // An array `va_list` (System V x86-64) decays to its element's address.
            let va_ty = if is_struct_ty(self.ty) && struct_ptr_depth(self.ty) > 0 {
                pointee_ty(self.ty)
            } else {
                self.ty
            };
            self.require_modifiable(va_ty, &format!("`{fn_name}` operand"))?;
            self.va_list_operand_address();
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
            if is(Intrinsic::VaCopy) {
                self.va_list_operand_address();
            } else {
                self.check_va_start_operand(self.ast_acc, at);
                self.va_operand_take_address();
            }
            if let Some(a) = self.ast_acc {
                ast_intrinsic_args.push(a);
            }
        } else if is(Intrinsic::VaEnd) {
            self.expr(Token::Assign as i64)?;
            self.va_list_operand_address();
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
        args: &mut alloc::vec::Vec<super::super::ast::ExprId>,
        fn_name: &str,
        index: usize,
    ) -> Result<(), C5Error> {
        let at = self.site();
        self.expr(Token::Assign as i64)?;
        // C99 6.5.2.2p7: the operand converts as if by assignment to the
        // builtin's parameter type.
        let zero = self.value_is_null_pointer_constant();
        let lax = self.lax_vectors;
        if let Some(m) =
            Self::type_warning_with_flags(&self.structs, to_ty, self.ty, zero, false, lax)
        {
            let want = crate::badc_codegen::types::format_type(to_ty, &self.structs);
            let got = crate::badc_codegen::types::format_type(self.ty, &self.structs);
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
                .push_expr(super::super::ast::Expr::Cast { child, to_ty }, pos);
            args.push(cast_id);
        }
        Ok(())
    }

    /// The type a variadic argument of type `ty` travels as: a `long double`
    /// wider than `double` that the convention does not pass as its image is
    /// passed as the binary64 badc computes with.
    fn va_arg_slot_ty(&self, ty: i64) -> i64 {
        if crate::badc_codegen::types::is_long_double_scalar(ty)
            && self.target.long_double() != crate::badc_codegen::target::LongDoubleKind::F64
            && super::long_double_agg_desc(self.target, self.current_func_conv).is_none()
        {
            Ty::Double as i64
        } else {
            ty
        }
    }

    /// The `va_arg` class of a `long double` passed as its image, by its
    /// classification: memory on System V, a vector register on AAPCS64.
    fn long_double_va_kind(&self, ty: i64) -> Option<u8> {
        use crate::badc_codegen::abi_classify::{AggClass, RegClass, classify_aggregate};
        if !crate::badc_codegen::types::is_long_double_scalar(ty) {
            return None;
        }
        let conv = self.current_func_conv;
        let desc = super::long_double_agg_desc(self.target, conv)?;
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
    fn sysv_va_arg_eightbytes(&self, ty: i64) -> Option<(u8, u8)> {
        use crate::badc_codegen::abi_classify::{
            AggClass, RegClass, classify_aggregate, register_slots,
        };
        use crate::badc_codegen::op::VaArgDesc;
        let conv = self.current_func_conv;
        let abi = self.target.abi_for(conv);
        if !abi.sysv_host_variadic() || !is_struct_value_ty(ty) || is_vector_ty(&self.structs, ty) {
            return None;
        }
        let desc = super::host_abi_agg_desc_conv(&self.structs, self.target, conv, ty)?;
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

    /// C99 7.15.1.4p1: `va_start` reaches the variable arguments of the
    /// function it appears in, so that function's parameter list ends in
    /// `...`. It is rejected anywhere else, in every spelling.
    pub(super) fn require_variadic_function(&self, what: &str) -> Result<(), C5Error> {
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
    fn take_arg_pack(&mut self, tail: bool) -> Result<bool, C5Error> {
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
    pub(super) fn check_va_start_operand(
        &mut self,
        operand: Option<super::super::ast::ExprId>,
        at: crate::badc_codegen::diag::Site,
    ) {
        use super::super::ast::Expr;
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
                    let t = crate::badc_codegen::types::format_type(ty, &self.structs);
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
        args: &mut alloc::vec::Vec<super::super::ast::ExprId>,
    ) -> Result<(i64, Option<(FnType, i64)>), C5Error> {
        // The first operand is reduced to the `va_list`'s storage address;
        // the second is the packed `VaArgDesc`.
        self.expr(Token::Assign as i64)?;
        self.va_list_operand_address();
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
            let t = crate::badc_codegen::types::format_type(arg_ty, &self.structs);
            let p = crate::badc_codegen::types::format_type(promoted, &self.structs);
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
        let size = self.size_of_type(self.va_arg_slot_ty(arg_ty)) as i64;
        // C99 6.5.2.2p6: a floating argument past the promotions is `double`
        // and rides the fp save area; a pointer or integer the gp save area.
        // A 64- or 128-bit vector rides the fp save area too, one whole
        // register per argument (System V AMD64 psABI 3.2.3, AAPCS64 6.4.2
        // C.1), which the third class selects.
        use crate::badc_codegen::op::VaArgDesc;
        let by_ref = !is_pointer
            && crate::badc_codegen::aggregate::passes_by_reference(
                &self.structs,
                self.target,
                crate::badc_codegen::target::CallConv::Target,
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
            self.sysv_va_arg_eightbytes(arg_ty)
        };
        let conv = self.current_func_conv;
        let in_nothing = !is_pointer
            && super::host_abi_agg_desc_conv(&self.structs, self.target, conv, arg_ty)
                .is_some_and(|d| d.size == 0);
        let ptr_align = self.target.ptr_width_bytes() as u32;
        let (kind, align) = if in_nothing {
            (VaArgDesc::NONE, ptr_align)
        } else if is_pointer || by_ref {
            (VaArgDesc::INT, ptr_align)
        } else if homogeneous.is_some() {
            (
                VaArgDesc::HOMOGENEOUS,
                crate::badc_codegen::aggregate::va_arg_align(&self.structs, self.target, arg_ty),
            )
        } else if let Some((kind, _)) = sysv {
            (
                kind,
                crate::badc_codegen::aggregate::va_arg_align(&self.structs, self.target, arg_ty),
            )
        } else if let Some(kind) = self.long_double_va_kind(arg_ty) {
            (kind, 16)
        } else if is_vector_ty(&self.structs, arg_ty) && matches!(size, 8 | 16) {
            (
                VaArgDesc::VECTOR,
                crate::badc_codegen::aggregate::va_arg_align(&self.structs, self.target, arg_ty),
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
                crate::badc_codegen::aggregate::va_arg_align(&self.structs, self.target, arg_ty),
            )
        };
        let descriptor = VaArgDesc {
            size: size as u32,
            kind,
            align,
            by_ref,
            elements: homogeneous.map_or(0, |h| h.count() as u8),
            eightbytes: sysv.map_or(0, |(_, e)| e),
        }
        .pack();
        let desc_id = self.ast_emit_int_lit(descriptor, Ty::Int as i64);
        args.push(desc_id);
        if homogeneous.is_some() || kind == VaArgDesc::EIGHTBYTES {
            let slots = self.slots_of_type(arg_ty);
            let slot = self.reserve_object_slots(arg_ty, slots)?;
            self.record_multi_cell_temp(slot, slots, arg_ty);
            self.commit_block_slot(slot);
            let pos = self.ast_src_pos();
            args.push(self.ast.push_expr(
                super::super::ast::Expr::CompoundLiteral {
                    slot_off: slot,
                    ty: arg_ty,
                    array_size: 0,
                    init: super::super::ast::LocalInit::None,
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

    fn parse_direct_call(&mut self, id_idx: usize, spelled: String) -> Result<(), C5Error> {
        let callee_at = self.lex.position_at(self.operand_start);
        let builtin_spelling = super::super::preprocessor::builtins::library_alias(&spelled)
            .is_some_and(|f| self.library_name_is_opaque(f));
        let s = &self.symbols[id_idx];
        let is_sys_call = s.class == Token::Sys as i64;
        let old_style_def = s.class == Token::Fun as i64 && s.unprototyped_def;
        let callee = DirectCallee {
            params: s.params().to_vec(),
            param_fns: s.fn_type.params.fn_types.clone(),
            is_variadic: s.is_variadic(),
            name: spelled,
            is_sys_call,
            narrows_to_params: is_sys_call,
            ret_ty: s.type_,
            returns_struct: s.class == Token::Fun as i64
                && is_struct_value_ty(s.type_)
                && self.sve_type_of(s.type_).is_none(),
            count_known: s.prototyped() || old_style_def,
            count_is_constraint: s.prototyped(),
            prototyped: s.prototyped(),
            object_size_params: s.object_size_params,
            builtin_spelling,
            nonnull: s.nonnull.clone(),
        };
        let mut nargs = 0;
        // The per-argument stores consume the AST vstack slots they push;
        // the right-to-left re-push and the out-pointer push do not, so the
        // vstack is truncated back to this depth before the call node is
        // built.
        let saved_ast_vstack_depth = self.ast_vstack.len();
        let saved_loc_offs_for_result = self.loc_offs;
        let result_temp_off: i64 = if callee.returns_struct {
            let ret_ty = callee.ret_ty;
            let slots = self.slots_of_type(ret_ty);
            let off = self.reserve_slots(slots);
            if slots >= 1 {
                self.record_multi_cell_temp(off, slots, ret_ty);
            }
            off
        } else {
            0
        };
        // Arguments are evaluated left to right into staging slots (side
        // effects in source order) and pushed right to left, so the first
        // declared parameter sits on top of the c5 stack.
        let saved_loc_offs = self.loc_offs;
        let mut temp_offsets: Vec<i64> = Vec::new();
        // The call node takes the per-argument nodes in source order; an
        // argument without a node leaves the call without one.
        let mut ast_arg_ids: Vec<Option<super::super::ast::ExprId>> = Vec::new();
        if self.lex.tk != ')' {
            loop {
                let (temp_off, arg_ast) = self.parse_call_argument(&callee, nargs)?;
                temp_offsets.push(temp_off);
                ast_arg_ids.push(arg_ast);
                nargs += 1;
                if !self.list_separator(')', "argument")? {
                    break;
                }
            }
        }
        for &temp_off in temp_offsets.iter().rev() {
            self.emit_lea(temp_off);
            self.mark_emit_other();
            self.ast_psh();
        }
        // The hidden out-pointer goes ahead of the first declared argument;
        // the callee's `return s` writes through it.
        if callee.returns_struct {
            self.emit_lea(result_temp_off);
            self.ast_psh();
        }
        // The staging slots are released; the result temp stays reserved
        // until the enclosing expression consumes it.
        let target_loc_offs = if callee.returns_struct {
            saved_loc_offs_for_result + self.slots_of_type(callee.ret_ty)
        } else {
            saved_loc_offs
        };
        // A compound literal reserved while evaluating the arguments has
        // block lifetime (C99 6.5.2.5p5) and is never reclaimed here.
        self.loc_offs = target_loc_offs.max(self.committed_loc_offs);
        if callee.count_known && (nargs as usize) < callee.params.len() {
            let at_least = if callee.is_variadic { "at least " } else { "" };
            let text = format!(
                "too few arguments to `{}` (expected {at_least}{}, got {nargs})",
                callee.name,
                callee.params.len(),
            );
            let at = self.site();
            self.report_arity(
                callee.count_is_constraint,
                Code::TOO_FEW_ARGUMENTS,
                at,
                text,
            )?;
        }
        self.next()?;
        if self.symbols[id_idx].class == Token::Sys as i64
            || self.symbols[id_idx].class == Token::Fun as i64
        {
            // A binding the unit defines later becomes one of its
            // functions, so a call made while it was bound counts too.
            self.symbols[id_idx].binding.was_referenced = true;
            self.flush_pending_stores();
            self.pending.last_emit_was_indirect_call = false;
            self.ast_acc = None;
        } else if self.symbols[id_idx].class == Token::Loc as i64
            || self.symbols[id_idx].class == Token::Glo as i64
        {
            // A call through a function-pointer variable: the read counts for
            // the dead-store diagnostic.
            if self.symbols[id_idx].class == Token::Loc as i64 {
                self.symbols[id_idx].binding.was_referenced = true;
                self.symbols[id_idx].binding.was_read = true;
            }
            self.flush_pending_stores();
            self.pending.last_emit_was_indirect_call = true;
            self.ast_acc = None;
        } else {
            let name = self.symbols[id_idx].name.clone();
            let suggestion = self.include_hint(&name);
            return Err(self.compile_err(
                Code::UNDECLARED_IDENTIFIER,
                format!("unknown function `{name}`{suggestion}"),
            ));
        }
        self.ast_vstack.truncate(saved_ast_vstack_depth);
        self.emit_direct_call_ast(id_idx, &callee, ast_arg_ids, (result_temp_off, callee_at));
        if self.sve_type_of(self.ty).is_some() {
            return Ok(());
        }
        // C99 6.5.2.2p1: the called function returns void or a complete
        // object type.
        self.require_complete_value(self.ty, Code::INVALID_OPERANDS, |t| {
            format!(
                "calling `{}` with incomplete return type `{t}`",
                callee.name
            )
        })
    }

    /// One argument of a direct call, evaluated into its staging slot.
    /// Returns the slot and the argument's AST node.
    fn parse_call_argument(
        &mut self,
        callee: &DirectCallee,
        nargs: i64,
    ) -> Result<(i64, Option<super::super::ast::ExprId>), C5Error> {
        let arg_at = self.site();
        let temp_off = self.reserve_slots(1);

        self.emit_lea(temp_off);
        self.ast_psh();
        // Under -O an argument to a parameter whose subobject the callee
        // measures carries the subobject's bound into the inlined body.
        let measured = self.optimize && nargs < 32 && callee.object_size_params >> nargs & 1 == 1;
        if measured {
            self.pending.object_size_operands += 1;
            self.pending.object_ref = None;
        }
        // An SVE parameter takes an SVE value of its own type (ACLE).
        let sve_param = callee
            .params
            .get(nargs as usize)
            .copied()
            .filter(|&t| self.sve_type_of(t).is_some());
        let parsed = match sve_param {
            Some(want) => {
                let what = format!("argument {} of `{}`", nargs + 1, callee.name);
                self.parse_sve_operand(want, &what).map(|id| {
                    self.ast_acc = Some(id);
                    self.ty = want;
                })
            }
            None => self.expr(Token::Assign as i64),
        };
        if measured {
            self.pending.object_size_operands -= 1;
        }
        parsed?;
        if self.take_arg_pack(callee.is_variadic && nargs as usize >= callee.params.len())? {
            let arg_ast = self.ast_acc;
            self.ast_assign();
            return Ok((temp_off, arg_ast));
        }
        self.reject_unnamed_sve_argument(sve_param)?;
        let bound = (measured.then(|| self.pending.object_ref.take()).flatten())
            .filter(|r| r.addr)
            .and_then(|r| r.sub);

        if sve_param.is_some() {
        } else if (nargs as usize) < callee.params.len() {
            self.convert_declared_argument(callee, nargs, arg_at)?;
        } else {
            if callee.count_known && !callee.is_variadic {
                let text = format!(
                    "too many arguments to `{}` (expected {}, got at least {})",
                    callee.name,
                    callee.params.len(),
                    nargs + 1,
                );
                let constraint = callee.count_is_constraint;
                self.report_arity(constraint, Code::TOO_MANY_ARGUMENTS, arg_at, text)?;
            }
            // C99 6.5.2.2p6: an argument past the declared parameters, or to a
            // callee with no prototype, undergoes the default argument
            // promotions; `float` becomes `double`.
            if is_float_ty(self.ty) {
                self.convert_assign_rhs(Ty::Double as i64);
            }
        }

        if let Some(arg) = self.ast_acc.filter(|_| measured) {
            match bound {
                Some(extent) => self.ast_wrap_subobject_bound(arg, extent.remaining()),
                None => self.note_object_size_param(arg),
            }
        }
        if let Some(arg) = self
            .ast_acc
            .filter(|_| callee.builtin_spelling && nargs == 0)
        {
            self.ast_wrap_builtin_arg(arg);
        }
        let number = nargs as u32 + 1;
        if let Some(arg) = self.ast_acc
            && crate::badc_codegen::types::is_pointer_ty(self.ty)
            && let Some(&(_, attr)) = (callee.nonnull.iter()).find(|n| n.0 == number || n.0 == 0)
        {
            let at = arg_at.offset.map_or((arg_at.line as u32, 0), |o| {
                self.lex.position_at(o as usize)
            });
            self.sanitize_nonnull_arg(arg, number, attr, at);
        }
        let arg_ast = self.ast_acc;
        self.ast_assign();
        Ok((temp_off, arg_ast))
    }

    /// An SVE value passed where no SVE parameter `sve_param` takes it.
    fn reject_unnamed_sve_argument(&self, sve_param: Option<i64>) -> Result<(), C5Error> {
        if sve_param.is_some() || self.sve_type_of(self.ty).is_none() {
            return Ok(());
        }
        // TODO: an SVE value past the prototype, which AAPCS64 passes as
        // the address of a copy.
        let t = crate::badc_codegen::types::format_type(self.ty, &self.structs);
        Err(self.compile_err(
            Code::INVALID_ARGUMENTS,
            format!(
                "an SVE argument of type `{t}` past the prototype, which badc does not compile yet"
            ),
        ))
    }

    /// An argument count that does not match the callee's parameters: an
    /// error when it violates a constraint, else the warning `code`.
    fn report_arity(
        &mut self,
        constraint: bool,
        code: Code,
        at: Site,
        text: String,
    ) -> Result<(), C5Error> {
        if constraint {
            return Err(self.compile_err_at(Code::INVALID_ARGUMENTS, at.line, text));
        }
        self.warn_at(code, at, text);
        Ok(())
    }

    /// C99 6.5.2.2p7: an argument to a declared parameter undergoes the
    /// assignment conversion to the parameter type; a GNU `transparent_union`
    /// parameter takes the member the argument converts to.
    fn convert_declared_argument(
        &mut self,
        callee: &DirectCallee,
        nargs: i64,
        arg_at: Site,
    ) -> Result<(), C5Error> {
        let want = callee.params[nargs as usize];
        let arg_ty = self.ty;
        let zero = self.value_is_null_pointer_constant();
        let untyped = self.last_emit_was_indirect_call();
        // A GNU `transparent_union` parameter accepts an argument compatible
        // with any member and takes it as that member.
        let tu_member = Self::transparent_union_member(&self.structs, want, self.ty, zero);
        // A `Token::Sys` prototype may spell `char *` for `void *` or another
        // pointee signedness, so only its qualifiers are compared (C17
        // 6.5.16.1p1).
        let sys_exempt = [
            Code::INCOMPATIBLE_POINTER_TYPES,
            Code::NESTED_QUALIFIERS,
            Code::POINTER_SIGN,
        ];
        let arg_fn = self.value_fn_type(self.ast_acc);
        let want_fn = callee.param_fn(nargs as usize);
        let fn_checked = tu_member.is_none() && !callee.is_sys_call && {
            let context = format!("argument {} of `{}`", nargs + 1, callee.name);
            let what = (context.as_str(), "param", "arg");
            let (to, from) = ((want, &want_fn), (self.ty, &arg_fn));
            self.check_function_conversion(to, from, true, arg_at, what)?
        };
        if tu_member.is_none()
            && !fn_checked
            && let Some(m) = Self::type_warning_with_flags(
                &self.structs,
                want,
                self.ty,
                zero,
                untyped,
                self.lax_vectors,
            )
            .filter(|m| !(callee.is_sys_call && sys_exempt.contains(&m.code)))
        {
            let got = self.ty;
            let want_s = self.typed_text(want, &want_fn);
            let got_s = self.typed_text(got, &arg_fn);
            let text = format!(
                "{} in argument {} of `{}` (param={want_s}, arg={got_s})",
                m.reason,
                nargs + 1,
                callee.name,
            );
            // C99 6.5.2.2p2: an argument the parameter type cannot take by
            // assignment violates the constraint, a library prototype's too.
            if m.no_conversion {
                return Err(self.compile_err_at(Code::INCOMPATIBLE_TYPES, arg_at.line, text));
            }
            self.report_mismatch(&m, arg_at, text)?;
        }
        if tu_member.is_none() && !callee.is_sys_call && callee.prototyped {
            self.check_value_conversion_of(self.ast_acc, want, 0, arg_at);
        }
        if let Some(member_ty) = tu_member {
            // The member is materialized in an anonymous union object, so every
            // backend passes the union.
            self.convert_assign_rhs(member_ty);
            let slots = self.slots_of_type(want);
            let off = self.reserve_slots(slots);
            if slots >= 1 {
                self.record_multi_cell_temp(off, slots, want);
            }
            if let Some(value) = self.ast_acc.take() {
                let init = super::super::ast::LocalInit::Runtime {
                    zero_init: None,
                    elements: alloc::vec![super::super::ast::RuntimeInitElement {
                        offset: 0,
                        value: super::super::ast::RuntimeInitValue::Expr(value,),
                        ty: member_ty,
                        bitfield: None,
                    }],
                    unions: Default::default(),
                };
                self.ast_emit_compound_literal(off, want, 0, init);
            }
            self.ty = want;
        } else {
            self.convert_assign_rhs(want);
        }
        // C99 6.5.2.2p4: a libc import reads the argument at the full
        // register width, so an argument wider than an integer parameter is
        // narrowed here; a c5 callee narrows in its own parameter load.
        if callee.narrows_to_params
            && !is_pointer_ty(want)
            && !is_floating_scalar(want)
            && !is_struct_ty(want)
            && self.size_of_type(arg_ty) > self.size_of_type(want)
        {
            self.renormalize_to_width(want);
        }
        Ok(())
    }

    fn emit_direct_call_ast(
        &mut self,
        id_idx: usize,
        callee: &DirectCallee,
        ast_arg_ids: Vec<Option<super::super::ast::ExprId>>,
        (result_temp_off, callee_at): (i64, (u32, u32)),
    ) {
        // The result type of a call through a function-pointer variable is
        // the pointer's type less one level (`int (*)()` is `int`); a
        // variable that is not a function pointer calls as `int`.
        let is_var_call = self.symbols[id_idx].class == Token::Loc as i64
            || self.symbols[id_idx].class == Token::Glo as i64;
        let result_ty = if is_var_call {
            let vt = self.symbols[id_idx].type_;
            if self.symbols[id_idx].fn_ptr_indirection > 0 && is_pointer_ty(vt) {
                pointee_ty(vt)
            } else {
                Ty::Int as i64
            }
        } else {
            callee.ret_ty
        };
        // For a struct type the walker allocates the hidden out-pointer's
        // object and yields its address as the call's value.
        let callee_ty = self.symbols[id_idx].type_;
        let callee_id = self.ast_synthesize_callee(id_idx as u32, callee_ty);
        if is_var_call && let Some(f) = self.ast.callee_types.get(&callee_id).cloned() {
            self.sanitize_function_call(callee_id, (result_ty, &f), callee_at);
        }
        self.ast_emit_call(callee_id, ast_arg_ids.clone(), result_ty);
        // A struct result is its temp's address (the address-as-value rule).
        if callee.returns_struct {
            self.emit_lea(result_temp_off);
        }
        self.ty = result_ty;
        self.drop_operand_array_decay();
        // A callee whose result leads to a function pointer seeds the decay
        // depth as a loaded variable of the result's type does: at depth 0 a
        // unary `*` is the C99 6.3.2.1p4 no-op.
        if self.symbols[id_idx].class == Token::Fun as i64
            && self.symbols[id_idx].fn_ptr_indirection > 0
        {
            self.pending.fn_ptr_chain_depth = self.symbols[id_idx].fn_ptr_indirection - 1;
        } else if is_var_call && self.symbols[id_idx].fn_ptr_ret_indirection > 0 {
            self.pending.fn_ptr_chain_depth = self.symbols[id_idx].fn_ptr_ret_indirection - 1;
        }
    }

    fn parse_enum_constant(&mut self, id_idx: usize) -> Result<(), C5Error> {
        let val = self.symbols[id_idx].val;
        // The registration typed the constant: `int`, or the enumerated type
        // of an enumeration with a value outside `int` (C23 6.7.2.2).
        let ty = self.symbols[id_idx].type_;
        self.emit_int_constant(val, ty);
        self.zig_spelling(crate::c5::ast::Spelling::Enumerator(id_idx as u32));
        if let Some(e) = self.enumeration_of_constant(id_idx) {
            self.set_expr_enum(self.ast_acc, Some(e));
        }
        Ok(())
    }

    /// A function name used as a value (C99 6.3.2.1p4): the function's
    /// address, typed as the return type at one pointer level. A `Token::Sys`
    /// import has no compile-time address; the walker materializes its stub.
    fn parse_function_designator(&mut self, id_idx: usize) -> Result<(), C5Error> {
        if self.symbols[id_idx].class == Token::Fun as i64 {
            self.symbols[id_idx].binding.was_referenced = true;
            // The `CODE_BASE` bias tells the VM a function pointer from a data
            // pointer; the walker resolves the address on the SSA side.
            self.emit_imm(CODE_BASE as i64 + self.symbols[id_idx].val);
            self.ty = self.ptr_level(self.symbols[id_idx].type_);
            self.ast_emit_ident(id_idx as u32, self.ty);
            // A following unary `*` is the C99 6.3.2.1p4 no-op at every level
            // (`(****g)(...)` calls `g`).
            self.pending.fn_ptr_chain_depth = 0;
        } else {
            // An import has no compile-time address; the walker materializes the
            // import's stub address from the binding index in `val`.
            self.emit_imm(CODE_BASE as i64);
            self.ty = self.ptr_level(self.symbols[id_idx].type_);
            self.ast_emit_ident(id_idx as u32, self.ty);
            self.pending.fn_ptr_chain_depth = 0;
        }
        Ok(())
    }

    fn parse_register_variable(&mut self, id_idx: usize) -> Result<(), C5Error> {
        // A stack-, frame- or platform-register variable reads as a
        // register move; badc takes no write to one.
        if self.lex.tk == Token::Assign
            || self.lex.tk == Token::AssignOp
            || self.lex.tk == Token::Inc
            || self.lex.tk == Token::Dec
        {
            return Err(self.compile_err(
                Code::INVALID_OPERANDS,
                format!(
                    "cannot write register variable `{}`",
                    self.symbols[id_idx].name
                ),
            ));
        }
        self.symbols[id_idx].binding.was_referenced = true;
        self.symbols[id_idx].binding.was_read = true;
        self.mark_emit_other();
        self.ty = self.symbols[id_idx].type_;
        let kind = match self.symbols[id_idx].asm_register {
            Some(crate::badc_codegen::symbol::AsmRegister::FramePointer) => {
                crate::badc_codegen::op::Intrinsic::FrameAddress
            }
            Some(crate::badc_codegen::symbol::AsmRegister::Gp(_)) => {
                crate::badc_codegen::op::Intrinsic::PlatformRegister
            }
            _ => crate::badc_codegen::op::Intrinsic::StackPointer,
        };
        // The 32-bit view of the platform register (`w18`) is its low half:
        // the 64-bit read, converted.
        let narrow = kind == crate::badc_codegen::op::Intrinsic::PlatformRegister
            && self.size_of_type(self.ty) < 8;
        let args = alloc::vec::Vec::new();
        let intr_ty = if narrow { Ty::LongLong as i64 } else { self.ty };
        let pos = self.ast_src_pos();
        let id = self.ast.push_expr(
            super::super::ast::Expr::Intrinsic {
                kind: kind as i64,
                args,
                ty: intr_ty,
            },
            pos,
        );
        self.ast_acc = Some(id);
        if narrow {
            self.ast_emit_cast(id, self.ty);
        }
        Ok(())
    }

    fn parse_variable(&mut self, id_idx: usize) -> Result<(), C5Error> {
        let identifier_is_local = self.symbols[id_idx].class == Token::Loc as i64;
        if identifier_is_local {
            self.symbols[id_idx].binding.was_referenced = true;
            self.emit_lea(self.symbols[id_idx].val);
        } else if self.symbols[id_idx].class == Token::Glo as i64
            && self.symbols[id_idx].is_thread_local
        {
            // A `_Thread_local` object is reached through the target's TLS
            // sequence; the operand is its offset in the TLS block.
            self.mark_emit_other();
        } else if self.symbols[id_idx].class == Token::Glo as i64 {
            self.emit_data_imm(self.symbols[id_idx].val);
        } else if self.is_bare_noop(&self.symbols[id_idx].name) {
            self.ms_noop_value();
            return Ok(());
        } else {
            return Err(self.compile_err(
                Code::UNDECLARED_IDENTIFIER,
                format!("undefined variable {}", self.symbols[id_idx].name),
            ));
        }
        self.ty = self.symbols[id_idx].type_;
        let is_struct_value = is_struct_value_ty(self.ty);
        let is_array_var =
            self.symbols[id_idx].array_size != 0 || self.symbols[id_idx].is_zero_len_array;
        let is_vla_var = self.symbols[id_idx].is_vla;
        self.pending.object_ref = self.declared_object_ref(id_idx);
        // A function-pointer variable's return lineage reaches `(*fp)(args)`.
        let fn_ptr = self.symbols[id_idx].fn_ptr_indirection >= 1;
        if !is_array_var && !is_struct_value && fn_ptr {
            self.pending.indirect_callee_ret_fn_ptr = self.symbols[id_idx].fn_ptr_ret_indirection;
        }
        if is_vla_var && self.sve_type_of(self.ty).is_some() {
            // An SVE object is its storage's base, as a struct value is its
            // address.
            let ptr_slot = self.symbols[id_idx].vla_ptr_slot;
            self.ast_emit_vla_base(ptr_slot, self.ty);
        } else if is_vla_var {
            // C99 6.3.2.1p3: a VLA decays to its runtime base pointer, loaded
            // from the hidden slot.
            let ptr_slot = self.symbols[id_idx].vla_ptr_slot;
            let vla = self.vla_array_type(self.ty, self.symbols[id_idx].vla_size_slot);
            self.ty = self.ptr_level(self.ty);
            self.ast_emit_vla_base(ptr_slot, self.ty);
            self.pending.last_array_decay_vla = Some(struct_id_of(vla));
        } else if is_array_var {
            self.decay_array_variable(id_idx, identifier_is_local);
        } else if is_struct_value {
            if identifier_is_local {
                // A struct object's value is its address, with no load to track a
                // read by; the object counts as address-escaped.
                self.symbols[id_idx].binding.address_escaped = true;
            }
            self.ast_emit_ident(id_idx as u32, self.ty);
        } else {
            self.load_scalar_variable(id_idx, identifier_is_local);
        }
        if (is_vla_var || is_array_var)
            && self.symbols[id_idx].binding.register_storage
            && let Some(id) = self.ast_acc
        {
            self.register_decays.push((id, id_idx, self.lex.line));
        }
        Ok(())
    }

    /// The `register` arrays (C99 6.3.2.1p3) converted since the parse was
    /// `since` entries in, not taken by a subscript or read whole by
    /// `sizeof` or `typeof`: each takes the array's address, which is
    /// rejected.
    pub(super) fn check_register_decays(&mut self, since: usize) -> Result<(), C5Error> {
        match self.register_decays.get(since) {
            Some(&(_, sym, line)) => Err(self.register_address_err(sym, line)),
            None => Ok(()),
        }
    }

    /// The operand `id` reads the `register` array it names, for a
    /// subscript, `sizeof` or `typeof`, which does not convert it.
    pub(super) fn take_register_decay(&mut self, id: Option<super::super::ast::ExprId>) {
        self.register_decays.retain(|&(at, ..)| Some(at) != id);
    }

    /// The object a declared identifier designates, for
    /// `__builtin_object_size`: its own extent is both the whole object
    /// and, until a member step narrows it, the closest surrounding
    /// subobject. An array's value is that address, so it answers
    /// without a `&`. A VLA and an array of unspecified bound (C99
    /// 6.7.5.2p4) have no extent this unit knows.
    fn declared_object_ref(&mut self, id_idx: usize) -> Option<super::ObjectRef> {
        if !self.tracks_objects() || self.symbols[id_idx].is_vla {
            return None;
        }
        // A later declaration of the unit may still size the array.
        if self.symbols[id_idx].class == Token::Glo as i64
            && self.provisional_bounds.contains(&id_idx)
        {
            return None;
        }
        let elem = self.size_of_type(self.symbols[id_idx].type_) as i64;
        let count = self.symbols[id_idx].array_size;
        if count == 0 && !self.symbols[id_idx].is_zero_len_array {
            return Some(super::ObjectRef::declared(elem, None));
        }
        let bytes = if count > 0 {
            count * elem
        } else if self.symbols[id_idx].is_zero_len_array {
            0
        } else {
            return None;
        };
        Some(super::ObjectRef {
            addr: true,
            ..super::ObjectRef::declared(bytes, Some(bytes))
        })
    }

    /// C99 6.3.2.1p3: an array object used as a value is the address of
    /// its first element, typed as a pointer to that element, with the
    /// shape left for an enclosing `sizeof`, `typeof` or `&` to read.
    fn decay_array_variable(&mut self, id_idx: usize, identifier_is_local: bool) {
        if identifier_is_local {
            // The decayed address may be indexed, passed or stored, none of
            // which is tracked; the array counts as address-escaped.
            self.symbols[id_idx].binding.address_escaped = true;
        }
        let dims = self.symbols[id_idx].array_dims.clone();
        self.ty = self.array_value_ty(self.ty, &dims);
        self.ast_emit_ident(id_idx as u32, self.ty);
        // The count of elements the value points into reaches an enclosing
        // `sizeof`. `array_size` is `-1` for `extern T x[]`, whose size this
        // unit does not know (C99 6.7.5.2); the hint stays clear.
        let count = self.symbols[id_idx].array_size;
        if count > 0 {
            self.pending.last_array_decay_size = dims.first().copied().unwrap_or(count);
        } else if self.symbols[id_idx].is_zero_len_array {
            // A zero-length array signals its array-ness with the `-1`
            // sentinel; its count of 0 would read as no hint.
            self.pending.last_array_decay_size = -1;
        }
        // The dimension list lets `&arr` and `typeof` rebuild the array
        // type: a zero-length array records its bound so `typeof` reads
        // `T[0]`, and an unspecified outer bound (C99 6.7.5.2p4, `extern
        // T x[]`) is -1, where the symbol holds the 0 placeholder.
        let mut shape = dims;
        if self.symbols[id_idx].is_zero_len_array {
            if shape.is_empty() {
                shape.push(0);
            }
        } else if self.symbols[id_idx].array_size < 0 {
            match shape.first_mut() {
                Some(outer) => *outer = -1,
                None => shape.push(-1),
            }
        }
        self.pending.last_array_decay_dims = shape;
        // A function-pointer element keeps its prototype for `arr[i](args)`
        // and its decay depth for `(*arr[i])(...)`: the subscript consumes
        // an array level, not an indirection level.
        let fpi = self.symbols[id_idx].fn_ptr_indirection;
        if fpi > 0 {
            self.pending.fn_ptr_chain_depth = fpi - 1;
            self.pending.fn_ptr_depth_is_array_elem = true;
        }
        if fpi > 0 {
            self.pending.indirect_callee_ret_fn_ptr = self.symbols[id_idx].fn_ptr_ret_indirection;
        }
    }

    /// A scalar or pointer object: its value is loaded, and the load is
    /// left as the trailing emit so an assignment or `&` can retract it.
    fn load_scalar_variable(&mut self, id_idx: usize, identifier_is_local: bool) {
        self.mark_emit_scalar_load();
        self.ast_emit_ident(id_idx as u32, self.ty);
        if identifier_is_local {
            // The read is tentative: an assignment or `&` that retracts the load
            // restores `was_read` and the pending stores through
            // `last_loaded_local`.
            self.pending.last_loaded_local = Some(id_idx);
            self.pending.last_loaded_local_prior_was_read = self.symbols[id_idx].binding.was_read;
            self.pending.last_loaded_local_prior_pending =
                core::mem::take(&mut self.symbols[id_idx].binding.pending_stores);
            self.symbols[id_idx].binding.was_read = true;
        }
        // `mark_emit_scalar_load` cleared the decay depth; the load consumed
        // one indirection level of the symbol's `fn_ptr_indirection`.
        let fpi = self.symbols[id_idx].fn_ptr_indirection;
        if fpi > 0 {
            self.pending.fn_ptr_chain_depth = fpi - 1;
        }
    }

    fn parse_parenthesized(&mut self) -> Result<(), C5Error> {
        let open_at = self.lex.position();
        self.next()?;
        if self.lex.tk == '{' {
            self.parse_stmt_expr_body()?;
            // The body's last expression is a value, not a designator, and an
            // array one has decayed.
            self.pending.object_ref = None;
            self.drop_operand_array_decay();
        } else if self.lex_is_type_start() {
            self.parse_cast_or_compound_literal(open_at)?;
        } else {
            self.expr_or_void(Token::Assign as i64)?;
            // A comma chain is reached only in parentheses because
            // `expr(Assign)` leaves `,` to its caller.
            self.parse_comma_operators()?;
            if self.lex.tk == ')' {
                self.zig_grouped();
                self.next()?;
            } else {
                return Err(self.compile_err(Code::SYNTAX, "close paren expected"));
            }
        }
        Ok(())
    }

    fn parse_cast_or_compound_literal(&mut self, open_at: (u32, u32)) -> Result<(), C5Error> {
        let unprototyped = self.unprototyped_lists.len();
        let type_name = self.parse_type_name()?;
        self.note_cast_type_name(type_name.base);
        if self.lex.tk == ')' {
            self.next()?;
        } else {
            return Err(self.compile_err(Code::INVALID_OPERANDS, "bad cast"));
        }
        // `-Wstrict-prototypes` passes over a cast's type name.
        if self.lex.tk != '{' {
            self.unprototyped_lists.truncate(unprototyped);
        }
        if self.lex.tk == '{' && type_name.vla.is_some() {
            // C99 6.5.2.5p1: no variable-length array type; a type derived
            // from one would need its size stored before the literal.
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "a compound literal may not have a variably modified type",
            ));
        }
        if self.lex.tk == '{' {
            // C99 6.5.2.5p1: an object type, or an array of unknown size of one.
            self.require_complete_value(type_name.ty, Code::INVALID_INITIALIZER, |t| {
                format!("compound literal has incomplete type `{t}`")
            })?;
            // C99 6.5.2.5 compound literal: `(type){ init }`. An array
            // typedef's dimensions complete the type from the inside:
            // `(row[2]){...}` with `typedef int row[3]` is `int[2][3]`
            // (C99 6.7.7); a `*` absorbed the typedef array into the
            // pointee instead.
            let elem_fn = type_name
                .fn_ty
                .as_ref()
                .filter(|f| f.ptr_depth >= 1 && !type_name.dims.is_empty())
                .map(|f| (f.f.clone(), f.ptr_depth as i64));
            self.parse_block_compound_literal((type_name.ty, elem_fn), &type_name.dims)?;
            let row = (type_name.dims.len() > 1)
                .then(|| crate::badc_codegen::types::remove_ptr_level(self.ty));
            if type_name.typedef.is_some() || row.is_some() {
                let typedef = type_name.typedef;
                self.zig_spelling(crate::c5::ast::Spelling::Literal { typedef, row });
            }
            // `__builtin_object_size` answers unknown for a compound literal's object.
            self.pending.object_ref = None;
            if let Some(id) = self.ast_acc
                && let Some((f, depth)) = self.type_name_fn(type_name)
            {
                self.set_expr_fn(id, f, depth);
            }
            return Ok(());
        }
        let function = type_name.fn_ty.as_ref().is_some_and(|f| f.ptr_depth == 0);
        self.reject_cast_type(!type_name.dims.is_empty() || type_name.is_vla, function)?;
        self.parse_cast_operand(type_name, open_at)
    }

    /// C99 6.5.4p2: a cast names `void` or a scalar type.
    pub(super) fn reject_cast_type(&self, array: bool, function: bool) -> Result<(), C5Error> {
        if array || function {
            let what = if array { "array" } else { "function" };
            let text = format!("cast specifies {what} type");
            return Err(self.compile_err(Code::INVALID_OPERANDS, text));
        }
        Ok(())
    }

    /// The operand of a cast and its conversion to the named type
    /// (C99 6.5.4).
    /// The operand of the cast whose `(` is at `open_at`.
    fn parse_cast_operand(
        &mut self,
        type_name: TypeName,
        open_at: (u32, u32),
    ) -> Result<(), C5Error> {
        // C99 6.5.4p5: a cast to a qualified type is one to its
        // unqualified version.
        let t = strip_object_const(type_name.ty);
        let at = self.site();
        self.expr_or_void(Token::Inc as i64)?;
        let from_ty = self.ty;
        if !is_void_ty(t) {
            self.reject_void_value(self.ty)?;
            self.reject_incomplete_value(self.ty)?;
            self.check_cast(t, self.ty)?;
        }
        if let Some(to) = type_name.fn_ty.as_ref().filter(|f| f.ptr_depth == 1)
            && let Some(from) = self.value_fn_type(self.ast_acc).filter(|f| f.1 == 1)
        {
            self.check_function_cast((t, &to.f), (self.ty, &from.0), at);
        }
        if let Some(member) = self.union_cast_member(t, self.ty) {
            return self.union_cast_literal(t, member);
        }
        let cast_child_ast = self.ast_acc;
        // A cast between floating and integer converts; one within a class
        // (integer / pointer, float / double) keeps the bit pattern.
        let target_is_fp = is_floating_scalar(t);
        let source_is_fp = is_floating_scalar(self.ty);
        if target_is_fp ^ source_is_fp {
            self.ast_fpcast();
        } else if !target_is_fp
            && !source_is_fp
            && (self.target.ptr_width_bytes() < 8 || (!is_pointer_ty(t) && !is_pointer_ty(self.ty)))
        {
            // Values are kept sign- or zero-extended to 64 bits, so a narrowing
            // cast re-extends to the target width: a mask for an unsigned
            // target (or an ILP32 pointer), a shift pair for a signed one.
            let target_size = self.size_of_type(t);
            let source_size = self.size_of_type(self.ty);
            let target_is_unsigned = is_unsigned_ty(t)
                || (is_pointer_ty(t) && !crate::badc_codegen::types::is_ptr32_ty(t));
            if target_is_unsigned {
                let mask: i64 = match target_size {
                    1 => 0xff,
                    2 => 0xffff,
                    4 => 0xffff_ffff,
                    _ => -1,
                };
                if mask != -1 {
                    self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::And, mask);
                }
            } else if target_size == 1 || target_size == 2 || target_size == 4 {
                // Needed when the cast narrows, or when the source is unsigned at
                // the same width (`(signed char)(unsigned char)` must turn values
                // at or above 0x80 negative, C99 6.3.1.3); a widening or same-width
                // signed source is already extended.
                let source_is_unsigned = is_unsigned_ty(self.ty)
                    || (is_pointer_ty(self.ty)
                        && !crate::badc_codegen::types::is_ptr32_ty(self.ty));
                let needs_extend =
                    target_size < source_size || (target_size == source_size && source_is_unsigned);
                if needs_extend {
                    let bits = 64i64 - (target_size as i64) * 8;
                    self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Shl, bits);
                    self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Shr, bits);
                }
            }
        }
        self.ty = t;
        // C99 6.5.4: the value has the cast type, so an operand's array
        // shape does not reach an enclosing `sizeof` / `typeof`.
        self.drop_operand_array_decay();
        // The cast node replaces the conversion's intermediate nodes, which
        // have no consumer.
        if let Some(child) = cast_child_ast {
            self.sanitize_cast(child, from_ty, t, open_at);
            self.ast_emit_cast(child, t);
            self.zig_spelling(match type_name.typedef {
                Some(td) => crate::c5::ast::Spelling::Typedef(td),
                None => crate::c5::ast::Spelling::Cast,
            });
        }
        // C99 6.7.5.2p5: the variable-length array the cast type derives
        // from takes its size when the cast is evaluated.
        if let (Some(vm), Some(value)) = (type_name.vla, self.ast_acc) {
            self.ast_emit_comma(vm.store, value, t);
        }
        // The value's function-pointer lineage is the cast type's, which lets
        // a following `*` chain decay (`(**(finder_type*)p)(...)`); a cast to
        // any other type yields no function pointer and no designator.
        let fpi = type_name.fn_ptr_indirection.filter(|&f| f > 0);
        self.pending.fn_ptr_chain_depth = fpi.map_or(-1, |f| f - 1);
        self.pending.fn_ptr_depth_is_array_elem = false;
        // C99 6.5.2.2p7: a call through the cast uses the cast's function
        // type, whatever the operand declared.
        if let Some((f, depth)) = self.type_name_fn(type_name) {
            self.pending.indirect_callee_ret_fn_ptr = 0;
            if cast_child_ast.is_some()
                && let Some(id) = self.ast_acc
            {
                self.set_expr_fn(id, f, depth);
            }
        }
        Ok(())
    }

    /// The function type a value of type `type_name` has and its depth,
    /// when it is a pointer to a function; an array value decays one
    /// level further per dimension.
    pub(super) fn type_name_fn(&self, type_name: TypeName) -> Option<(FnType, i64)> {
        let dims = type_name.dims.len() as i64;
        let f = type_name.fn_ty.filter(|f| f.ptr_depth >= 1)?;
        Some((f.f, f.ptr_depth as i64 + dims))
    }

    fn parse_deref(&mut self) -> Result<(), C5Error> {
        let star_at = self.lex.position();
        self.next()?;
        self.expr(Token::Inc as i64)?;
        self.lvalue_at = star_at;
        let operand_ref = self.pending.object_ref.take();
        // Whether `*e` is an array row, whose value is its address; any
        // other pointer result is a value loaded out of the object.
        let mut row = false;
        if let Some(id) = self.ptr_array_id_depth1(self.ty) {
            row = true;
            // A pointer-to-array tag is never a function pointer, and a cast
            // leaves the decay depth at 0, so this is tested first: `*p` reaches
            // the array, which decays to a pointer to its first element (C99
            // 6.3.2.1p3) with no load. A decayed array of arrays is one.
            let pointer = self.ast_acc;
            self.decay_ptr_array_value(id);
            self.retag_expr_fn_depth(|d| if d >= 2 { d - 1 } else { d });
            self.zig_pointee(pointer);
        } else if self.value_is_function_pointer() {
            // C99 6.5.3.2p4: `*` on a pointer to a function yields the
            // function designator, which 6.3.2.1p4 decays right back to the
            // same pointer; the depth stays 0 so further `*`s decay too. A
            // decayed array of function pointers is not one: `*arr` is its
            // first element, loaded below. The operand's node stands for
            // the designator.
            self.retag_expr_fn_depth(|_| 0);
        } else {
            if is_pointer_ty(self.ty) {
                self.ty = pointee_ty(self.ty);
            } else {
                return Err(self.compile_err(Code::INVALID_OPERANDS, "bad dereference"));
            }
            // A struct value is its address: no load.
            let result_is_struct_value = is_struct_value_ty(self.ty);
            let deref_child_ast = self.ast_acc;
            if !result_is_struct_value {
                let prior_depth = self.pending.fn_ptr_chain_depth;
                let prior_elem = self.pending.fn_ptr_depth_is_array_elem;
                self.mark_emit_scalar_load();
                // A decayed array's depth already describes the element the
                // load reaches; otherwise a real dereference consumes one
                // indirection level toward the function pointer, and -1
                // (untracked) stays.
                if prior_elem {
                    self.pending.fn_ptr_chain_depth = prior_depth;
                } else if prior_depth > 0 {
                    self.pending.fn_ptr_chain_depth = prior_depth - 1;
                }
            }
            if let Some(child) = deref_child_ast {
                let result_ty = self.ty;
                let pos = self.ast_src_pos();
                let id = self.ast.push_expr(
                    super::super::ast::Expr::Unary {
                        op: super::super::ast::UnOp::Deref,
                        child,
                        ty: result_ty,
                    },
                    pos,
                );
                self.sanitize_bool_load(id, result_ty);
                if !is_void_ty(result_ty) {
                    let align = self.align_of_type(result_ty) as i64;
                    self.sanitize_access(id, operand_ref, (result_ty, align), star_at);
                }
                self.ast_acc = Some(id);
            }
            // `*arr` is the first element, not the array: an enclosing
            // `sizeof` reads `sizeof(T)`.
            self.drop_operand_array_decay();
        }
        // `*e` is element 0 of what `e` points at: of the object the
        // operand designates when its value is that address, and of an
        // object reached through a pointer otherwise.
        if self.tracks_objects() {
            let decays = row;
            self.pending.object_ref = Some(match operand_ref {
                Some(r) if r.addr => {
                    let stride = if decays {
                        self.pending.last_array_decay_bytes
                    } else {
                        self.size_of_type(self.ty) as i64
                    };
                    Self::object_ref_subscript(r, Some(0), stride, decays)
                }
                _ => super::ObjectRef {
                    addr: decays,
                    ..super::ObjectRef::THROUGH_POINTER
                },
            });
        }
        Ok(())
    }

    fn parse_label_address(&mut self) -> Result<(), C5Error> {
        // GNU C labels as values: `&&label` is the label's address as
        // `void *`; a forward reference is interned and resolved by the
        // walker.
        let label = self.parse_label_addr_operand()?;
        let pos = self.ast_src_pos();
        let id = self
            .ast
            .push_expr(super::super::ast::Expr::LabelAddr(label), pos);
        self.ast_acc = Some(id);
        self.ty = crate::badc_codegen::types::void_ptr_ty();
        Ok(())
    }

    fn parse_address_of(&mut self) -> Result<(), C5Error> {
        self.next()?;
        // The operand is designated, not read: `&*p` takes a `void *` `p`.
        self.expr_or_void(Token::Inc as i64)?;
        if let Some(operand) = self.ast_acc {
            self.sanitize_address_of(operand);
        }
        if let Some(sym) = self.ast_acc.and_then(|id| self.register_object(id)) {
            return Err(self.register_address_err(sym, self.lex.line));
        }
        // The result type is set before the trailing load is dropped, so
        // the `AddrOf` node built there carries the pointer type. A struct
        // value's address is already the value, and a load emitted earlier
        // in its chain (`p` for `p->mutex`) must stay, so the struct case is
        // decided on the type before any load is popped.
        let pre_addr_ty = self.ty;
        // C99 6.5.3.2p3: an operand of function type yields a pointer to
        // that function. 6.3.2.1p4 exempts `&`'s operand from the decay,
        // but c5 has no separate function type -- a designator already
        // carries the pointer tag -- so the result is the operand's own
        // type and no level is added.
        let addr_of_function = self.value_is_fn_designator();
        let vla = self.pending.last_array_decay_vla;
        // The shape of a decayed array operand, read before the load that
        // produced its value is considered: `&*p` on a pointer to an array
        // keeps the load of `p`, whose value is the array's address.
        let decayed_array = if is_pointer_ty(pre_addr_ty) {
            self.decayed_array(pre_addr_ty)
        } else {
            None
        };
        self.ty = self.ptr_level(self.ty);
        if is_struct_value_ty(pre_addr_ty) && !self.value_designates_object() {
            return Err(self.compile_err(Code::INVALID_OPERANDS, "bad address-of"));
        }
        if is_struct_value_ty(pre_addr_ty) {
            // The address stands; an `AddrOf` node over the lvalue forms the
            // walker handles records the pointer type, so a consumer tells a
            // struct pointer from a by-value struct. A compound literal is an
            // lvalue (C99 6.5.2.5p4); a call result keeps its struct type.
            let wrappable = match self.ast_acc {
                Some(id) => matches!(
                    self.ast.expr(id),
                    super::super::ast::Expr::Ident { .. }
                        | super::super::ast::Expr::Member { .. }
                        | super::super::ast::Expr::Index { .. }
                        | super::super::ast::Expr::Binary { .. }
                        | super::super::ast::Expr::CompoundLiteral { .. }
                        | super::super::ast::Expr::VlaBase { .. }
                        | super::super::ast::Expr::Unary {
                            op: super::super::ast::UnOp::Deref,
                            ..
                        }
                ),
                None => false,
            };
            if wrappable {
                self.ast_apply_unary(super::super::ast::UnOp::AddrOf);
            }
        } else if addr_of_function {
            // The designator's value is already the function's address.
            self.ty = pre_addr_ty;
            self.retag_expr_fn_depth(|_| 1);
            self.zig_spelling(crate::c5::ast::Spelling::FunctionAddress);
        } else if let Some(id) = vla {
            // A variable-length array: its address is the value.
            self.ty = self.ptr_level(crate::badc_codegen::types::struct_ty_for(id));
            self.drop_operand_array_decay();
            self.retag_expr_fn_depth(|d| d + 1);
        } else if let Some((elem_ty, dims)) = decayed_array {
            // A decayed array: its address was the value already, so `&` emits
            // nothing. C99 6.5.3.2p3: the type is pointer to the array, rebuilt
            // from the shape the decay left -- a whole array, a row of one or
            // of a pointer to one, a string literal -- so `(*p)[i]`, `p[i][j]`,
            // `p + 1`, `sizeof(&arr)` and `typeof(&arr)` see it.
            let agg = self.array_agg_type(elem_ty, &dims);
            self.ty = self.ptr_level(agg);
            self.zig_array_address(self.ty);
            self.drop_operand_array_decay();
            self.retag_expr_fn_depth(|d| d + 1);
        } else if self.pop_trailing_scalar_load() {
            // A scalar or pointer lvalue: dropping the load leaves its address.
        } else if matches!(
            self.ast_acc,
            Some(id) if matches!(
                self.ast.expr(id),
                super::super::ast::Expr::CompoundLiteral { .. }
            )
        ) {
            // C99 6.5.2.5p4: a compound literal is an lvalue. A scalar literal
            // was materialized without a trailing load, so the walker's lvalue
            // path yields its slot address.
            self.ast_apply_unary(super::super::ast::UnOp::AddrOf);
        } else {
            // C99 6.5.3.2p1: no lvalue, no function designator, no array.
            return Err(self.compile_err(Code::INVALID_OPERANDS, "bad address-of"));
        }
        // `&` adds one level toward a tracked function pointer; -1
        // (untracked) stays. The address of a function designator is the
        // same function pointer, so its depth is unchanged.
        if !addr_of_function && self.pending.fn_ptr_chain_depth >= 0 {
            self.pending.fn_ptr_chain_depth += 1;
        }
        // The value is now the address of the object the operand
        // designates, which is what `__builtin_object_size` answers for;
        // an array element's address answers for the array holding it.
        if let Some(r) = self.pending.object_ref {
            self.pending.object_ref = Some(super::ObjectRef {
                addr: true,
                sub: r.element_of.or(r.sub),
                element_of: None,
                ..r
            });
        }
        Ok(())
    }

    /// The `register` object the lvalue `id` designates, or is a member or
    /// an element of, by its symbol (C99 6.5.3.2p1).
    fn register_object(&self, id: super::super::ast::ExprId) -> Option<usize> {
        use super::super::ast::Expr;
        match *self.ast.expr(id) {
            Expr::Ident {
                sym, class, val, ..
            } if class == Token::Loc as i64 => {
                let s = &self.symbols[sym as usize];
                (s.binding.register_storage && s.val == val).then_some(sym as usize)
            }
            Expr::Member { obj, .. } if !is_pointer_ty(self.ast.expr_value_ty(obj)) => {
                self.register_object(obj)
            }
            // An element of an array object; a pointer's pointee is elsewhere.
            Expr::Index { array, .. } => match *self.ast.expr(array) {
                Expr::Ident { array_size, .. } | Expr::Member { array_size, .. }
                    if array_size != 0 =>
                {
                    self.register_object(array)
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The error for the address of a `register` object (C99 6.5.3.2p1).
    fn register_address_err(&self, sym: usize, line: usize) -> C5Error {
        let name = &self.symbols[sym].name;
        let text = format!("address of `register` object `{name}` requested");
        self.compile_err_at(Code::INVALID_OPERANDS, line, text)
    }

    /// C99 6.5.3.3p1; a GNU vector has its own rule.
    fn require_unary_operand(&self, op: &str, category: Category) -> Result<(), C5Error> {
        if is_vector_ty(&self.structs, self.ty) {
            return Ok(());
        }
        let what = format!("operand of unary `{op}`");
        self.require_category(self.ty, category, Code::INVALID_OPERANDS, &what)
    }

    /// The member of union `to` a GNU cast from `from` initializes: the
    /// first of `from`'s unqualified type, an array or a bit-field aside.
    pub(super) fn union_cast_member(
        &self,
        to: i64,
        from: i64,
    ) -> Option<crate::badc_codegen::types::StructField> {
        let unqualified = crate::badc_codegen::types::unqualified_object_ty;
        let u = self.structs.get(struct_id_of(to)).filter(|u| u.is_union)?;
        let plain =
            |f: &&crate::badc_codegen::types::StructField| f.array_size == 0 && f.bit_width == 0;
        (is_struct_value_ty(to) && unqualified(to) != unqualified(from))
            .then(|| {
                (u.fields.iter().filter(plain)).find(|f| unqualified(f.ty) == unqualified(from))
            })
            .flatten()
            .cloned()
    }

    /// C99 6.5.4p2 and C11 6.5.4p4: a cast to a non-`void` type converts a
    /// scalar to a scalar, and no pointer to or from a floating type. GNU C
    /// adds a cast to the operand's own type, a union from a member's type,
    /// and a cast between a vector and a vector or an integer (not `_Bool`)
    /// of the same size, and no other.
    pub(super) fn check_cast(&self, to: i64, from: i64) -> Result<(), C5Error> {
        let bare = |ty: i64| {
            crate::badc_codegen::types::sign_blind(
                crate::badc_codegen::types::unqualified_object_ty(ty),
            )
        };
        let vector = |ty: i64| is_vector_ty(&self.structs, ty);
        let lane_bits = |ty: i64| {
            vector(ty)
                || (self.operand(ty) == Operand::Integer
                    && !crate::badc_codegen::types::is_bool_ty(ty))
        };
        let fits = if vector(to) || vector(from) {
            lane_bits(to) && lane_bits(from) && self.size_of_type(to) == self.size_of_type(from)
        } else {
            match (self.operand(to), self.operand(from)) {
                (Operand::Pointer, Operand::Floating) | (Operand::Floating, Operand::Pointer) => {
                    false
                }
                (Operand::Other, _) | (_, Operand::Other) => {
                    bare(to) == bare(from) || self.union_cast_member(to, from).is_some()
                }
                _ => true,
            }
        };
        if fits {
            return Ok(());
        }
        let from = format_type(from, &self.structs);
        let to = format_type(to, &self.structs);
        Err(self.compile_err(
            Code::INVALID_OPERANDS,
            format!("invalid cast from `{from}` to `{to}`"),
        ))
    }

    fn parse_logical_not(&mut self) -> Result<(), C5Error> {
        self.next()?;
        self.expr(Token::Inc as i64)?;
        // A GNU vector is not an operand of `!`.
        self.require_category(
            self.ty,
            Category::Scalar,
            Code::INVALID_OPERANDS,
            "operand of unary `!`",
        )?;
        self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Eq, 0);
        self.zig_spelling(crate::c5::ast::Spelling::LogicalNot);
        self.ty = Ty::Int as i64;
        // The result is an `int` value, not the array a pointer operand
        // decayed from.
        self.drop_operand_array_decay();
        Ok(())
    }

    fn parse_bit_not(&mut self) -> Result<(), C5Error> {
        self.next()?;
        self.expr(Token::Inc as i64)?;
        self.require_unary_operand("~", Category::Integer)?;
        // Vector extension: `~v` is element-wise over an integer
        // vector and the result keeps the vector type (no promotion).
        if is_vector_ty(&self.structs, self.ty) {
            let elem_ty = self.structs[struct_id_of(self.ty)].fields[0].ty;
            if is_floating_scalar(elem_ty) {
                return Err(self.compile_err(
                    Code::INVALID_OPERANDS,
                    "invalid operand to unary `~` (vector of float)",
                ));
            }
            self.ast_apply_unary(super::super::ast::UnOp::BitNot);
        } else {
            // C99 6.5.3.3p4: the result has the promoted operand type, so a
            // `long` keeps its width and signedness for a following `>>`.
            // The node is built under that type: a `~` over a promoted
            // `uint8_t` is an `int` whose consumers convert it as one. A
            // 4-byte unsigned result is masked back: the xor set all 64 bits.
            let promoted = integer_promote(self.ty);
            self.ty = promoted;
            self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Xor, -1);
            self.zig_spelling(crate::c5::ast::Spelling::BitNot);
            if is_unsigned_ty(promoted) && self.size_of_type(promoted) == 4 {
                self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::And, 0xffff_ffff);
                self.zig_spelling(crate::c5::ast::Spelling::Mask);
            }
        }
        Ok(())
    }

    fn parse_unary_plus(&mut self) -> Result<(), C5Error> {
        // C99 6.5.3.3p2: the result has the promoted operand type; a
        // floating operand keeps its type.
        self.next()?;
        self.expr(Token::Inc as i64)?;
        self.require_unary_operand("+", Category::Arithmetic)?;
        if !is_floating_scalar(self.ty) {
            self.ty = integer_promote(self.ty);
            if self.ast_acc.and_then(|id| self.expr_enum(id)).is_some() {
                self.set_expr_enum(self.ast_acc, None);
            }
        }
        Ok(())
    }

    fn parse_unary_minus(&mut self) -> Result<(), C5Error> {
        let at = self.lex.position();
        self.next()?;
        // `-<integer constant>` folds; a floating constant does not, its
        // negation applies to the f64 bits.
        if self.lex.tk == Token::Num {
            let val = self.lex.ival;
            // C99 6.5.3.3p3: the promoted type of the constant's 6.4.4.1p5 type,
            // so a value past INT_MAX does not stay `int`.
            self.ty = integer_promote(self.num_token_type(val));
            // 6.2.5p9: an unsigned negation wraps modulo 2^N (`-1U` is
            // UINT_MAX).
            let negated = narrow_const_int(
                self.size_of_type(self.ty),
                is_unsigned_ty(self.ty),
                false,
                i128::from(val.wrapping_neg()),
            ) as i64;
            self.emit_imm(negated);
            self.ast_emit_int_lit(negated, self.ty);
            self.zig_negated_constant(val);
            self.next()?;
        } else {
            self.expr(Token::Inc as i64)?;
            self.require_unary_operand("-", Category::Arithmetic)?;
            if is_vector_ty(&self.structs, self.ty) {
                // Vector extension: `-v` is element-wise and the
                // result keeps the vector type (no promotion).
                self.ast_apply_unary(super::super::ast::UnOp::Neg);
            } else if is_floating_scalar(self.ty) {
                self.ast_neg();
            } else {
                // C99 6.5.3.3p3: the result has the promoted operand type.
                self.ty = integer_promote(self.ty);
                self.ast_neg();
                self.operator_at = at;
                let (acc, ty) = (self.ast_acc, self.ty);
                let checked = acc.is_some_and(|id| self.sanitize_arith(id, None, ty));
                // Negating the type minimum overflows the width, so a 32-bit
                // result is renormalized for a later 64-bit read.
                if self.size_of_type(self.ty) == 4 {
                    self.renormalize(self.ty, !self.wrapv && !checked);
                }
            }
        }
        Ok(())
    }

    /// C99 6.5.3.1: prefix `++` / `--`.
    fn parse_prefix_inc_dec(&mut self) -> Result<(), C5Error> {
        let is_inc = self.lex.tk == Token::Inc;
        let at = self.lex.position();
        self.next()?;
        self.expr(Token::Inc as i64)?;
        self.operator_at = at;
        self.require_modifiable(self.ty, if is_inc { "increment" } else { "decrement" })?;
        if let Some((lvalue, ty)) = self.direct_inc_lvalue() {
            return self.emit_direct_inc_dec(lvalue, ty, is_inc, false);
        }
        self.require_complete_pointee(self.ty, if is_inc { "++" } else { "--" })?;
        let (lvalue, fn_ptr_step) = self.inc_dec_lvalue("pre-increment")?;
        let step = if fn_ptr_step {
            1
        } else {
            self.pointee_step(self.ty)
        };
        self.emit_imm(step);
        self.ast_binop(if is_inc {
            crate::badc_codegen::ir::BinOp::Add
        } else {
            crate::badc_codegen::ir::BinOp::Sub
        });
        self.ast_assign();
        let ty = self.ty;
        if let (Some(lvalue), Some(slot)) = (lvalue, self.vla_pointee_slot(ty)) {
            self.ast_acc = Some(self.vla_step_assign(lvalue, slot, is_inc, ty));
        } else if let Some(lvalue) = lvalue {
            self.ast_emit_pre_inc(lvalue, if is_inc { step } else { -step }, ty);
        }
        Ok(())
    }

    /// `lvalue += size` (or `-=`) for a pointer to a variable-length array.
    fn vla_step_assign(
        &mut self,
        lvalue: super::super::ast::ExprId,
        slot: i64,
        is_inc: bool,
        ty: i64,
    ) -> super::super::ast::ExprId {
        let pos = self.ast_src_pos();
        let size = self.ast_emit_vla_sizeof(slot);
        let op = if is_inc {
            crate::badc_codegen::ir::BinOp::Add
        } else {
            crate::badc_codegen::ir::BinOp::Sub
        };
        self.ast.push_expr(
            super::super::ast::Expr::CompoundAssign {
                op,
                lhs: lvalue,
                rhs: size,
                ty,
                op_ty: ty,
                nsw: false,
            },
            pos,
        )
    }

    /// The lvalue of a `++` / `--` that reads and stores through the
    /// trailing load: the load becomes a push of the address, and the
    /// local it read is recorded as read and written. Returns the lvalue
    /// node and whether the value is a function pointer, which steps by
    /// one byte.
    fn inc_dec_lvalue(
        &mut self,
        what: &str,
    ) -> Result<(Option<super::super::ast::ExprId>, bool), C5Error> {
        self.reject_function_designator(what)?;
        let lvalue = self.ast_acc;
        let fn_ptr_step = self.value_is_function_pointer();
        self.rewrite_trailing_load_as_psh().ok_or_else(|| {
            self.compile_err(Code::INVALID_OPERANDS, format!("bad lvalue in {what}"))
        })?;
        let at = self.site();
        if let Some(idx) = self.take_last_loaded_local() {
            self.symbols[idx].binding.was_read = true;
            self.symbols[idx].binding.was_written = true;
            self.record_local_read(idx);
            self.record_local_store(idx, at);
        }
        self.mark_emit_other();
        self.ast_psh();
        Ok((lvalue, fn_ptr_step))
    }

    /// A `++` / `--` on a bitfield member or a 128-bit integer, whose
    /// read is not one scalar load: the node is built over the lvalue and
    /// the walker performs the read-modify-write.
    fn emit_direct_inc_dec(
        &mut self,
        lvalue: super::super::ast::ExprId,
        ty: i64,
        is_inc: bool,
        postfix: bool,
    ) -> Result<(), C5Error> {
        let by = if is_inc { 1 } else { -1 };
        let src = self.ast_src_pos();
        let expr = if postfix {
            self.next()?;
            super::super::ast::Expr::PostInc {
                lvalue,
                by,
                ty,
                nsw: false,
            }
        } else {
            super::super::ast::Expr::PreInc {
                lvalue,
                by,
                ty,
                nsw: false,
            }
        };
        let id = self.ast.push_expr(expr, src);
        self.ast_acc = Some(id);
        self.ty = ty;
        Ok(())
    }

    /// One step of the precedence-climbing loop: the postfix or binary
    /// operator at the current token, applied to the operand the loop holds.
    fn parse_operator(&mut self) -> Result<(), C5Error> {
        self.reject_void_value(self.ty)?;
        let lhs_ty = self.ty;
        // An operator consumes the operand, so its array shape does not
        // reach an enclosing `sizeof`.
        self.drop_operand_array_decay();
        let object_ref = self.pending.object_ref.take();
        // The postfix steps that keep designating an object re-set the
        // channel; every other operator consumes the operand, so what
        // its own subexpressions left there does not stand.
        let designates = self.lex.tk == Token::Brak
            || self.lex.tk == Token::Arrow
            || self.lex.tk == Token::Dot
            || self.lex.tk == Token::AddOp
            || self.lex.tk == Token::SubOp;
        // A subscript or a member access may select an array, whose shape
        // it records; every other operator yields a value that is not one
        // (C99 6.3.2.1p3), whatever its right operand decayed from.
        let selects =
            self.lex.tk == Token::Brak || self.lex.tk == Token::Arrow || self.lex.tk == Token::Dot;
        let applied = if self.lex.tk == '(' {
            self.parse_indirect_call()
        } else if self.lex.tk == Token::Assign {
            self.parse_assignment(lhs_ty)
        } else if self.lex.tk == Token::AssignOp {
            self.parse_compound_assignment(lhs_ty)
        } else if self.lex.tk == Token::Cond {
            self.parse_conditional()
        } else if let Some(op) = binary_op(self.lex.tk.raw()) {
            self.parse_binary(lhs_ty, op, object_ref)
        } else if self.lex.tk == Token::Inc || self.lex.tk == Token::Dec {
            self.parse_postfix_inc_dec()
        } else if self.lex.tk == Token::Brak {
            self.parse_subscript(lhs_ty, object_ref)
        } else if self.lex.tk == Token::Arrow || self.lex.tk == Token::Dot {
            self.parse_member_access(lhs_ty, object_ref)
        } else {
            Err(self.compile_err(
                Code::INTERNAL,
                format!(
                    "compiler error: unexpected {}",
                    super::super::token::describe(self.lex.tk)
                ),
            ))
        };
        if !designates {
            self.pending.object_ref = None;
        }
        if !selects {
            self.drop_operand_array_decay();
        }
        applied
    }

    fn parse_indirect_call(&mut self) -> Result<(), C5Error> {
        let callee_ast = self.ast_acc;
        let callee_at = self.lex.position_at(self.operand_start);
        let callee_text = String::from(self.lex.text_from(self.operand_start));
        let ast_vstack_snapshot = self.ast_vstack.len();
        let mut indirect_arg_ids: alloc::vec::Vec<Option<super::super::ast::ExprId>> =
            alloc::vec::Vec::new();
        // A call on a function-pointer value: `s.fp(args)`, `arr[i](args)`,
        // `(*fp)(args)`, `(**fpp)(args)`. Unary `*` cannot know that its
        // operand will be called and loads through the last pointer level
        // regardless; when the type ended below a pointer and the last emit
        // was a pointer-sized load, that load is dropped and the level
        // restored (C99 6.3.2.1p4).
        if !is_pointer_ty(self.ty) {
            let trailing = self.current_scalar_load_kind();
            let is_load = matches!(
                trailing,
                Some(LoadKind::I64)
                    | Some(LoadKind::U8)
                    | Some(LoadKind::I32)
                    | Some(LoadKind::U32)
            );
            if is_load {
                self.clear_recent_emits();
                self.ty = self.ptr_level(self.ty);
            }
        }
        self.next()?;
        // The result type is the function pointer's type less one level
        // (`int (*)()` is `int`); a non-pointer callee calls as `int`.
        let callee_fp_ty = self.ty;
        let indirect_ret_ty = if is_pointer_ty(callee_fp_ty) {
            pointee_ty(callee_fp_ty)
        } else {
            Ty::Int as i64
        };
        // C99 6.5.2.2p1, as for a direct call.
        if self.sve_type_of(indirect_ret_ty).is_none() {
            self.require_complete_value(indirect_ret_ty, Code::INVALID_OPERANDS, |t| {
                format!("calling a function with incomplete return type `{t}`")
            })?;
        }
        let fp_temp = self.reserve_slots(1);
        self.mark_emit_other();
        // Arguments are evaluated left to right into staging slots and
        // converted to the parameter types of the callee expression's
        // function type (C99 6.5.2.2p7), as for a direct call.
        let callee_fn = self.callee_fn(callee_ast);
        let callee = callee_fn.as_ref().map(|f| DirectCallee {
            params: f.params.types.clone(),
            param_fns: f.params.fn_types.clone(),
            is_variadic: f.params.variadic,
            name: callee_text,
            is_sys_call: callee_ast.is_some_and(|id| self.fn_type_from_binding(id)),
            narrows_to_params: false,
            ret_ty: indirect_ret_ty,
            returns_struct: false,
            count_known: f.params.prototyped,
            count_is_constraint: f.params.prototyped,
            prototyped: f.params.prototyped,
            object_size_params: 0,
            builtin_spelling: false,
            nonnull: Vec::new(),
        });
        let callee_ret_fn_ptr = core::mem::take(&mut self.pending.indirect_callee_ret_fn_ptr);
        let mut arg_idx: usize = 0;
        let call_line = self.lex.line;
        if self.lex.tk != ')' {
            loop {
                let temp_off = self.reserve_slots(1);
                let arg_at = self.site();
                self.emit_lea(temp_off);
                self.ast_psh();
                let sve_param = (callee.as_ref())
                    .and_then(|c| c.params.get(arg_idx).copied())
                    .filter(|&t| self.sve_type_of(t).is_some());
                match sve_param {
                    Some(want) => {
                        let what = format!("argument {} of the call", arg_idx + 1);
                        self.ast_acc = Some(self.parse_sve_operand(want, &what)?);
                        self.ty = want;
                    }
                    None => self.expr(Token::Assign as i64)?,
                }
                let tail = callee
                    .as_ref()
                    .is_some_and(|c| c.is_variadic && arg_idx >= c.params.len());
                let pack = self.take_arg_pack(tail)?;
                if !pack {
                    self.reject_unnamed_sve_argument(sve_param)?;
                }
                match &callee {
                    _ if sve_param.is_some() || pack => {}
                    Some(c) if arg_idx < c.params.len() => {
                        self.convert_declared_argument(c, arg_idx as i64, arg_at)?;
                    }
                    // C99 6.5.2.2p6: past the prototype, or with none, `float` becomes `double`.
                    Some(_) if is_float_ty(self.ty) => self.convert_assign_rhs(Ty::Double as i64),
                    _ => {}
                }
                indirect_arg_ids.push(self.ast_acc);
                self.ast_assign();
                arg_idx += 1;
                if !self.list_separator(')', "argument")? {
                    break;
                }
            }
        }
        if let Some(p) = callee_fn
            .as_ref()
            .map(|f| &f.params)
            .filter(|p| p.prototyped)
        {
            let (want, variadic) = (p.types.len(), p.variadic);
            if arg_idx < want || (arg_idx > want && !variadic) {
                let (dir, at_least) = if arg_idx < want {
                    ("few", if variadic { "at least " } else { "" })
                } else {
                    ("many", "")
                };
                let text = format!(
                    "too {dir} arguments to function call (expected {at_least}{want}, got {arg_idx})"
                );
                return Err(self.compile_err_at(Code::INVALID_ARGUMENTS, call_line, text));
            }
        }
        self.next()?; // consume `)`
        self.flush_pending_stores();
        self.pending.last_emit_was_indirect_call = true;
        self.ast_acc = None;
        let _ = fp_temp;
        self.ty = indirect_ret_ty;
        // A callee returning a function pointer leaves one, so a following
        // unary `*` is the C99 6.3.2.1p4 no-op.
        if callee_ret_fn_ptr > 0 {
            self.pending.fn_ptr_chain_depth = callee_ret_fn_ptr - 1;
        }
        self.drop_operand_array_decay();
        self.ast_vstack.truncate(ast_vstack_snapshot);
        self.emit_indirect_call_ast(callee_ast, indirect_arg_ids, callee_fn, callee_at);
        Ok(())
    }

    fn emit_indirect_call_ast(
        &mut self,
        callee_ast: Option<super::super::ast::ExprId>,
        indirect_arg_ids: alloc::vec::Vec<Option<super::super::ast::ExprId>>,
        callee_fn: Option<FnType>,
        callee_at: (u32, u32),
    ) {
        let return_ty = self.ty;
        if let Some(callee_id) = callee_ast {
            let pos = self.ast_src_pos();
            let mut resolved: alloc::vec::Vec<super::super::ast::ExprId> =
                alloc::vec::Vec::with_capacity(indirect_arg_ids.len());
            let mut all_some = true;
            for a in indirect_arg_ids {
                match a {
                    Some(id) => resolved.push(id),
                    None => {
                        all_some = false;
                        break;
                    }
                }
            }
            if all_some {
                // The walker places the arguments by it after the scope is gone.
                if let Some(f) = callee_fn {
                    self.sanitize_function_call(callee_id, (return_ty, &f), callee_at);
                    self.ast.callee_types.insert(callee_id, f);
                }
                let id = self.ast.push_expr(
                    super::super::ast::Expr::Call {
                        callee: callee_id,
                        args: resolved,
                        ty: return_ty,
                    },
                    pos,
                );
                self.ast_acc = Some(id);
            } else {
                self.ast_acc = None;
            }
        } else {
            self.ast_acc = None;
        }
    }

    /// C17 6.3.2.1p1: `*fp` designates a function, not an object, though its
    /// node is the pointer's.
    fn reject_function_designator(&self, what: &str) -> Result<(), C5Error> {
        let designator = self
            .ast_acc
            .and_then(|id| self.expr_fn(id))
            .is_some_and(|(_, d)| d == 0);
        if designator {
            return Err(self.compile_err(Code::INVALID_OPERANDS, format!("bad lvalue in {what}")));
        }
        Ok(())
    }

    fn parse_assignment(&mut self, lhs_ty: i64) -> Result<(), C5Error> {
        self.require_modifiable(lhs_ty, "assignment")?;
        self.reject_function_designator("assignment")?;
        let lhs_fn = self.ast_acc.and_then(|id| self.expr_fn(id));
        self.next()?;
        // A parenthesized bitfield lvalue (`(s.f) = v`, C99 6.5.1p5) arrives
        // as the read node the member parser built, since the parentheses
        // hid the `=`; it becomes a bitfield store.
        let bf_lvalue = self
            .object_lvalue()
            .and_then(|id| match &self.ast.exprs[id as usize] {
                super::super::ast::Expr::Member {
                    obj,
                    field_off,
                    bitfield: Some(desc),
                    ..
                } => Some((*obj, *field_off, *desc)),
                _ => None,
            });
        let lhs_is_struct_value = is_struct_value_ty(lhs_ty);
        if let Some((obj, field_off, desc)) = bf_lvalue {
            let at = self.site();
            self.expr(Token::Assign as i64)?;
            let bits = u32::from(desc.bit_width);
            self.check_value_conversion_of(self.ast_acc, desc.ty, bits, at);
            if let Some(rhs) = self.ast_acc {
                self.ty = Ty::Int as i64;
                let res_ty = self.ty;
                self.ast_emit_bitfield_assign(obj, field_off, desc, rhs, res_ty);
            }
        } else if lhs_is_struct_value && self.value_designates_object() {
            self.parse_struct_assignment(lhs_ty)?;
        } else if self.rewrite_trailing_load_as_psh().is_some() {
            // The trailing load becomes a push of the address. The dead-store
            // record follows the right operand's parse: `x = x + 1` reads the
            // prior value.
            let at = self.site();
            let assigned_local = self.take_last_loaded_local();
            if let Some(idx) = assigned_local {
                self.symbols[idx].binding.was_written = true;
            }
            self.expr(Token::Assign as i64)?;
            let rhs_is_zero = self.value_is_null_pointer_constant();
            let rhs_is_untyped = self.last_emit_was_indirect_call();
            let rhs_fn = self.value_fn_type(self.ast_acc);
            let what = ("assignment", "lhs", "rhs");
            let (to, from) = ((lhs_ty, &lhs_fn), (self.ty, &rhs_fn));
            if !self.check_function_conversion(to, from, false, at, what)?
                && let Some(m) = Self::type_warning_with_flags(
                    &self.structs,
                    lhs_ty,
                    self.ty,
                    rhs_is_zero,
                    rhs_is_untyped,
                    self.lax_vectors,
                )
            {
                let lhs_s = self.typed_text(lhs_ty, &lhs_fn);
                let rhs_s = self.typed_text(self.ty, &rhs_fn);
                let text = format!("{} in assignment (lhs={lhs_s}, rhs={rhs_s})", m.reason);
                if m.no_conversion {
                    return Err(self.compile_err_at(Code::INVALID_OPERANDS, at.line, text));
                }
                self.report_mismatch(&m, at, text)?;
            }
            self.check_value_conversion_of(self.ast_acc, lhs_ty, 0, at);
            self.convert_assign_rhs(lhs_ty);
            self.ty = lhs_ty;
            self.ast_assign();
            if let Some(idx) = assigned_local {
                self.record_local_store(idx, at);
                let prior = core::mem::replace(&mut self.symbols[idx].binding.was_read, true);
                self.pending.value_assignment = self.ast_acc.map(|id| (id, idx, prior));
            }
        } else {
            return Err(self.compile_err(Code::INVALID_OPERANDS, "bad lvalue in assignment"));
        }
        Ok(())
    }

    fn parse_struct_assignment(&mut self, lhs_ty: i64) -> Result<(), C5Error> {
        // The walker emits the copy from the node and yields the
        // destination address. The lvalue is not pushed on the AST vstack:
        // a subexpression leaves the vstack as found, or an enclosing
        // assignment pops the stray entry as its own lvalue. Decided before
        // the scalar rewrite: `*p = s` on a struct pointer leaves the
        // pointer's load tag, which the scalar path would rewrite.
        let struct_lhs_ast = self.ast_acc.take();
        self.mark_emit_other();
        if self.sve_type_of(lhs_ty).is_some() {
            let rhs = self.parse_sve_operand(lhs_ty, "assignment")?;
            self.mark_emit_other();
            self.ty = lhs_ty;
            let pos = self.ast_src_pos();
            self.ast_acc = struct_lhs_ast.map(|lhs| {
                let e = super::super::ast::Expr::Assign {
                    lhs,
                    rhs,
                    ty: lhs_ty,
                };
                self.ast.push_expr(e, pos)
            });
            return Ok(());
        }
        self.expr(Token::Assign as i64)?;
        let mut struct_rhs_ast = self.ast_acc;
        if !is_struct_ty(self.ty) || struct_ptr_depth(self.ty) != 0 {
            // A scalar assigned to a 128-bit integer is widened by a cast; any
            // other struct rejects a non-struct operand (C99 6.5.16.1p1).
            if self.is_int128_ty(lhs_ty) {
                if let Some(rhs) = struct_rhs_ast {
                    let pos = self.ast_src_pos();
                    struct_rhs_ast = Some(self.ast.push_expr(
                        super::super::ast::Expr::Cast {
                            child: rhs,
                            to_ty: lhs_ty,
                        },
                        pos,
                    ));
                }
                self.ty = lhs_ty;
            } else {
                return Err(self.compile_err(
                    Code::INVALID_OPERANDS,
                    "cannot assign non-struct value to a struct",
                ));
            }
        }
        // C99 6.5.16.1p1: compatible unqualified struct types; lvalue
        // conversion (6.3.2.1p2) dropped the qualifiers, and the 128-bit
        // integer's signedness bit converts by a bit copy (6.3.1.3).
        if crate::badc_codegen::types::strip_unsigned(lhs_ty)
            != crate::badc_codegen::types::strip_unsigned(self.ty)
            && !Self::lax_vector_pair(&self.structs, lhs_ty, self.ty, self.lax_vectors)
        {
            let lhs_s = format_type(lhs_ty, &self.structs);
            let rhs_s = format_type(self.ty, &self.structs);
            let vector =
                is_vector_ty(&self.structs, lhs_ty) || is_vector_ty(&self.structs, self.ty);
            let what = if vector { "types" } else { "struct types" };
            return Err(self.compile_err(
                Code::INCOMPATIBLE_TYPES,
                format!("{what} differ on either side of `=` (lhs={lhs_s}, rhs={rhs_s})"),
            ));
        }
        self.mark_emit_other();
        self.ty = lhs_ty;
        if let (Some(lhs), Some(rhs)) = (struct_lhs_ast, struct_rhs_ast) {
            let pos = self.ast_src_pos();
            let id = self.ast.push_expr(
                super::super::ast::Expr::Assign {
                    lhs,
                    rhs,
                    ty: lhs_ty,
                },
                pos,
            );
            self.ast_acc = Some(id);
        } else {
            self.ast_acc = None;
        }
        Ok(())
    }

    fn parse_compound_assignment(&mut self, lhs_ty: i64) -> Result<(), C5Error> {
        self.reject_function_designator("compound assignment")?;
        self.require_modifiable(lhs_ty, "assignment")?;
        // The lexer left the operator's token in `lex.ival`.
        let binop = self.lex.ival;
        let compound_lhs_ast = self.object_lvalue();
        // Vector extension: `v OP= w` is `v = v OP w` (C99 6.5.16.2p3),
        // with the side-effect-free lvalue as both store target and
        // operand.
        if is_vector_ty(&self.structs, lhs_ty) && is_vector_binop_token(binop) {
            return self.parse_vector_compound_assignment(lhs_ty, binop, compound_lhs_ast);
        }
        // The 128-bit integer's lvalue is an address and a bit-field's is
        // the read node the member parser built: neither has a scalar load
        // to rewrite, and the walker evaluates both once (C99 6.5.16.2p3).
        let is_bitfield = compound_lhs_ast.is_some_and(|id| {
            matches!(
                self.ast.expr(id),
                super::super::ast::Expr::Member {
                    bitfield: Some(_),
                    ..
                }
            )
        });
        if self.is_int128_ty(lhs_ty) || is_bitfield {
            return self.parse_rmw_compound_assignment(lhs_ty, binop, compound_lhs_ast);
        }
        self.parse_scalar_compound_assignment(binop, compound_lhs_ast)
    }

    fn parse_vector_compound_assignment(
        &mut self,
        lhs_ty: i64,
        binop: i64,
        compound_lhs_ast: Option<super::super::ast::ExprId>,
    ) -> Result<(), C5Error> {
        let vec_ty = lhs_ty;
        let op_name = vector_binop_name(binop);
        let lhs_node = compound_lhs_ast.ok_or_else(|| {
            self.compile_err(Code::INVALID_OPERANDS, "bad lvalue in compound assignment")
        })?;
        let pos = self.ast_src_pos();
        self.next()?; // consume `OP=`
        self.expr(Token::Assign as i64)?; // parse the rhs
        let rhs_node = self.ast_acc.ok_or_else(|| {
            self.compile_err(Code::INVALID_OPERANDS, "bad operand in compound assignment")
        })?;
        if self.vector_binop_ty(vec_ty, self.ty, op_name) != Some(vec_ty) {
            return Err(self.compile_err(
                Code::INVALID_OPERANDS,
                format!("invalid operands to vector compound `{op_name}=`"),
            ));
        }
        // The nominal opcode; the walker picks the signed /
        // unsigned / floating flavor from the element type.
        let bop = vector_binop_op(binop);
        let bin = self.ast.push_expr(
            super::super::ast::Expr::Binary {
                op: bop,
                lhs: lhs_node,
                rhs: rhs_node,
                ty: vec_ty,
            },
            pos,
        );
        let asg = self.ast.push_expr(
            super::super::ast::Expr::Assign {
                lhs: lhs_node,
                rhs: bin,
                ty: vec_ty,
            },
            pos,
        );
        self.ast_acc = Some(asg);
        self.ty = vec_ty;
        Ok(())
    }

    /// `E1 op= E2` over a 128-bit integer or a bit-field. Its overflow is
    /// never marked undefined: a bit-field's is a conversion to its
    /// width, and the 128-bit operations do not carry the mark.
    fn parse_rmw_compound_assignment(
        &mut self,
        lhs_ty: i64,
        binop: i64,
        compound_lhs_ast: Option<super::super::ast::ExprId>,
    ) -> Result<(), C5Error> {
        let lhs_node = compound_lhs_ast.ok_or_else(|| {
            self.compile_err(Code::INVALID_OPERANDS, "bad lvalue in compound assignment")
        })?;
        let at = self.lex.position();
        self.next()?;
        self.expr(Token::Assign as i64)?;
        self.operator_at = at;
        let (bop, op_ty) = self.compound_assign_operation(binop, lhs_ty, false)?;
        let rhs_node = self.ast_acc.ok_or_else(|| {
            self.compile_err(Code::INVALID_OPERANDS, "bad rhs in compound assignment")
        })?;
        self.ast_emit_compound_assign(bop, lhs_node, rhs_node, lhs_ty, op_ty, false);
        self.ty = lhs_ty;
        Ok(())
    }

    /// C99 6.5.16.2: the operation of `E1 op= E2`, with the right operand
    /// parsed into the accumulator and `E1` of type `lhs_ty`. The operands
    /// are checked and the right one is converted or scaled as `E1 op E2`
    /// takes it. Returns the operator and the type of `E1 op E2`, which
    /// the operation is performed in: the usual arithmetic conversions of
    /// both operands (6.3.1.8), the promoted `E1` for a shift (6.5.7p3),
    /// the pointer for `+=` / `-=` on one (6.5.6p8).
    fn compound_assign_operation(
        &mut self,
        binop: i64,
        lhs_ty: i64,
        lhs_fn_ptr: bool,
    ) -> Result<(crate::badc_codegen::ir::BinOp, i64), C5Error> {
        use crate::badc_codegen::ir::BinOp as B;
        let rhs_ty = self.ty;
        let op_is_fp = is_floating_scalar(lhs_ty) || is_floating_scalar(rhs_ty);
        let bop = self.compound_assign_binop(binop, lhs_ty, rhs_ty, op_is_fp)?;
        if is_pointer_ty(lhs_ty) {
            let op = if bop == B::Add { "+=" } else { "-=" };
            self.require_complete_pointee(lhs_ty, op)?;
            self.int128_offset_acc_to_ptrdiff();
            if let Some(slot) = self.vla_pointee_slot(lhs_ty) {
                self.emit_binop_with_vla_size(B::Mul, slot);
            } else if !lhs_fn_ptr && self.is_ptr_scaling_nontrivial(lhs_ty) {
                let scale = self.pointee_size(lhs_ty);
                self.emit_binop_with_imm(B::Mul, scale);
            }
            return Ok((bop, lhs_ty));
        }
        if matches!(bop, B::Shl | B::Shr | B::Shru) {
            self.narrow_int128_shift_count(lhs_ty);
            return Ok((bop, integer_promote(lhs_ty)));
        }
        if !op_is_fp {
            return Ok((bop, self.arith_common_ty(lhs_ty, rhs_ty)));
        }
        // A floating lvalue takes an integer operand converted to its
        // type; an integer lvalue is converted by the walker.
        if is_floating_scalar(lhs_ty) {
            self.require_both_float(lhs_ty, "compound assign")?;
        }
        Ok((bop, fp_result_ty(lhs_ty, rhs_ty)))
    }

    fn parse_scalar_compound_assignment(
        &mut self,
        binop: i64,
        compound_lhs_ast: Option<super::super::ast::ExprId>,
    ) -> Result<(), C5Error> {
        let op_at = self.lex.position();
        self.next()?;
        let lhs_fn_ptr = self.value_is_function_pointer();
        self.rewrite_trailing_load_as_psh().ok_or_else(|| {
            self.compile_err(Code::INVALID_OPERANDS, "bad lvalue in compound assignment")
        })?;
        // The operand is read and stored; the dead-store record follows
        // the operator so a self-referencing right operand does not cancel
        // the store.
        let at = self.site();
        let assigned_local = self.take_last_loaded_local();
        if let Some(idx) = assigned_local {
            self.symbols[idx].binding.was_read = true;
            self.symbols[idx].binding.was_written = true;
            self.record_local_read(idx);
        }
        self.mark_emit_other();
        self.ast_psh();
        let lhs_ty = self.ty;
        self.expr(Token::Assign as i64)?;
        let (bop, op_ty) = self.compound_assign_operation(binop, lhs_ty, lhs_fn_ptr)?;
        // The scaled or converted operand, so the walker applies it as is.
        let compound_rhs_ast = self.ast_acc;
        self.ast_binop(bop);
        self.ty = lhs_ty;
        self.ast_assign();
        if let Some(idx) = assigned_local {
            self.record_local_store(idx, at);
        }
        if let (Some(lhs), Some(rhs)) = (compound_lhs_ast, compound_rhs_ast) {
            // The operation is performed in the lvalue's own type, or the
            // store back is a conversion rather than an overflow.
            let nsw = self.overflow_undefined(bop, op_ty)
                && self.overflow_undefined(bop, lhs_ty)
                && self.size_of_type(op_ty) == self.size_of_type(lhs_ty);
            self.operator_at = op_at;
            self.ast_emit_compound_assign(bop, lhs, rhs, lhs_ty, op_ty, nsw);
        }
        Ok(())
    }

    fn parse_conditional(&mut self) -> Result<(), C5Error> {
        self.require_category(
            self.ty,
            Category::Scalar,
            Code::INVALID_OPERANDS,
            "first operand of `?:`",
        )?;
        let cond_ast = self.ast_acc;
        // C99 6.5.15p4: only the arm the condition selects is evaluated.
        let cond_value = cond_ast.and_then(|c| self.expr_const_int(c));
        self.next()?; // consume `?`
        self.flush_pending_stores();
        // GNU `a ?: b`: the condition's own value is the result when
        // nonzero; the then-arm mirrors the condition for the conversions.
        let elvis = self.lex.tk == ':';
        let mut then_ast = cond_ast;
        if !elvis {
            self.evaluated_if(cond_value != Some(0), |c| {
                c.expr_or_void(Token::Assign as i64)?;
                // C99 6.5.15: the middle operand is an expression, so a comma
                // chain is legal there; `expr(Assign)` stops at `,`.
                c.parse_comma_operators()
            })?;
            then_ast = self.ast_acc;
        }
        let then_ty = self.ty;
        if self.lex.tk == ':' {
            self.next()?;
        } else {
            return Err(self.compile_err(Code::SYNTAX, "conditional missing colon"));
        }
        self.flush_pending_stores();
        let else_taken = cond_value.is_none_or(|v| v == 0);
        self.evaluated_if(else_taken, |c| c.expr_or_void(Token::Cond as i64))?;
        let mut else_ast = self.ast_acc;
        let else_ty = self.ty;
        let result_ty = self.conditional_result_ty(then_ty, else_ty, then_ast, else_ast);
        // The GNU form's first arm is the promoted condition.
        let arm_enum = |a: Option<super::super::ast::ExprId>| a.and_then(|a| self.expr_enum(a));
        let result_enum =
            super::enum_conversion::common_enum(arm_enum(then_ast), arm_enum(else_ast))
                .filter(|_| !elvis);
        // C99 6.5.15p6: pointers to compatible function types compose; a
        // prototype, where either arm has one, is the result's (6.2.7p3).
        let arm_fns = [then_ast, else_ast].map(|a| a.and_then(|a| self.expr_fn(a)));
        let [then_fn, else_fn] = arm_fns;
        let result_fn = match (then_fn, else_fn) {
            (Some(t), Some(e)) if !t.0.params.prototyped => Some(e),
            (Some(t), _) => Some(t),
            (None, e) => e,
        };
        // Both arms convert to the result type, so the join stores one
        // width and signedness.
        if then_ty != result_ty && then_ast.is_some() {
            let pos = self.ast_src_pos();
            then_ast = Some(self.ast.push_expr(
                super::super::ast::Expr::Cast {
                    child: then_ast.unwrap(),
                    to_ty: result_ty,
                },
                pos,
            ));
        }
        if else_ty != result_ty && else_ast.is_some() {
            let pos = self.ast_src_pos();
            else_ast = Some(self.ast.push_expr(
                super::super::ast::Expr::Cast {
                    child: else_ast.unwrap(),
                    to_ty: result_ty,
                },
                pos,
            ));
        }
        if let (Some(cond), Some(then_e), Some(else_e)) = (cond_ast, then_ast, else_ast) {
            let pos = self.ast_src_pos();
            let id = self.ast.push_expr(
                super::super::ast::Expr::Ternary {
                    cond,
                    then_e,
                    else_e,
                    ty: result_ty,
                    elvis,
                },
                pos,
            );
            self.ast_acc = Some(id);
            if result_enum.is_some() {
                self.set_expr_enum(Some(id), result_enum);
            }
            // A designator arm decays (C99 6.3.2.1p4).
            if let Some((f, depth)) = result_fn {
                self.set_expr_fn(id, f, depth.max(1));
            }
        }
        self.drop_operand_array_decay();
        self.ty = result_ty;
        Ok(())
    }

    fn conditional_result_ty(
        &self,
        then_ty: i64,
        else_ty: i64,
        then_ast: Option<super::super::ast::ExprId>,
        else_ast: Option<super::super::ast::ExprId>,
    ) -> i64 {
        // C99 6.5.15p5; a single `void` arm is the GNU extension with the same result.
        if is_void_ty(then_ty) || is_void_ty(else_ty) {
            return void_ty();
        }
        let mut result_ty = else_ty;
        // The 128-bit integer is laid out as an aggregate but is arithmetic.
        let arith = |t: i64| !is_pointer_ty(t) && (!is_struct_ty(t) || self.is_int128_ty(t));
        let arms_fp = is_floating_scalar(then_ty) || is_floating_scalar(else_ty);
        let then_ptr = is_pointer_ty(then_ty);
        let else_ptr = is_pointer_ty(else_ty);
        // Two arithmetic arms take the usual arithmetic conversions even
        // when their types agree, so two `short` arms give an `int`.
        if arith(then_ty) && arith(else_ty) {
            result_ty = if arms_fp {
                fp_result_ty(then_ty, else_ty)
            } else {
                self.arith_common_ty(then_ty, else_ty)
            };
        } else if then_ptr || else_ptr {
            // C99 6.5.15p6: a null pointer constant arm takes the other arm's
            // type, else a `void *` arm yields `void *`. The null pointer test
            // is a value test: `(void*)0` qualifies, `(void*)(x * 0)` does not.
            let then_npc = then_ast.is_some_and(|e| self.expr_is_null_pointer_constant(e));
            let else_npc = else_ast.is_some_and(|e| self.expr_is_null_pointer_constant(e));
            let then_sp = is_struct_ty(then_ty) && struct_ptr_depth(then_ty) > 0;
            let else_sp = is_struct_ty(else_ty) && struct_ptr_depth(else_ty) > 0;
            // The composition below carries both pointees' qualifiers onto
            // every pointer result.
            result_ty = if then_ptr && else_ptr && then_npc && !else_npc {
                else_ty
            } else if then_ptr && else_ptr && ((else_npc && !then_npc) || is_void_ptr_ty(then_ty)) {
                then_ty
            } else if then_ptr && else_ptr && is_void_ptr_ty(else_ty) {
                else_ty
            } else if then_sp && !else_sp {
                then_ty
            } else if else_sp && !then_sp {
                else_ty
            } else if then_ptr && !else_ptr {
                then_ty
            } else {
                else_ty
            };
            // C99 6.5.15p6: the result points to a type qualified with
            // both pointees' qualifiers.
            if then_ptr && else_ptr {
                result_ty = strip_object_const(result_ty)
                    | pointee_qual_bits(then_ty, result_ty)
                    | pointee_qual_bits(else_ty, result_ty);
            }
        }
        result_ty
    }

    fn parse_binary(
        &mut self,
        lhs_ty: i64,
        op: &BinaryOp,
        object_ref: Option<super::ObjectRef>,
    ) -> Result<(), C5Error> {
        match op.kind {
            BinaryKind::ShortCircuit(sc) => self.parse_short_circuit(lhs_ty, op, sc),
            BinaryKind::Bitwise(bop) => self.parse_bitwise(lhs_ty, op, bop),
            BinaryKind::Equality { int, fp } => self.parse_equality(lhs_ty, op, int, fp),
            BinaryKind::Relational {
                signed,
                unsigned,
                fp,
            } => self.parse_relational(lhs_ty, op, signed, unsigned, fp),
            BinaryKind::Shift { signed, unsigned } => {
                self.parse_shift(lhs_ty, op, signed, unsigned)
            }
            BinaryKind::Additive { int, fp } => {
                self.parse_additive(lhs_ty, op, int, fp, object_ref)
            }
            BinaryKind::Multiplicative {
                signed,
                unsigned,
                fp,
            } => self.parse_multiplicative(lhs_ty, op, signed, unsigned, fp),
        }
    }

    /// C99 6.5.13 / 6.5.14: `&&` and `||`. Either operand may be
    /// evaluated only after the other, so the pending stores are
    /// flushed at the sequence point.
    fn parse_short_circuit(
        &mut self,
        lhs_ty: i64,
        op: &BinaryOp,
        sc: super::super::ast::ShortCircuitOp,
    ) -> Result<(), C5Error> {
        let lhs_ast = self.ast_acc;
        // C99 6.5.13p4 / 6.5.14p4: a constant left side decides whether the
        // right one is evaluated.
        let skipped = match (lhs_ast.and_then(|l| self.expr_const_int(l)), sc) {
            (Some(0), super::super::ast::ShortCircuitOp::Lan) => true,
            (Some(v), super::super::ast::ShortCircuitOp::Lor) => v != 0,
            _ => false,
        };
        self.next()?;
        self.flush_pending_stores();
        self.evaluated_if(!skipped, |c| c.expr(op.rhs_lev as i64))?;
        self.check_binary_operands(lhs_ty, self.ty, op.name)?;
        let rhs_ast = self.ast_acc;
        self.ty = Ty::Int as i64;
        if let (Some(lhs), Some(rhs)) = (lhs_ast, rhs_ast) {
            self.ast_emit_short_circuit(sc, lhs, rhs, Ty::Int as i64);
        }
        Ok(())
    }

    /// C99 6.5.10-6.5.12: `&`, `^`, `|`. The result has the common type
    /// of the usual arithmetic conversions; forcing `int` would drop the
    /// upper half of a 64-bit operand when a following operator narrows.
    /// The result type is set before the node is built because the
    /// walker reads the node type as the cast source type.
    fn parse_bitwise(
        &mut self,
        lhs_ty: i64,
        op: &BinaryOp,
        bop: crate::badc_codegen::ir::BinOp,
    ) -> Result<(), C5Error> {
        self.next()?;
        self.ast_psh();
        self.expr(op.rhs_lev as i64)?;
        let rhs_ty = self.ty;
        self.check_binary_operands(lhs_ty, rhs_ty, op.name)?;
        if let Some(vty) = self.vector_binop_ty(lhs_ty, rhs_ty, op.name) {
            self.ty = vty;
            self.ast_binop(bop);
            return Ok(());
        }
        let common = self.arith_common_ty(lhs_ty, rhs_ty);
        // An operand converted to an unsigned common type (C99 6.3.1.8)
        // still sits sign-extended in the accumulator, and `|` and `^`
        // carry its high bits into the result where `&` clears them. A
        // non-negative literal has none to carry.
        let lhs_carries = !is_unsigned_ty(lhs_ty)
            && !self
                .ast_vstack
                .last()
                .copied()
                .flatten()
                .is_some_and(|id| self.is_nonnegative_literal(id));
        let rhs_carries = !is_unsigned_ty(rhs_ty)
            && !self
                .ast_acc
                .is_some_and(|id| self.is_nonnegative_literal(id));
        self.ty = common;
        self.ast_binop(bop);
        if !matches!(bop, crate::badc_codegen::ir::BinOp::And)
            && is_unsigned_ty(common)
            && (lhs_carries || rhs_carries)
        {
            self.maybe_mask_to_unsigned_width(lhs_ty, rhs_ty);
        }
        Ok(())
    }

    fn is_nonnegative_literal(&self, id: super::super::ast::ExprId) -> bool {
        matches!(self.ast.expr(id), super::super::ast::Expr::IntLit { val, .. } if *val >= 0)
    }

    /// C99 6.5.9: `==` and `!=`.
    fn parse_equality(
        &mut self,
        lhs_ty: i64,
        op: &BinaryOp,
        int: crate::badc_codegen::ir::BinOp,
        fp: crate::badc_codegen::ir::BinOp,
    ) -> Result<(), C5Error> {
        let invert = op.tok == Token::NeOp;
        self.next()?;
        self.ast_psh();
        self.expr(op.rhs_lev as i64)?;
        self.check_binary_operands(lhs_ty, self.ty, op.name)?;
        if let Some(vty) = self.vector_compare_ty(lhs_ty, self.ty) {
            let vop = self.vector_compare_op(lhs_ty, self.ty, int, int, fp);
            self.ty = vty;
            self.ast_binop(vop);
        } else if is_floating_scalar(lhs_ty) || is_floating_scalar(self.ty) {
            self.require_both_float(lhs_ty, op.name)?;
            self.ast_binop(fp);
            self.ty = Ty::Int as i64;
        } else {
            self.emit_eq_with_common_width(lhs_ty, invert);
            self.ty = Ty::Int as i64;
        }
        Ok(())
    }

    /// C99 6.5.8: the relational operators. Addresses order by unsigned
    /// magnitude: the common-type rule does not apply to pointers, and a
    /// signed compare misorders any address with bit 63 set.
    fn parse_relational(
        &mut self,
        lhs_ty: i64,
        op: &BinaryOp,
        signed: crate::badc_codegen::ir::BinOp,
        unsigned: crate::badc_codegen::ir::BinOp,
        fp: crate::badc_codegen::ir::BinOp,
    ) -> Result<(), C5Error> {
        self.next()?;
        self.ast_psh();
        self.expr(op.rhs_lev as i64)?;
        self.check_binary_operands(lhs_ty, self.ty, op.name)?;
        if let Some(vty) = self.vector_compare_ty(lhs_ty, self.ty) {
            let vop = self.vector_compare_op(lhs_ty, self.ty, signed, unsigned, fp);
            self.ty = vty;
            self.ast_binop(vop);
            return Ok(());
        }
        if is_floating_scalar(lhs_ty) || is_floating_scalar(self.ty) {
            self.require_both_float(lhs_ty, op.name)?;
            self.ast_binop(fp);
        } else if is_pointer_ty(lhs_ty)
            || is_pointer_ty(self.ty)
            || is_unsigned_ty(self.arith_common_ty(lhs_ty, self.ty))
        {
            self.ast_binop(unsigned);
        } else {
            self.ast_binop(signed);
        }
        self.ty = Ty::Int as i64;
        Ok(())
    }

    /// C99 6.5.7: `E1 << E2` and `E1 >> E2` have the type of `E1` after
    /// integer promotion; the shift count does not participate. The
    /// result type is set before the node is built so a later cast reads
    /// the right signedness. A left shift can carry bits past a 32-bit
    /// result's width, so that result is renormalized as the arithmetic
    /// operators do.
    fn parse_shift(
        &mut self,
        lhs_ty: i64,
        op: &BinaryOp,
        signed: crate::badc_codegen::ir::BinOp,
        unsigned: crate::badc_codegen::ir::BinOp,
    ) -> Result<(), C5Error> {
        let at = self.lex.position();
        self.next()?;
        self.ast_psh();
        self.expr(op.rhs_lev as i64)?;
        self.operator_at = at;
        self.check_binary_operands(lhs_ty, self.ty, op.name)?;
        if let Some(vty) = self.vector_binop_ty(lhs_ty, self.ty, op.name) {
            self.ty = vty;
            self.ast_binop(signed);
            return Ok(());
        }
        self.narrow_int128_shift_count(lhs_ty);
        // C99 6.5.7p3: the type of the promoted left operand.
        let result_ty = integer_promote(lhs_ty);
        let amount_ty = integer_promote(self.ty);
        self.ty = result_ty;
        self.ast_binop(if is_unsigned_ty(lhs_ty) {
            unsigned
        } else {
            signed
        });
        if let Some(id) = self.ast_acc {
            self.sanitize_shift(id, result_ty, amount_ty);
        }
        if op.tok == Token::ShlOp && self.size_of_type(result_ty) == 4 {
            self.renormalize_to_width(result_ty);
            self.ty = result_ty;
        }
        Ok(())
    }

    /// C99 6.5.6: `+` and `-`. The left operand's function-pointer lineage
    /// is read before the right operand's parse overwrites it.
    fn parse_additive(
        &mut self,
        lhs_ty: i64,
        op: &BinaryOp,
        int: crate::badc_codegen::ir::BinOp,
        fp: crate::badc_codegen::ir::BinOp,
        object_ref: Option<super::ObjectRef>,
    ) -> Result<(), C5Error> {
        let at = self.lex.position();
        self.next()?;
        let lhs_fn_ptr = self.value_is_function_pointer();
        self.ast_psh();
        self.expr(op.rhs_lev as i64)?;
        self.operator_at = at;
        let displaced = self.additive_object_ref(lhs_ty, op.tok, object_ref);
        let fn_ptr_arith = lhs_fn_ptr || self.value_is_function_pointer();
        self.check_binary_operands(lhs_ty, self.ty, op.name)?;
        self.require_complete_pointee(lhs_ty, op.name)?;
        self.require_complete_pointee(self.ty, op.name)?;
        if op.tok == Token::SubOp
            && is_pointer_ty(lhs_ty)
            && is_pointer_ty(self.ty)
            && !self.ptr_diff_compatible(lhs_ty, self.ty)
        {
            let (l, r) = (
                format_type(lhs_ty, &self.structs),
                format_type(self.ty, &self.structs),
            );
            return Err(self.compile_err(
                Code::POINTER_DIFFERENCE,
                format!("`{l}` and `{r}` are not pointers to compatible types"),
            ));
        }
        if let Some(vty) = self.vector_binop_ty(lhs_ty, self.ty, op.name) {
            self.ty = vty;
            self.ast_binop(int);
            return Ok(());
        }
        if is_floating_scalar(lhs_ty) || is_floating_scalar(self.ty) {
            self.require_both_float(lhs_ty, op.name)?;
            self.ty = fp_result_ty(lhs_ty, self.ty);
            self.ast_binop(fp);
            return Ok(());
        }
        if op.tok == Token::AddOp {
            self.add_values(lhs_ty, fn_ptr_arith);
        } else {
            self.sub_values(lhs_ty, fn_ptr_arith);
        }
        if is_pointer_ty(self.ty) {
            self.sanitize_pointer_binary(at);
            if self.target.ptr_width_bytes() == 4 {
                let fn_tag = self.ast_acc.and_then(|id| self.expr_fn(id));
                self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::And, 0xffff_ffff);
                if let (Some(id), Some((f, d))) = (self.ast_acc, fn_tag) {
                    self.set_expr_fn(id, f, d);
                }
            }
        }
        self.pending.object_ref = displaced;
        Ok(())
    }

    /// Check the pointer arithmetic node the accumulator holds, `p + k`,
    /// `k + p` or `p - k`, at `at`.
    fn sanitize_pointer_binary(&mut self, at: (u32, u32)) {
        use crate::badc_codegen::ir::BinOp;
        let Some(id) = self.ast_acc else {
            return;
        };
        if let super::super::ast::Expr::Binary {
            op: BinOp::Add | BinOp::Sub,
            lhs,
            rhs,
            ..
        } = *self.ast.expr(id)
        {
            let lhs_ty = super::super::ast::expr_ty(self.ast.expr(lhs));
            let lhs_is_pointer = lhs_ty.is_some_and(is_pointer_ty);
            let offset = if lhs_is_pointer { rhs } else { lhs };
            self.sanitize_pointer_step(id, Some(offset), at);
        }
    }

    /// C99 6.5.6p8: `p + k` and `p - k` with a constant `k` designate
    /// the same object `k` elements further in. A non-constant
    /// displacement has no parse-time offset, and a pointer difference
    /// is an integer, so both leave no designator.
    fn additive_object_ref(
        &self,
        lhs_ty: i64,
        tok: Token,
        object_ref: Option<super::ObjectRef>,
    ) -> Option<super::ObjectRef> {
        let base = object_ref.filter(|r| r.addr)?;
        if !is_pointer_ty(lhs_ty) || is_pointer_ty(self.ty) {
            return None;
        }
        let super::super::ast::Expr::IntLit { val, .. } = *self.ast.expr(self.ast_acc?) else {
            return None;
        };
        let scale = self.pointee_size(lhs_ty);
        let bytes = if tok == Token::SubOp {
            -val * scale
        } else {
            val * scale
        };
        // The result is no longer the start of the array, so a following
        // subscript moves the offset rather than narrowing to it.
        Some(super::ObjectRef {
            array: None,
            ..base.advanced(bytes)
        })
    }

    /// C99 6.5.7p3 promotes each operand of a shift on its own. An
    /// `__int128` count of a narrower left operand converts to `long long`,
    /// which holds every count the shift is defined for.
    fn narrow_int128_shift_count(&mut self, lhs_ty: i64) {
        if self.is_int128_ty(self.ty) && !self.is_int128_ty(lhs_ty) {
            self.ast_apply_assign_conv(Ty::LongLong as i64);
            self.ty = Ty::LongLong as i64;
        }
    }

    /// C99 6.5.6p8 adds an integer of any type to a pointer. An `__int128`
    /// offset converts to `ptrdiff_t`, which holds every displacement the
    /// result is defined for, so the scaling and the add stay scalar.
    fn int128_offset_to_ptrdiff(
        &mut self,
        offset: Option<super::super::ast::ExprId>,
    ) -> (Option<super::super::ast::ExprId>, i64) {
        let to_ty = self.ptrdiff_t_ty();
        let pos = self.ast_src_pos();
        let offset = offset.map(|child| {
            self.ast
                .push_expr(super::super::ast::Expr::Cast { child, to_ty }, pos)
        });
        (offset, to_ty)
    }

    /// [`Self::int128_offset_to_ptrdiff`] over the accumulator.
    fn int128_offset_acc_to_ptrdiff(&mut self) {
        if self.is_int128_ty(self.ty) {
            (self.ast_acc, self.ty) = self.int128_offset_to_ptrdiff(self.ast_acc);
        }
    }

    /// Integer and pointer addition (C99 6.5.6p8).
    fn add_values(&mut self, lhs_ty: i64, fn_ptr_arith: bool) {
        let mut lhs_ty = lhs_ty;
        if is_pointer_ty(lhs_ty) {
            self.int128_offset_acc_to_ptrdiff();
        } else if is_pointer_ty(self.ty)
            && self.is_int128_ty(lhs_ty)
            && let Some(top) = self.ast_vstack.pop()
        {
            // `int + ptr`: the integer is the stacked left operand.
            let (top, ty) = self.int128_offset_to_ptrdiff(top);
            self.ast_vstack.push(top);
            lhs_ty = ty;
        }
        if !is_pointer_ty(lhs_ty) && is_pointer_ty(self.ty) {
            // `int + ptr` has the pointer type. A pointee wider than a byte
            // scales the integer, which sits on the c5 stack: the pointer is
            // spilled, the integer scaled and pushed, and the pointer reloaded.
            let rhs_ty = self.ty;
            if let Some(slot) = self.vla_pointee_slot(rhs_ty) {
                // The pointee is a variable-length array: `k * size + p`.
                self.mark_emit_other();
                let lhs_ast = self.ast_vstack.pop().flatten();
                let rhs_ast = self.ast_acc.take();
                self.ty = strip_object_const(rhs_ty);
                self.ast_acc = None;
                if let (Some(lhs), Some(rhs)) = (lhs_ast, rhs_ast) {
                    let pos = self.ast_src_pos();
                    let size = self.ast_emit_vla_sizeof(slot);
                    let scaled = self.ast.push_expr(
                        super::super::ast::Expr::Binary {
                            op: crate::badc_codegen::ir::BinOp::Mul,
                            lhs,
                            rhs: size,
                            ty: lhs_ty,
                        },
                        pos,
                    );
                    let added = self.ast.push_expr(
                        super::super::ast::Expr::Binary {
                            op: crate::badc_codegen::ir::BinOp::Add,
                            lhs: scaled,
                            rhs,
                            ty: rhs_ty,
                        },
                        pos,
                    );
                    self.ast_acc = Some(added);
                }
            } else if !fn_ptr_arith && self.is_ptr_scaling_nontrivial(rhs_ty) {
                // The scaling sequence's intermediate stores consume AST vstack
                // slots: the operands are taken off first, the sequence runs against
                // a sentinel, and the node is rebuilt.
                let lhs_ast = self.ast_vstack.pop().flatten();
                let rhs_ast = self.ast_acc.take();
                let saved_vstack = core::mem::take(&mut self.ast_vstack);
                self.ast_vstack.push(None);
                let scale = self.pointee_size(rhs_ty);
                let rhs_temp = self.reserve_slots(1);
                self.mark_emit_other();
                self.emit_imm(0);
                self.ast_binop(crate::badc_codegen::ir::BinOp::Or);
                self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Mul, scale);
                self.ast_psh();
                self.emit_lea(rhs_temp);
                self.mark_emit_other();
                self.ast_binop(crate::badc_codegen::ir::BinOp::Add);
                self.ast_vstack.clear();
                self.ast_vstack.extend(saved_vstack);
                // C99 6.5.6p8: the result has the pointer type.
                self.ty = strip_object_const(rhs_ty);
                if let (Some(lhs), Some(rhs)) = (lhs_ast, rhs_ast) {
                    let pos = self.ast_src_pos();
                    let scale_lit = self.ast.push_expr(
                        super::super::ast::Expr::IntLit {
                            val: scale,
                            ty: crate::badc_codegen::types::Ty::Int as i64,
                        },
                        pos,
                    );
                    let scaled = self.ast.push_expr(
                        super::super::ast::Expr::Binary {
                            op: crate::badc_codegen::ir::BinOp::Mul,
                            lhs,
                            rhs: scale_lit,
                            ty: lhs_ty,
                        },
                        pos,
                    );
                    let added = self.ast.push_expr(
                        super::super::ast::Expr::Binary {
                            op: crate::badc_codegen::ir::BinOp::Add,
                            lhs: scaled,
                            rhs,
                            ty: rhs_ty,
                        },
                        pos,
                    );
                    self.ast_acc = Some(added);
                } else {
                    self.ast_acc = None;
                }
            } else {
                self.ast_binop(crate::badc_codegen::ir::BinOp::Add);
                self.ty = strip_object_const(rhs_ty);
            }
        } else {
            let rhs_ty = self.ty;
            if let Some(slot) = self.vla_pointee_slot(lhs_ty) {
                self.emit_binop_with_vla_size(crate::badc_codegen::ir::BinOp::Mul, slot);
            } else if !fn_ptr_arith && self.is_ptr_scaling_nontrivial(lhs_ty) {
                let scale = self.pointee_size(lhs_ty);
                self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Mul, scale);
            }
            // The result type is set before the node is built, so the node
            // carries the C99 6.3.1.8 common type.
            if is_pointer_ty(lhs_ty) {
                self.ty = strip_object_const(lhs_ty);
            } else {
                self.ty = self.arith_common_ty(lhs_ty, rhs_ty);
            }
            self.ast_binop(crate::badc_codegen::ir::BinOp::Add);
            if !is_pointer_ty(lhs_ty) {
                self.maybe_mask_to_unsigned_width(lhs_ty, rhs_ty);
            }
        }
    }

    /// Integer and pointer subtraction (C99 6.5.6p8-p9).
    fn sub_values(&mut self, lhs_ty: i64, fn_ptr_arith: bool) {
        if is_pointer_ty(lhs_ty) {
            self.int128_offset_acc_to_ptrdiff();
        }
        if is_pointer_ty(lhs_ty) && self.ptr_diff_compatible(lhs_ty, self.ty) {
            // C99 6.5.6p9: `ptr - ptr` is the element distance, the byte
            // distance divided by the pointee size both operands share, of
            // type `ptrdiff_t`. The type is set before the node is built.
            self.ty = self.ptrdiff_t_ty();
            self.ast_binop(crate::badc_codegen::ir::BinOp::Sub);
            if let Some(slot) = self.vla_pointee_slot(lhs_ty) {
                self.emit_binop_with_vla_size(crate::badc_codegen::ir::BinOp::Div, slot);
            } else if !fn_ptr_arith && self.pointee_size(lhs_ty) > 1 {
                // Zero-size elements share one address, so their byte
                // distance, zero, is the result. C17 6.5.6p9 guarantees the
                // byte difference is an exact multiple of `scale`, so exact
                // division by `odd * 2^k` lowers to an arithmetic right shift
                // and (on 64-bit `ptrdiff_t` without UB instrumentation) a
                // modular-inverse multiply instead of rounding division.
                let scale = self.pointee_size(lhs_ty);
                if scale > 0 && (scale as u64).is_power_of_two() {
                    self.emit_binop_with_imm(
                        crate::badc_codegen::ir::BinOp::Shr,
                        scale.trailing_zeros() as i64,
                    );
                } else if scale > 0 && self.sanitize.enabled == 0 && self.size_of_type(self.ty) == 8
                {
                    let k = scale.trailing_zeros() as i64;
                    let odd = (scale as u64) >> k;
                    if k > 0 {
                        self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Shr, k);
                    }
                    let mut inv = odd;
                    for _ in 0..5 {
                        inv = inv.wrapping_mul(2u64.wrapping_sub(odd.wrapping_mul(inv)));
                    }
                    let ptrdiff_ty = self.ty;
                    self.ast_psh();
                    self.emit_imm(inv as i64);
                    self.ast_emit_int_lit(inv as i64, ptrdiff_ty);
                    self.ast_binop(crate::badc_codegen::ir::BinOp::Mul);
                } else {
                    self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Div, scale);
                }
            }
        } else if let Some(slot) = self.vla_pointee_slot(lhs_ty) {
            self.emit_binop_with_vla_size(crate::badc_codegen::ir::BinOp::Mul, slot);
            self.ty = strip_object_const(lhs_ty);
            self.ast_binop(crate::badc_codegen::ir::BinOp::Sub);
        } else if !fn_ptr_arith && self.is_ptr_scaling_nontrivial(lhs_ty) {
            let scale = self.pointee_size(lhs_ty);
            self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Mul, scale);
            // C99 6.5.6p8: the result has the pointer type, set before the node
            // is built.
            self.ty = strip_object_const(lhs_ty);
            self.ast_binop(crate::badc_codegen::ir::BinOp::Sub);
        } else {
            let rhs_ty = self.ty;
            // The result type is set before the node is built, so the node
            // carries the C99 6.3.1.8 common type.
            if is_pointer_ty(lhs_ty) {
                self.ty = strip_object_const(lhs_ty);
            } else {
                self.ty = self.arith_common_ty(lhs_ty, rhs_ty);
            }
            self.ast_binop(crate::badc_codegen::ir::BinOp::Sub);
            if !is_pointer_ty(lhs_ty) {
                self.maybe_mask_to_unsigned_width(lhs_ty, rhs_ty);
            }
        }
    }

    /// C99 6.5.5: `*`, `/`, `%`. An operator with no floating form
    /// rejects a floating operand; the left one before the right operand
    /// is parsed, as the source order reads. Division follows the
    /// 6.3.1.8 common type's signedness, masking the operands to that
    /// width first so a sign-extended `-1` enters an unsigned divide as
    /// the narrow value.
    fn parse_multiplicative(
        &mut self,
        lhs_ty: i64,
        op: &BinaryOp,
        signed: crate::badc_codegen::ir::BinOp,
        unsigned: Option<crate::badc_codegen::ir::BinOp>,
        fp: Option<crate::badc_codegen::ir::BinOp>,
    ) -> Result<(), C5Error> {
        let at = self.lex.position();
        self.next()?;
        self.ast_psh();
        self.expr(op.rhs_lev as i64)?;
        self.operator_at = at;
        self.check_binary_operands(lhs_ty, self.ty, op.name)?;
        if let Some(vty) = self.vector_binop_ty(lhs_ty, self.ty, op.name) {
            self.ty = vty;
            self.ast_binop(signed);
            return Ok(());
        }
        if is_floating_scalar(lhs_ty) || is_floating_scalar(self.ty) {
            let Some(fp) = fp else {
                return Err(self.compile_err(
                    Code::INVALID_OPERANDS,
                    format!("`{}` is not defined on floating-point operands", op.name),
                ));
            };
            self.require_both_float(lhs_ty, op.name)?;
            self.ty = fp_result_ty(lhs_ty, self.ty);
            self.ast_binop(fp);
            return Ok(());
        }
        let rhs_ty = self.ty;
        let common = self.arith_common_ty(lhs_ty, rhs_ty);
        let Some(unsigned) = unsigned else {
            self.ty = common;
            self.ast_binop(signed);
            self.maybe_mask_to_unsigned_width(lhs_ty, rhs_ty);
            return Ok(());
        };
        if is_unsigned_ty(common) {
            self.emit_unsigned_division(lhs_ty, rhs_ty, unsigned, common);
            if let Some(id) = self.ast_acc {
                self.sanitize_divide(id, common);
            }
        } else {
            self.ty = common;
            self.ast_binop(signed);
            let checked = self
                .ast_acc
                .is_some_and(|id| self.sanitize_divide(id, common));
            // INT_MIN / -1 overflows the width, as `+ - *` can.
            self.renormalize(common, self.overflow_undefined(signed, common) && !checked);
        }
        self.ty = common;
        Ok(())
    }

    /// An unsigned divide or remainder. The operand masking routes
    /// intermediate emits through the AST tracker, which would consume
    /// the outer expression's operands: the operands are taken off the
    /// tracker first, the sequence runs against a sentinel, and the node
    /// is rebuilt from the taken operands.
    fn emit_unsigned_division(
        &mut self,
        lhs_ty: i64,
        rhs_ty: i64,
        op: crate::badc_codegen::ir::BinOp,
        common: i64,
    ) {
        let lhs_ast = self.ast_vstack.pop().flatten();
        let rhs_ast = self.ast_acc.take();
        let saved_vstack = core::mem::take(&mut self.ast_vstack);
        self.ast_vstack.push(None);
        self.maybe_mask_operands_to_unsigned_common(lhs_ty, rhs_ty);
        self.ast_binop(op);
        self.ast_vstack.clear();
        self.ast_vstack.extend(saved_vstack);
        if let (Some(lhs), Some(rhs)) = (lhs_ast, rhs_ast) {
            let pos = self.ast_src_pos();
            let id = self.ast.push_expr(
                super::super::ast::Expr::Binary {
                    op,
                    lhs,
                    rhs,
                    ty: common,
                },
                pos,
            );
            self.ast_acc = Some(id);
        } else {
            self.ast_acc = None;
        }
    }

    /// C99 6.5.2.4: postfix `++` / `--`. The value is the operand before
    /// the update: the updated value is stored, then stepped back on the
    /// accumulator.
    fn parse_postfix_inc_dec(&mut self) -> Result<(), C5Error> {
        let is_inc = self.lex.tk == Token::Inc;
        self.require_modifiable(self.ty, if is_inc { "increment" } else { "decrement" })?;
        if let Some((lvalue, ty)) = self.direct_inc_lvalue() {
            return self.emit_direct_inc_dec(lvalue, ty, is_inc, true);
        }
        self.require_complete_pointee(self.ty, if is_inc { "++" } else { "--" })?;
        let (lvalue, fn_ptr_step) = self.inc_dec_lvalue("post-increment")?;
        let step = if fn_ptr_step {
            1
        } else {
            self.pointee_step(self.ty)
        };
        self.emit_imm(step);
        self.ast_binop(if is_inc {
            crate::badc_codegen::ir::BinOp::Add
        } else {
            crate::badc_codegen::ir::BinOp::Sub
        });
        self.ast_assign();
        self.ast_psh();
        self.emit_imm(step);
        self.ast_binop(if is_inc {
            crate::badc_codegen::ir::BinOp::Sub
        } else {
            crate::badc_codegen::ir::BinOp::Add
        });
        let ty = self.ty;
        if let (Some(lvalue), Some(slot)) = (lvalue, self.vla_pointee_slot(ty)) {
            let stored = self.vla_step_assign(lvalue, slot, is_inc, ty);
            let pos = self.ast_src_pos();
            let size = self.ast_emit_vla_sizeof(slot);
            let op = if is_inc {
                crate::badc_codegen::ir::BinOp::Sub
            } else {
                crate::badc_codegen::ir::BinOp::Add
            };
            let id = self.ast.push_expr(
                super::super::ast::Expr::Binary {
                    op,
                    lhs: stored,
                    rhs: size,
                    ty,
                },
                pos,
            );
            self.ast_acc = Some(id);
        } else if let Some(lvalue) = lvalue {
            self.operator_at = self.lex.position();
            self.ast_emit_post_inc(lvalue, if is_inc { step } else { -step }, ty);
        }
        self.next()
    }

    fn parse_subscript(
        &mut self,
        lhs_ty: i64,
        object_ref: Option<super::ObjectRef>,
    ) -> Result<(), C5Error> {
        let mut lhs_ty = lhs_ty;
        self.next()?;
        // Where the subscripted operand begins, for a check's site: before
        // the bracket, or inside it in the order `i[a]`.
        let inner_begin = self.lex.position();
        self.pending.last_array_decay_dims.clear();
        self.pending.last_array_decay_vla = None;
        let index = self.peek_constant_index();
        // Vector extension: `v[i]` is lane `i`, an element-typed
        // lvalue; the vector's address is its value, as for an array.
        if is_vector_ty(&self.structs, lhs_ty) {
            let elem_ty = self.structs[struct_id_of(lhs_ty)].fields[0].ty;
            lhs_ty = self.ptr_level(elem_ty);
            self.ty = lhs_ty;
        }
        let SubscriptIndex {
            base_ty,
            base_ast: array_ast,
            swapped_ref,
            idx_ty,
            idx_ast,
            fn_ptr_chain_depth: saved_fn_ptr_chain,
            fn_ptr_depth_is_array_elem: saved_fn_ptr_elem,
        } = self.parse_subscript_index(lhs_ty)?;
        lhs_ty = base_ty;
        let begin = match swapped_ref {
            Some(_) => inner_begin,
            None => self.lex.position_at(self.operand_start),
        };
        let object_ref = swapped_ref.unwrap_or(object_ref);
        // Subscripting a `register` array, as either operand, is accepted.
        self.take_register_decay(array_ast);
        self.take_register_decay(idx_ast);
        if self.lex.tk == ']' {
            self.next()?;
        } else {
            return Err(self.compile_err(Code::SYNTAX, "close bracket expected"));
        }
        // C99 6.5.2.1p1: one operand is a pointer to an object type. A
        // function designator decays to a pointer to a function.
        if !is_pointer_ty(lhs_ty) {
            let ty = format_type(lhs_ty, &self.structs);
            return Err(self.subscripted_value_err(ty, "not a pointer or an array"));
        }
        if let Some((f, _)) = array_ast
            .and_then(|a| self.expr_fn(a))
            .filter(|&(_, d)| d <= 1)
        {
            let ty = self.fn_type_text(lhs_ty, &f, 1);
            return Err(self.subscripted_value_err(ty, "a pointer to a function"));
        }
        if self.points_to_incomplete(lhs_ty) {
            let what = if self.sizeless_spelling(lhs_ty).is_some() {
                "a pointer to a sizeless type"
            } else {
                "a pointer to an incomplete type"
            };
            let ty = format_type(lhs_ty, &self.structs);
            return Err(self.subscripted_value_err(ty, what));
        }
        self.require_category(
            idx_ty,
            Category::Integer,
            Code::INVALID_OPERANDS,
            "array subscript",
        )?;
        // The accumulator holds the index in either operand order.
        let idx_ast = if self.is_int128_ty(idx_ty) {
            let (idx, ty) = self.int128_offset_to_ptrdiff(idx_ast);
            self.ast_acc = idx;
            if !is_pointer_ty(self.ty) {
                self.ty = ty;
            }
            idx
        } else {
            idx_ast
        };
        // The step the index moves the designated object by, and whether
        // the element is itself an array whose address is the value.
        let stride;
        let mut decays = true;
        if let Some(id) = self.ptr_array_id_depth1(lhs_ty) {
            // `p[i]` on a single-level pointer to an array selects row `i`,
            // which decays to a pointer to its first element with no load
            // (C99 6.3.2.1p3); a decayed array of arrays is such a pointer.
            let row = self.structs[id].size as i64;
            stride = row;
            if let Some(slot) = self.structs[id].vla_size_slot {
                self.emit_binop_with_vla_size(crate::badc_codegen::ir::BinOp::Mul, slot);
            } else if row != 1 {
                self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Mul, row);
            }
            // The step yields a pointer to the row.
            self.ty = lhs_ty;
            self.ast_binop(crate::badc_codegen::ir::BinOp::Add);
            self.sanitize_pointer_binary(begin);
            self.record_row_fn(array_ast);
            self.decay_ptr_array_value(id);
            self.zig_spelling(crate::c5::ast::Spelling::Row { ty: self.ty });
            // The row's address is the value: no indirection level is
            // consumed, so the operand's decay depth stands.
            self.pending.fn_ptr_chain_depth = saved_fn_ptr_chain;
            self.pending.fn_ptr_depth_is_array_elem = saved_fn_ptr_elem;
        } else {
            decays = false;
            stride = self.pointee_size(lhs_ty);
            if self.is_ptr_scaling_nontrivial(lhs_ty) {
                self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Mul, stride);
            }
            // The scaled index, so the walker adds without re-deriving the
            // pointee size.
            let idx_ast_scaled = if self.is_ptr_scaling_nontrivial(lhs_ty) {
                self.ast_acc.or(idx_ast)
            } else {
                idx_ast
            };
            self.ast_binop(crate::badc_codegen::ir::BinOp::Add);
            self.ty = pointee_ty(lhs_ty);
            // A struct element is its address: no load.
            let elem_is_struct_value = is_struct_value_ty(self.ty);
            if !elem_is_struct_value {
                self.mark_emit_scalar_load();
                // `p[i]` is `*(p + i)` (C99 6.5.2.1p2). A decayed array's depth
                // already describes the element (`(*fparr[i])()`); a pointer
                // to function pointers loses one indirection level, as under
                // unary `*`.
                if saved_fn_ptr_elem {
                    self.pending.fn_ptr_chain_depth = saved_fn_ptr_chain;
                } else if saved_fn_ptr_chain > 0 {
                    self.pending.fn_ptr_chain_depth = saved_fn_ptr_chain - 1;
                }
            }
            if let (Some(array), Some(idx)) = (array_ast, idx_ast_scaled) {
                let elem_ty = self.ty;
                self.lvalue_at = begin;
                self.ast_emit_index(array, idx, elem_ty);
                if let Some(id) = self.ast_acc {
                    self.sanitize_pointer_step(id, Some(idx), begin);
                    let align = self.align_of_type(elem_ty) as i64;
                    self.sanitize_access(id, object_ref, (elem_ty, align), begin);
                }
            }
        }
        if let (Some(r), Some(subscript), Some(index)) = (object_ref, self.ast_acc, idx_ast) {
            let elem_ty = pointee_ty(lhs_ty);
            self.sanitize_subscript(r, (subscript, index), (idx_ty, elem_ty), stride, begin);
        }
        // `a[i]` is `*(a + i)`: it designates an element of the object
        // `a`'s value addresses, and one reached through a pointer when
        // that value was read out of an object instead.
        self.pending.object_ref = match object_ref {
            Some(r) if r.addr => Some(Self::object_ref_subscript(r, index, stride, decays)),
            _ if self.tracks_objects() => Some(super::ObjectRef {
                addr: decays,
                ..super::ObjectRef::THROUGH_POINTER
            }),
            _ => None,
        };
        Ok(())
    }

    fn subscripted_value_err(&self, ty: alloc::string::String, what: &str) -> C5Error {
        self.compile_err(
            Code::INVALID_OPERANDS,
            format!("subscripted value has type `{ty}`, {what}"),
        )
    }

    fn parse_subscript_index(&mut self, lhs_ty: i64) -> Result<SubscriptIndex, C5Error> {
        // The element keeps the return lineage and decay depth the array
        // decay left; the index expression must neither consume nor clear
        // them.
        let saved_callee_ret = core::mem::take(&mut self.pending.indirect_callee_ret_fn_ptr);
        let saved_fn_ptr_chain = self.pending.fn_ptr_chain_depth;
        let saved_fn_ptr_elem = self.pending.fn_ptr_depth_is_array_elem;
        let lhs_ast = self.ast_acc;
        self.ast_psh();
        self.expr(Token::Assign as i64)?;
        let idx_ast = self.ast_acc;
        // C99 6.5.2.1p1: the integer may come first. `i[p]` is `p[i]` with the
        // callee lineage the pointer operand's parse left.
        if !is_pointer_ty(lhs_ty) && is_pointer_ty(self.ty) {
            self.ast_vstack.pop();
            self.ast_vstack.push(idx_ast);
            self.ast_acc = lhs_ast;
            return Ok(SubscriptIndex {
                base_ty: self.ty,
                base_ast: idx_ast,
                swapped_ref: Some(self.pending.object_ref),
                idx_ty: lhs_ty,
                idx_ast: lhs_ast,
                fn_ptr_chain_depth: self.pending.fn_ptr_chain_depth,
                fn_ptr_depth_is_array_elem: self.pending.fn_ptr_depth_is_array_elem,
            });
        }
        self.pending.indirect_callee_ret_fn_ptr = saved_callee_ret;
        self.pending.fn_ptr_chain_depth = saved_fn_ptr_chain;
        self.pending.fn_ptr_depth_is_array_elem = saved_fn_ptr_elem;
        Ok(SubscriptIndex {
            base_ty: lhs_ty,
            base_ast: lhs_ast,
            swapped_ref: None,
            idx_ty: self.ty,
            idx_ast,
            fn_ptr_chain_depth: saved_fn_ptr_chain,
            fn_ptr_depth_is_array_elem: saved_fn_ptr_elem,
        })
    }

    fn parse_member_access(
        &mut self,
        lhs_ty: i64,
        object_ref: Option<super::ObjectRef>,
    ) -> Result<(), C5Error> {
        // `->` runs on a struct pointer the operand loaded; `.` on a struct
        // value, whose address is already the value.
        let obj_ast = self.ast_acc;
        let begin = self.lex.position_at(self.operand_start);
        let is_dot = self.lex.tk == Token::Dot;
        let valid = if is_dot {
            is_struct_value_ty(lhs_ty)
        } else {
            is_struct_ty(lhs_ty) && struct_ptr_depth(lhs_ty) == 1
        };
        if !valid {
            let want = if is_dot {
                "struct value"
            } else {
                "single-level struct pointer"
            };
            let op = if is_dot { "." } else { "->" };
            return Err(self.compile_err(Code::INVALID_OPERANDS, format!("{op} requires a {want}")));
        }
        self.next()?;
        if self.lex.tk != Token::Id {
            let op = if is_dot { "." } else { "->" };
            return Err(self.compile_err(Code::SYNTAX, format!("field name expected after {op}")));
        }
        let member_at = self.lex.position();
        let name_at = self.site();
        let field_name = self.symbols[self.lex.curr_id_idx].name.clone();
        self.next()?;

        let sid = struct_id_of(lhs_ty);
        let field_idx = self.structs[sid]
            .fields
            .iter()
            .position(|f| f.name == field_name)
            .ok_or_else(|| {
                self.compile_err(
                    Code::UNDECLARED_IDENTIFIER,
                    format!(
                        "struct {} has no field {}",
                        self.structs[sid].name, field_name
                    ),
                )
            })?;
        self.warn_deprecated_member(sid, &field_name, name_at);
        let field = self.structs[sid].fields[field_idx].clone();
        // `->` reaches its object through a pointer; `.` continues the
        // chain its operand designates, and designates nothing where the
        // operand does not (a call result, a compound literal).
        let base = if is_dot {
            object_ref
        } else if self.tracks_objects() {
            Some(super::ObjectRef::THROUGH_POINTER)
        } else {
            None
        };
        let step = base.map(|b| self.object_ref_member(b, sid, field_idx));

        // A function-pointer member's return lineage reaches a following
        // call; any other member clears it.
        let field_is_fn_ptr =
            field.fn_ptr_indirection > 0 || !field.fn_type.params.types.is_empty();
        self.pending.indirect_callee_ret_fn_ptr = if field_is_fn_ptr {
            field.fn_ptr_ret_indirection
        } else {
            0
        };

        if field.offset > 0 {
            self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Add, field.offset as i64);
        }
        // C99 6.5.2.3p3: a member of a qualified object is so qualified.
        // A named address space is likewise a property of the object, so
        // a member of a segment-qualified struct is reached through the
        // same segment.
        let obj_ty = if is_dot { lhs_ty } else { pointee_ty(lhs_ty) };
        // C11 6.5.2.3p5: a member of an atomic structure or union is not
        // accessed atomically, which is undefined; refused.
        if crate::badc_codegen::types::is_atomic_object_ty(obj_ty) {
            return Err(self.compile_err(
                Code::INVALID_OPERANDS,
                "accessing a member of an atomic structure or union",
            ));
        }
        let obj_seg_bits = object_segment_bits(obj_ty);
        if obj_seg_bits != 0 && segment_of_ty(field.ty).is_some() {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "segment-qualified member of a segment-qualified object",
            ));
        }
        let obj_const = if is_const_object_ty(obj_ty) {
            CONST_BIT
        } else {
            0
        };
        let field_ty = apply_qual_bits(field.ty, obj_seg_bits | obj_const);
        self.ty = field_ty;

        if field.bit_width > 0 {
            self.parse_bitfield_member(obj_ast, &field, field_ty)?;
        } else {
            self.member_value(&field);
        }
        self.pending.object_ref = step;
        if field.bit_width == 0
            && let Some(obj) = obj_ast
        {
            let mty = self.ty;
            self.lvalue_at = member_at;
            self.ast_emit_member(obj, field.offset as i64, None, mty, field.array_size);
            self.zig_member(field_idx);
            if let Some(id) = self.ast_acc
                && let Some((f, depth)) = self.field_fn_type(&field)
            {
                self.set_expr_fn(id, f, depth);
            }
        }
        if let Some(obj) = obj_ast {
            // A bit-field's storage unit and an array, which decays, are not
            // accessed as the member's type.
            let accessed = field.bit_width == 0 && field.array_size == 0;
            let member = self.ast_acc.filter(|_| accessed);
            let off = field.offset as i64;
            let at = (member_at, begin);
            self.sanitize_member((obj, member), (obj_ty, !is_dot), (field_ty, off), at);
        }
        Ok(())
    }

    fn parse_bitfield_member(
        &mut self,
        obj_ast: Option<super::super::ast::ExprId>,
        field: &crate::badc_codegen::types::StructField,
        field_ty: i64,
    ) -> Result<(), C5Error> {
        // The token after the member decides between a store, which
        // preserves the other bits of the storage unit, and an extraction.
        let at = self.site();
        let is_bf_assign = self.lex.tk == Token::Assign;
        let is_bf_incdec = self.lex.tk == Token::Inc || self.lex.tk == Token::Dec;
        if is_bf_assign || is_bf_incdec {
            let what = if self.lex.tk == Token::Inc {
                "increment"
            } else if self.lex.tk == Token::Dec {
                "decrement"
            } else {
                "assignment"
            };
            self.require_modifiable(field_ty, what)?;
            if !obj_ast.is_none_or(|obj| self.member_designates_object(obj)) {
                let op = if is_bf_assign {
                    "assignment"
                } else {
                    "post-increment"
                };
                return Err(self.compile_err(Code::INVALID_OPERANDS, format!("bad lvalue in {op}")));
            }
        }
        let bf_desc = super::super::ast::BitfieldDesc {
            bit_offset: field.bit_offset as u8,
            bit_width: field.bit_width as u8,
            unit_size: field.bit_unit_size,
            // C99 6.2.5p2: a `_Bool` bitfield is unsigned even at width 1.
            signed: !is_unsigned_ty(field.ty) && !is_bool_ty(field.ty),
            ty: field_ty,
        };
        let bf_field_off = field.offset as i64;
        // The node carries the access type the integer promotions may
        // narrow (C99 6.3.1.1p2).
        let bf_field_ty = super::emit::bitfield_value_ty(field.bit_width, field_ty);
        self.pending.bf_assign_rhs = None;
        // `emit_bitfield_access` runs the c5 stack through stores the AST
        // tracker reads as assignments; its vstack pushes are dropped and
        // the one node this access needs is built below.
        let bf_vstack_depth = self.ast_vstack.len();
        self.emit_bitfield_access(field.bit_offset, field.bit_width, field_ty)?;
        if self.ast_vstack.len() > bf_vstack_depth {
            self.ast_vstack.truncate(bf_vstack_depth);
        }
        self.ast_acc = None;
        if let Some(obj) = obj_ast {
            if is_bf_assign {
                // The stored value was parsed inside `emit_bitfield_access` and
                // kept in `pending.bf_assign_rhs`.
                if let Some(rhs) = self.pending.bf_assign_rhs.take() {
                    self.check_value_conversion_of(Some(rhs), field.ty, field.bit_width, at);
                    let res_ty = self.ty;
                    self.ast_emit_bitfield_assign(obj, bf_field_off, bf_desc, rhs, res_ty);
                }
            } else if is_bf_incdec {
                // Postfix `++` / `--` on the member: the access ran in read mode
                // and left the token.
                let by = if self.lex.tk == Token::Inc { 1 } else { -1 };
                self.next()?;
                let src = self.ast_src_pos();
                let lvalue = self.ast.push_expr(
                    super::super::ast::Expr::Member {
                        obj,
                        field_off: bf_field_off,
                        bitfield: Some(bf_desc),
                        ty: bf_field_ty,
                        array_size: 0,
                    },
                    src,
                );
                let id = self.ast.push_expr(
                    super::super::ast::Expr::PostInc {
                        lvalue,
                        by,
                        ty: bf_field_ty,
                        nsw: false,
                    },
                    src,
                );
                self.ast_acc = Some(id);
            } else {
                self.ast_emit_member(obj, bf_field_off, Some(bf_desc), bf_field_ty, 0);
            }
        }
        Ok(())
    }

    fn member_value(&mut self, field: &crate::badc_codegen::types::StructField) {
        // A scalar member is loaded, the load left for an assignment to
        // rewrite; a struct member's address propagates so `s.inner.field`
        // chains; an array member decays as an array object does.
        let field_is_struct_value = is_struct_value_ty(self.ty);
        if field.array_size != 0 {
            self.ty = self.array_value_ty(self.ty, &field.array_dims);
            // A function-pointer element seeds the decay depth for
            // `(*s.fparr[i])(...)`, as an array object does.
            if field.fn_ptr_indirection > 0 {
                self.pending.fn_ptr_chain_depth = field.fn_ptr_indirection - 1;
                self.pending.fn_ptr_depth_is_array_elem = true;
            }
            if field.array_size > 0 {
                // The count of elements the value points into reaches an
                // enclosing `sizeof`, and the dimension list lets
                // `typeof(s.xs)` rebuild the array type.
                let dims = field.array_dims.clone();
                self.pending.last_array_decay_size =
                    dims.first().copied().unwrap_or(field.array_size);
                self.pending.last_array_decay_dims = dims;
            } else {
                // A flexible array member (C99 6.7.2.1p16) is an incomplete array,
                // signaled to `typeof` / `__builtin_types_compatible_p` with the
                // `-1` sentinel as for a zero-length array object.
                self.pending.last_array_decay_size = -1;
                // A multi-dimensional flexible member records a 0 placeholder for
                // its outer dimension. The dimension list spells that bound as
                // unspecified, or as 0 for a member declared `[0]`, so `&s->fa`
                // is `T (*)[]` or `T (*)[0]`.
                let mut shape = field.array_dims.clone();
                let outer = if field.zero_len { 0 } else { -1 };
                match shape.first_mut() {
                    Some(d) => *d = outer,
                    None => shape.push(outer),
                }
                self.pending.last_array_decay_dims = shape;
            }
        } else if !field_is_struct_value {
            self.mark_emit_scalar_load();
            // A function-pointer member's lineage lets a following unary `*`
            // decay (C99 6.3.2.1p4), as for a variable.
            if field.fn_ptr_indirection > 0 {
                self.pending.fn_ptr_chain_depth = field.fn_ptr_indirection - 1;
            }
        }
    }

    /// C99 6.3.2.1p3 at the last level of a pointer to an array: the
    /// value holds the array's address, so the dereference decays to a
    /// pointer to the array's first element with no load; the array's
    /// shape is left for `sizeof`, `typeof` and `&`.
    fn decay_ptr_array_value(&mut self, id: usize) {
        // The row is an array of its own: the operand's shape does not stand.
        self.drop_operand_array_decay();
        if self.structs[id].vla_size_slot.is_some() {
            self.pending.last_array_decay_vla = Some(id);
            self.ty = self.ptr_level(self.structs[id].fields[0].ty);
            return;
        }
        let f = &self.structs[id].fields[0];
        let elem_ty = f.ty;
        let dims: alloc::vec::Vec<i64> = if f.array_dims.len() >= 2 {
            f.array_dims.clone()
        } else {
            alloc::vec![f.array_size]
        };
        self.pending.last_array_decay_bytes = self.structs[id].size as i64;
        if self.structs[id].size == 0 {
            // A zero-size or unspecified row (`T (*p)[0]`, `T (*p)[]`): the
            // byte channel cannot say 0, so the sentinel does.
            self.pending.last_array_decay_size = -1;
        }
        self.ty = self.array_value_ty(elem_ty, &dims);
        // Exact row dimensions (-1 = unspecified bound, C99 6.7.5.2p4)
        // for `typeof` / `&` recovery of the undecayed array type.
        self.pending.last_array_decay_dims = dims;
    }

    /// The array a value of type `value_ty` just decayed from (C99
    /// 6.3.2.1p3) as its element type and its bounds, outermost first, or
    /// `None` when it did not decay from one. A bound is -1 when unspecified
    /// and 0 for a zero-length array. The decay recorded the exact bounds,
    /// the byte count of a 1D array, or its element count, with -1 for a
    /// count of zero.
    pub(super) fn decayed_array(&self, value_ty: i64) -> Option<(i64, alloc::vec::Vec<i64>)> {
        let p = &self.pending;
        let dims = if !p.last_array_decay_dims.is_empty() {
            p.last_array_decay_dims.clone()
        } else if p.last_array_decay_bytes > 0 {
            let elem_size = self.size_of_type(remove_ptr_level(value_ty)) as i64;
            if elem_size <= 0 || p.last_array_decay_bytes % elem_size != 0 {
                return None;
            }
            alloc::vec![p.last_array_decay_bytes / elem_size]
        } else {
            match p.last_array_decay_size {
                n if n > 0 => alloc::vec![n],
                n if n < 0 => alloc::vec![0],
                _ => return None,
            }
        };
        Some((self.decayed_elem_ty(value_ty, &dims), dims))
    }

    /// The element type of the array with bounds `dims` that a value of
    /// type `value_ty` decayed from: the value points to the first element,
    /// which for more than one bound is the row whose element it is.
    pub(super) fn decayed_elem_ty(&self, value_ty: i64, dims: &[i64]) -> i64 {
        match self.ptr_array_id_depth1(value_ty) {
            Some(id) if dims.len() >= 2 => self.structs[id].fields[0].ty,
            _ => remove_ptr_level(value_ty),
        }
    }

    /// C11 6.5.1.1 `_Generic(controlling-expr, T1: e1, ..., default: eN)`.
    /// The controlling expression is parsed for its type only and its
    /// emitted state rewound; the association list is scanned by bracket
    /// depth to select, each other expression is then parsed unevaluated,
    /// and the selected one is parsed live, through a lexer snapshot taken
    /// at its start.
    pub(super) fn parse_generic_selection(&mut self) -> Result<(), C5Error> {
        let after = self.generic_select_to_winner()?;
        self.expr_or_void(Token::Assign as i64)?;
        self.resume_after_generic(after)
    }

    /// Resume past a `_Generic` once `,` or `)` ends the selected expression.
    pub(super) fn resume_after_generic(
        &mut self,
        after: super::super::lexer::LexerSnapshot,
    ) -> Result<(), C5Error> {
        if self.lex.tk != ',' && self.lex.tk != ')' {
            return Err(self.generic_association_error());
        }
        self.restore_lex(after);
        Ok(())
    }

    fn generic_association_error(&self) -> C5Error {
        self.compile_err(
            Code::SYNTAX,
            format!(
                "expected `,` or `)` after generic association (got {})",
                super::super::token::describe(self.lex.tk)
            ),
        )
    }

    /// Shared front half of `_Generic` for the runtime and constant
    /// paths. Consumes `_Generic ( controlling , assoc-list )`, selects
    /// the association, and leaves the lexer positioned at the selected
    /// expression's first token so the caller can parse it with either
    /// the runtime or the constant grammar. Returns the lexer snapshot
    /// just past the closing `)`, to restore after parsing the winner.
    pub(super) fn generic_select_to_winner(
        &mut self,
    ) -> Result<super::super::lexer::LexerSnapshot, C5Error> {
        self.next()?; // _Generic
        self.consume(b'(', "`(` expected after `_Generic`")?;

        // The lexer appends string-literal bytes to the data section as it
        // scans the associations; they are rewound before the selected
        // expression is parsed.
        let data_start = self.data.len();

        // Controlling expression: recover its type as lvalue conversion
        // leaves it (6.5.1.1p2), discard everything the parse pushed
        // (unevaluated per the same paragraph).
        // A function designator converts to a pointer to the function.
        let (ctrl_ty, ctrl_fn) = self.discard_operand(
            |c| c.expr_or_void(Token::Assign as i64),
            |c| {
                let f = c.ast_acc.and_then(|id| c.expr_fn(id));
                (unqualified_version_ty(c.ty), f.map(|(f, d)| (f, d.max(1))))
            },
        )?;
        self.consume(b',', "`,` expected after `_Generic` controlling expression")?;

        // A type match wins over `default` in any order (6.5.1.1p3). The
        // snapshot is taken at the `:`, before the expression's first token
        // is lexed, so re-lexing appends its string data after the rewind.
        let mut winner = None;
        let mut default_assoc = None;
        // The names each association mentions, and whether it is the type
        // match (`Some(true)`) or the `default` (`Some(false)`).
        let mut mentions: Vec<(Option<bool>, Vec<usize>)> = Vec::new();
        // Each association's expression, from its `:`.
        let mut exprs = Vec::new();
        loop {
            let mut role = None;
            if self.lex.tk == Token::Default {
                self.next()?; // default
                if default_assoc.is_none() {
                    default_assoc = Some(self.lex.snapshot());
                    role = Some(false);
                }
                exprs.push(self.lex.snapshot());
                self.consume(b':', "`:` expected after `default`")?;
            } else {
                // An array type never matches: the controlling expression's
                // array decayed. A function type matches by C99 6.7.5.3p15.
                let assoc = self.parse_type_name()?;
                // C11 6.5.1.1p2: no variably modified association type.
                if assoc.vla.is_some() {
                    return Err(self.compile_err(
                        Code::INVALID_DECLARATION,
                        "a generic association type may not be variably modified",
                    ));
                }
                let ctrl = ctrl_fn.as_ref().map(|(f, d)| (f, *d));
                let is_match = winner.is_none()
                    && assoc.dims.is_empty()
                    && self.tags_compatible(ctrl_ty, assoc.ty)
                    && self.value_fn_types_compatible(
                        ctrl,
                        assoc.fn_ty.as_ref().map(|f| f.at_depth()),
                    );
                if is_match {
                    winner = Some(self.lex.snapshot());
                    role = Some(true);
                }
                exprs.push(self.lex.snapshot());
                self.consume(b':', "`:` expected after generic association type")?;
            }
            let names = self.skip_generic_assoc_expr()?;
            mentions.push((role, names));
            if self.lex.tk == ',' {
                self.next()?;
                continue;
            }
            break;
        }
        self.consume(b')', "`)` expected to close `_Generic`")?;
        let after = self.lex.snapshot();
        let chosen = Some(winner.is_some());
        let mut unselected = Vec::new();
        for ((role, names), at) in mentions.into_iter().zip(exprs) {
            if role != chosen {
                names
                    .into_iter()
                    .for_each(|idx| self.mark_unevaluated_use(idx));
                unselected.push(at);
            }
        }

        let Some(chosen) = winner.or(default_assoc) else {
            return Err(self.compile_err(
                Code::INVALID_OPERANDS,
                "no `_Generic` association matches the controlling type",
            ));
        };
        // The other expressions are expressions of the unit all the same,
        // unevaluated (6.5.1.1p3): they are parsed for their diagnostics.
        for at in unselected {
            self.truncate_data(data_start);
            self.restore_lex(at);
            self.next()?;
            self.discard_unevaluated_expr()?;
            if self.lex.tk != ',' && self.lex.tk != ')' {
                return Err(self.generic_association_error());
            }
        }
        // Drop the data the scan appended, then position at the selected
        // association's `:`; the following `next` re-lexes its first
        // token, appending any string data at `data_start`.
        self.truncate_data(data_start);
        self.restore_lex(chosen);
        self.next()?; // the `:` -> the expression's first token
        Ok(after)
    }

    /// Parse one assignment-expression unevaluated and drop the code,
    /// relocations and AST it emitted; the lexer stays past it. The value
    /// is the integer constant the expression is, if it is one.
    pub(super) fn discard_unevaluated_expr(&mut self) -> Result<Option<i64>, C5Error> {
        let node = self.discard_unevaluated_node()?;
        Ok(node.and_then(|e| self.expr_const_int(e)))
    }

    /// [`Self::discard_unevaluated_expr`], answering the node it parsed.
    pub(super) fn discard_unevaluated_node(
        &mut self,
    ) -> Result<Option<super::super::ast::ExprId>, C5Error> {
        Ok(self.discard_unevaluated_typed()?.0)
    }

    /// [`Self::discard_unevaluated_node`] with the expression's type.
    pub(super) fn discard_unevaluated_typed(
        &mut self,
    ) -> Result<(Option<super::super::ast::ExprId>, i64), C5Error> {
        self.discard_operand(
            |c| c.expr_or_void(Token::Assign as i64),
            |c| (c.ast_acc, c.ty),
        )
    }

    /// Parse one assignment-expression for its type only. The lexer
    /// position and every emitted artifact (code, data, relocs, AST)
    /// are rewound, as for a `_Generic` controlling expression (C99
    /// 6.5.1.1p2 unevaluated semantics).
    pub(super) fn peek_expr_type(&mut self) -> Result<i64, C5Error> {
        let snap = self.mark_parse();
        let ty = self.discard_operand(|c| c.expr_or_void(Token::Assign as i64), |c| c.ty);
        self.rewind_parse(snap);
        ty
    }

    /// Parse `__builtin_types_compatible_p ( type-name , type-name )`
    /// (GCC) and return 1 when the two type names are compatible (flat
    /// tags equal once the qualifiers on the types themselves are
    /// dropped; a pointee's qualification is compared), else 0. The
    /// leading keyword has been consumed.
    pub(super) fn parse_types_compatible_p(&mut self) -> Result<i64, C5Error> {
        self.consume(b'(', "`(` expected after `__builtin_types_compatible_p`")?;
        let a = self.parse_type_name()?;
        self.consume(b',', "`,` expected between type names")?;
        let b = self.parse_type_name()?;
        self.consume(b')', "`)` expected after `__builtin_types_compatible_p`")?;
        // C99 6.7.6.2: an array type and a pointer type are never
        // compatible, even when the element / pointee coincide -- the flat
        // type collapses both to the element pointer, so the recorded
        // dimensions carry the array-vs-pointer distinction a compile-time
        // element-count macro depends on. The flat tag likewise holds only
        // a function type's return type, so the signature settles the rest.
        let (fa, fb) = (a.fn_ty.as_ref(), b.fn_ty.as_ref());
        Ok(
            (self.tags_compatible(unqualified_version_ty(a.ty), unqualified_version_ty(b.ty))
                && array_dims_match(&a.dims, &b.dims)
                && self
                    .value_fn_types_compatible(fa.map(|f| f.at_depth()), fb.map(|f| f.at_depth())))
                as i64,
        )
    }

    /// Flat-tag compatibility for `_Generic` association selection and
    /// `__builtin_types_compatible_p`: equal tags (a qualifier on the
    /// type itself is the caller's to drop, a pointee's is compared), or
    /// pointers at equal depth to array
    /// pointees whose element types match and whose bounds are
    /// compatible (C99 6.7.5.1p2, 6.7.5.2p6: an unspecified bound is
    /// compatible with any). Distinct bounds or element qualifiers
    /// intern distinct aggregate tags, so the second test is what lets
    /// `T (*)[]` match `T (*)[N]`.
    pub(super) fn tags_compatible(&self, a: i64, b: i64) -> bool {
        self.tags_compatible_as(a, b, false)
    }

    /// [`Self::tags_compatible`] where, with `pointee_unqualified`, the
    /// elements of an array a single-level pointer points to compare
    /// without their own qualifiers: an array's qualifiers are its
    /// elements' (C99 6.7.3p8), and a pointer difference lets the
    /// pointees' differ (6.5.6p3).
    pub(super) fn tags_compatible_as(&self, a: i64, b: i64, pointee_unqualified: bool) -> bool {
        if generic_type_match(a, b) {
            return true;
        }
        let (Some(ia), Some(ib)) = (self.ptr_array_id(a), self.ptr_array_id(b)) else {
            return false;
        };
        // The pointer levels' qualifiers, as `generic_type_match` compares them.
        let quals = |t: i64| {
            crate::badc_codegen::types::without_volatile_bit(
                crate::badc_codegen::types::markers_of(t),
            )
        };
        if struct_ptr_depth(a) != struct_ptr_depth(b) || quals(a) != quals(b) {
            return false;
        }
        let shape = |id| crate::badc_codegen::types::array_shape(&self.structs, id);
        let ((ea, da), (eb, db)) = (shape(ia), shape(ib));
        let unqualified = |ty: i64| match pointee_unqualified && struct_ptr_depth(a) == 1 {
            true => unqualified_version_ty(ty),
            false => ty,
        };
        generic_type_match(unqualified(ea), unqualified(eb)) && array_dims_match(&da, &db)
    }

    /// `__builtin_offsetof ( type-name , member-designator )` (GCC / C11
    /// 7.19), the keyword consumed; the designator is a member name and
    /// a chain of `.field` and `[index]` steps. Returns `Some(off)` for a
    /// constant offset. Under `allow_runtime` a non-constant subscript
    /// (GNU C extension) makes the offset a `size_t` value emitted onto the
    /// accumulator, and `None` is returned.
    pub(super) fn parse_builtin_offsetof(
        &mut self,
        allow_runtime: bool,
    ) -> Result<Option<i64>, C5Error> {
        use crate::badc_codegen::ir::BinOp;
        self.consume(b'(', "`(` expected after `__builtin_offsetof`")?;
        let ty = self.parse_type_name()?.ty;
        if !is_struct_ty(ty) || struct_ptr_depth(ty) != 0 {
            return Err(self.compile_err(
                Code::INVALID_OPERANDS,
                "`__builtin_offsetof` requires a struct or union type",
            ));
        }
        self.consume(b',', "`,` expected after the `__builtin_offsetof` type")?;
        // Resolve the leading member and then each `.field` / `[index]` step,
        // accumulating the byte offset. `cur_ty` / `cur_dims` track the
        // element type and remaining array dimensions of the current member.
        let field_dims = |f: &crate::badc_codegen::types::StructField| -> alloc::vec::Vec<i64> {
            if !f.array_dims.is_empty() {
                f.array_dims.clone()
            } else if f.array_size > 0 {
                alloc::vec![f.array_size]
            } else {
                alloc::vec![]
            }
        };
        let mut offset: i64 = 0;
        // Set once a non-constant subscript term has been emitted onto the
        // accumulator; later runtime terms add to it, and the constant
        // `offset` is added at the end.
        let mut have_runtime = false;
        let mut sid = struct_id_of(ty);
        let f = self.offsetof_member(sid)?;
        offset += f.offset as i64;
        let mut cur_ty = f.ty;
        let mut cur_dims = field_dims(&f);
        loop {
            if self.lex.tk == Token::Dot {
                self.next()?;
                if !cur_dims.is_empty() || !is_struct_ty(cur_ty) || struct_ptr_depth(cur_ty) != 0 {
                    return Err(self.compile_err(
                        Code::INVALID_ARGUMENTS,
                        "`.` in `__builtin_offsetof` on a non-struct member",
                    ));
                }
                sid = struct_id_of(cur_ty);
                let f = self.offsetof_member(sid)?;
                offset += f.offset as i64;
                cur_ty = f.ty;
                cur_dims = field_dims(&f);
            } else if self.lex.tk == Token::Brak {
                self.next()?;
                // The row stride: the product of the dimensions below this one
                // times the element size. A flexible or zero-length trailing array
                // records no dimension; its stride is the element's size.
                let inner: i64 = if cur_dims.is_empty() {
                    1
                } else {
                    cur_dims[1..].iter().product::<i64>().max(1)
                };
                let stride = inner * self.size_of_type(cur_ty) as i64;
                match self.try_parse_constant_dim()? {
                    Some(idx) => offset += idx * stride,
                    None => {
                        // A runtime array subscript contributes
                        // `(size_t)i * stride`; multiple runtime subscripts sum.
                        if !allow_runtime {
                            return Err(self.compile_err(
                                Code::CONSTANT_EXPRESSION,
                                "constant integer expected in `__builtin_offsetof` subscript",
                            ));
                        }
                        if have_runtime {
                            self.ast_psh();
                        }
                        self.expr(Token::Assign as i64)?;
                        self.ast_apply_assign_conv(self.size_t_ty());
                        self.ty = self.size_t_ty();
                        self.emit_binop_with_imm(BinOp::Mul, stride);
                        if have_runtime {
                            self.ast_binop(BinOp::Add);
                        }
                        have_runtime = true;
                    }
                }
                self.consume(b']', "`]` expected after `__builtin_offsetof` subscript")?;
                if !cur_dims.is_empty() {
                    cur_dims.remove(0);
                }
            } else {
                break;
            }
        }
        self.consume(b')', "`)` expected after `__builtin_offsetof`")?;
        if have_runtime {
            if offset != 0 {
                self.emit_binop_with_imm(BinOp::Add, offset);
            }
            let size_ty = self.size_t_ty();
            self.ty = size_ty;
            self.renormalize_to_width(size_ty);
            return Ok(None);
        }
        Ok(Some(offset))
    }

    /// Consume one member name and return its `StructField` in struct `sid`.
    fn offsetof_member(
        &mut self,
        sid: usize,
    ) -> Result<crate::badc_codegen::types::StructField, C5Error> {
        if self.lex.tk != Token::Id {
            return Err(
                self.compile_err(Code::SYNTAX, "member name expected in `__builtin_offsetof`")
            );
        }
        let name = self.symbols[self.lex.curr_id_idx].name.clone();
        self.warn_deprecated_member(sid, &name, self.site());
        self.next()?;
        self.structs[sid]
            .fields
            .iter()
            .find(|f| f.name == name)
            .cloned()
            .ok_or_else(|| {
                self.compile_err(
                    Code::UNDECLARED_IDENTIFIER,
                    format!("struct {} has no member {name}", self.structs[sid].name),
                )
            })
    }

    /// C99 6.7.6 type-name: a specifier-qualifier-list and an optional
    /// abstract declarator, entered on the first specifier and left on the
    /// token after the declarator. The type carriers the base parse seeds
    /// are consumed here, so none reaches a following declarator.
    pub(super) fn parse_type_name(&mut self) -> Result<TypeName, C5Error> {
        // A type name's attributes are its own (C99 6.7.6): none of the
        // enclosing declaration's applies to it, and none of its leaves it.
        let outer = core::mem::take(&mut self.pending.attrs);
        let r = self.parse_type_name_inner();
        self.settle_deprecated(None);
        self.pending.attrs = outer;
        let t = r?;
        self.check_ptr32_placement(t.ty)?;
        Ok(t)
    }

    fn parse_type_name_inner(&mut self) -> Result<TypeName, C5Error> {
        self.pending.typeof_operand_was_array = false;
        self.pending.clear_base_array();
        // The typedef the specifiers name, kept apart from an enclosing
        // declaration's.
        let outer = self.pending.spell_base_typedef.take();
        let base = self.parse_type_name_base();
        let typedef = core::mem::replace(&mut self.pending.spell_base_typedef, outer);
        let base = base?;
        let is_function = core::mem::take(&mut self.pending.base_is_function_type);
        let base_fn = self.pending.fn_ptr_type.take();
        self.pending.fn_ptr_ret_indirection = 0;
        let fn_ptr_indirection = self.pending.fn_ptr_indirection.take();
        let type_align = core::mem::take(&mut self.pending.type_align);
        let base_extent = core::mem::take(&mut self.pending.typedef_base_array_size);
        let base_dims = core::mem::take(&mut self.pending.typedef_base_array_dims);
        let base_zero_len = core::mem::take(&mut self.pending.typedef_base_zero_len);
        let dims = if base_extent == 0 && !base_zero_len {
            alloc::vec::Vec::new()
        } else if !base_dims.is_empty() {
            // A typedef of unknown size records its outer bound as 0.
            let mut dims = base_dims;
            if base_extent < 0 && !base_zero_len && dims[0] == 0 {
                dims[0] = -1;
            }
            dims
        } else if base_zero_len {
            alloc::vec![0]
        } else {
            alloc::vec![if base_extent > 0 { base_extent } else { -1 }]
        };
        // An array typedef's bounds are levels above its element's function
        // type, as a declared bound is.
        let fn_ty = fn_ptr_indirection.map(|depth| FnTypeName {
            ptr_depth: if is_function {
                0
            } else {
                depth.max(0) as usize
            } + dims.len(),
            f: base_fn.unwrap_or_default(),
        });
        let vla_value = dims.is_empty() && self.vla_value_slot(base).is_some();
        let tk = self.lex.tk;
        let declarator = tk == Token::MulOp || tk == Token::Brak || tk == '(';
        let mut t = DerivedType {
            ty: base,
            own_bounds: dims.len(),
            dims,
            fn_ty,
            is_function,
            fn_ptr_indirection,
            ptr_levels: 0,
            vla: None,
            vla_value,
        };
        // The leading pointers are the declarator's last derivations, so
        // they apply to the base type first (C99 6.7.5.1).
        while self.lex.tk == Token::MulOp {
            self.next()?;
            self.derive_pointer(&mut t);
            let mut uptr = false;
            while self.lex.tk == Token::TypeQual {
                t.ty = self.apply_pointer_qualifier(t.ty, &mut uptr)?;
            }
        }
        if self.lex.tk == '(' {
            let abs = self.paren_declarator()?;
            self.apply_derivations(&mut t, abs)?;
        }
        // Abstract array declarator `T []` / `T [N]`, outermost bound first;
        // an array typedef base supplies the inner bounds.
        let mut outer = alloc::vec::Vec::new();
        while self.lex.tk == Token::Brak {
            self.next()?;
            let n = self.parse_type_name_bound()?;
            if self.lex.tk != ']' {
                return Err(
                    self.compile_err(Code::SYNTAX, "close bracket expected in an array type name")
                );
            }
            self.next()?;
            outer.push(n);
        }
        for n in outer.into_iter().rev() {
            match n {
                TypeNameBound::Fixed(n) => self.derive_array(&mut t, n)?,
                TypeNameBound::Runtime(dim) => self.derive_runtime_array(&mut t, dim)?,
            }
        }
        if let Some(f) = t.fn_ty.as_mut() {
            f.ptr_depth -= t.own_bounds;
            // A specifier's convention names the function type the type
            // leads to, as a declaration's does.
            if let Some(conv) = self.add_conv(f.f.named_conv(), self.pending.attrs.call_conv)? {
                (f.f.conv, f.f.conv_named) = (conv, true);
            }
        }
        Ok(TypeName {
            base,
            typedef,
            declarator,
            ty: t.ty,
            dims: t.dims,
            ptr_levels: t.ptr_levels,
            fn_ty: t.fn_ty,
            fn_ptr_indirection: t.fn_ptr_indirection,
            type_align,
            vla: t.vla,
            is_vla: t.vla_value,
        })
    }

    /// The parenthesized part of an abstract declarator at its `(`: a
    /// nested declarator or a function's parameter list (C99 6.7.6).
    fn paren_declarator(&mut self) -> Result<super::declarator::AbstractDecl, C5Error> {
        if !self.paren_opens_param_type_list() {
            return self.parse_abstract_ptr_declarator(true);
        }
        self.next()?;
        let pp = self.parse_type_name_params()?;
        let derivations = alloc::vec![Derivation::Function(Some(alloc::boxed::Box::new(pp)), None)];
        Ok(super::declarator::AbstractDecl { derivations })
    }

    /// Apply `abs`'s derivations to `t`, nearest the identifier last.
    fn apply_derivations(
        &mut self,
        t: &mut DerivedType,
        abs: super::declarator::AbstractDecl,
    ) -> Result<(), C5Error> {
        for step in abs.derivations.into_iter().rev() {
            match step {
                Derivation::Pointer(quals) => {
                    self.derive_pointer(t);
                    t.ty = apply_qual_bits(t.ty, quals);
                }
                Derivation::Array(n) => self.derive_array(t, n)?,
                Derivation::RuntimeArray(dim) => self.derive_runtime_array(t, dim)?,
                Derivation::Function(pp, conv) => self.derive_function(t, pp.map(|p| *p), conv)?,
            }
        }
        Ok(())
    }

    /// A constant expression's type name derived through the parenthesized
    /// abstract declarator at the cursor; no bound may vary (C99 6.6p6).
    pub(super) fn derive_const_declarator(
        &mut self,
        ty: i64,
        dims: alloc::vec::Vec<i64>,
        (fn_ty, is_function): (Option<(FnType, i64)>, bool),
    ) -> Result<super::const_expr::ConstTypeName, C5Error> {
        let abs = self.paren_declarator()?;
        if abs
            .derivations
            .iter()
            .any(|d| matches!(d, Derivation::RuntimeArray(_)))
        {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "a variably modified type in a constant expression",
            ));
        }
        let mut t = DerivedType {
            ty,
            own_bounds: dims.len(),
            dims,
            fn_ptr_indirection: fn_ty.as_ref().map(|&(_, d)| d),
            fn_ty: fn_ty.map(|(f, d)| FnTypeName {
                ptr_depth: if is_function { 0 } else { d as usize },
                f,
            }),
            is_function,
            ptr_levels: 0,
            vla: None,
            vla_value: false,
        };
        self.apply_derivations(&mut t, abs)?;
        let fn_ty = t
            .fn_ty
            .map(|f| (f.f, f.ptr_depth as i64 - t.own_bounds as i64));
        Ok(super::const_expr::ConstTypeName {
            ty: t.ty,
            dims: t.dims,
            object_is_const: crate::badc_codegen::types::is_const_object_ty(t.ty),
            fn_ty,
            is_function: t.is_function,
        })
    }

    /// The bound of an array type name at the cursor, `]` not consumed: a
    /// constant, `-1` when omitted, or the expression of a variable-length
    /// array's bound, which C99 6.7.5.2p2 admits only at block scope.
    pub(super) fn parse_type_name_bound(&mut self) -> Result<TypeNameBound, C5Error> {
        if self.lex.tk == ']' {
            return Ok(TypeNameBound::Fixed(-1));
        }
        if let Some(n) = self.with_const_object_fold_masked(|c| c.try_parse_constant_dim())? {
            if n < 0 {
                return Err(self.compile_err(
                    Code::INVALID_DECLARATION,
                    "array dimension in a type name must not be negative",
                ));
            }
            return Ok(TypeNameBound::Fixed(n));
        }
        if !self.in_function_body() {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "a variably modified type is only allowed at block scope",
            ));
        }
        let saved_ty = self.ty;
        self.expr(Token::Assign as i64)?;
        self.require_integer_size(self.ty)?;
        self.ty = saved_ty;
        match self.ast_acc.take() {
            Some(dim) => Ok(TypeNameBound::Runtime(dim)),
            None => Err(self.compile_err(Code::SYNTAX, "array bound expected in a type name")),
        }
    }

    /// A pointer to the type `t` holds. The first one above a function type
    /// is the level its pre-decayed tag already has; one above an array
    /// folds the bounds into the aggregate-backed pointee (C99 6.7.7p3).
    fn derive_pointer(&mut self, t: &mut DerivedType) {
        t.vla_value = false;
        if t.is_function {
            t.is_function = false;
        } else {
            if !t.dims.is_empty() {
                t.ty = self.array_agg_type(t.ty, &t.dims);
                t.dims.clear();
                t.own_bounds = 0;
            }
            t.ty = self.ptr_level(t.ty);
            if let Some(fpi) = t.fn_ptr_indirection.as_mut() {
                *fpi += 1;
            }
        }
        if let Some(f) = t.fn_ty.as_mut() {
            f.ptr_depth += 1;
        }
        t.ptr_levels += 1;
    }

    /// An array of `n` of the type `t` holds; only its outermost bound may
    /// be unspecified, and its element is complete and no function (C99
    /// 6.7.5.2p1).
    fn derive_array(&mut self, t: &mut DerivedType, n: i64) -> Result<(), C5Error> {
        if t.is_function {
            return Err(self.compile_err(Code::INVALID_DECLARATION, "array of functions"));
        }
        if t.vla_value {
            if n < 0 {
                return Err(self.unknown_size_element_err());
            }
            let (pos, ty) = (self.ast_src_pos(), self.size_t_ty());
            let dim = self
                .ast
                .push_expr(super::super::ast::Expr::IntLit { val: n, ty }, pos);
            self.derive_array_of_vla(t, dim);
            return Ok(());
        }
        t.dims.insert(0, n);
        self.require_complete_elements(t.ty, &t.dims)?;
        t.own_bounds += 1;
        if let Some(f) = t.fn_ty.as_mut() {
            f.ptr_depth += 1;
        }
        Ok(())
    }

    /// A variable-length array of the type `t` holds, `dim` elements long
    /// (C99 6.7.5.2p4): its size is stored in a frame slot when the type
    /// name is evaluated, and the constant inner bounds fold into the
    /// element. Only the outermost bound may be variable.
    fn derive_runtime_array(
        &mut self,
        t: &mut DerivedType,
        dim: super::super::ast::ExprId,
    ) -> Result<(), C5Error> {
        if t.is_function {
            return Err(self.compile_err(Code::INVALID_DECLARATION, "array of functions"));
        }
        if t.vla_value {
            self.derive_array_of_vla(t, dim);
            return Ok(());
        }
        let mut dims = alloc::vec![-1];
        dims.extend_from_slice(&t.dims);
        self.require_complete_elements(t.ty, &dims)?;
        let elem = if t.dims.is_empty() {
            t.ty
        } else {
            self.array_agg_type(t.ty, &t.dims)
        };
        let (ty, bound) = self.vla_bound_type(elem, dim);
        t.ty = ty;
        t.dims.clear();
        t.own_bounds = 0;
        t.vla_value = true;
        t.vla = Some(bound);
        if let Some(f) = t.fn_ty.as_mut() {
            f.ptr_depth += 1;
        }
        Ok(())
    }

    /// An array of `dim` of the variable-length array type `t` holds: another
    /// one, whose size store runs after the element's, which it reads.
    fn derive_array_of_vla(&mut self, t: &mut DerivedType, dim: super::super::ast::ExprId) {
        let (ty, bound) = self.vla_bound_type(t.ty, dim);
        let inner = t.vla.take().expect("a variable-length array type's bound");
        let (pos, size_t) = (self.ast_src_pos(), self.size_t_ty());
        let both = super::super::ast::Expr::Comma {
            lhs: inner.store,
            rhs: bound.store,
            ty: size_t,
        };
        let store = self.ast.push_expr(both, pos);
        t.ty = ty;
        t.vla = Some(VmBound {
            slot: bound.slot,
            store,
        });
        if let Some(f) = t.fn_ty.as_mut() {
            f.ptr_depth += 1;
        }
    }

    /// The variable-length array type of `dim` elements of `elem`, and the
    /// store of its byte count into the frame slot the type reads, which
    /// runs where the declaration or type name is evaluated (C99 6.7.5.2p4).
    /// An element of variable-length array type contributes the byte count
    /// its own slot holds.
    pub(super) fn vla_bound_type(
        &mut self,
        elem: i64,
        dim: super::super::ast::ExprId,
    ) -> (i64, VmBound) {
        let scale = self.element_bytes(elem);
        let slot = self.reserve_slots(1);
        let size_t = self.size_t_ty();
        let pos = self.ast_src_pos();
        use super::super::ast::Expr;
        let count = self.ast.push_expr(
            Expr::Cast {
                child: dim,
                to_ty: size_t,
            },
            pos,
        );
        let size = self.ast.push_expr(
            Expr::Binary {
                op: crate::badc_codegen::ir::BinOp::Mul,
                lhs: count,
                rhs: scale,
                ty: size_t,
            },
            pos,
        );
        let store = self.ast.push_expr(
            Expr::CompoundLiteral {
                slot_off: slot,
                ty: size_t,
                array_size: 0,
                init: super::super::ast::LocalInit::Scalar(size),
            },
            pos,
        );
        self.vla_type_sizes.insert(slot, size);
        (self.vla_array_type(elem, slot), VmBound { slot, store })
    }

    /// The byte count of one `elem`, as a `size_t` expression: the frame slot
    /// of a variable-length array type, else the constant size.
    pub(super) fn element_bytes(&mut self, elem: i64) -> super::super::ast::ExprId {
        use super::super::ast::Expr;
        let pos = self.ast_src_pos();
        match self.vla_value_slot(elem) {
            Some(size_slot) => self.ast.push_expr(Expr::VlaSizeof { size_slot }, pos),
            None => {
                let val = self.size_of_type(elem) as i64;
                let ty = self.size_t_ty();
                self.ast.push_expr(Expr::IntLit { val, ty }, pos)
            }
        }
    }

    /// A function returning the type `t` holds, on convention `conv`, which
    /// is spelled as that type one pointer level up; the function type `t`
    /// leads to becomes the returned pointer's (C99 6.7.5.3p1: no array or
    /// function result).
    fn derive_function(
        &mut self,
        t: &mut DerivedType,
        params: Option<super::function::ParsedParams>,
        conv: Option<crate::badc_codegen::target::CallConv>,
    ) -> Result<(), C5Error> {
        if t.is_function || !t.dims.is_empty() || t.vla_value {
            return Err(self.compile_err(
                Code::INVALID_DECLARATION,
                "function returning an array or a function",
            ));
        }
        let ret = t
            .fn_ty
            .take()
            .map(|f| (alloc::boxed::Box::new(f.f), f.ptr_depth as i64));
        let f = FnType {
            params: params.map(|p| p.fn_params()).unwrap_or_default(),
            conv: conv.unwrap_or_default(),
            conv_named: conv.is_some(),
            ret,
            block: false,
        };
        t.fn_ty = Some(FnTypeName { ptr_depth: 0, f });
        t.ty = self.ptr_level(t.ty);
        t.is_function = true;
        t.fn_ptr_indirection = Some(1);
        Ok(())
    }

    /// The parameter list of an abstract function declarator, entered
    /// after its `(`. C99 6.2.1p4: parameter names in a type name have no
    /// scope, so their types are recorded without binding the names.
    fn parse_type_name_params(&mut self) -> Result<super::function::ParsedParams, C5Error> {
        let saved = self.pending.parsing_fn_ptr_proto;
        self.pending.parsing_fn_ptr_proto = true;
        let pp = self.parse_function_params();
        self.pending.parsing_fn_ptr_proto = saved;
        pp
    }

    /// Advance the lexer past one generic association's expression to
    /// the terminating top-level `,` or `)`, tracking bracket depth so
    /// commas and parens inside the expression do not end the scan, and
    /// return the declared names it mentions, member names aside.
    fn skip_generic_assoc_expr(&mut self) -> Result<Vec<usize>, C5Error> {
        let mut depth = 0i32;
        let mut conditionals = 0i32;
        let (mut names, mut member) = (Vec::new(), false);
        loop {
            let tk = self.lex.tk;
            if depth == 0 && (tk == ',' || tk == ')') {
                return Ok(names);
            }
            if tk == 0 {
                return Err(self.generic_association_error());
            }
            if tk == Token::Id && !member && self.symbols[self.lex.curr_id_idx].class != 0 {
                names.push(self.lex.curr_id_idx);
            }
            member = tk == Token::Dot || tk == Token::Arrow;
            // No expression holds a type name, `default` or an unpaired `:`
            // outside brackets; one here starts the next association.
            if depth == 0 {
                if tk == Token::Cond {
                    conditionals += 1;
                } else if tk == ':' && conditionals > 0 {
                    conditionals -= 1;
                } else if tk == ':' || tk == Token::Default || self.lex_is_type_start() {
                    return Err(self.generic_association_error());
                }
            }
            // The lexer emits `Token::Brak` for a subscript `[` (not the
            // raw `[` byte), so an arm containing `&x[i]` must count it or
            // the bracket depth unbalances and the scan stops at the wrong
            // `)` / `,`.
            if tk == '(' || tk == '[' || tk == Token::Brak || tk == '{' {
                depth += 1;
            } else if tk == ')' || tk == ']' || tk == '}' {
                depth -= 1;
            }
            self.next()?;
        }
    }
}

/// C11 6.5.1.1p2 type match for a generic association: compare the flat
/// type tags without the conservative [`VOLATILE_BIT`](crate::badc_codegen::types::VOLATILE_BIT). `unsigned`-ness,
/// each level's `const` and `volatile` and the pointer level / aggregate
/// identity stay significant, so `unsigned int`, `const T *`,
/// `T *volatile *` and `T **` select distinct associations; an
/// enumerated type matches itself and its integer type.
fn generic_type_match(ctrl: i64, assoc: i64) -> bool {
    use crate::badc_codegen::types::{enum_compatible, without_volatile_bit};
    enum_compatible(without_volatile_bit(ctrl), without_volatile_bit(assoc))
}

/// A binary operator of C99 6.5.5-6.5.14 as the precedence-climbing loop
/// applies it: its token and spelling, the level its right operand is
/// parsed at, and the opcodes its kind distinguishes.
struct BinaryOp {
    tok: Token,
    name: &'static str,
    rhs_lev: Token,
    kind: BinaryKind,
}

#[derive(Copy, Clone, PartialEq)]
enum BinaryKind {
    ShortCircuit(super::super::ast::ShortCircuitOp),
    Bitwise(crate::badc_codegen::ir::BinOp),
    Equality {
        int: crate::badc_codegen::ir::BinOp,
        fp: crate::badc_codegen::ir::BinOp,
    },
    Relational {
        signed: crate::badc_codegen::ir::BinOp,
        unsigned: crate::badc_codegen::ir::BinOp,
        fp: crate::badc_codegen::ir::BinOp,
    },
    Shift {
        signed: crate::badc_codegen::ir::BinOp,
        unsigned: crate::badc_codegen::ir::BinOp,
    },
    Additive {
        int: crate::badc_codegen::ir::BinOp,
        fp: crate::badc_codegen::ir::BinOp,
    },
    /// `unsigned` is `None` for multiplication, whose low bits do not
    /// depend on signedness; `fp` is `None` for `%`, which has no
    /// floating form.
    Multiplicative {
        signed: crate::badc_codegen::ir::BinOp,
        unsigned: Option<crate::badc_codegen::ir::BinOp>,
        fp: Option<crate::badc_codegen::ir::BinOp>,
    },
}

impl BinaryKind {
    /// The opcode the vector extension lowers element-wise; the
    /// walker picks the signed, unsigned or floating flavor from the
    /// element type. `None` for an operator the extension does not take.
    fn vector_op(self) -> Option<crate::badc_codegen::ir::BinOp> {
        match self {
            BinaryKind::Bitwise(op) => Some(op),
            BinaryKind::Shift { signed, .. }
            | BinaryKind::Additive { int: signed, .. }
            | BinaryKind::Multiplicative { signed, .. } => Some(signed),
            BinaryKind::ShortCircuit(_)
            | BinaryKind::Equality { .. }
            | BinaryKind::Relational { .. } => None,
        }
    }
}

impl BinaryOp {
    const fn new(tok: Token, name: &'static str, rhs_lev: Token, kind: BinaryKind) -> Self {
        BinaryOp {
            tok,
            name,
            rhs_lev,
            kind,
        }
    }
}

static BINARY_OPS: [BinaryOp; 18] = {
    use super::super::ast::ShortCircuitOp as S;
    use crate::badc_codegen::ir::BinOp as B;
    use BinaryKind as K;
    use BinaryOp as Op;
    [
        Op::new(Token::Lor, "||", Token::Lan, K::ShortCircuit(S::Lor)),
        Op::new(Token::Lan, "&&", Token::OrOp, K::ShortCircuit(S::Lan)),
        Op::new(Token::OrOp, "|", Token::XorOp, K::Bitwise(B::Or)),
        Op::new(Token::XorOp, "^", Token::AndOp, K::Bitwise(B::Xor)),
        Op::new(Token::AndOp, "&", Token::EqOp, K::Bitwise(B::And)),
        Op::new(
            Token::EqOp,
            "==",
            Token::LtOp,
            K::Equality {
                int: B::Eq,
                fp: B::Feq,
            },
        ),
        Op::new(
            Token::NeOp,
            "!=",
            Token::LtOp,
            K::Equality {
                int: B::Ne,
                fp: B::Fne,
            },
        ),
        Op::new(
            Token::LtOp,
            "<",
            Token::ShlOp,
            K::Relational {
                signed: B::Lt,
                unsigned: B::Ult,
                fp: B::Flt,
            },
        ),
        Op::new(
            Token::GtOp,
            ">",
            Token::ShlOp,
            K::Relational {
                signed: B::Gt,
                unsigned: B::Ugt,
                fp: B::Fgt,
            },
        ),
        Op::new(
            Token::LeOp,
            "<=",
            Token::ShlOp,
            K::Relational {
                signed: B::Le,
                unsigned: B::Ule,
                fp: B::Fle,
            },
        ),
        Op::new(
            Token::GeOp,
            ">=",
            Token::ShlOp,
            K::Relational {
                signed: B::Ge,
                unsigned: B::Uge,
                fp: B::Fge,
            },
        ),
        Op::new(
            Token::ShlOp,
            "<<",
            Token::AddOp,
            K::Shift {
                signed: B::Shl,
                unsigned: B::Shl,
            },
        ),
        Op::new(
            Token::ShrOp,
            ">>",
            Token::AddOp,
            K::Shift {
                signed: B::Shr,
                unsigned: B::Shru,
            },
        ),
        Op::new(
            Token::AddOp,
            "+",
            Token::MulOp,
            K::Additive {
                int: B::Add,
                fp: B::Fadd,
            },
        ),
        Op::new(
            Token::SubOp,
            "-",
            Token::MulOp,
            K::Additive {
                int: B::Sub,
                fp: B::Fsub,
            },
        ),
        Op::new(
            Token::MulOp,
            "*",
            Token::Inc,
            K::Multiplicative {
                signed: B::Mul,
                unsigned: None,
                fp: Some(B::Fmul),
            },
        ),
        Op::new(
            Token::DivOp,
            "/",
            Token::Inc,
            K::Multiplicative {
                signed: B::Div,
                unsigned: Some(B::Divu),
                fp: Some(B::Fdiv),
            },
        ),
        Op::new(
            Token::ModOp,
            "%",
            Token::Inc,
            K::Multiplicative {
                signed: B::Mod,
                unsigned: Some(B::Modu),
                fp: None,
            },
        ),
    ]
};

fn binary_op(tk: i64) -> Option<&'static BinaryOp> {
    BINARY_OPS.iter().find(|op| op.tok as i64 == tk)
}

fn is_vector_binop_token(tk: i64) -> bool {
    binary_op(tk).is_some_and(|op| op.kind.vector_op().is_some())
}

fn vector_binop_name(tk: i64) -> &'static str {
    binary_op(tk).map_or("", |op| op.name)
}

fn vector_binop_op(tk: i64) -> crate::badc_codegen::ir::BinOp {
    binary_op(tk)
        .and_then(|op| op.kind.vector_op())
        .unwrap_or(crate::badc_codegen::ir::BinOp::Add)
}

/// A builtin recognized at a call on a bare identifier.
enum BuiltinCall {
    Simd(u32),
    MemTransfer(super::super::ast::MemTransferOp),
    /// `memcmp` under `-finline-stringops=memcmp`.
    MemCompare,
    ChooseExpr,
    ShuffleVector,
    ConstantP,
    HasAttribute,
    /// clang's os_log buffer builtins; `true` for the buffer size.
    OsLog(bool),
    ObjectSize,
    Overflow,
    GccAtomic,
    Value(super::value_builtin::ValueBuiltin),
    Intrinsic(i64),
    /// One of the MSVC intrinsics the PE targets lower at the call site.
    Ms,
}

/// What the intrinsic-operand parse hands the node build: the operands,
/// the type `__builtin_va_arg` yields with the function type it leads to,
/// and the frame-walk level of the frame builtins.
struct IntrinsicOperands {
    args: alloc::vec::Vec<super::super::ast::ExprId>,
    va_arg_result_ty: Option<(i64, Option<(FnType, i64)>)>,
    frame_walk_levels: i64,
    walked_return_slot: bool,
}

/// The declaration of a direct call's callee, read once before the
/// arguments are parsed: a recursive call cannot change it under the
/// per-argument checks.
struct DirectCallee {
    params: Vec<i64>,
    /// `FnParams::fn_types` of the callee's type.
    param_fns: Vec<(usize, FnType, i64)>,
    is_variadic: bool,
    name: String,
    /// The prototype is a libc binding's, which approximates the
    /// platform's, so its pointer parameters are not compared.
    is_sys_call: bool,
    /// A libc import reads each argument at the ABI register width and
    /// never re-narrows to its declared parameter type, so the caller
    /// narrows for it; a c5 callee narrows in its own prologue.
    narrows_to_params: bool,
    ret_ty: i64,
    /// The struct result goes through a hidden out-pointer the caller
    /// allocates; for a `Token::Sys` callee the walker tags the call
    /// `ret_agg` instead and the emitter gathers the platform-ABI return
    /// registers into that object.
    returns_struct: bool,
    /// The parameter count is part of the callee's type: a prototype, or an
    /// old-style definition's identifier list (C99 6.9.1p7).
    count_known: bool,
    /// A count mismatch violates C99 6.5.2.2p2: the callee has a prototype
    /// the unit declared. An old-style definition binds no constraint, and a
    /// libc binding's prototype approximates the platform's; those warn.
    count_is_constraint: bool,
    /// Arguments convert as if by assignment (C99 6.5.2.2p7).
    prototyped: bool,
    object_size_params: u32,
    /// A `__builtin_` spelling of a library function `-fno-builtin` keeps a
    /// plain call, whose first argument is marked to fold as the builtin.
    builtin_spelling: bool,
    /// [`crate::badc_codegen::symbol::Symbol::nonnull`].
    nonnull: Vec<(u32, (u32, u32, u32))>,
}

impl DirectCallee {
    /// The function type parameter `pos` leads to, and its depth.
    fn param_fn(&self, pos: usize) -> Option<(FnType, i64)> {
        let (_, f, depth) = self.param_fns.iter().find(|(p, ..)| *p == pos)?;
        Some((f.clone(), *depth))
    }
}

/// What a subscript's index parse hands back: the pointer and index
/// operands, in either order the source gave them, and the
/// function-pointer decay depth parked across the parse.
struct SubscriptIndex {
    base_ty: i64,
    base_ast: Option<super::super::ast::ExprId>,
    /// The object the bracketed operand designates, where it is the
    /// pointer (`i[a]`); `None` in the usual order.
    swapped_ref: Option<Option<super::ObjectRef>>,
    idx_ty: i64,
    idx_ast: Option<super::super::ast::ExprId>,
    fn_ptr_chain_depth: i64,
    fn_ptr_depth_is_array_elem: bool,
}

/// A C99 6.7.6 type name as its consumers read it.
pub(super) struct TypeName {
    /// The specifier-qualifier-list's type, before the declarator.
    pub base: i64,
    /// The typedef name the specifiers spell the base type with.
    pub typedef: Option<u32>,
    /// Whether an abstract declarator follows the specifiers.
    pub declarator: bool,
    /// The named type: an array type name carries its element type here
    /// and its bounds in `dims`; a pointer to an array carries the
    /// aggregate-backed pointee.
    pub ty: i64,
    /// Bounds of an array type name, outermost first, `-1` for an
    /// unspecified bound; empty for a non-array.
    pub dims: alloc::vec::Vec<i64>,
    /// Pointer levels the declarator added.
    pub ptr_levels: i64,
    /// The function type the name denotes or points to.
    pub fn_ty: Option<FnTypeName>,
    /// Function-pointer lineage of the named type, as
    /// `Symbol::fn_ptr_indirection` counts it; `None` without a function type.
    pub fn_ptr_indirection: Option<i64>,
    /// Explicit alignment a typedef base carries (GNU `aligned(N)`).
    pub type_align: i64,
    /// The variable-length array the type is or is derived from.
    pub vla: Option<VmBound>,
    /// The type is that array itself, whose size is known only when the
    /// type name is evaluated (C99 6.5.3.4p2).
    pub is_vla: bool,
}

/// The bound of an array type name: a constant (`-1` when omitted) or the
/// expression computing a variable-length array's.
pub(super) enum TypeNameBound {
    Fixed(i64),
    Runtime(super::super::ast::ExprId),
}

/// A variably modified type's variable-length array (C99 6.7.5.2): the
/// frame slot holding its byte count and the expression that stores the
/// count there, which the type name's evaluation runs.
#[derive(Clone, Copy)]
pub(super) struct VmBound {
    pub slot: i64,
    pub store: super::super::ast::ExprId,
}

/// The type a type name derives, from its base type outward.
struct DerivedType {
    /// The tag; the element's when `dims` is not empty.
    ty: i64,
    /// Bounds of the array the type is, outermost first.
    dims: alloc::vec::Vec<i64>,
    /// Of `dims`, how many `fn_ty`'s depth counts.
    own_bounds: usize,
    fn_ty: Option<FnTypeName>,
    /// The type is `fn_ty` itself, whose tag is pre-decayed.
    is_function: bool,
    fn_ptr_indirection: Option<i64>,
    ptr_levels: i64,
    /// The variable-length array the type is or is derived from.
    vla: Option<VmBound>,
    /// The type is that array itself, not derived from it.
    vla_value: bool,
}

impl TypeName {
    /// Whether the name denotes a function type, not a pointer to one.
    pub(super) fn names_function(&self) -> bool {
        self.dims.is_empty() && self.fn_ty.as_ref().is_some_and(|f| f.ptr_depth == 0)
    }
}

/// A function type named by a type name. The flat type tag carries only
/// the return type, so C99 6.7.5.3 compatibility needs the parameter list
/// and the indirection above the function alongside it.
pub(super) struct FnTypeName {
    /// Pointer and array levels applied to the function type: 0 names a
    /// function type, 1 a pointer to function.
    ptr_depth: usize,
    f: FnType,
}

impl FnTypeName {
    /// The function type and its depth, as an expression's is recorded.
    pub(super) fn at_depth(&self) -> (&FnType, i64) {
        (&self.f, self.ptr_depth as i64)
    }
}

/// C99 6.7.5.2p6 array compatibility: two array types are compatible when
/// they have the same rank and, for each dimension where both bounds are
/// specified, the bounds agree. An unspecified bound (`-1`) matches any.
/// A rank mismatch also covers array-vs-non-array, since a non-array type
/// name has rank 0. The flat type tag does not carry the element type of
/// an inner dimension, so the rank comparison stands in for it: `int[2][3]`
/// and `int[]` differ in rank and are correctly incompatible.
fn array_dims_match(a: &[i64], b: &[i64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| *x < 0 || *y < 0 || x == y)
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
fn library_mem_transfer_op(name: &str) -> Option<super::super::ast::MemTransferOp> {
    use super::super::ast::MemTransferOp;
    Some(match name {
        "memcpy" => MemTransferOp::Copy,
        "memmove" => MemTransferOp::Move,
        "memset" => MemTransferOp::Fill,
        _ => return None,
    })
}

/// The transfer kind of a memory-transfer builtin name.
fn mem_transfer_op(name: &str) -> Option<super::super::ast::MemTransferOp> {
    use super::super::ast::MemTransferOp;
    Some(match name {
        "__builtin_memcpy" => MemTransferOp::Copy,
        "__builtin_memmove" => MemTransferOp::Move,
        "__builtin_memset" => MemTransferOp::Fill,
        _ => return None,
    })
}

/// Tokens the precedence-climbing loop applies to an operand; any other token
/// ends the expression.
fn is_operator(tk: super::super::token::Tok) -> bool {
    (Token::Assign as i64..=Token::Brak as i64).contains(&tk.raw())
        || tk == Token::Arrow
        || tk == Token::Dot
}
