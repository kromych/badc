//! The lowering of checked bodies to HIR, for the concrete arguments of one instance.

mod asm;
mod call;
mod closure;
mod coerce;
mod consts;
mod expr;
mod extend;
mod functions;
mod instruction;
mod intrinsics;
mod pat;
mod place;
mod promote;
mod types;
mod vtable;

use place::Place;
pub(crate) use vtable::ObjectLayout;

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::hash::{HashMap, HashSet};

use super::Sema;
use super::constant::ValueBody;
use super::typeck::body::{Body, BodyTypes, Key, LocalId as Var, expr_key, pat_key};
use super::typeck::capture::{Place as Captured, Step};
use super::typeck::defs::{DefId, Res};
use super::typeck::ty::{Args, Exact, Ty};
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::Span;
use crate::rust::types::*;

/// A loop or a labeled block that `break` can leave.
pub(super) struct Exit {
    label: Option<String>,
    is_loop: bool,
    id: LabelId,
    ty: TypeId,
}

/// The variables and the ways out of a body, or of a constant in it.
pub(super) struct Frame {
    locals: Locals,
    vars: HashMap<Var, LocalId>,
    /// The captured places, and what reaches them here.
    outer: Vec<(Captured, HirExpr)>,
    ret: TypeId,
    exits: Vec<Exit>,
    /// The labels of the `try` blocks, and the types of their values.
    tries: Vec<(LabelId, TypeId)>,
}

/// The variables of a function under construction.
#[derive(Default)]
pub(super) struct Locals(pub Vec<HirLocal>);

pub(crate) struct Lowerer<'a> {
    sema: &'a mut Sema,
    types: Rc<BodyTypes>,
    /// The arguments for the parameters of the function.
    args: Args,
    ids: HashMap<Exact<Ty>, TypeId>,
    /// The modules of the function and of the enclosing blocks with items.
    mods: Vec<usize>,
    frames: Vec<Frame>,
    /// The expressions whose temporaries, and the patterns of `super let` whose variables, live
    /// like the variables of the `let` around them.
    extended: HashSet<Key>,
    /// Whether the code is the value of a constant or a static, which is evaluated once.
    in_constant: bool,
    /// The function, if this is an instance with `Demands::Checked`.
    checked: Option<DefId>,
}

impl Locals {
    pub fn add(&mut self, name: LocalName, ty: TypeId, is_mut: bool, span: Span) -> LocalId {
        let id = LocalId(self.0.len() as u32);
        self.0.push(HirLocal {
            id,
            name,
            ty,
            is_mut,
            is_param: false,
            lives: Lives::Block,
            span,
        });
        id
    }

    pub fn param(&mut self, name: LocalName, ty: TypeId, is_mut: bool, span: Span) -> LocalId {
        let id = self.add(name, ty, is_mut, span);
        self.0[id.0 as usize].is_param = true;
        id
    }
}

impl Frame {
    pub fn new(ret: TypeId) -> Self {
        Self {
            locals: Locals::default(),
            vars: HashMap::default(),
            outer: Vec::new(),
            ret,
            exits: Vec::new(),
            tries: Vec::new(),
        }
    }
}

pub(crate) fn hir(kind: HirExprKind, ty: TypeId, span: Span) -> HirExpr {
    HirExpr { kind, ty, span }
}

pub(crate) fn unit(span: Span) -> HirExpr {
    hir(HirExprKind::Unit, TY_UNIT, span)
}

pub(crate) fn local(id: LocalId, ty: TypeId, span: Span) -> HirExpr {
    hir(HirExprKind::Local(id), ty, span)
}

pub(crate) fn unary(op: UnaryOp, e: HirExpr, ty: TypeId) -> HirExpr {
    let span = e.span;
    let expr = Box::new(e);
    hir(HirExprKind::Unary { op, expr }, ty, span)
}

pub(crate) fn cast(e: HirExpr, ty: TypeId) -> HirExpr {
    let span = e.span;
    hir(HirExprKind::Cast { expr: Box::new(e) }, ty, span)
}

/// The block `{ stmts; tail }`.
pub(crate) fn block(stmts: Vec<HirStmt>, tail: HirExpr) -> HirExpr {
    let (ty, span) = (tail.ty, tail.span);
    let block = Box::new(HirBlock {
        stmts,
        tail: Some(Box::new(tail)),
        ty,
        span,
    });
    let label_id = None;
    hir(HirExprKind::Block { label_id, block }, ty, span)
}

pub(crate) fn stmt(expr: HirExpr) -> HirStmt {
    let span = expr.span;
    HirStmt::Expr { expr, span }
}

pub(crate) fn let_local(id: LocalId, init: HirExpr) -> HirStmt {
    let span = init.span;
    HirStmt::Let {
        pat: Box::new(binding(id, false, init.ty, span)),
        init: Some(Box::new(init)),
        span,
    }
}

pub(crate) fn pat(kind: HirPatKind, ty: TypeId, span: Span) -> HirPat {
    HirPat { kind, ty, span }
}

pub(crate) fn binding(local: LocalId, by_ref: bool, ty: TypeId, span: Span) -> HirPat {
    let subpat = None;
    let by = match by_ref {
        true => BindBy::Ref,
        false => BindBy::Value,
    };
    pat(HirPatKind::Binding { local, by, subpat }, ty, span)
}

impl Sema {
    /// Lowers the function `pf` for the arguments of its instance.
    pub(crate) fn lower_fn(&mut self, id: FnId, def: DefId, args: &Args) -> Res<HirFn> {
        let types = self.body_types(def)?;
        let declared = self.def(def);
        let Some((decl_params, body)) = self.body_of(declared) else {
            return Err(self.type_error("the function has no body", self.tys.error));
        };
        let span = self.item_name(declared).1;
        let mod_id = self.def_info(def)?.scope.mod_id;
        let sig = &self.fn_sigs[id.0 as usize];
        let (params, ret) = (sig.params.clone(), sig.ret);
        let is_checked = self.checked_fns.contains(&id);
        let mut l = Lowerer::new(self, mod_id, ret);
        l.types = types;
        l.args = Rc::clone(args);
        l.checked = is_checked.then_some(def);
        let (mut pats, mut variadic): (Vec<Option<&Pat>>, _) = (Vec::new(), None);
        for p in decl_params.iter() {
            match p {
                FnParam::SelfParam { .. } => pats.push(None),
                FnParam::Typed { pat, .. } => pats.push(Some(pat)),
                FnParam::Variadic { pat, .. } => variadic = Some(pat),
            }
        }
        let (mut ids, mut stmts) = l.params(&pats, &params, span)?;
        if let Some(p) = variadic {
            let ty = l.va_list(p.span)?;
            let pat = Box::new(l.pattern(p, ty)?);
            let init = Some(Box::new(hir(HirExprKind::VaStart, ty, p.span)));
            let span = p.span;
            stmts.push(HirStmt::Let { pat, init, span });
        }
        for &ty in &params[ids.len()..] {
            let locals = &mut l.frame().locals;
            ids.push(locals.param(LocalName::temp("caller"), ty, false, span));
        }
        let body = match &body {
            Body::Block(body) => l.fn_body(body, ret, stmts)?,
            Body::Value(value) => return l.err(value.span, "the function is a constant"),
            Body::Asm(asm) => {
                let asm = HirExprKind::NakedAsm(Box::new(l.naked_asm(asm)?));
                HirBlock {
                    tail: Some(Box::new(hir(asm, TY_NEVER, span))),
                    ..HirBlock::empty(span)
                }
            }
        };
        let locals = l.frames.pop().map(|f| f.locals).unwrap_or_default();
        Ok(self.hir_fn(id, ids, locals.0, body, span))
    }

    /// The variables and the value of a constant.
    pub(crate) fn lower_value(&mut self, body: &ValueBody) -> Res<(Vec<HirLocal>, HirExpr)> {
        let mut l = Lowerer::new(self, body.mod_id, body.ty);
        l.types = Rc::clone(&body.types);
        l.args = Rc::clone(&body.args);
        l.in_constant = true;
        // Its temporaries can be a part of the constant.
        l.extends_like_let(&body.value);
        let value = l.expr_to(&body.value, body.ty)?;
        let locals = l.frames.pop().map(|f| f.locals).unwrap_or_default();
        Ok((locals.0, value))
    }
}

impl<'a> Lowerer<'a> {
    fn new(sema: &'a mut Sema, mod_id: usize, ret: TypeId) -> Self {
        Self {
            sema,
            types: Rc::default(),
            args: Rc::default(),
            ids: HashMap::default(),
            mods: alloc::vec![mod_id],
            frames: alloc::vec![Frame::new(ret)],
            extended: HashSet::default(),
            in_constant: false,
            checked: None,
        }
    }
}

impl Lowerer<'_> {
    fn err<T>(&self, span: Span, msg: impl Into<String>) -> Res<T> {
        Err(RustError::new(Phase::Sema, span, msg.into()))
    }

    /// The type `core::ffi::VaList`.
    fn va_list(&mut self, span: Span) -> Res<TypeId> {
        let Some(id) = self.sema.core_adt("ffi", "VaList") else {
            return self.err(span, "missing the type `VaList`");
        };
        let ty = self.sema.tys.adt(id, Vec::new());
        let ty = self.sema.type_id_of(ty)?;
        self.sema.demand_parts(ty, span)?;
        Ok(ty)
    }

    fn mod_id(&self) -> usize {
        self.mods[self.mods.len() - 1]
    }

    fn frame(&mut self) -> &mut Frame {
        let last = self.frames.len() - 1;
        &mut self.frames[last]
    }

    /// The layout of a type of the body.
    fn id_of(&mut self, ty: Ty) -> Res<TypeId> {
        if let Some(&id) = self.ids.get(&Exact(ty)) {
            return Ok(id);
        }
        let concrete = self.sema.instance_ty(ty, &self.args)?;
        let id = self.sema.type_id_of(concrete)?;
        self.sema.check_size(id, Span::DUMMY)?;
        self.ids.insert(Exact(ty), id);
        Ok(id)
    }

    /// The type of `e` before its coercion.
    fn ty_of(&mut self, e: &Expr) -> Res<TypeId> {
        match self.types.exprs.get(&expr_key(e)) {
            Some(&t) => self.id_of(t).map_err(|error| error.or_at(e.span)),
            None => self.err(e.span, "the expression was not checked"),
        }
    }

    fn pat_ty(&mut self, p: &Pat) -> Res<TypeId> {
        match self.types.pats.get(&pat_key(p)) {
            Some(&t) => self.id_of(t).map_err(|error| error.or_at(p.span)),
            None => self.err(p.span, "the pattern was not checked"),
        }
    }

    fn kind(&self, ty: TypeId) -> TypeKind {
        self.sema.types.get(ty).clone()
    }

    /// The kind of a type with its parts.
    fn with_parts(&mut self, ty: TypeId, span: Span) -> Res<TypeKind> {
        self.sema.demand_parts(ty, span)?;
        Ok(self.kind(ty))
    }

    fn reference(&mut self, mutable: bool, ty: TypeId) -> TypeId {
        self.sema.types.intern_ref(mutable, ty)
    }

    /// A new variable of the current function.
    fn temp(&mut self, name: &'static str, ty: TypeId, span: Span) -> LocalId {
        self.frame()
            .locals
            .add(LocalName::temp(name), ty, true, span)
    }

    /// Makes the variable for one of the checked body.
    fn declare(&mut self, var: Var, is_mut: bool) -> Res<LocalId> {
        if let Some(&id) = self.frame().vars.get(&var) {
            return Ok(id);
        }
        let types = Rc::clone(&self.types);
        let info = &types.locals[var.0 as usize];
        let ty = self.id_of(info.ty)?;
        let id = self
            .frame()
            .locals
            .add(LocalName::of(&info.name), ty, is_mut, info.span);
        self.frame().vars.insert(var, id);
        Ok(id)
    }

    /// The parameters of a function with these patterns, `None` for `self`, and the statements
    /// that take the parameters apart.
    fn params(
        &mut self,
        pats: &[Option<&Pat>],
        tys: &[TypeId],
        span: Span,
    ) -> Res<(Vec<LocalId>, Vec<HirStmt>)> {
        let mut ids = Vec::with_capacity(tys.len());
        let mut stmts = Vec::new();
        // A parameter is dropped after the variables of its pattern, and before the parameters
        // that come before it. Statements declare those after such variables once more.
        let mut is_after_parts = false;
        for (p, &ty) in pats.iter().zip(tys) {
            let var = match p {
                None => Some((Var(0), false)),
                Some(p) => self.plain_binding(p),
            };
            let needs_drop = self.sema.type_needs_drop(ty);
            let moves = is_after_parts && needs_drop;
            if let (Some((var, is_mut)), false) = (var, moves) {
                let id = self.declare(var, is_mut)?;
                self.frame().locals.0[id.0 as usize].is_param = true;
                ids.push(id);
                continue;
            }
            let locals = &mut self.frame().locals;
            let mut id = locals.param(LocalName::temp("arg"), ty, false, span);
            ids.push(id);
            if moves {
                let given = local(id, ty, span);
                id = match var {
                    Some((var, is_mut)) => self.declare(var, is_mut)?,
                    None => self.temp("arg", ty, span),
                };
                let pat = Box::new(binding(id, false, ty, span));
                let init = Some(Box::new(given));
                stmts.push(HirStmt::Let { pat, init, span });
            }
            let Some(p) = p.filter(|_| var.is_none()) else {
                continue;
            };
            let span = p.span;
            let pat = Box::new(self.pattern(p, ty)?);
            let init = Some(Box::new(local(id, ty, span)));
            stmts.push(HirStmt::Let { pat, init, span });
            let types = Rc::clone(&self.types);
            let has_variables = p.any(&mut |p| types.bindings.contains_key(&pat_key(p)));
            is_after_parts |= needs_drop && has_variables;
        }
        Ok((ids, stmts))
    }

    /// The variable that a pattern without parts binds by value, and whether it is `mut`.
    fn plain_binding(&self, p: &Pat) -> Option<(Var, bool)> {
        match &p.kind {
            PatKind::Ident {
                is_mut,
                by_ref: false,
                subpat: None,
                ..
            } => {
                let var = self.types.bindings.get(&pat_key(p));
                var.map(|&v| (v, *is_mut))
            }
            _ => None,
        }
    }

    fn fn_body(&mut self, b: &Block, ret: TypeId, mut stmts: Vec<HirStmt>) -> Res<HirBlock> {
        let mut block = self.block(b, ret)?;
        if !stmts.is_empty() {
            stmts.append(&mut block.stmts);
            block.stmts = stmts;
        }
        block.ty = ret;
        Ok(block)
    }

    /// The variant that a struct literal or a pattern names.
    fn variant(&self, key: Key, span: Span) -> Res<u32> {
        match self.types.variants.get(&key) {
            Some(v) => Ok(v.index),
            None => self.err(span, "the variant is not known"),
        }
    }
}
