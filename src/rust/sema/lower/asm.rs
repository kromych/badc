//! Inline assembly.

use super::super::PendingGlobalAsm;
use super::super::asm::Asm;
use super::super::const_eval::ConstVal;
use super::super::typeck::body::{BodyDecl, Value};
use super::super::typeck::defs::{Scope, Sig};
use super::super::typeck::ty::TyKind;
use super::*;

/// The values and places of an operand, before the code runs.
type Parts = (Option<HirExpr>, Option<HirExpr>);

impl Lowerer<'_> {
    pub(super) fn inline_asm(&mut self, a: &InlineAsmExpr, span: Span) -> Res<HirExpr> {
        let mut stmts = Vec::new();
        let asm = self.asm_operands(&a.operands, &mut stmts)?;
        let asm = asm.inline(&a.templates, &a.clobber_abis, &a.options, span)?;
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

    pub(super) fn naked_asm(&mut self, a: &NakedAsmExpr, span: Span) -> Res<HirNakedAsm> {
        let asm = self.asm_operands(&a.operands, &mut Vec::new())?;
        asm.naked(&a.templates, &a.options, span)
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
                    is_split: false,
                    ..
                } => (None, Some(self.hir_place(in_expr, true)?)),
                AsmOperandKind::InOut {
                    in_expr, out_expr, ..
                } => {
                    let value = self.asm_input(in_expr)?;
                    let place = out_expr.as_ref().map(|e| self.hir_place(e, true));
                    (Some(value), place.transpose()?)
                }
                AsmOperandKind::Const(_) | AsmOperandKind::Sym(_) | AsmOperandKind::Label(_) => {
                    (None, None)
                }
            });
        }
        let mut used = parts
            .iter()
            .flat_map(|(value, place)| value.iter().chain(place));
        if used.any(HirExpr::may_write) {
            for (value, place) in &mut parts {
                if let Some(v) = value.take() {
                    let id = self.temp("asm_in", v.ty, v.span);
                    *value = Some(local(id, v.ty, v.span));
                    stmts.push(let_local(id, v));
                }
                *place = place.take().map(|p| self.once(p, stmts));
            }
        }
        let mut asm = Asm::new(self.sema.config.target);
        for (o, (value, place)) in operands.iter().zip(parts) {
            for e in value.iter().chain(&place) {
                self.check_asm_type(e.ty, o.span)?;
            }
            match (&o.kind, value) {
                (AsmOperandKind::In { reg, .. }, Some(value)) => {
                    asm.input(&o.name, asm.register(reg, o.span)?, value);
                }
                (AsmOperandKind::Out { reg, late, .. }, _) => {
                    asm.output(&o.name, asm.register(reg, o.span)?, *late, place);
                }
                (AsmOperandKind::InOut { reg, late, .. }, value) => {
                    let reg = asm.register(reg, o.span)?;
                    let Some(value) = value.or_else(|| place.clone()) else {
                        return self.err(o.span, "the operand has no value");
                    };
                    asm.in_out(&o.name, reg, *late, value, place);
                }
                (AsmOperandKind::Const(e), _) => {
                    let value = self.expr(e)?;
                    let (is_int, value) = (
                        self.sema.types.int_kind(value.ty).is_some(),
                        self.sema.eval_hir_const(&value),
                    );
                    let (true, Some(ConstVal::Int(v))) = (is_int, value) else {
                        return self.err(o.span, "a `const` operand must be an integer constant");
                    };
                    asm.constant(&o.name, v);
                }
                (AsmOperandKind::Sym(e), _) => self.asm_symbol(&o.name, e, &mut asm)?,
                (AsmOperandKind::Label(b), _) => {
                    let block = self.block(b, TY_UNIT)?;
                    asm.label(&o.name, block);
                }
                _ => return self.err(o.span, "the operand has no value"),
            }
        }
        Ok(asm)
    }

    /// The place `p`, whose address is computed by `stmts` if that has effects.
    fn once(&mut self, p: HirExpr, stmts: &mut Vec<HirStmt>) -> HirExpr {
        if !p.may_write() {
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

    fn check_asm_type(&self, ty: TypeId, span: Span) -> Res<()> {
        let types = &self.sema.types;
        let fits = match types.get(ty) {
            TypeKind::Never | TypeKind::Int(_) | TypeKind::Float(_) | TypeKind::FnPtr(_) => true,
            TypeKind::Ptr { .. } | TypeKind::Ref { .. } => !types.is_fat_ptr(ty),
            // TODO: only vectors and `MaybeUninit`, once the vector types are marked.
            TypeKind::Struct(_) | TypeKind::Union(_) => matches!(types.size_of(ty), 1..=16),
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

    fn asm_symbol(&mut self, name: &Option<String>, e: &Expr, asm: &mut Asm) -> Res<()> {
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
                        self.sema.extern_fns[id.0 as usize].link_name.clone()
                    }
                    _ => return self.err(e.span, "the function has no symbol"),
                };
                (item, link_name)
            }
            _ => return self.err(e.span, "the path was not checked"),
        };
        asm.symbol(name, &item, &link_name);
        Ok(())
    }
}

impl Sema {
    /// The code of a `global_asm!` item.
    pub(in super::super) fn lower_file_asm(&mut self, item: &PendingGlobalAsm) -> Res<HirNakedAsm> {
        let never = self.tys.never;
        let body = Expr {
            kind: ExprKind::NakedAsm(Box::new(item.asm.clone())),
            span: item.span,
        };
        let body = Block {
            stmts: Default::default(),
            tail: Some(Box::new(body)),
            items: None,
            span: item.span,
        };
        let types = self.check_body_types(&BodyDecl {
            scope: Rc::new(Scope {
                mod_id: item.mod_id,
                ..Scope::default()
            }),
            preds: Rc::default(),
            def: None,
            params: &[],
            sig: Sig {
                params: Vec::new(),
                ret: never,
                has_self: false,
                is_c_abi: false,
                is_variadic: false,
            },
            opaques: Vec::new(),
            body: &body,
        })?;
        let mut l = Lowerer::new(self, item.mod_id, TY_NEVER);
        l.types = Rc::new(types);
        match body.tail.as_deref().map(|e| &e.kind) {
            Some(ExprKind::NakedAsm(a)) => l.naked_asm(a, item.span),
            _ => l.err(item.span, "the item is not assembly"),
        }
    }
}
