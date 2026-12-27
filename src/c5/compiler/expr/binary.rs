//! Binary, conditional, and assignment operators.

use alloc::format;

use super::{
    BinaryKind, BinaryOp, C5Error, Category, Code, Compiler, Token, Ty, binary_op, fp_result_ty,
    integer_promote, is_floating_scalar, is_pointer_ty, is_struct_ty, is_struct_value_ty,
    is_unsigned_ty, is_vector_ty, is_void_ptr_ty, is_void_ty, struct_id_of, struct_ptr_depth,
    void_ty,
};

impl Compiler {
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
    pub(super) fn direct_inc_lvalue(&self) -> Option<(crate::c5::ast::ExprId, i64)> {
        let lv = self.object_lvalue()?;
        if let crate::c5::ast::Expr::Member {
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

    /// C17 6.3.2.1p1: `*fp` designates a function, not an object, though its
    /// node is the pointer's.
    pub(super) fn reject_function_designator(&self, what: &str) -> Result<(), C5Error> {
        let designator = self
            .ast_acc
            .and_then(|id| self.expr_fn(id))
            .is_some_and(|(_, d)| d == 0);
        if designator {
            return Err(self.compile_err(Code::INVALID_OPERANDS, format!("bad lvalue in {what}")));
        }
        Ok(())
    }

    pub(super) fn parse_assignment(&mut self, lhs_ty: i64) -> Result<(), C5Error> {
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
                crate::c5::ast::Expr::Member {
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
                && let Some(m) = self.type_warning_with_flags(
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
                self.record_assignment_value(idx);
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
                let e = crate::c5::ast::Expr::Assign {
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
                        crate::c5::ast::Expr::Cast {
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
            let lhs_s = self.quals.format_type(lhs_ty, &self.structs);
            let rhs_s = self.quals.format_type(self.ty, &self.structs);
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
                crate::c5::ast::Expr::Assign {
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

    pub(super) fn parse_compound_assignment(&mut self, lhs_ty: i64) -> Result<(), C5Error> {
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
                crate::c5::ast::Expr::Member {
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
        compound_lhs_ast: Option<crate::c5::ast::ExprId>,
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
            crate::c5::ast::Expr::Binary {
                op: bop,
                lhs: lhs_node,
                rhs: rhs_node,
                ty: vec_ty,
            },
            pos,
        );
        let asg = self.ast.push_expr(
            crate::c5::ast::Expr::Assign {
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
        compound_lhs_ast: Option<crate::c5::ast::ExprId>,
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
            self.narrow_int128_shift_count(lhs_ty, bop == B::Shl);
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
        compound_lhs_ast: Option<crate::c5::ast::ExprId>,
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
        if let Some(idx) = assigned_local {
            self.record_assignment_value(idx);
        }
        Ok(())
    }

    pub(super) fn parse_conditional(&mut self) -> Result<(), C5Error> {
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
        // ACLE sizeless values can be selected, but the arms must agree
        // even on the lane type. A void arm keeps the GNU void result.
        let then_sve = self.sve_type_of(then_ty);
        if then_sve != self.sve_type_of(else_ty) && !is_void_ty(then_ty) && !is_void_ty(else_ty) {
            let l = self.quals.format_type(then_ty, &self.structs);
            let r = self.quals.format_type(else_ty, &self.structs);
            return Err(self.compile_err(
                Code::INCOMPATIBLE_TYPES,
                format!("types differ in the conditional expression ({l} and {r})"),
            ));
        }
        let result_ty = self.conditional_result_ty(then_ty, else_ty, then_ast, else_ast);
        // The GNU form's first arm is the promoted condition.
        let arm_enum = |a: Option<crate::c5::ast::ExprId>| a.and_then(|a| self.expr_enum(a));
        let result_enum = crate::c5::compiler::enum_conversion::common_enum(
            arm_enum(then_ast),
            arm_enum(else_ast),
        )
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
        if then_sve.is_none() && then_ty != result_ty && then_ast.is_some() {
            let pos = self.ast_src_pos();
            then_ast = Some(self.ast.push_expr(
                crate::c5::ast::Expr::Cast {
                    child: then_ast.unwrap(),
                    to_ty: result_ty,
                },
                pos,
            ));
        }
        if else_ty != result_ty && else_ast.is_some() {
            let pos = self.ast_src_pos();
            else_ast = Some(self.ast.push_expr(
                crate::c5::ast::Expr::Cast {
                    child: else_ast.unwrap(),
                    to_ty: result_ty,
                },
                pos,
            ));
        }
        if let (Some(cond), Some(then_e), Some(else_e)) = (cond_ast, then_ast, else_ast) {
            let pos = self.ast_src_pos();
            let id = self.ast.push_expr(
                crate::c5::ast::Expr::Ternary {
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
        then_ast: Option<crate::c5::ast::ExprId>,
        else_ast: Option<crate::c5::ast::ExprId>,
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
                result_ty = self
                    .quals
                    .with_pointee_quals(self.quals.strip_object_const(result_ty), then_ty);
                result_ty = self.quals.with_pointee_quals(result_ty, else_ty);
            }
        }
        result_ty
    }

    pub(super) fn parse_binary(
        &mut self,
        lhs_ty: i64,
        op: &BinaryOp,
        object_ref: Option<crate::c5::compiler::ObjectRef>,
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
        sc: crate::c5::ast::ShortCircuitOp,
    ) -> Result<(), C5Error> {
        let lhs_ast = self.ast_acc;
        // C99 6.5.13p4 / 6.5.14p4: a constant left side decides whether the
        // right one is evaluated.
        let skipped = match (lhs_ast.and_then(|l| self.expr_const_int(l)), sc) {
            (Some(0), crate::c5::ast::ShortCircuitOp::Lan) => true,
            (Some(v), crate::c5::ast::ShortCircuitOp::Lor) => v != 0,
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

    fn is_nonnegative_literal(&self, id: crate::c5::ast::ExprId) -> bool {
        matches!(self.ast.expr(id), crate::c5::ast::Expr::IntLit { val, .. } if *val >= 0)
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
        self.narrow_int128_shift_count(lhs_ty, op.tok == Token::ShlOp);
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
        object_ref: Option<crate::c5::compiler::ObjectRef>,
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
                self.quals.format_type(lhs_ty, &self.structs),
                self.quals.format_type(self.ty, &self.structs),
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
    pub(super) fn sanitize_pointer_binary(&mut self, at: (u32, u32)) {
        use crate::badc_codegen::ir::BinOp;
        let Some(id) = self.ast_acc else {
            return;
        };
        if let crate::c5::ast::Expr::Binary {
            op: BinOp::Add | BinOp::Sub,
            lhs,
            rhs,
            ..
        } = *self.ast.expr(id)
        {
            let lhs_ty = crate::c5::ast::expr_ty(self.ast.expr(lhs));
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
        object_ref: Option<crate::c5::compiler::ObjectRef>,
    ) -> Option<crate::c5::compiler::ObjectRef> {
        let base = object_ref.filter(|r| r.addr)?;
        if !is_pointer_ty(lhs_ty) || is_pointer_ty(self.ty) {
            return None;
        }
        let crate::c5::ast::Expr::IntLit { val, .. } = *self.ast.expr(self.ast_acc?) else {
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
        Some(crate::c5::compiler::ObjectRef {
            array: None,
            ..base.advanced(bytes)
        })
    }

    /// C99 6.5.7p3 promotes each operand of a shift on its own. An
    /// `__int128` count of a narrower left operand converts to `long long`,
    /// which holds every count the shift is defined for.
    /// A checked shift must retain even the invalid counts for reporting.
    fn narrow_int128_shift_count(&mut self, lhs_ty: i64, left: bool) {
        if self.is_int128_ty(self.ty)
            && !self.is_int128_ty(lhs_ty)
            && self.shift_checks(left, integer_promote(lhs_ty)) == 0
        {
            self.ast_apply_assign_conv(Ty::LongLong as i64);
            self.ty = Ty::LongLong as i64;
        }
    }

    /// C99 6.5.6p8 adds an integer of any type to a pointer. An `__int128`
    /// offset converts to `ptrdiff_t`, which holds every displacement the
    /// result is defined for, so the scaling and the add stay scalar.
    pub(super) fn int128_offset_to_ptrdiff(
        &mut self,
        offset: Option<crate::c5::ast::ExprId>,
    ) -> (Option<crate::c5::ast::ExprId>, i64) {
        let to_ty = self.ptrdiff_t_ty();
        let pos = self.ast_src_pos();
        let offset = offset.map(|child| {
            self.ast
                .push_expr(crate::c5::ast::Expr::Cast { child, to_ty }, pos)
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
                self.ty = self.quals.strip_object_const(rhs_ty);
                self.ast_acc = None;
                if let (Some(lhs), Some(rhs)) = (lhs_ast, rhs_ast) {
                    let pos = self.ast_src_pos();
                    let size = self.ast_emit_vla_sizeof(slot);
                    let scaled = self.ast.push_expr(
                        crate::c5::ast::Expr::Binary {
                            op: crate::badc_codegen::ir::BinOp::Mul,
                            lhs,
                            rhs: size,
                            ty: lhs_ty,
                        },
                        pos,
                    );
                    let added = self.ast.push_expr(
                        crate::c5::ast::Expr::Binary {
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
                self.ty = self.quals.strip_object_const(rhs_ty);
                if let (Some(lhs), Some(rhs)) = (lhs_ast, rhs_ast) {
                    let pos = self.ast_src_pos();
                    let scale_lit = self.ast.push_expr(
                        crate::c5::ast::Expr::IntLit {
                            val: scale,
                            ty: crate::badc_codegen::types::Ty::Int as i64,
                        },
                        pos,
                    );
                    let scaled = self.ast.push_expr(
                        crate::c5::ast::Expr::Binary {
                            op: crate::badc_codegen::ir::BinOp::Mul,
                            lhs,
                            rhs: scale_lit,
                            ty: lhs_ty,
                        },
                        pos,
                    );
                    let added = self.ast.push_expr(
                        crate::c5::ast::Expr::Binary {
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
                self.ty = self.quals.strip_object_const(rhs_ty);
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
                self.ty = self.quals.strip_object_const(lhs_ty);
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
            self.ty = self.quals.strip_object_const(lhs_ty);
            self.ast_binop(crate::badc_codegen::ir::BinOp::Sub);
        } else if !fn_ptr_arith && self.is_ptr_scaling_nontrivial(lhs_ty) {
            let scale = self.pointee_size(lhs_ty);
            self.emit_binop_with_imm(crate::badc_codegen::ir::BinOp::Mul, scale);
            // C99 6.5.6p8: the result has the pointer type, set before the node
            // is built.
            self.ty = self.quals.strip_object_const(lhs_ty);
            self.ast_binop(crate::badc_codegen::ir::BinOp::Sub);
        } else {
            let rhs_ty = self.ty;
            // The result type is set before the node is built, so the node
            // carries the C99 6.3.1.8 common type.
            if is_pointer_ty(lhs_ty) {
                self.ty = self.quals.strip_object_const(lhs_ty);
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
                crate::c5::ast::Expr::Binary {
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
