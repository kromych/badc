//! Direct and indirect calls, prototypes, and argument conversions.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::{
    BuiltinCall, C5Error, Code, Compiler, FnType, LoadKind, Loc, Site, Token, Ty, is_float_ty,
    is_floating_scalar, is_pointer_ty, is_struct_ty, is_struct_value_ty,
};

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

impl Compiler {
    /// A call on a bare identifier, the `(` consumed: a builtin lowered
    /// at the call site, or a call to the declared function.
    pub(super) fn parse_call(
        &mut self,
        id_idx: usize,
        undeclared: Option<Loc>,
    ) -> Result<(), C5Error> {
        // An alias of a library function its header binds to an intrinsic
        // lowers to the intrinsic, whatever the unit declares.
        if self.symbols[id_idx].class == 0
            && let Some(kind) = crate::c5::preprocessor::builtins::library_alias_intrinsic(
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
                let compare = crate::c5::ast::StringOp::Compare;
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
                self.parse_direct_call(id_idx, spelled, undeclared)
            }
        }
    }

    /// C90 6.3.2.2: a call to an undeclared identifier declares it as if
    /// `extern int identifier();` preceded it. A library function the
    /// auto-include retry can declare keeps the error that starts it.
    fn declare_implicitly(&mut self, idx: usize) -> Result<(), C5Error> {
        use crate::c5::compiler::redeclaration::{DeclaredType, LinkClaim, Params, Spelled};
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
                crate::c5::preprocessor::builtins::library_alias(&self.symbols[id_idx].name);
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

    fn parse_direct_call(
        &mut self,
        id_idx: usize,
        spelled: String,
        undeclared: Option<Loc>,
    ) -> Result<(), C5Error> {
        let callee_at = self.lex.position_at(self.operand_start);
        let builtin_spelling = crate::c5::preprocessor::builtins::library_alias(&spelled)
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
        let mut ast_arg_ids: Vec<Option<crate::c5::ast::ExprId>> = Vec::new();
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
            return Err(Self::error_at_loc(
                Code::UNDECLARED_IDENTIFIER,
                undeclared.unwrap_or_else(|| self.loc_of(&self.lex.file, self.site())),
                &format!("unknown function `{name}`{suggestion}"),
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
    ) -> Result<(i64, Option<crate::c5::ast::ExprId>), C5Error> {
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
        let t = self.quals.format_type(self.ty, &self.structs);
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
        let tu_member = self.transparent_union_member(want, self.ty, zero);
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
            && let Some(m) = self
                .type_warning_with_flags(want, self.ty, zero, untyped, self.lax_vectors)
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
                let init = crate::c5::ast::LocalInit::Runtime {
                    zero_init: None,
                    elements: alloc::vec![crate::c5::ast::RuntimeInitElement {
                        offset: 0,
                        value: crate::c5::ast::RuntimeInitValue::Expr(value,),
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
        ast_arg_ids: Vec<Option<crate::c5::ast::ExprId>>,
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
                self.quals.pointee_ty(vt)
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

    pub(super) fn parse_indirect_call(&mut self) -> Result<(), C5Error> {
        let callee_ast = self.ast_acc;
        let callee_at = self.lex.position_at(self.operand_start);
        let callee_text = String::from(self.lex.text_from(self.operand_start));
        let ast_vstack_snapshot = self.ast_vstack.len();
        let mut indirect_arg_ids: alloc::vec::Vec<Option<crate::c5::ast::ExprId>> =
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
            self.quals.pointee_ty(callee_fp_ty)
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
        callee_ast: Option<crate::c5::ast::ExprId>,
        indirect_arg_ids: alloc::vec::Vec<Option<crate::c5::ast::ExprId>>,
        callee_fn: Option<FnType>,
        callee_at: (u32, u32),
    ) {
        let return_ty = self.ty;
        if let Some(callee_id) = callee_ast {
            let pos = self.ast_src_pos();
            let mut resolved: alloc::vec::Vec<crate::c5::ast::ExprId> =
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
                    crate::c5::ast::Expr::Call {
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
}
