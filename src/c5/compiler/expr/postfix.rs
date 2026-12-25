//! Postfix updates, array subscripts, and member access.

use alloc::format;

use super::{
    C5Error, CONST_BIT, Category, Code, Compiler, Token, is_bool_ty, is_pointer_ty, is_struct_ty,
    is_struct_value_ty, is_unsigned_ty, is_vector_ty, object_segment_bits, remove_ptr_level,
    segment_of_ty, struct_id_of, struct_ptr_depth,
};

/// What a subscript's index parse hands back: the pointer and index
/// operands, in either order the source gave them, and the
/// function-pointer decay depth parked across the parse.
struct SubscriptIndex {
    base_ty: i64,
    base_ast: Option<crate::c5::ast::ExprId>,
    /// The object the bracketed operand designates, where it is the
    /// pointer (`i[a]`); `None` in the usual order.
    swapped_ref: Option<Option<crate::c5::compiler::ObjectRef>>,
    idx_ty: i64,
    idx_ast: Option<crate::c5::ast::ExprId>,
    fn_ptr_chain_depth: i64,
    fn_ptr_depth_is_array_elem: bool,
}

impl Compiler {
    /// C99 6.5.2.4: postfix `++` / `--`. The value is the operand before
    /// the update: the updated value is stored, then stepped back on the
    /// accumulator.
    pub(super) fn parse_postfix_inc_dec(&mut self) -> Result<(), C5Error> {
        let is_inc = self.lex.tk == Token::Inc;
        self.require_modifiable(self.ty, if is_inc { "increment" } else { "decrement" })?;
        if let Some((lvalue, ty)) = self.direct_inc_lvalue() {
            return self.emit_direct_inc_dec(lvalue, ty, is_inc, true);
        }
        self.require_complete_pointee(self.ty, if is_inc { "++" } else { "--" })?;
        let (lvalue, fn_ptr_step, local) = self.inc_dec_lvalue("post-increment")?;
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
                crate::c5::ast::Expr::Binary {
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
        if let Some(idx) = local {
            self.record_assignment_value(idx);
        }
        self.next()
    }

    pub(super) fn parse_subscript(
        &mut self,
        lhs_ty: i64,
        object_ref: Option<crate::c5::compiler::ObjectRef>,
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
            let ty = self.quals.format_type(lhs_ty, &self.structs);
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
            let ty = self.quals.format_type(lhs_ty, &self.structs);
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
            self.ty = self.quals.pointee_ty(lhs_ty);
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
            let elem_ty = self.quals.pointee_ty(lhs_ty);
            self.sanitize_subscript(r, (subscript, index), (idx_ty, elem_ty), stride, begin);
        }
        // `a[i]` is `*(a + i)`: it designates an element of the object
        // `a`'s value addresses, and one reached through a pointer when
        // that value was read out of an object instead.
        self.pending.object_ref = match object_ref {
            Some(r) if r.addr => Some(Self::object_ref_subscript(r, index, stride, decays)),
            _ if self.tracks_objects() => Some(crate::c5::compiler::ObjectRef {
                addr: decays,
                ..crate::c5::compiler::ObjectRef::THROUGH_POINTER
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

    pub(super) fn parse_member_access(
        &mut self,
        lhs_ty: i64,
        object_ref: Option<crate::c5::compiler::ObjectRef>,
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
            Some(crate::c5::compiler::ObjectRef::THROUGH_POINTER)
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
        let obj_ty = if is_dot {
            lhs_ty
        } else {
            self.quals.pointee_ty(lhs_ty)
        };
        // C11 6.5.2.3p5: a member of an atomic structure or union is not
        // accessed atomically, which is undefined; refused.
        if self.quals.is_atomic_object_ty(obj_ty) {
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
        let obj_const = if self.quals.is_const_object_ty(obj_ty) {
            CONST_BIT
        } else {
            0
        };
        let field_ty = self
            .quals
            .apply_qual_bits(field.ty, obj_seg_bits | obj_const);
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
        obj_ast: Option<crate::c5::ast::ExprId>,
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
        let bf_desc = crate::c5::ast::BitfieldDesc {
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
        let bf_field_ty = crate::c5::compiler::emit::bitfield_value_ty(field.bit_width, field_ty);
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
                    crate::c5::ast::Expr::Member {
                        obj,
                        field_off: bf_field_off,
                        bitfield: Some(bf_desc),
                        ty: bf_field_ty,
                        array_size: 0,
                    },
                    src,
                );
                let id = self.ast.push_expr(
                    crate::c5::ast::Expr::PostInc {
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
    pub(super) fn decay_ptr_array_value(&mut self, id: usize) {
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
    pub(in crate::c5::compiler) fn decayed_array(
        &self,
        value_ty: i64,
    ) -> Option<(i64, alloc::vec::Vec<i64>)> {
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
    pub(in crate::c5::compiler) fn decayed_elem_ty(&self, value_ty: i64, dims: &[i64]) -> i64 {
        match self.ptr_array_id_depth1(value_ty) {
            Some(id) if dims.len() >= 2 => self.structs[id].fields[0].ty,
            _ => remove_ptr_level(value_ty),
        }
    }
}
