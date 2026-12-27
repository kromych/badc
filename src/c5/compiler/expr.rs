//! Expression parser: C99 6.5 as a primary / unary layer and a
//! precedence-climbing layer over the postfix and binary operators.
//! `expr(lev)` parses an expression whose operators bind at least as
//! tightly as `lev`; the operand's type is left in `self.ty` and its
//! node in `self.ast_acc`.

mod binary;
mod builtins;
mod calls;
mod postfix;
mod type_names;

use alloc::format;
use alloc::string::String;

use super::super::token::Token;
use super::CODE_BASE;
use super::Compiler;
use super::declarator::Derivation;
use super::diag::{Category, Operand};
use crate::badc_codegen::diag::Site;
use crate::badc_codegen::diag::{Code, Loc};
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
    CONST_BIT, add_ptr_level, fp_result_ty, integer_promote, is_bool_ty, is_float_ty,
    is_floating_scalar, is_pointer_ty, is_struct_ty, is_struct_value_ty, is_unsigned_ty,
    is_vector_ty, is_void_ptr_ty, is_void_ty, long_double_ty, narrow_const_int,
    object_segment_bits, remove_ptr_level, segment_of_ty, struct_id_of, struct_ptr_depth,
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

    /// A value-producing operator (function call, conditional, ...) yields a
    /// fresh rvalue whose type is its own, never an array-decayed operand.
    /// Drop the pending array-decay hints an array / string operand left set
    /// so `sizeof` / `typeof` of the result read the result type, not the
    /// operand's array shape (C99 6.3.2.1p3). Mirrors the cast and binary-
    /// operator sites.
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
        // Preserve the name before advancing through a possible call.
        // A normal binding needs no saved diagnostic location.
        let undeclared =
            (self.symbols[id_idx].class == 0).then(|| self.loc_of(&self.lex.file, self.site()));
        self.lvalue_at = self.lex.position();
        // Lookahead can cross a #line. Preserve the identifier's site for
        // diagnostics without adding files or moving debug locations.
        let read = (self.symbols[id_idx].class == Token::Loc as i64
            && self.uninitialized_enabled())
        .then(|| {
            let file = self.last_source_file;
            let other = (self.source_files.get(file) != Some(&self.lex.file))
                .then(|| self.lex.file.clone());
            (self.site(), file, other)
        });
        self.next()?;
        if self.lex.tk == '(' {
            self.next()?;
            let called = self.parse_call(id_idx, undeclared);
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
            self.parse_variable(id_idx, undeclared)?;
            if let Some((site, file, other)) = read
                && let Some(id) = self.ast_acc
            {
                let pos = self.ast.expr_src[id as usize];
                if site.line != pos.line as usize
                    || site.offset != Some(pos.offset)
                    || file != pos.file as usize
                    || other.is_some()
                {
                    let name = other.unwrap_or_else(|| self.source_files[file].clone());
                    self.pending.local_read_sites.insert(id, (name, site));
                }
            }
            Ok(())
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

    fn parse_variable(&mut self, id_idx: usize, undeclared: Option<Loc>) -> Result<(), C5Error> {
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
            return Err(Self::error_at_loc(
                Code::UNDECLARED_IDENTIFIER,
                undeclared.unwrap_or_else(|| self.loc_of(&self.lex.file, self.site())),
                &format!("undefined variable {}", self.symbols[id_idx].name),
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
            element_typedef: self.symbols[id_idx].binding.decl_spelling.typedef,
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
        let t = self.quals.strip_object_const(type_name.ty);
        let at = self.site();
        self.expr_or_void(Token::Inc as i64)?;
        let from_ty = self.ty;
        if !is_void_ty(t) {
            self.reject_void_value(self.ty)?;
            self.reject_incomplete_value(self.ty)?;
            self.check_cast(t, self.ty)?;
            self.check_pointer_cast_size(t, self.ty, at);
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
                self.ty = self.quals.pointee_ty(self.ty);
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
        let unqualified = |t| self.quals.unqualified_object_ty(t);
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
        let bare =
            |ty: i64| crate::badc_codegen::types::sign_blind(self.quals.unqualified_object_ty(ty));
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
        let from = self.quals.format_type(from, &self.structs);
        let to = self.quals.format_type(to, &self.structs);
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
        let (lvalue, fn_ptr_step, local) = self.inc_dec_lvalue("pre-increment")?;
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
        if let Some(idx) = local {
            self.record_assignment_value(idx);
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
    /// old value feeds the update. The caller records whether the
    /// expression's result is used once it has built the final node.
    fn inc_dec_lvalue(
        &mut self,
        what: &str,
    ) -> Result<(Option<super::super::ast::ExprId>, bool, Option<usize>), C5Error> {
        self.reject_function_designator(what)?;
        let lvalue = self.ast_acc;
        let fn_ptr_step = self.value_is_function_pointer();
        self.rewrite_trailing_load_as_psh().ok_or_else(|| {
            self.compile_err(Code::INVALID_OPERANDS, format!("bad lvalue in {what}"))
        })?;
        let at = self.site();
        let local = self.take_last_loaded_local();
        if let Some(idx) = local {
            self.symbols[idx].binding.was_written = true;
            self.record_local_read(idx);
            self.record_local_store(idx, at);
        }
        self.mark_emit_other();
        self.ast_psh();
        Ok((lvalue, fn_ptr_step, local))
    }

    /// A read-modify-write consumes the preceding store, but only a use of
    /// the result counts for unused-binding warnings. `discard_value` undoes
    /// this tentative use. Capture prior reads after evaluating the RHS.
    fn record_assignment_value(&mut self, idx: usize) {
        let prior = core::mem::replace(&mut self.symbols[idx].binding.was_read, true);
        self.pending.value_assignment = self.ast_acc.map(|id| (id, idx, prior));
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
            self.operator_at = self.lex.position();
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
        if self.is_int128_ty(ty) {
            self.check_inc(id, by, ty);
        }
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

/// Tokens the precedence-climbing loop applies to an operand; any other token
/// ends the expression.
fn is_operator(tk: super::super::token::Tok) -> bool {
    (Token::Assign as i64..=Token::Brak as i64).contains(&tk.raw())
        || tk == Token::Arrow
        || tk == Token::Dot
}
