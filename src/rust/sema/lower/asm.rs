//! Inline assembly.

use super::super::PendingGlobalAsm;
use super::super::asm::Asm;
use super::super::registers;
use super::super::typeck::body::{BodyDecl, Value};
use super::super::typeck::defs::{Scope, Sig};
use super::super::typeck::ty::TyKind;
use super::super::value::ConstVal;
use super::*;

/// The values and places of an operand, before the code runs.
type Parts = (Option<HirExpr>, Option<HirExpr>);

impl Lowerer<'_> {
    pub(super) fn inline_asm(&mut self, a: &InlineAsmExpr, span: Span) -> Res<HirExpr> {
        let mut stmts = Vec::new();
        let asm = self.asm_operands(&a.operands, &mut stmts)?;
        let asm = asm.inline(&a.template, &a.clobber_abis, &a.options, span)?;
        let reaches_end = asm.labels.iter().any(|b| b.ty != TY_NEVER);
        let ty = match asm.noreturn && !reaches_end {
            true => TY_NEVER,
            false => TY_UNIT,
        };
        let asm = hir(HirExprKind::InlineAsm(Box::new(asm)), ty, span);
        Ok(match stmts.is_empty() {
            true => asm,
            false => block(stmts, asm),
        })
    }

    pub(super) fn naked_asm(&mut self, a: &NakedAsmExpr) -> Res<HirNakedAsm> {
        let asm = self.asm_operands(&a.operands, &mut Vec::new())?;
        asm.naked(&a.template, &a.options, a.span)
    }

    /// The operands. `stmts` computes those that must be evaluated before the code runs and in
    /// the order of the source.
    fn asm_operands(&mut self, operands: &[AsmOperandSpec], stmts: &mut Vec<HirStmt>) -> Res<Asm> {
        let mut parts: Vec<Parts> = Vec::with_capacity(operands.len());
        for o in operands {
            parts.push(match &o.kind {
                AsmOperandKind::In { expr, .. } => (Some(self.asm_input(expr)?), None),
                AsmOperandKind::Out { expr, .. } => {
                    let place = expr.as_ref().map(|e| self.hir_place(e, true));
                    (None, place.transpose()?)
                }
                AsmOperandKind::InOut {
                    in_expr,
                    output: AsmOutput::Same,
                    ..
                } => (None, Some(self.hir_place(in_expr, true)?)),
                AsmOperandKind::InOut {
                    in_expr,
                    output: AsmOutput::Discarded,
                    ..
                } => (Some(self.asm_input(in_expr)?), None),
                AsmOperandKind::InOut {
                    in_expr,
                    output: AsmOutput::Place(e),
                    ..
                } => (
                    Some(self.asm_input(in_expr)?),
                    Some(self.hir_place(e, true)?),
                ),
                AsmOperandKind::Const(_) | AsmOperandKind::Sym(_) | AsmOperandKind::Label(_) => {
                    (None, None)
                }
            });
        }
        let mut used = parts
            .iter()
            .flat_map(|(value, place)| value.iter().chain(place));
        if used.any(HirExpr::may_write) {
            for (o, (value, place)) in operands.iter().zip(&mut parts) {
                let is_read = matches!(
                    &o.kind,
                    AsmOperandKind::InOut {
                        output: AsmOutput::Same,
                        ..
                    }
                );
                if is_read {
                    *place = place.take().map(|p| self.once(p, stmts));
                    value.clone_from(place);
                }
                if let Some(v) = value.take() {
                    let id = self.temp("asm_in", v.ty, v.span);
                    *value = Some(local(id, v.ty, v.span));
                    stmts.push(let_local(id, v));
                }
                if !is_read {
                    *place = place.take().map(|p| self.once(p, stmts));
                }
            }
        }
        let target = self.sema.config.target;
        let mut registers = Vec::with_capacity(operands.len());
        for o in operands {
            let register = o.kind.reg().map(|reg| registers::find(target, reg));
            let register = register.transpose();
            registers.push(register.or_else(|message| self.err(o.span, message))?);
        }
        let mut asm = Asm::new(target, registers.iter().flatten().copied());
        for ((o, (value, place)), register) in operands.iter().zip(parts).zip(registers) {
            for e in value.iter().chain(&place) {
                self.check_asm_type(e.ty, o.span)?;
            }
            let held = value.as_ref().or(place.as_ref());
            let bytes = held.map(|e| self.sema.types.size_of(e.ty));
            let reg = register.map(|register| asm.place(register, bytes, o.span));
            let reg = reg.transpose()?.flatten();
            match (&o.kind, value, reg) {
                (AsmOperandKind::In { .. }, Some(value), Some(reg)) => {
                    asm.input(reg, value);
                }
                (AsmOperandKind::Out { .. }, None, None) => asm.clobber(),
                (AsmOperandKind::Out { late, .. }, _, Some(reg)) => {
                    asm.output(reg, *late, place);
                }
                (AsmOperandKind::InOut { late, .. }, value, Some(reg)) => {
                    let Some(value) = value.or_else(|| place.clone()) else {
                        return self.err(o.span, "the operand has no value");
                    };
                    asm.in_out(reg, *late, value, place);
                }
                (AsmOperandKind::Const(e), ..) => {
                    let value = self.expr(e)?;
                    let ConstVal::Int(v) = self.sema.interpret(&[], &value, value.span)? else {
                        return self.err(o.span, "a `const` operand must be an integer constant");
                    };
                    asm.constant(v);
                }
                (AsmOperandKind::Sym(e), ..) => self.asm_symbol(e, &mut asm)?,
                (AsmOperandKind::Label(b), ..) => {
                    let block = self.block(b, TY_UNIT)?;
                    asm.label(block);
                }
                _ => return self.err(o.span, "the operand has no value"),
            }
        }
        Ok(asm)
    }

    /// The place `p`, whose address `stmts` compute if it depends on values.
    fn once(&mut self, p: HirExpr, stmts: &mut Vec<HirStmt>) -> HirExpr {
        if is_fixed(&p) {
            return p;
        }
        let (ty, span) = (p.ty, p.span);
        let p = self.addr_of(p, true);
        let id = self.temp("asm_place", p.ty, span);
        let target = unary(UnaryOp::Deref, local(id, p.ty, span), ty);
        stmts.push(let_local(id, p));
        target
    }

    fn asm_input(&mut self, e: &Expr) -> Res<HirExpr> {
        let value = self.expr(e)?;
        let ty = self.sema.ty_of(value.ty);
        match self.sema.tys.kind(ty) {
            TyKind::FnDef(..) => {
                let to = self.sema.fn_pointer_type(ty)?;
                self.coerce(value, to)
            }
            _ => Ok(value),
        }
    }

    fn check_asm_type(&mut self, ty: TypeId, span: Span) -> Res<()> {
        self.sema.demand_layout(ty, span)?;
        let types = &self.sema.types;
        let fits = match types.get(ty) {
            TypeKind::Never | TypeKind::Int(_) | TypeKind::Float(_) | TypeKind::FnPtr(_) => true,
            TypeKind::Ptr { .. } | TypeKind::Ref { .. } => !types.is_fat_ptr(ty),
            // TODO: of these only vectors and `MaybeUninit`.
            TypeKind::Struct(_) | TypeKind::Union(_) => {
                match self.sema.config.target.is_aarch64() {
                    true => matches!(types.size_of(ty), 1..=16),
                    false => matches!(types.size_of(ty), 1..=16 | 32 | 64),
                }
            }
            _ => false,
        };
        match fits {
            true => Ok(()),
            false => {
                let ty = types.type_name(ty);
                let msg = alloc::format!("cannot use a value of type `{ty}` for inline assembly");
                self.err(span, msg)
            }
        }
    }

    fn asm_symbol(&mut self, e: &Expr, asm: &mut Asm) -> Res<()> {
        let types = Rc::clone(&self.types);
        let (item, link_name) = match types.values.get(&expr_key(e)) {
            Some(Value::Static(id)) => {
                let link_name = self.sema.globals[id.0 as usize].symbol();
                (HirExprKind::Global(*id), link_name)
            }
            Some(Value::Fn(def, args)) => {
                let args = self.concrete(args)?;
                let item = self.fn_ref(*def, &args, TY_UNIT, e.span)?.kind;
                let link_name = match &item {
                    HirExprKind::FnRef(id) => self.sema.fn_sigs[id.0 as usize].head.symbol(*id),
                    HirExprKind::ExternFnRef(id) => {
                        self.sema.extern_fns[id.0 as usize].import.symbol.clone()
                    }
                    _ => return self.err(e.span, "the function has no symbol"),
                };
                (item, link_name)
            }
            _ => return self.err(e.span, "the path was not checked"),
        };
        asm.symbol(&item, &link_name);
        Ok(())
    }
}

/// Whether the place is always the same memory: a variable, a static, or a field of one.
fn is_fixed(place: &HirExpr) -> bool {
    match &place.kind {
        HirExprKind::Local(_) | HirExprKind::Global(_) => true,
        HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } => is_fixed(base),
        _ => false,
    }
}

impl Sema {
    pub(in super::super) fn lower_global_asms(&mut self) {
        for item in core::mem::take(&mut self.pending_global_asms) {
            match self.lower_file_asm(&item) {
                Ok(asm) => self.file_asm.push(asm),
                Err(e) => self.errors.push(e.or_at(item.asm.span)),
            }
        }
    }

    /// The code of a `global_asm!` item.
    fn lower_file_asm(&mut self, item: &PendingGlobalAsm) -> Res<HirNakedAsm> {
        let types = self.check_body_types(&BodyDecl {
            scope: Rc::new(Scope {
                mod_id: item.mod_id,
                ..Scope::default()
            }),
            preds: Rc::default(),
            def: None,
            params: &[],
            sig: Sig::of_value(self.tys.never),
            opaques: Vec::new(),
            body: &Body::Asm(Rc::clone(&item.asm)),
        })?;
        let mut l = Lowerer::new(self, item.mod_id, TY_NEVER);
        l.types = Rc::new(types);
        l.naked_asm(&item.asm)
    }
}
