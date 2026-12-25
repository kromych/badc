//! Runtime function body semantic analysis, typechecking, RLS coercions,
//! `inline` unrolling, `defer`/`errdefer` lowering, and HIR construction.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::zig::ast::*;
use crate::zig::hir::*;
use crate::zig::span::Span;
use crate::zig::types::*;

use super::comptime_val::*;
use super::eval::{DeferItem, EvalEnv, LocalSlot};
use super::{CallPos, DeclBinding, EvalSite, Peer, Sema};
use crate::badc_codegen::bigint::BigInt;
use crate::badc_codegen::softfloat::F128;

mod access;
mod asm;
mod binary;
mod branches;
mod builtins;
mod calls;
mod coerce;
mod constants;
mod init;
mod loops;
mod payloads;
mod statements;
mod switch;
mod transfer;

#[derive(Debug, Clone)]
enum LocalEntry {
    Runtime {
        id: LocalId,
        ty: TypeId,
        comptime_val: Option<TypedComptime>,
    },
    Comptime(TypedComptime),
    ComptimeVar {
        slot: u32,
        ty: TypeId,
    },
}

/// The switch operand an arm's captures read.
#[derive(Clone, Copy)]
struct SwitchArmOperand<'h> {
    cond_ref: &'h HirExpr,
    /// The operand's tag, or the operand itself when it has none.
    disc: &'h HirExpr,
    cond_ty: TypeId,
    tag_ty: TypeId,
    /// The values the other prongs list, for an `else` prong.
    covered: &'h [(BigInt, BigInt)],
}

/// The most values one `inline` prong is expanded to.
const MAX_INLINE_PRONG_VALUES: i128 = 1 << 16;

/// A label's break type, when a `break` to it has a value, and the span of
/// the `break` that gave it.
type LabelBreaks = (Option<TypeId>, Option<Span>);

/// What a pass over the `break`s to a label makes of each one's operand,
/// given the operand, if any, and the `break`'s span.
type BreakOperandFn<'a, 'f> =
    dyn FnMut(&mut FnAnalyzer<'a>, Option<HirExpr>, Span) -> Option<HirExpr> + 'f;

struct Scope {
    bindings: BTreeMap<String, LocalEntry>,
    cleanups: Vec<DeferItem>,
    label: Option<(String, u32)>,
    loop_id: Option<u32>,
    inline_continue_label: Option<u32>,
    continue_ty: Option<TypeId>,
    /// A labeled switch's operand local, and whether it holds a pointer to
    /// the operand: `continue` with an operand stores it there.
    switch_operand: Option<(LocalId, bool)>,
    is_loop: bool,
    /// Where the scope's `break` operands go.
    break_rl: ResultLoc,
    /// The peer type of the `break` operands checked so far.
    break_ty: Option<TypeId>,
    /// Where the first `break` operand is.
    break_at: Option<Span>,
    /// The `break`s that target this scope.
    breaks: u32,
    /// The `continue`s that target this scope.
    continues: u32,
}

/// Where a value goes, as AstGen's `ResultInfo.Loc`: an `if`, `switch`,
/// `catch` or `orelse` passes its own to its branches, and a labeled block
/// or loop to its `break` operands and `else`.
#[derive(Clone, Debug, PartialEq, Eq)]
enum ResultLoc {
    /// No result type: the value keeps its type, branches their peer type.
    None,
    /// The value coerces to the type.
    Ty(TypeId),
    /// `_ =`: the value is discarded, and branches have no peer type.
    Discard,
    /// `&`: the value is taken by reference, with the address's result type.
    Ref(Option<TypeId>),
    /// A destructuring, with the element result types.
    Destructure(Vec<Option<TypeId>>),
}

impl ResultLoc {
    fn of(t: Option<TypeId>) -> Self {
        t.map_or(Self::None, Self::Ty)
    }

    /// The result type the value is analyzed and merged with.
    fn ty(&self) -> Option<TypeId> {
        match self {
            Self::Ty(t) => Some(*t),
            Self::Ref(t) => *t,
            _ => None,
        }
    }

    /// Whether branch values join element by element.
    fn elems(&self) -> bool {
        matches!(self, Self::Destructure(_))
    }
}

/// The operand of a `try`, or of a `catch` or `orelse` with its capture
/// and handler.
type UnwrapRef = (ExprId, Option<(Option<String>, ExprId)>);

impl Scope {
    fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
            cleanups: Vec::new(),
            label: None,
            loop_id: None,
            inline_continue_label: None,
            continue_ty: None,
            switch_operand: None,
            is_loop: false,
            break_rl: ResultLoc::None,
            break_ty: None,
            break_at: None,
            breaks: 0,
            continues: 0,
        }
    }
}

pub struct FnAnalyzer<'a> {
    pub sema: &'a mut Sema,
    pub fn_id: FnId,
    pub file: FileId,
    pub cid: ContainerId,
    pub ret_ty: TypeId,
    pub locals: Vec<HirLocal>,
    scopes: Vec<Scope>,
    /// The constant slot of each container-level constant at the root of a
    /// place under `&`, which lowers to that slot's global.
    decl_places: BTreeMap<ExprId, u32>,
    /// The span and value of the last comptime field read, which an
    /// assignment to it stores to at comptime.
    comptime_field_read: Option<(Span, TypedComptime)>,
    /// The constant slots of `const` locals that state an alignment.
    aligned_const_slots: BTreeMap<u32, u32>,
    /// The labeled blocks one `break` leaves.
    sole_break_labels: BTreeSet<u32>,
    /// The inline calls whose bodies are being analyzed here, outermost first.
    inlined: Vec<InlineFrame>,
}

/// An inline call whose body is analyzed in the caller, as Zig's
/// `Block.Inlining`: `return` in it breaks to `label`.
struct InlineFrame {
    key: FnTemplateKey,
    comptime_args: bool,
    label: u32,
    /// Where the call is, in the file of the function analyzed.
    call: Span,
}

/// The state of the function being analyzed that an inlined body does not
/// see: its file, container, return type, scopes and expression marks.
struct CallerState {
    file: FileId,
    cid: ContainerId,
    ret_ty: TypeId,
    scopes: Vec<Scope>,
    decl_places: BTreeMap<ExprId, u32>,
    comptime_field_read: Option<(Span, TypedComptime)>,
}

#[allow(clippy::too_many_arguments)]
pub fn analyze_body_expr(
    sema: &mut Sema,
    fn_id: FnId,
    file: FileId,
    cid: ContainerId,
    runtime_params: &[(String, TypeId)],
    comptime_bindings: &BTreeMap<String, TypedComptime>,
    ret_ty: TypeId,
    body_expr: ExprId,
    fn_span: Span,
) -> HirFn {
    let existing = sema.hir_fns[fn_id.0 as usize].clone();
    let mut analyzer = FnAnalyzer {
        sema,
        fn_id,
        file,
        cid,
        ret_ty,
        locals: Vec::new(),
        scopes: vec![Scope::new()],
        decl_places: BTreeMap::new(),
        comptime_field_read: None,
        aligned_const_slots: BTreeMap::new(),
        sole_break_labels: BTreeSet::new(),
        inlined: Vec::new(),
    };

    let mut params = Vec::with_capacity(runtime_params.len());
    for (pname, pty) in runtime_params {
        let lid = analyzer.alloc_local(pname.clone(), *pty, true, None, fn_span);
        analyzer.bind_local(
            pname.clone(),
            LocalEntry::Runtime {
                id: lid,
                ty: *pty,
                comptime_val: None,
            },
        );
        params.push((lid, *pty));
    }
    for (cname, cval) in comptime_bindings {
        if !matches!(cval.val, ComptimeVal::RuntimeValue) {
            analyzer.bind_local(cname.clone(), LocalEntry::Comptime(cval.clone()));
        }
    }

    let body_hir = analyzer.check_expr(body_expr, Some(ret_ty));
    let mut body_block = match body_hir.kind {
        HirExprKind::Block(b) => b,
        _ => HirBlock {
            label: None,
            stmts: vec![HirStmt::Expr(body_hir)],
            result: None,
            ty: ret_ty,
            span: fn_span,
        },
    };
    // Ensure void or error-union-of-void functions end cleanly with an implicit return.
    if analyzer.in_naked_fn() {
        body_block.stmts.push(HirStmt::Expr(HirExpr {
            kind: HirExprKind::NakedEnd,
            ty: TypeId::NORETURN,
            span: fn_span,
        }));
    } else if ret_ty == TypeId::VOID {
        body_block.stmts.push(HirStmt::Expr(HirExpr {
            kind: HirExprKind::Return(None),
            ty: TypeId::NORETURN,
            span: fn_span,
        }));
    } else if let TypeKind::ErrorUnion { payload, .. } = analyzer.sema.types.get(ret_ty).clone()
        && payload == TypeId::VOID
    {
        let ok_void = HirExpr {
            kind: HirExprKind::ErrorUnionOk(Box::new(HirExpr {
                kind: HirExprKind::Void,
                ty: TypeId::VOID,
                span: fn_span,
            })),
            ty: ret_ty,
            span: fn_span,
        };
        body_block.stmts.push(HirStmt::Expr(HirExpr {
            kind: HirExprKind::Return(Some(Box::new(ok_void))),
            ty: TypeId::NORETURN,
            span: fn_span,
        }));
    }

    HirFn {
        id: fn_id,
        name: existing.name,
        link_name: existing.link_name,
        is_exported: existing.is_exported,
        sym: existing.sym.clone(),
        align: existing.align,
        is_noinline: existing.is_noinline,
        is_varargs: existing.is_varargs,
        callconv: existing.callconv,
        stack_align: existing.stack_align,
        params,
        ret: ret_ty,
        locals: analyzer.locals,
        body: body_block,
        file,
        span: fn_span,
    }
}

/// Whether the body `e` of an unrolled iteration, labeled `iter_lid` for
/// `continue`, ends in a `break` out of the loop or a `return`: a jump taken at
/// compile time, after which the loop unrolls no further.
fn leaves_inline_iteration(e: &HirExpr, iter_lid: u32) -> bool {
    if e.ty != TypeId::NORETURN {
        return false;
    }
    match &e.kind {
        HirExprKind::Break { label, .. } => *label != iter_lid,
        HirExprKind::Return(_) => true,
        HirExprKind::Block(b) => match (b.stmts.last(), &b.result) {
            (_, Some(r)) if r.ty == TypeId::NORETURN => leaves_inline_iteration(r, iter_lid),
            (Some(HirStmt::Expr(s)), _) => leaves_inline_iteration(s, iter_lid),
            _ => false,
        },
        _ => false,
    }
}

/// An operand of a run-time `for` loop: a range from `start_loc`, or a
/// slice, many-item or C pointer, or array in `loc`, indexed in place.
enum ForSrc {
    Range {
        start_loc: LocalId,
    },
    Indexed {
        loc: LocalId,
        ty: TypeId,
        elem_ty: TypeId,
    },
}

impl<'a> FnAnalyzer<'a> {
    /// The place `e` names, with each run-time operand in it -- a pointer
    /// it dereferences, an index, a slice it indexes -- evaluated once into
    /// a temporary ahead of `out`, so the place may be read and written.
    fn stable_place(&mut self, e: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        let HirExpr { kind, ty, span } = e;
        let kind = match kind {
            HirExprKind::Deref(p) => HirExprKind::Deref(Box::new(self.once(*p, out))),
            HirExprKind::Field { base, field_idx } => HirExprKind::Field {
                base: Box::new(self.stable_operand(*base, out)),
                field_idx,
            },
            HirExprKind::Index { base, index } => HirExprKind::Index {
                base: Box::new(self.stable_operand(*base, out)),
                index: Box::new(self.once(*index, out)),
            },
            HirExprKind::OptionalUnwrap { base, checked } => HirExprKind::OptionalUnwrap {
                base: Box::new(self.stable_place(*base, out)),
                checked,
            },
            HirExprKind::UnionPayload {
                base,
                field_idx,
                checked,
            } => HirExprKind::UnionPayload {
                base: Box::new(self.stable_place(*base, out)),
                field_idx,
                checked,
            },
            kind => kind,
        };
        HirExpr { kind, ty, span }
    }

    /// The base of a field or an element: a place when it holds the
    /// aggregate, a value once when it is a pointer or slice to it.
    fn stable_operand(&mut self, e: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        match self.sema.types.get(e.ty) {
            TypeKind::Pointer(_) => self.once(e, out),
            _ => self.stable_place(e, out),
        }
    }

    /// `e` evaluated once: itself when it reads only locals, globals and
    /// constants, else a temporary initialized from it ahead of `out`.
    fn once(&mut self, e: HirExpr, out: &mut Vec<HirStmt>) -> HirExpr {
        fn plain(e: &HirExpr) -> bool {
            match &e.kind {
                HirExprKind::Local(_) | HirExprKind::Global(_) | HirExprKind::Int(_) => true,
                HirExprKind::AddrOf(b) | HirExprKind::Deref(b) => plain(b),
                HirExprKind::Field { base, .. } => plain(base),
                HirExprKind::Index { base, index } => plain(base) && plain(index),
                _ => false,
            }
        }
        if plain(&e) {
            return e;
        }
        let (ty, span) = (e.ty, e.span);
        let local = self.alloc_local(String::from("__place"), ty, false, None, span);
        out.push(HirStmt::InitLocal {
            local,
            value: Some(e),
            span,
        });
        HirExpr {
            kind: HirExprKind::Local(local),
            ty,
            span,
        }
    }

    fn alloc_local(
        &mut self,
        name: String,
        ty: TypeId,
        is_param: bool,
        align: Option<u64>,
        span: Span,
    ) -> LocalId {
        let id = LocalId(self.locals.len() as u32);
        // A local of an inlined body is declared at the call, in this file.
        let span = self.inlined.first().map_or(span, |f| f.call);
        self.locals.push(HirLocal {
            id,
            name,
            ty,
            is_param,
            is_var: false,
            align,
            span,
        });
        id
    }

    /// The function is `callconv(.naked)`, whose body has no frame.
    fn in_naked_fn(&self) -> bool {
        self.sema.hir_fns[self.fn_id.0 as usize].callconv == CallConvKind::Naked
    }

    /// Reports a runtime `what` in a naked function, as Zig's `analyzeCall`.
    fn naked_runtime(&mut self, what: &str, span: Span) {
        if self.in_naked_fn() {
            let msg = format!("runtime {what} not allowed in naked function");
            self.sema.err(self.file, span, msg);
        }
    }

    fn fn_callconv(&self, fn_ty: TypeId) -> CallConvKind {
        match self.sema.types.get(fn_ty) {
            TypeKind::Fn(f) => f.callconv,
            _ => CallConvKind::Auto,
        }
    }

    /// Reports a call of a naked function, which Zig's `callConvIsCallable`
    /// refuses, with a note at its declaration when there is one.
    fn check_callable(&mut self, cc: CallConvKind, span: Span, decl: Option<(FileId, Span)>) {
        if cc != CallConvKind::Naked {
            return;
        }
        let msg = "unable to call function with calling convention `naked`";
        match decl {
            Some((f, at)) => (self.sema).err_with_note_in(
                self.file,
                span,
                msg,
                f,
                (at, "function declared here"),
            ),
            None => self.sema.err(self.file, span, msg),
        }
    }

    fn bind_local(&mut self, name: String, entry: LocalEntry) {
        if name == "_" {
            return;
        }
        // A runtime local's type has its layout, which `one_possible_value`
        // reads.
        if let LocalEntry::Runtime { ty, .. } = entry {
            self.sema.ensure_type_laid_out(ty);
        }
        if let Some(s) = self.scopes.last_mut() {
            s.bindings.insert(name, entry);
        }
    }

    fn lookup_local(&self, name: &str) -> Option<LocalEntry> {
        for s in self.scopes.iter().rev() {
            if let Some(e) = s.bindings.get(name) {
                return Some(e.clone());
            }
        }
        None
    }

    /// A runtime local of type `ty` as the evaluator sees it: its value when the
    /// type has only one.
    fn runtime_value(&self, ty: TypeId) -> TypedComptime {
        let v = one_possible_value(&self.sema.types, ty).unwrap_or(ComptimeVal::RuntimeValue);
        TypedComptime::new(ty, v)
    }

    /// The bindings a comptime evaluation sees, as [`Self::current_comptime_slots`].
    fn current_comptime_env(&mut self) -> EvalEnv {
        self.current_comptime_slots()
    }

    /// The comptime value of `@name(args)` when its operands are comptime-known,
    /// reporting nothing otherwise.
    fn fold_comptime_builtin(
        &mut self,
        name: &str,
        args: &[ExprId],
        span: Span,
    ) -> Option<TypedComptime> {
        if args.iter().any(|&a| self.expr_references_runtime_local(a)) {
            return None;
        }
        let env = self.current_comptime_env();
        let cp = self.sema.begin_speculation();
        let mut frame = super::eval::EvalFrame::new(&env);
        let site = EvalSite {
            file: self.file,
            cid: self.cid,
            span,
        };
        let res = (self.sema).eval_comptime_builtin(site, &mut frame, name, args, None);
        self.keep_speculation(cp, res)
    }

    /// The bindings a comptime evaluation sees: each local by name, and as
    /// `&name` the address of each run-time variable and of each constant
    /// whose value is not comptime-known. A constant that states an
    /// alignment is its own constant slot.
    fn current_comptime_slots(&mut self) -> BTreeMap<String, LocalSlot> {
        let mut slots = BTreeMap::new();
        let mut runtime = Vec::new();
        let mut aligned = Vec::new();
        for scope in &self.scopes {
            for (k, entry) in &scope.bindings {
                let slot = match entry {
                    LocalEntry::Comptime(cv) => LocalSlot::Const(cv.clone()),
                    LocalEntry::ComptimeVar { slot, ty } => LocalSlot::Var {
                        slot: *slot,
                        ty: *ty,
                    },
                    LocalEntry::Runtime {
                        id,
                        ty,
                        comptime_val,
                    } => {
                        if comptime_val.is_none() || self.locals[id.0 as usize].is_var {
                            runtime.push((k.clone(), *id, *ty));
                        } else if self.locals[id.0 as usize].align.is_some() {
                            aligned.push((k.clone(), *id, comptime_val.clone()));
                        }
                        let cv = comptime_val.clone();
                        LocalSlot::Const(cv.unwrap_or_else(|| self.runtime_value(*ty)))
                    }
                };
                slots.insert(k.clone(), slot);
            }
        }
        for (k, id, ty) in runtime {
            let place = HirExpr {
                kind: HirExprKind::Local(id),
                ty,
                span: Span::default(),
            };
            let pty = self.place_ptr_ty(&place, ty, false);
            let addr = TypedComptime::new(pty, ComptimeVal::RuntimeValue);
            slots.insert(format!("&{k}"), LocalSlot::Const(addr));
        }
        for (k, id, cv) in aligned {
            if let Some(slot) = cv.and_then(|cv| self.aligned_const_slot(id, &cv)) {
                let ty = self.locals[id.0 as usize].ty;
                slots.insert(k, LocalSlot::Var { slot, ty });
            }
        }
        slots
    }

    fn site(&self, span: Span) -> super::CallSite {
        super::CallSite::at(self.file, span)
    }

    fn eval_comptime_live(
        &mut self,
        expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        Some(self.eval_comptime_live_flow(expr, target_ty)?.0)
    }

    fn eval_comptime_live_flow(
        &mut self,
        expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<(TypedComptime, bool)> {
        let slots = self.current_comptime_slots();
        let tys = (target_ty, Some(self.ret_ty));
        (self.sema).eval_comptime_with_slots(self.file, self.cid, slots, expr, tys)
    }

    /// The value of `expr` if comptime-known in this run-time context, silently.
    fn speculate_comptime(&mut self, expr: ExprId) -> Option<TypedComptime> {
        let cp = self.sema.begin_speculation();
        self.sema.comptime_stop = None;
        let slots = self.current_comptime_slots();
        let (file, cid, tys) = (self.file, self.cid, (None, Some(self.ret_ty)));
        let res = (self.sema).comptime_scope(false, |s| {
            s.eval_comptime_with_slots(file, cid, slots, expr, tys)
        });
        self.keep_speculation(cp, res.and_then(|(v, ret)| (!ret).then_some(v)))
    }

    /// The value of a speculation begun at `cp`, kept when it is fully known,
    /// reported nothing and wrote no comptime variable, which the analysis
    /// that follows does; otherwise none, with the speculation undone.
    fn keep_speculation(
        &mut self,
        cp: super::Checkpoint,
        res: Option<TypedComptime>,
    ) -> Option<TypedComptime> {
        let res = res.filter(|cv| {
            !cv.val.holds_runtime()
                && !self.sema.reported_since(cp)
                && !self.sema.heap.speculation_wrote()
        });
        self.sema.end_speculation(cp, res.is_some());
        res
    }

    /// `a ++ b`, or `a ** repeat`, with an operand known only at run time.
    /// Each run-time operand is evaluated once into a temporary, and the
    /// result is assembled from the elements: a tuple when every operand is
    /// one, otherwise an array of the peer type of the indexable operands'
    /// elements (`getArrayCatInfo`), or a constant pointer to one when an
    /// operand is a pointer.
    fn check_runtime_cat(
        &mut self,
        operands: &[(ExprId, Option<TypedComptime>)],
        repeat: u64,
        span: Span,
    ) -> HirExpr {
        let mut stmts = Vec::new();
        let mut places = Vec::new();
        for (e, known) in operands.iter().cloned() {
            let (ty, place) = match known {
                Some(cv) => (cv.ty, Err(cv)),
                None => {
                    let h = self.check_expr(e, None);
                    let ty = h.ty;
                    let tmp = self.alloc_local(String::from("cat"), ty, false, None, span);
                    stmts.push(HirStmt::InitLocal {
                        local: tmp,
                        value: Some(h),
                        span,
                    });
                    let local = HirExpr {
                        kind: HirExprKind::Local(tmp),
                        ty,
                        span,
                    };
                    (ty, Ok(local))
                }
            };
            places.push((e, ty, place));
        }
        let is_tuple =
            |s: &Self, t| matches!(s.sema.types.get(t), TypeKind::Struct(st) if st.is_tuple);
        let tuple = places.iter().all(|&(_, ty, _)| is_tuple(self, ty));
        // An element known at comptime stays a value until its type is known.
        let mut fields: Vec<(StructFieldInfo, Option<Result<HirExpr, TypedComptime>>)> = Vec::new();
        let (mut elem_ty, mut sentinels, mut by_ptr) = (None, Vec::new(), false);
        for (e, ty, place) in places {
            let tuple_fields = match self.sema.types.get(ty) {
                TypeKind::Struct(s) if s.is_tuple => Some(s.fields.clone()),
                _ => None,
            };
            if let Some(tf) = tuple_fields {
                let vals = place.as_ref().err().and_then(|cv| match &cv.val {
                    ComptimeVal::Struct(v) => Some(v.clone()),
                    _ => None,
                });
                for (i, mut f) in tf.into_iter().enumerate() {
                    f.name = format!("{}", fields.len());
                    let h = match (&place, &vals) {
                        _ if f.is_comptime && tuple => None,
                        (Err(_), Some(v)) => Some(Err(TypedComptime::new(f.ty, v[i].clone()))),
                        _ if f.is_comptime => f
                            .comptime_val_idx
                            .map(|ci| Err(self.sema.comptime_defaults[ci].clone())),
                        (Ok(local), _) => Some(Ok(HirExpr {
                            kind: HirExprKind::Field {
                                base: Box::new(local.clone()),
                                field_idx: i,
                            },
                            ty: f.ty,
                            span,
                        })),
                        (Err(_), None) => None,
                    };
                    fields.push((f, h));
                }
                continue;
            }
            let (ety, sentinel, ptr) = self.sema.seq_shape(ty);
            let elems: Vec<Result<HirExpr, TypedComptime>> = match &place {
                Err(cv) => {
                    let vals = self.sema.seq_elems(cv).unwrap_or_default();
                    vals.into_iter()
                        .map(|v| Err(TypedComptime::new(ety, v)))
                        .collect()
                }
                Ok(local) => {
                    let arr = match self.sema.types.get(ty) {
                        TypeKind::Pointer(p) => p.child,
                        _ => ty,
                    };
                    let TypeKind::Array(a) = self.sema.types.get(arr).clone() else {
                        let at = self.sema.files[self.file.0 as usize].ast.expr(e).span;
                        self.sema
                            .err(self.file, at, "unable to resolve comptime value");
                        return self.void_expr(span);
                    };
                    let base = if ptr {
                        let k = HirExprKind::Deref(Box::new(local.clone()));
                        HirExpr {
                            kind: k,
                            ty: arr,
                            span,
                        }
                    } else {
                        local.clone()
                    };
                    (0..a.len)
                        .map(|i| {
                            let index = HirExpr {
                                kind: HirExprKind::Int(i128::from(i)),
                                ty: TypeId::USIZE,
                                span,
                            };
                            Ok(self.elem_hir(base.clone(), index, a.child, span))
                        })
                        .collect()
                }
            };
            let at = Some(self.expr_span(e));
            elem_ty = Some(match elem_ty {
                None => (ety, at),
                Some(t) => (self.peer(span, t, (ety, at)), t.1),
            });
            sentinels.push(sentinel);
            by_ptr |= ptr;
            for h in elems {
                let f = StructFieldInfo {
                    name: format!("{}", fields.len()),
                    ty: ety,
                    is_comptime: false,
                    offset: 0,
                    bit_offset: 0,
                    bit_width: 0,
                    align: 0,
                    default_expr: None,
                    comptime_val_idx: None,
                };
                fields.push((f, Some(h)));
            }
        }
        let fields = (0..repeat).flat_map(|_| fields.iter().cloned());
        let fields: Vec<_> = (fields.enumerate())
            .map(|(i, (f, h))| {
                let name = format!("{i}");
                (StructFieldInfo { name, ..f }, h)
            })
            .collect();
        let (ty, kind) = if tuple {
            let (sfields, inits): (Vec<_>, Vec<_>) = fields.into_iter().unzip();
            let inits = (inits.into_iter().zip(&sfields).enumerate())
                .filter_map(|(i, (h, f))| match h? {
                    Ok(h) => Some((i, h)),
                    Err(cv) => Some((i, self.comptime_to_hir(cv, Some(f.ty), span))),
                })
                .collect();
            (
                self.sema.intern_tuple(sfields),
                HirExprKind::StructInit(inits),
            )
        } else {
            let ety = elem_ty.map_or(TypeId::U8, |t| t.0);
            let sentinel = match sentinels[..] {
                [a, b] => super::eval::cat_sentinel(a, b),
                [a] => a,
                _ => None,
            };
            let elems = fields
                .into_iter()
                .filter_map(|(_, h)| match h? {
                    Ok(h) => Some(self.coerce_hir(h, ety)),
                    Err(cv) => Some(self.comptime_to_hir(cv, Some(ety), span)),
                })
                .collect::<Vec<_>>();
            let arr = self
                .sema
                .types
                .intern_array(elems.len() as u64, ety, sentinel);
            (arr, self.array_init(elems, arr, span).kind)
        };
        let mut result = HirExpr { kind, ty, span };
        if by_ptr && !tuple {
            let tmp = self.alloc_local(String::from("cat"), ty, false, None, span);
            stmts.push(HirStmt::InitLocal {
                local: tmp,
                value: Some(result),
                span,
            });
            let local = HirExpr {
                kind: HirExprKind::Local(tmp),
                ty,
                span,
            };
            let pty = self.sema.types.intern_one_ptr(ty, true);
            result = HirExpr {
                kind: HirExprKind::AddrOf(Box::new(local)),
                ty: pty,
                span,
            };
        }
        let ty = result.ty;
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: None,
                stmts,
                result: Some(Box::new(result)),
                ty,
                span,
            }),
            ty,
            span,
        }
    }

    fn eval_comptime_checked(
        &mut self,
        expr: ExprId,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> Option<TypedComptime> {
        Some(self.eval_comptime_checked_flow(expr, target_ty, span)?.0)
    }

    fn eval_comptime_checked_flow(
        &mut self,
        expr: ExprId,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> Option<(TypedComptime, bool)> {
        let diags = self.sema.reports;
        self.sema.comptime_stop = None;
        match self.eval_comptime_live_flow(expr, target_ty) {
            Some((cv, ret)) if matches!(cv.val, ComptimeVal::RuntimeValue) => {
                self.sema
                    .err(self.file, span, "unable to resolve comptime value");
                Some((cv, ret))
            }
            Some(cv) => Some(cv),
            None => {
                if self.sema.reports == diags {
                    let msg = "unable to evaluate comptime expression";
                    self.sema.err_comptime_failed(self.file, span, msg);
                }
                None
            }
        }
    }

    /// The constant at the root of the place `e`, through fields, elements
    /// and payloads: a container-level constant of a runtime type, or a
    /// comptime-known value interned as one constant, as Zig interns an
    /// anonymous value. Its expression and its constant slot.
    fn const_decl_place_root(&mut self, mut e: ExprId) -> Option<(ExprId, u32)> {
        let start = e;
        loop {
            match self.sema.files[self.file.0 as usize]
                .ast
                .expr(e)
                .kind
                .clone()
            {
                ExprKind::Ident(n) => {
                    if self.lookup_local(&n).is_some() {
                        return None;
                    }
                    let owner = self.sema.declaring_container(self.cid, &n)?;
                    return self.decl_slot(owner, &n).map(|s| (e, s));
                }
                ExprKind::Field { base, name, .. } => {
                    let ns = (self.try_eval_comptime(base, None))
                        .filter(|cv| cv.ty == TypeId::TYPE)
                        .and_then(|cv| cv.val.as_type())
                        .and_then(|t| self.sema.types.container_id_of(t));
                    if let Some(owner) = ns {
                        self.sema.ensure_container_fields(owner);
                        return self.decl_slot(owner, &name).map(|s| (e, s));
                    }
                    e = base;
                }
                ExprKind::Index { base, .. } | ExprKind::UnwrapOptional(base) => e = base,
                _ if e != start && !self.is_place_syntax(e) => {
                    let cv = self.try_eval_comptime(e, None)?;
                    if !self.sema.types.is_aggregate(cv.ty) {
                        return None;
                    }
                    return self.sema.const_slot(&cv).map(|s| (e, s));
                }
                _ => return None,
            }
        }
    }

    /// Whether `e` is place syntax, whose address `&` takes in place rather
    /// than the address of its value.
    fn is_place_syntax(&self, e: ExprId) -> bool {
        matches!(
            self.sema.files[self.file.0 as usize].ast.expr(e).kind,
            ExprKind::Ident(_)
                | ExprKind::Deref(_)
                | ExprKind::Field { .. }
                | ExprKind::Index { .. }
                | ExprKind::Slice { .. }
                | ExprKind::Try(_)
                | ExprKind::Catch { .. }
                | ExprKind::UnwrapOptional(_)
        )
    }

    fn decl_slot(&mut self, owner: ContainerId, name: &str) -> Option<u32> {
        match self.sema.resolve_container_decl(owner, name)? {
            DeclBinding::Comptime(v) => self.sema.decl_const_slot(owner, name, &v),
            _ => None,
        }
    }

    /// The global of the container-level constant held in `slot`, as a place.
    fn decl_place_hir(&mut self, slot: u32, span: Span) -> HirExpr {
        let gid = self.sema.const_slot_global(slot, self.file, span);
        let ty = self.sema.hir_globals[gid.0 as usize].ty;
        HirExpr {
            kind: HirExprKind::Global(gid),
            ty,
            span,
        }
    }

    /// Whether the lvalue `lhs` names a `comptime var` or a part of one.
    fn stores_into_comptime_var(&self, mut lhs: ExprId) -> bool {
        loop {
            match &self.sema.files[self.file.0 as usize].ast.expr(lhs).kind {
                ExprKind::Field { base, .. }
                | ExprKind::Index { base, .. }
                | ExprKind::UnwrapOptional(base) => lhs = *base,
                ExprKind::Ident(n) => {
                    return matches!(self.lookup_local(n), Some(LocalEntry::ComptimeVar { .. }));
                }
                _ => return false,
            }
        }
    }

    /// Whether `e` reads through a constant that refers to a `comptime var`.
    fn through_comptime_var_ptr(&self, mut e: ExprId) -> bool {
        let ast = &self.sema.files[self.file.0 as usize].ast;
        if !matches!(
            ast.expr(e).kind,
            ExprKind::Deref(_)
                | ExprKind::Index { .. }
                | ExprKind::Field { .. }
                | ExprKind::Slice { .. }
        ) {
            return false;
        }
        loop {
            match &ast.expr(e).kind {
                ExprKind::Deref(b)
                | ExprKind::Index { base: b, .. }
                | ExprKind::Field { base: b, .. }
                | ExprKind::Slice { base: b, .. }
                | ExprKind::UnwrapOptional(b) => e = *b,
                ExprKind::Ident(n) => {
                    return matches!(self.lookup_local(n),
                        Some(LocalEntry::Comptime(cv)) if cv.val.refs_comptime_var(&self.sema.heap));
                }
                _ => return false,
            }
        }
    }

    /// Whether the place `lhs` is in a `comptime var`, reached through a pointer.
    fn in_comptime_var(&mut self, lhs: ExprId) -> bool {
        if self.expr_references_runtime_local(lhs) {
            return false;
        }
        let slots = self.current_comptime_slots();
        let cp = self.sema.begin_speculation();
        let addr = (self.sema).eval_comptime_addr_of(self.file, self.cid, slots, lhs);
        self.sema.end_speculation(cp, false);
        let heap = &self.sema.heap;
        addr.is_some_and(|a| {
            matches!(a.val, ComptimeVal::Ptr(ComptimePtr::Slot { slot, .. }) if !heap.is_const(slot))
        })
    }

    /// The value of `dest` when it points into a `comptime var`.
    fn comptime_var_dest(&mut self, dest: ExprId) -> Option<TypedComptime> {
        if self.expr_references_runtime_local(dest) {
            return None;
        }
        let cp = self.sema.begin_speculation();
        let v = self.eval_comptime_live(dest, None);
        self.sema.end_speculation(cp, false);
        let v = v?;
        let heap = &self.sema.heap;
        let slot_ptr =
            |p: &ComptimePtr| matches!(p, ComptimePtr::Slot { slot, .. } if !heap.is_const(*slot));
        match &v.val {
            ComptimeVal::Ptr(p) | ComptimeVal::Slice { ptr: p, .. } if slot_ptr(p) => Some(v),
            _ => None,
        }
    }

    /// Try to evaluate `expr` purely at comptime without recording errors if it uses runtime locals.
    fn try_eval_comptime(
        &mut self,
        expr: ExprId,
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        if self.expr_references_runtime_local(expr) {
            return None;
        }
        let env = self.current_comptime_env();
        let cp = self.sema.begin_speculation();
        let (file, cid) = (self.file, self.cid);
        let res = (self.sema).comptime_scope(false, |s| {
            s.eval_comptime_with_slots(file, cid, env, expr, (target_ty, None))
        });
        let res = res.and_then(|(v, ret)| (!ret).then_some(v));
        // A speculative evaluation that reports anything, or whose value has a
        // run-time part, leaves the expression to runtime analysis.
        self.keep_speculation(cp, res)
    }

    fn expr_references_runtime_local(&mut self, expr_id: ExprId) -> bool {
        let expr = self.sema.files[self.file.0 as usize]
            .ast
            .expr(expr_id)
            .kind
            .clone();
        match &expr {
            ExprKind::Ident(n) => matches!(
                self.lookup_local(n),
                Some(LocalEntry::Runtime {
                    ty,
                    comptime_val: None,
                    ..
                }) if one_possible_value(&self.sema.types, ty).is_none()
            ),
            ExprKind::Unary {
                op: UnaryOp::AddrOf,
                operand,
            } => {
                self.lvalue_root_is_runtime_local(*operand)
                    || self.expr_references_runtime_local(*operand)
            }
            // The length of an array, or of the array a pointer points to, is
            // its type's.
            ExprKind::Field { base, name, .. }
                if name == "len" && self.local_has_array_len(*base) =>
            {
                false
            }
            // A `comptime` field is read from the type; the evaluator decides.
            ExprKind::Field { base, .. } if self.local_has_comptime_field(*base) => false,
            ExprKind::Index { base, index } if self.local_has_comptime_field(*base) => {
                self.expr_references_runtime_local(*index)
            }
            ExprKind::BuiltinCall { name, args }
                if name == "field"
                    && args
                        .first()
                        .is_some_and(|&b| self.local_has_comptime_field(b)) =>
            {
                args[1..]
                    .iter()
                    .any(|&a| self.expr_references_runtime_local(a))
            }
            ExprKind::Unary { operand, .. }
            | ExprKind::Deref(operand)
            | ExprKind::UnwrapOptional(operand)
            | ExprKind::Try(operand)
            | ExprKind::Field { base: operand, .. } => self.expr_references_runtime_local(*operand),
            // An operand known at comptime to decide `and` or `or` decides it
            // alone. The left one short-circuits; the right one drops the left
            // from a folded result, which must then have no effects.
            ExprKind::Binary {
                op: op @ (BinaryOp::And | BinaryOp::Or),
                lhs,
                rhs,
            } => {
                let decides = *op == BinaryOp::Or;
                let (l, r) = (*lhs, *rhs);
                let decided = |s: &mut Self, e: ExprId| {
                    !s.expr_references_runtime_local(e)
                        && s.try_eval_comptime(e, Some(TypeId::BOOL))
                            .is_some_and(|v| v.val.as_bool() == Some(decides))
                };
                match (
                    self.expr_references_runtime_local(l),
                    self.expr_references_runtime_local(r),
                ) {
                    (false, false) => false,
                    (false, true) => !decided(self, l),
                    (true, false) => self.has_effects(l) || !decided(self, r),
                    (true, true) => true,
                }
            }
            ExprKind::Binary { lhs, rhs, .. } | ExprKind::Catch { lhs, rhs, .. } => {
                self.expr_references_runtime_local(*lhs) || self.expr_references_runtime_local(*rhs)
            }
            ExprKind::Index { base, index } => {
                self.expr_references_runtime_local(*base)
                    || self.expr_references_runtime_local(*index)
            }
            ExprKind::Slice {
                base, start, end, ..
            } => {
                self.expr_references_runtime_local(*base)
                    || self.expr_references_runtime_local(*start)
                    || end.is_some_and(|e| self.expr_references_runtime_local(e))
            }
            ExprKind::Call { callee, args, .. } => {
                self.expr_references_runtime_local(*callee)
                    || args.iter().any(|&a| self.expr_references_runtime_local(a))
            }
            ExprKind::BuiltinCall { name, args } => {
                if super::reify::is_reflection_builtin(name) {
                    false
                } else {
                    args.iter().any(|&a| self.expr_references_runtime_local(a))
                }
            }
            ExprKind::Init { fields, .. } => fields.iter().any(|f| match f {
                InitField::Named { value, .. } | InitField::Positional(value) => {
                    self.expr_references_runtime_local(*value)
                }
            }),
            // A comptime-known condition or operand selects one branch: only a
            // run-time local in that one stops the evaluation.
            ExprKind::If {
                cond,
                then_expr,
                else_expr,
                ..
            } => {
                if self.expr_references_runtime_local(*cond) {
                    return true;
                }
                match self
                    .try_eval_comptime(*cond, None)
                    .and_then(|c| c.val.as_bool())
                {
                    Some(true) => self.expr_references_runtime_local(*then_expr),
                    Some(false) => else_expr.is_some_and(|e| self.expr_references_runtime_local(e)),
                    None => {
                        self.expr_references_runtime_local(*then_expr)
                            || else_expr.is_some_and(|e| self.expr_references_runtime_local(e))
                    }
                }
            }
            ExprKind::Switch {
                label,
                cond,
                prongs,
            } => {
                if self.expr_references_runtime_local(*cond) {
                    return true;
                }
                let taken = match label {
                    None => self
                        .try_eval_comptime(*cond, None)
                        .and_then(|cv| self.comptime_prong(&cv, prongs)),
                    Some(_) => None,
                };
                match taken {
                    Some(i) => self.expr_references_runtime_local(prongs[i].body),
                    None => prongs
                        .iter()
                        .any(|p| self.expr_references_runtime_local(p.body)),
                }
            }
            ExprKind::Block { stmts, .. } => stmts
                .iter()
                .any(|&st| self.stmt_references_runtime_local(st)),
            ExprKind::Break { value, .. } | ExprKind::Continue { value, .. } => {
                value.is_some_and(|e| self.expr_references_runtime_local(e))
            }
            // A `return` the evaluation takes is no value; folding refuses it.
            ExprKind::Return(value) => value.is_some_and(|e| self.expr_references_runtime_local(e)),
            ExprKind::While { .. } | ExprKind::For { .. } => true,
            _ => false,
        }
    }

    /// [`Self::expr_references_runtime_local`] for a statement of a block: a
    /// run-time `var` the block declares makes its value run-time too.
    /// Whether `e` can have run-time effects: it holds a call or a block.
    fn has_effects(&self, e: ExprId) -> bool {
        self.sema.files[self.file.0 as usize].ast.any_expr(e, |k| {
            matches!(
                k,
                ExprKind::Call { .. }
                    | ExprKind::BuiltinCall { .. }
                    | ExprKind::Block { .. }
                    | ExprKind::Asm(_)
            )
        })
    }

    /// The prong of `prongs` a switch on the comptime-known `cv` takes: the
    /// first whose case matches, else the `else` prong.
    fn comptime_prong(&mut self, cv: &TypedComptime, prongs: &[SwitchProng]) -> Option<usize> {
        let env = self.current_comptime_env();
        let case_target = match self.sema.types.get(cv.ty) {
            TypeKind::Union(u) if !self.sema.types.is_packed(cv.ty) => u.tag_ty,
            TypeKind::ErrorSet(_) => Some(TypeId::ANYERROR),
            _ => Some(cv.ty),
        };
        let (file, cid) = (self.file, self.cid);
        let matches = |s: &mut Self, case: &SwitchCase, span: Span| match case {
            SwitchCase::Single(ce) => {
                (s.sema.eval_comptime_expr(file, cid, &env, *ce, case_target))
                    .is_some_and(|ccv| s.sema.comptime_eq(cv, &ccv))
            }
            SwitchCase::Range(..) => {
                let ranges = s.switch_case_ranges(case, span, cv.ty, &env);
                switch_value(&s.sema.types, &cv.val, cv.ty)
                    .is_some_and(|v| ranges.iter().any(|(lo, hi)| *lo <= v && v <= *hi))
            }
            SwitchCase::Unnamed => s.sema.types.is_unnamed_enum_value(cv.ty, &cv.val),
        };
        for (i, p) in prongs.iter().enumerate() {
            if !p.is_else && p.cases.iter().any(|c| matches(self, c, p.span)) {
                return Some(i);
            }
        }
        prongs.iter().position(|p| p.is_else)
    }

    fn stmt_references_runtime_local(&mut self, st: StmtId) -> bool {
        match &self.sema.files[self.file.0 as usize]
            .ast
            .stmt(st)
            .kind
            .clone()
        {
            StmtKind::VarDecl(vd) => {
                !(vd.is_const || vd.is_comptime)
                    || (vd.ty.iter().chain(&vd.init))
                        .any(|&e| self.expr_references_runtime_local(e))
            }
            StmtKind::Assign { lhs, rhs, .. } => {
                self.expr_references_runtime_local(*lhs) || self.expr_references_runtime_local(*rhs)
            }
            StmtKind::Expr(e) | StmtKind::Comptime(e) | StmtKind::NoSuspend(e) => {
                self.expr_references_runtime_local(*e)
            }
            StmtKind::Destructure { .. } | StmtKind::Defer { .. } | StmtKind::ErrDefer { .. } => {
                true
            }
        }
    }

    fn local_has_array_len(&self, expr_id: ExprId) -> bool {
        let Some(ty) = self.local_place_type(expr_id) else {
            return false;
        };
        matches!(
            self.sema.types.get(self.one_ptr_child(ty)),
            TypeKind::Array(_)
        )
    }

    /// The child of `ty` when it is a single-item pointer, else `ty`.
    fn one_ptr_child(&self, ty: TypeId) -> TypeId {
        match self.sema.types.get(ty) {
            TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
            _ => ty,
        }
    }

    /// The type of the place `e` names from a run-time local through
    /// fields, elements, dereferences and unwraps, without analyzing it.
    fn local_place_type(&self, e: ExprId) -> Option<TypeId> {
        let types = &self.sema.types;
        Some(
            match &self.sema.files[self.file.0 as usize].ast.expr(e).kind {
                ExprKind::Ident(n) => match self.lookup_local(n)? {
                    LocalEntry::Runtime { ty, .. } => ty,
                    _ => return None,
                },
                ExprKind::Field { base, name, .. } => {
                    match types.get(self.one_ptr_child(self.local_place_type(*base)?)) {
                        TypeKind::Struct(s) => s.fields.iter().find(|f| f.name == *name)?.ty,
                        TypeKind::Union(u) => u.fields.iter().find(|f| f.name == *name)?.ty,
                        _ => return None,
                    }
                }
                ExprKind::Index { base, .. } => {
                    match types.get(self.one_ptr_child(self.local_place_type(*base)?)) {
                        TypeKind::Array(ArrayTypeInfo { child, .. })
                        | TypeKind::Vector(VectorTypeInfo { child, .. }) => *child,
                        TypeKind::Pointer(p) if p.size != PtrSize::One => p.child,
                        _ => return None,
                    }
                }
                ExprKind::Deref(base) => match types.get(self.local_place_type(*base)?) {
                    TypeKind::Pointer(p) => p.child,
                    _ => return None,
                },
                ExprKind::UnwrapOptional(base) => match types.get(self.local_place_type(*base)?) {
                    TypeKind::Optional(c) => *c,
                    _ => return None,
                },
                _ => return None,
            },
        )
    }

    fn points_to_comptime_data(&self, ty: TypeId) -> bool {
        let t = &self.sema.types;
        match t.get(ty) {
            TypeKind::Pointer(p) if !matches!(t.get(p.child), TypeKind::Fn(_)) => {
                t.is_comptime_only(p.child)
            }
            _ => false,
        }
    }

    fn local_has_comptime_field(&self, expr_id: ExprId) -> bool {
        let ExprKind::Ident(n) = &self.sema.files[self.file.0 as usize].ast.expr(expr_id).kind
        else {
            return false;
        };
        let Some(LocalEntry::Runtime { ty, .. }) = self.lookup_local(n) else {
            return false;
        };
        let ty = match self.sema.types.get(ty) {
            TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
            _ => ty,
        };
        matches!(self.sema.types.get(ty), TypeKind::Struct(s) if s.fields.iter().any(|f| f.is_comptime))
    }

    /// `&x` of a local constant whose value is comptime-known: the value in
    /// constant data, which outlives the frame, as Zig places a comptime
    /// value whose address is taken.
    fn known_const_addr(&mut self, operand: ExprId, span: Span) -> Option<HirExpr> {
        let ExprKind::Ident(name) = &self.sema.files[self.file.0 as usize].ast.expr(operand).kind
        else {
            return None;
        };
        let (ty, cv, align, ptr_ty) = match self.lookup_local(name)? {
            LocalEntry::Runtime {
                id,
                ty,
                comptime_val: Some(cv),
            } => {
                let local = &self.locals[id.0 as usize];
                if local.is_var || local.is_param {
                    return None;
                }
                let align = local.align.unwrap_or(1);
                let place = HirExpr {
                    kind: HirExprKind::Local(id),
                    ty,
                    span,
                };
                (ty, cv, align, self.place_ptr_ty(&place, ty, true))
            }
            LocalEntry::Comptime(cv)
                if !self.sema.comptime_only(cv.ty)
                    && !cv.val.refs_comptime_var(&self.sema.heap) =>
            {
                let ptr_ty = self.sema.types.intern_one_ptr(cv.ty, true);
                (cv.ty, cv, 1, ptr_ty)
            }
            _ => return None,
        };
        if matches!(cv.val, ComptimeVal::RuntimeValue) {
            return None;
        }
        let align = self.sema.align_of(ty).max(align) as usize;
        let (bytes, relocs) = self.sema.serialize_value(ty, &cv.val, self.file, span);
        Some(HirExpr {
            kind: HirExprKind::ConstData {
                bytes,
                align,
                relocs,
            },
            ty: ptr_ty,
            span,
        })
    }

    fn lvalue_root_is_runtime_local(&self, expr_id: ExprId) -> bool {
        match &self.sema.files[self.file.0 as usize].ast.expr(expr_id).kind {
            // A comptime-known constant is at a comptime-known address.
            ExprKind::Ident(n) => matches!(
                self.lookup_local(n),
                Some(LocalEntry::Runtime { id, comptime_val, .. })
                    if comptime_val.is_none() || self.locals[id.0 as usize].is_var
            ),
            ExprKind::Field { base, .. }
            | ExprKind::Index { base, .. }
            | ExprKind::Slice { base, .. } => self.lvalue_root_is_runtime_local(*base),
            _ => false,
        }
    }

    /// The result type `target_ty` when it fixes the type of a merge: Zig
    /// coerces each result to a run-time result type.
    fn result_type(&mut self, target_ty: Option<TypeId>) -> Option<TypeId> {
        target_ty.filter(|&t| !self.sema.comptime_only(t))
    }

    /// The type of a merge of results `a` and `b` at `at`: the result type
    /// `target_ty` if it fixes one, else their peer type.
    fn merge_type(&mut self, target_ty: Option<TypeId>, at: Span, a: Peer, b: Peer) -> TypeId {
        self.merge_in(target_ty, at, a, b, false)
    }

    /// `merge_type`, of the values of a destructuring when `elems`.
    fn merge_in(
        &mut self,
        target_ty: Option<TypeId>,
        at: Span,
        a: Peer,
        b: Peer,
        elems: bool,
    ) -> TypeId {
        match self.result_type(target_ty) {
            Some(t) => t,
            None => self.sema.peer_type_in(self.file, at, a, b, elems),
        }
    }

    /// The peer type of `a` and `b`, reported as incompatible at `at`.
    fn peer(&mut self, at: Span, a: Peer, b: Peer) -> TypeId {
        self.sema.peer_type_at(self.file, at, a, b)
    }

    /// The operand `h` of `e` beside an operand of type `other`: a
    /// comptime-known integer takes a float's type whatever its width, as
    /// Zig's `fixed_float` peer strategy admits it.
    fn known_int_operand(&mut self, h: HirExpr, e: ExprId, other: TypeId) -> HirExpr {
        let t = &self.sema.types;
        if !t.is_int(h.ty) || !t.is_float(other) || self.try_eval_comptime(e, None).is_none() {
            return h;
        }
        self.coerce_value(e, h, other)
    }

    /// The literal `v` of the float type `ty`, rounded to its precision.
    fn float_lit(&self, v: F128, ty: TypeId, span: Span) -> HirExpr {
        let kind = HirExprKind::Float(self.sema.round_float(ty, v));
        HirExpr { kind, ty, span }
    }

    fn void_expr(&self, span: Span) -> HirExpr {
        HirExpr {
            kind: HirExprKind::Void,
            ty: TypeId::VOID,
            span,
        }
    }

    fn check_expr(&mut self, expr_id: ExprId, target_ty: Option<TypeId>) -> HirExpr {
        self.check_expr_rl(expr_id, &ResultLoc::of(target_ty))
    }

    /// `expr_id` with the result location `rl`, which a branching
    /// expression passes to its branches and any other takes.
    fn check_expr_rl(&mut self, expr_id: ExprId, rl: &ResultLoc) -> HirExpr {
        let passes = self.passes_result(expr_id, rl);
        if let ResultLoc::Ref(t) = rl
            && !passes
        {
            let span = self.sema.files[self.file.0 as usize].ast.expr(expr_id).span;
            return self.check_unary(UnaryOp::AddrOf, expr_id, *t, span);
        }
        if let Some(slot) = self.decl_places.remove(&expr_id) {
            let span = self.sema.files[self.file.0 as usize].ast.expr(expr_id).span;
            return self.decl_place_hir(slot, span);
        }
        match rl {
            ResultLoc::Destructure(tys) if !passes => self.check_destructured(expr_id, tys),
            ResultLoc::Discard if passes => {
                let h = self.check_expr_kind(expr_id, rl);
                self.discard_value(h)
            }
            ResultLoc::Discard => {
                let h = self.check_expr_kind(expr_id, &ResultLoc::None);
                let span = self.expr_span(expr_id);
                self.sema.ensure_result_non_error(self.file, span, h.ty);
                self.discard_value(h)
            }
            _ => self.check_expr_kind(expr_id, rl),
        }
    }

    /// Whether `expr_id` passes the result location `rl` to its branches:
    /// an `if` with an `else`, a `switch`, a labeled block, and a loop pass
    /// any; a `catch`, `orelse`, and an `if` with no `else` pass a result
    /// type or a discard.
    fn passes_result(&self, expr_id: ExprId, rl: &ResultLoc) -> bool {
        let discard = !matches!(rl, ResultLoc::Ref(_) | ResultLoc::Destructure(_));
        match &self.sema.files[self.file.0 as usize].ast.expr(expr_id).kind {
            ExprKind::If { else_expr, .. } => discard || else_expr.is_some(),
            ExprKind::Switch { .. }
            | ExprKind::Block { label: Some(_), .. }
            | ExprKind::While { .. }
            | ExprKind::For { .. } => true,
            ExprKind::Catch { .. } => discard,
            ExprKind::Binary {
                op: BinaryOp::Orelse,
                ..
            } => discard,
            _ => false,
        }
    }

    /// `h` as a statement of type `void` whose value is discarded.
    fn discard_value(&mut self, h: HirExpr) -> HirExpr {
        let span = h.span;
        match h.ty {
            TypeId::VOID | TypeId::NORETURN => h,
            t if self.sema.comptime_only(t) => self.void_expr(span),
            _ => HirExpr {
                kind: HirExprKind::Block(HirBlock {
                    label: None,
                    stmts: vec![HirStmt::Expr(h)],
                    result: None,
                    ty: TypeId::VOID,
                    span,
                }),
                ty: TypeId::VOID,
                span,
            },
        }
    }

    /// The branch value or `break` operand `value` of a destructuring with
    /// the element result types `tys`, as a tuple: a tuple literal takes
    /// them, and with every target typed each element has its target's
    /// type, as Zig stores it to the target.
    fn check_destructured(&mut self, value: ExprId, tys: &[Option<TypeId>]) -> HirExpr {
        let expr = self.sema.files[self.file.0 as usize].ast.expr(value);
        let h = match expr.kind.clone() {
            ExprKind::Init { ty: None, fields }
                if fields.len() == tys.len()
                    && fields.iter().all(|f| matches!(f, InitField::Positional(_))) =>
            {
                self.check_anon_init(&fields, tys, expr.span)
            }
            _ => self.check_expr_kind(value, &ResultLoc::None),
        };
        self.destructure_elems(value, h, tys)
    }

    fn check_expr_kind(&mut self, expr_id: ExprId, rl: &ResultLoc) -> HirExpr {
        let target_ty = rl.ty();
        let expr = self.sema.files[self.file.0 as usize]
            .ast
            .expr(expr_id)
            .clone();
        let span = expr.span;
        // A load through a pointer into a `comptime var` is at comptime.
        if self.through_comptime_var_ptr(expr_id)
            && let Some(cv) = self.eval_comptime_live(expr_id, target_ty)
        {
            return self.comptime_to_hir(cv, target_ty, span);
        }

        match expr.kind {
            ExprKind::IntLit(v) => {
                let ty = match target_ty {
                    Some(t) if self.sema.types.is_int(t) || self.sema.types.is_float(t) => t,
                    _ => TypeId::COMPTIME_INT,
                };
                if self.sema.types.is_float(ty) {
                    let lit = self.sema.int_lit(self.file, span, v, TypeId::COMPTIME_INT);
                    match lit {
                        Some(cv) => self.comptime_to_hir(cv, Some(ty), span),
                        None => self.void_expr(span),
                    }
                } else {
                    match self.sema.int_lit(self.file, span, v, ty) {
                        Some(cv) => self.comptime_to_hir(cv, None, span),
                        None => self.void_expr(span),
                    }
                }
            }
            ExprKind::BigIntLit(limbs) => {
                let v = ComptimeVal::from_big(BigInt::from_limbs(&limbs));
                let cv = TypedComptime::new(TypeId::COMPTIME_INT, v);
                let target =
                    target_ty.filter(|&t| self.sema.types.is_int(t) || self.sema.types.is_float(t));
                self.comptime_to_hir(cv, target, span)
            }
            ExprKind::FloatLit(v) => {
                let ty = match target_ty {
                    Some(t) if self.sema.types.is_float(t) => t,
                    _ => TypeId::COMPTIME_FLOAT,
                };
                self.float_lit(v, ty, span)
            }
            ExprKind::CharLit(c) => {
                let cv = TypedComptime::new(TypeId::COMPTIME_INT, ComptimeVal::Int(i128::from(c)));
                let target = target_ty.filter(|&t| self.sema.types.is_int(t));
                self.comptime_to_hir(cv, target, span)
            }
            ExprKind::StringLit(bytes) => {
                let len = bytes.len() as u64;
                let arr_ty = self
                    .sema
                    .types
                    .intern_array(len, TypeId::U8, Some(Sentinel::ZERO));
                let ptr_ty = self.sema.types.intern_one_ptr(arr_ty, true);
                let mut data = bytes;
                data.push(0);
                let raw = HirExpr {
                    kind: HirExprKind::ConstData {
                        bytes: data,
                        align: 1,
                        relocs: Vec::new(),
                    },
                    ty: ptr_ty,
                    span,
                };
                if let Some(tt) = target_ty {
                    self.coerce_hir(raw, tt)
                } else {
                    raw
                }
            }
            ExprKind::Unreachable => HirExpr {
                kind: HirExprKind::Unreachable,
                ty: TypeId::NORETURN,
                span,
            },
            ExprKind::EnumLiteral(name) => {
                let lit = HirExpr {
                    kind: HirExprKind::EnumLiteral(name),
                    ty: TypeId::ENUM_LITERAL,
                    span,
                };
                match target_ty {
                    Some(tt) => self.coerce_enum_literal(lit, tt),
                    None => lit,
                }
            }
            ExprKind::ErrorValue(name) => {
                let code = self.sema.intern_error(&name);
                let es = self.sema.types.intern_error_set(vec![name]);
                let raw = HirExpr {
                    kind: HirExprKind::ErrorCode(code),
                    ty: es,
                    span,
                };
                match target_ty {
                    Some(tt) => self.coerce_value(expr_id, raw, tt),
                    None => raw,
                }
            }
            ExprKind::Ident(name) => {
                if let Some(b) = self.sema.bare_primitive(self.file, expr_id, &name) {
                    return self.binding_to_hir(b, target_ty, span);
                }
                if let Some(entry) = self.lookup_local(&name) {
                    return match entry {
                        LocalEntry::Runtime {
                            id,
                            comptime_val: Some(cv),
                            ..
                        } if !self.locals[id.0 as usize].is_var
                            && let Some(g) = self.local_const_global(id, &cv, target_ty, span) =>
                        {
                            g
                        }
                        LocalEntry::Runtime { id, ty, .. } => HirExpr {
                            kind: HirExprKind::Local(id),
                            ty,
                            span,
                        },
                        LocalEntry::Comptime(cv) => self.comptime_to_hir(cv, target_ty, span),
                        LocalEntry::ComptimeVar { slot, ty } => {
                            let val = self
                                .sema
                                .heap
                                .read_slot(slot)
                                .cloned()
                                .unwrap_or(ComptimeVal::Undef);
                            self.comptime_to_hir(TypedComptime::new(ty, val), target_ty, span)
                        }
                    };
                }
                if let Some(binding) = self.sema.lookup_lexical(self.cid, &name) {
                    if let DeclBinding::Comptime(cv) = &binding
                        && let Some(g) = self.const_global_expr(cv, Some(&name), target_ty, span)
                    {
                        return g;
                    }
                    return self.binding_to_hir(binding, target_ty, span);
                }
                if !self.sema.declared_lexically(self.cid, &name) {
                    self.sema.unresolved_name(self.file, span, &name);
                }
                self.void_expr(span)
            }
            ExprKind::Comptime(inner) => match self.check_comptime_transfer(inner) {
                Some(h) => h,
                None => match self.eval_comptime_checked_flow(inner, target_ty, span) {
                    Some((cv, true)) => self.comptime_return(cv, span),
                    Some((cv, false)) => self.comptime_to_hir(cv, target_ty, span),
                    None => self.void_expr(span),
                },
            },
            ExprKind::NoSuspend(inner) | ExprKind::Resume(inner) => {
                self.check_expr(inner, target_ty)
            }
            ExprKind::Suspend(_) => self.void_expr(span),
            ExprKind::Unary { op, operand } => self.check_unary(op, operand, target_ty, span),
            ExprKind::Binary { op, lhs, rhs } => self.check_binary(op, lhs, rhs, rl, span),
            ExprKind::Try(inner) => self.check_try(inner, target_ty, span),
            ExprKind::Catch { lhs, capture, rhs } => self.check_catch(
                lhs,
                capture.as_ref().map(|c| c.name.as_str()),
                rhs,
                rl,
                span,
            ),
            ExprKind::Field {
                base,
                name,
                name_at,
            } => self.check_field(base, (&name, name_at), target_ty, span),
            ExprKind::Deref(base) => {
                let b = self.check_expr(base, None);
                let b = self.slice_array_pointer(base, b);
                let child = match self.sema.types.get(b.ty).clone() {
                    TypeKind::Pointer(p) if matches!(p.size, PtrSize::One | PtrSize::C) => p.child,
                    TypeKind::Void | TypeKind::NoReturn | TypeKind::Generic => b.ty,
                    kind => {
                        let what = match kind {
                            TypeKind::Pointer(p) if p.size == PtrSize::Slice => {
                                "index syntax required for slice type"
                            }
                            TypeKind::Pointer(_) => {
                                "index syntax required for unknown-length pointer type"
                            }
                            _ => "cannot dereference non-pointer type",
                        };
                        let name = self.sema.types.type_name(b.ty);
                        self.sema.err(self.file, span, format!("{what} `{name}`"));
                        return self.void_expr(span);
                    }
                };
                // A load resolves the layout of what it reads, as Zig's
                // `analyzeLoad`; one of a comptime-only type is comptime-known.
                self.sema.ensure_type_laid_out(child);
                if child != b.ty && self.sema.comptime_only(child) {
                    if let Some(cv) = self.try_eval_comptime(expr_id, None) {
                        return self.comptime_to_hir(cv, None, span);
                    }
                    let (cn, pn) = (
                        self.sema.types.type_name(child),
                        self.sema.types.type_name(b.ty),
                    );
                    let note = (b.span, format!("pointer of type `{pn}` is runtime-known"));
                    let msg = format!("cannot load comptime-only type `{cn}`");
                    self.sema.err_with_notes(self.file, span, &msg, vec![note]);
                    return self.void_expr(span);
                }
                HirExpr {
                    kind: HirExprKind::Deref(Box::new(b)),
                    ty: child,
                    span,
                }
            }
            ExprKind::UnwrapOptional(base) => {
                // A payload of a comptime-only type has no run-time value: a
                // comptime-known optional decides the unwrap, as Zig's
                // `zirOptionalPayload`.
                if let Some(cv) = self.try_eval_comptime(base, None)
                    && let TypeKind::Optional(payload) = *self.sema.types.get(cv.ty)
                    && self.sema.comptime_only(payload)
                {
                    match cv.val {
                        ComptimeVal::Optional(Some(v)) => {
                            let v = TypedComptime::new(payload, *v);
                            return self.comptime_to_hir(v, target_ty, span);
                        }
                        ComptimeVal::Optional(None) => {
                            return HirExpr {
                                kind: HirExprKind::FailedCheck(PanicFn::UnwrapNull),
                                ty: TypeId::NORETURN,
                                span,
                            };
                        }
                        _ => {}
                    }
                }
                let b = self.check_expr(base, None);
                let inner_ty = match self.sema.types.get(b.ty) {
                    TypeKind::Optional(c) => *c,
                    _ => return b,
                };
                HirExpr {
                    kind: HirExprKind::OptionalUnwrap {
                        base: Box::new(b),
                        checked: true,
                    },
                    ty: inner_ty,
                    span,
                }
            }
            ExprKind::Index { base, index } => {
                let mut b = self.check_expr(base, None);
                // A single-item pointer to a tuple or a vector indexes its pointee.
                let mut through_ptr = false;
                if let TypeKind::Pointer(p) = self.sema.types.get(b.ty).clone()
                    && p.size == PtrSize::One
                {
                    self.sema.ensure_type_laid_out(p.child);
                    if matches!(self.sema.types.get(p.child), TypeKind::Struct(s) if s.is_tuple)
                        || matches!(self.sema.types.get(p.child), TypeKind::Vector(_))
                    {
                        let kind = HirExprKind::Deref(Box::new(b));
                        b = HirExpr {
                            kind,
                            ty: p.child,
                            span,
                        };
                        through_ptr = true;
                    }
                }
                self.sema.ensure_fields(b.ty);
                // A tuple's fields have their own types and comptime fields have no
                // storage, so its index is a comptime-known field number.
                if let TypeKind::Struct(s) = self.sema.types.get(b.ty).clone()
                    && s.is_tuple
                {
                    let len = s.fields.len();
                    let Some(cv) = self.try_eval_comptime(index, Some(TypeId::USIZE)) else {
                        self.sema.err(
                            self.file,
                            span,
                            "a tuple index must be a comptime-known integer",
                        );
                        return self.void_expr(span);
                    };
                    let Some(i) = self
                        .sema
                        .checked_usize(self.file, index, cv)
                        .and_then(|v| v.as_usize())
                    else {
                        return self.void_expr(span);
                    };
                    if i < len {
                        return self.struct_field_read(b, &s, i, span);
                    }
                    self.sema.err(
                        self.file,
                        span,
                        format!("index {i} outside tuple of length {len}"),
                    );
                    return self.void_expr(span);
                }
                let idx_raw = self.check_expr(index, Some(TypeId::USIZE));
                let known = self
                    .constant_operand(&idx_raw)
                    .and_then(|v| usize::try_from(v.val.as_int()?).ok());
                let mut idx = self.coerce_value(index, idx_raw, TypeId::USIZE);
                if let Some(i) = known
                    && !self
                        .sema
                        .check_array_index(self.file, self.expr_span(index), b.ty, i)
                {
                    return self.void_expr(span);
                }
                // A comptime-known lane index is the constant that addresses
                // the lane as a place.
                if matches!(self.sema.types.get(b.ty), TypeKind::Vector(_))
                    && !matches!(idx.kind, HirExprKind::Int(_))
                    && let Some(k) = self
                        .try_eval_comptime(index, Some(TypeId::USIZE))
                        .and_then(|cv| cv.val.as_int())
                {
                    idx.kind = HirExprKind::Int(k);
                }
                // Zig's `elemVal` reads a lane through a pointer by its address.
                if through_ptr {
                    self.check_lane_index(b.ty, &idx);
                }
                let elem_ty = match self.sema.types.get(b.ty).clone() {
                    TypeKind::Array(a) => a.child,
                    TypeKind::Vector(v) => v.child,
                    TypeKind::Pointer(p) => match self.sema.types.get(p.child) {
                        TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                        _ => p.child,
                    },
                    _ => {
                        if b.ty != TypeId::VOID {
                            let name = self.sema.types.type_name(b.ty);
                            let msg = format!("type `{name}` does not support indexing");
                            self.sema.err(self.file, span, msg);
                        }
                        return self.void_expr(span);
                    }
                };
                // An element of a comptime-only type is comptime-known, as Zig's
                // `elemVal`, which rejects a runtime index.
                if self.sema.comptime_only(elem_ty) {
                    if let Some(cv) = self.try_eval_comptime(expr_id, None) {
                        return self.comptime_to_hir(cv, None, span);
                    }
                    let tn = self.sema.types.type_name(b.ty);
                    let msg = format!(
                        "values of type `{tn}` must be comptime-known, but index value is runtime-known"
                    );
                    self.sema.err(self.file, span, msg);
                    return self.void_expr(span);
                }
                self.elem_hir(b, idx, elem_ty, span)
            }
            ExprKind::Slice {
                base,
                start,
                end,
                sentinel,
            } => self.check_slice(base, start, end, sentinel, span),
            ExprKind::Call {
                callee,
                args,
                lparen,
            } => {
                let inline = self.sema.call_inline.get(&(self.file, expr_id)).copied();
                let pos = CallPos {
                    span,
                    lparen,
                    inline,
                };
                self.check_call(callee, &args, target_ty, pos)
            }
            ExprKind::BuiltinCall { name, args } => {
                self.check_builtin(&name, &args, target_ty, span)
            }
            ExprKind::Init { ty, fields } => self.check_init(ty, &fields, target_ty, span),
            ExprKind::Block { label, stmts } => {
                self.check_block(Label::name_of(&label), &stmts, rl, span)
            }
            ExprKind::If {
                cond,
                capture,
                then_expr,
                else_capture,
                else_expr,
            } => hoist_constant(self.check_if(
                cond,
                capture.as_ref(),
                then_expr,
                else_capture.as_ref(),
                else_expr,
                rl,
                span,
            )),
            ExprKind::While {
                label,
                is_inline,
                cond,
                capture,
                cont,
                body,
                else_capture,
                else_expr,
            } => self.check_while(
                Label::name_of(&label),
                is_inline,
                cond,
                capture.as_ref(),
                cont,
                body,
                else_capture.as_ref(),
                else_expr,
                rl,
                false,
                span,
            ),
            ExprKind::For {
                label,
                is_inline,
                inputs,
                captures,
                body,
                else_expr,
            } => self.check_for(
                Label::name_of(&label),
                is_inline,
                &inputs,
                &captures,
                body,
                else_expr,
                rl,
                false,
                span,
            ),
            ExprKind::Switch {
                label,
                cond,
                prongs,
            } => self.check_switch(Label::name_of(&label), cond, &prongs, rl, span, None),
            ExprKind::Return(val_expr) => self.check_return(val_expr, span),
            ExprKind::Break { label, value } => {
                self.check_break(label.as_deref(), value, false, span)
            }
            ExprKind::Continue { label, value } => {
                self.check_continue(label.as_deref(), value, false, span)
            }
            // Type expressions in value context evaluate at comptime.
            ExprKind::OptionalType(_)
            | ExprKind::PtrType(_)
            | ExprKind::ArrayType { .. }
            | ExprKind::ErrorSet(_)
            | ExprKind::ErrorUnion { .. }
            | ExprKind::InferredErrorUnion(_)
            | ExprKind::FnType(_)
            | ExprKind::AnyFrameType(_)
            | ExprKind::Container { .. } => {
                let env = self.current_comptime_env();
                if let Some(cv) = self
                    .sema
                    .eval_comptime_expr(self.file, self.cid, &env, expr_id, target_ty)
                {
                    self.comptime_to_hir(cv, target_ty, span)
                } else {
                    self.void_expr(span)
                }
            }
            ExprKind::Asm(asm) => self.check_asm(&asm, span),
        }
    }

    fn check_unary(
        &mut self,
        op: UnaryOp,
        operand: ExprId,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        if op == UnaryOp::AddrOf {
            // `&func` is the function's address.
            match self.try_eval_comptime(operand, None) {
                Some(TypedComptime {
                    val: ComptimeVal::FnTemplate(key),
                    ..
                }) => {
                    if let Some(fid) = self.sema.instantiate_concrete(&key, self.site(span)) {
                        let ptr_ty = self.sema.fn_ptr_type(fid);
                        return HirExpr {
                            kind: HirExprKind::FnAddr(fid),
                            ty: ptr_ty,
                            span,
                        };
                    }
                }
                Some(TypedComptime {
                    val: ComptimeVal::ExternFn(eid),
                    ty,
                }) => {
                    return HirExpr {
                        kind: HirExprKind::ExternFnAddr(eid),
                        ty: self.sema.extern_fn_ptr_type(eid, ty),
                        span,
                    };
                }
                _ => {}
            }
            if self.passes_result(operand, &ResultLoc::Ref(None)) {
                return self.check_expr_rl(operand, &ResultLoc::Ref(target_ty));
            }
            let inner_target = self.sema.ref_operand_ty(self.file, operand, target_ty);
            // In Zig, `&rvalue` of a comptime-known non-lvalue (e.g. `&.{ .drain = ... }`,
            // `&[_]u8{1, 2}`) has static lifetime and lives in static constant data.
            if !self.is_place_syntax(operand)
                && let Some(cv) = self.try_eval_comptime(operand, inner_target)
                && !matches!(cv.val, ComptimeVal::RuntimeValue)
            {
                let to = self.sema.ref_value_ty(target_ty, cv.ty).or(inner_target);
                return self.const_data_addr(cv, to, span);
            }
            if let Some(h) = self.check_addr_of_unwrap(operand, span) {
                return h;
            }
            if let Some(h) = self.known_const_addr(operand, span) {
                return h;
            }
            // The address of a part of a `comptime var` is comptime-known.
            if self.stores_into_comptime_var(operand) {
                let slots = self.current_comptime_slots();
                let addr = (self.sema).eval_comptime_addr_of(self.file, self.cid, slots, operand);
                if let Some(cv) = addr {
                    return self.comptime_to_hir(cv, None, span);
                }
            }
            // A comptime-only value has no run-time place.
            if let Some(cv) = self.try_eval_comptime(operand, inner_target)
                && !matches!(cv.val, ComptimeVal::RuntimeValue)
                && self.sema.comptime_only(cv.ty)
            {
                return self.const_data_addr(cv, inner_target, span);
            }
            // A container-level constant is one object, as Zig's `decl_ref`:
            // its places are in the global its comptime address lowers to.
            let decl_root = self.const_decl_place_root(operand);
            let inner = match decl_root {
                Some((root, slot)) if root == operand => self.decl_place_hir(slot, span),
                root => {
                    if let Some((root, slot)) = root {
                        self.decl_places.insert(root, slot);
                    }
                    let inner = self.check_place_expr(operand, inner_target);
                    if let Some((root, _)) = root {
                        self.decl_places.remove(&root);
                    }
                    inner
                }
            };
            // A branch that does not complete yields no place.
            if inner.ty == TypeId::NORETURN {
                return inner;
            }
            // A value that is not a place takes the pointer's child type.
            let inner = match self.sema.ref_value_ty(target_ty, inner.ty) {
                Some(t) if !self.is_place_syntax(operand) => self.coerce_value(operand, inner, t),
                _ => inner,
            };
            let child_ty = inner.ty;
            self.check_vector_lane_place(&inner);
            let ptr_ty = self.place_ptr_ty(&inner, child_ty, false);
            return HirExpr {
                kind: HirExprKind::AddrOf(Box::new(inner)),
                ty: ptr_ty,
                span,
            };
        }
        if matches!(op, UnaryOp::Neg | UnaryOp::NegWrap)
            && let Some(v) = self.sema.int_lit_value(self.file, operand)
            && target_ty.is_none_or(|t| !self.sema.types.is_float(t))
        {
            return match self.sema.neg_int_lit(self.file, span, v, target_ty) {
                Some(cv) => self.comptime_to_hir(cv, None, span),
                None => self.void_expr(span),
            };
        }
        // A comptime-known `comptime_int` negates exactly: its run-time form
        // past i128::MAX is a `u128`.
        if matches!(op, UnaryOp::Neg | UnaryOp::NegWrap)
            && let Some(cv) = self.try_eval_comptime(operand, None)
            && cv.ty == TypeId::COMPTIME_INT
            && let Some(v) = int_value(&self.sema.types, &cv.val, cv.ty)
        {
            let neg = ComptimeVal::from_big(v.neg());
            return self.comptime_to_hir(TypedComptime::new(TypeId::COMPTIME_INT, neg), None, span);
        }
        // The operand has no result type, as AstGen evaluates it.
        let inner = self.check_expr(operand, None);
        if op == UnaryOp::Neg && !self.sema.check_negation(self.file, span, inner.ty) {
            return self.void_expr(span);
        }
        let hop = match op {
            UnaryOp::Not => HirUnaryOp::Not,
            UnaryOp::Neg => HirUnaryOp::Neg,
            UnaryOp::NegWrap => HirUnaryOp::NegWrap,
            UnaryOp::BitNot => HirUnaryOp::BitNot,
            UnaryOp::AddrOf => unreachable!(),
        };
        // Fold literal unary negation/not directly so comptime_int/comptime_float
        // literals keep their exact constant value during coercion.
        match (hop, &inner.kind) {
            (
                HirUnaryOp::Neg | HirUnaryOp::NegWrap,
                HirExprKind::Int(_) | HirExprKind::WideInt(_),
            ) => {
                let v = literal_val(&inner.kind)
                    .and_then(|v| int_value(&self.sema.types, &v, inner.ty))
                    .unwrap_or_else(|| BigInt::from_i128(0));
                let wrap = hop == HirUnaryOp::NegWrap;
                let Some(r) = int_of_type(&self.sema.types, &v.neg(), inner.ty, wrap) else {
                    self.sema.int_overflow(self.file, span, inner.ty, &v.neg());
                    return HirExpr {
                        kind: HirExprKind::Int(0),
                        ty: inner.ty,
                        span,
                    };
                };
                return self.comptime_to_hir(TypedComptime::new(inner.ty, r), None, span);
            }
            (HirUnaryOp::Neg | HirUnaryOp::NegWrap, HirExprKind::Float(v)) => {
                return HirExpr {
                    kind: HirExprKind::Float(-*v),
                    ty: inner.ty,
                    span,
                };
            }
            (HirUnaryOp::BitNot, HirExprKind::Int(_) | HirExprKind::WideInt(_)) => {
                let r = literal_val(&inner.kind)
                    .and_then(|v| int_value(&self.sema.types, &v, inner.ty))
                    .and_then(|v| int_of_type(&self.sema.types, &v.not(), inner.ty, true))
                    .unwrap_or(ComptimeVal::Int(0));
                return self.comptime_to_hir(TypedComptime::new(inner.ty, r), None, span);
            }
            (HirUnaryOp::Not, HirExprKind::Bool(b)) => {
                return HirExpr {
                    kind: HirExprKind::Bool(!*b),
                    ty: TypeId::BOOL,
                    span,
                };
            }
            _ => {}
        }
        let is_vector = matches!(self.sema.types.get(inner.ty), TypeKind::Vector(_));
        let rty = if hop == HirUnaryOp::Not && !is_vector {
            TypeId::BOOL
        } else {
            inner.ty
        };
        HirExpr {
            kind: HirExprKind::Unary {
                op: hop,
                operand: Box::new(inner),
            },
            ty: rty,
            span,
        }
    }

    fn binding_to_hir(
        &mut self,
        binding: DeclBinding,
        target_ty: Option<TypeId>,
        span: Span,
    ) -> HirExpr {
        match binding {
            DeclBinding::Comptime(cv) => self.comptime_to_hir(cv, target_ty, span),
            DeclBinding::Global { id, ty, .. } => HirExpr {
                kind: HirExprKind::Global(id),
                ty,
                span,
            },
            DeclBinding::ExternFn { id, ty } => HirExpr {
                kind: HirExprKind::ExternFnAddr(id),
                ty,
                span,
            },
            DeclBinding::FnTemplate(key) => {
                // If target expects a function pointer, instantiate with zero comptime args.
                if let Some(tt) = target_ty
                    && let TypeKind::Pointer(p) = self.sema.types.get(tt).clone()
                    && matches!(self.sema.types.get(p.child), TypeKind::Fn(_))
                    && let Some(fid) = self.sema.instantiate_concrete(&key, self.site(span))
                {
                    return HirExpr {
                        kind: HirExprKind::FnAddr(fid),
                        ty: tt,
                        span,
                    };
                }
                // Otherwise instantiate directly if non-generic.
                if let Some(fid) = self.sema.instantiate_concrete(&key, self.site(span)) {
                    let pty = self.sema.fn_ptr_type(fid);
                    return HirExpr {
                        kind: HirExprKind::FnAddr(fid),
                        ty: pty,
                        span,
                    };
                }
                self.void_expr(span)
            }
        }
    }

    /// The amount `r` of a saturating shift of `lty`, as Zig's `zirShl`: a
    /// comptime-known amount takes the smallest unsigned type that holds the
    /// bit count, clamped to it, and a run-time amount must be unsigned.
    fn saturating_shift_amount(&mut self, lty: TypeId, r: HirExpr) -> Option<HirExpr> {
        let types = &self.sema.types;
        let Some((_, bits)) = types.int_info(types.scalar_type(lty)) else {
            return Some(r);
        };
        let span = r.span;
        if r.ty == TypeId::COMPTIME_INT {
            let negative = match &r.kind {
                HirExprKind::Int(v) => (*v < 0).then(|| format!("{v}")),
                HirExprKind::WideInt(v) => v.is_neg().then(|| format!("{v}")),
                _ => None,
            };
            if let Some(v) = negative {
                let msg = format!("shift by negative amount `{v}`");
                self.sema.err(self.file, span, msg);
                return None;
            }
            let n = match r.kind {
                HirExprKind::Int(v) => v.min(i128::from(bits)),
                HirExprKind::WideInt(_) => i128::from(bits),
                _ => return Some(r),
            };
            let width = (u16::BITS - bits.leading_zeros()) as u16;
            let ty = self.sema.types.intern_int(false, width);
            let kind = HirExprKind::Int(n);
            return Some(HirExpr { kind, ty, span });
        }
        let scalar = self.sema.types.scalar_type(r.ty);
        if self
            .sema
            .types
            .int_info(scalar)
            .is_some_and(|(signed, _)| signed)
        {
            let name = self.sema.types.type_name(r.ty);
            self.sema
                .err(self.file, span, format!("shift by signed type `{name}`"));
            return None;
        }
        Some(r)
    }

    fn check_block(
        &mut self,
        label: Option<&str>,
        stmts: &[StmtId],
        rl: &ResultLoc,
        span: Span,
    ) -> HirExpr {
        let lid = label.map(|_| self.sema.fresh_label());
        let mut sc = Scope::new();
        if let (Some(name), Some(id)) = (label, lid) {
            sc.label = Some((String::from(name), id));
            (sc.break_rl, sc.break_ty) = (rl.clone(), rl.ty());
        }
        self.scopes.push(sc);
        let mut hir_stmts = Vec::new();
        let diverged = self.check_block_stmts(stmts, &mut hir_stmts);
        let scope_idx = self.scopes.len() - 1;
        if !diverged {
            self.emit_defers_from(scope_idx, &mut hir_stmts);
        }
        // A labeled block whose end is reachable leaves it as `break :l {}`.
        if let Some(id) = lid.filter(|_| !diverged) {
            let value = self.void_break(scope_idx, span);
            self.scopes[scope_idx].breaks += 1;
            hir_stmts.push(HirStmt::Expr(HirExpr {
                kind: HirExprKind::Break { label: id, value },
                ty: TypeId::NORETURN,
                span,
            }));
        }
        let popped = self.scopes.pop().unwrap();
        self.finish_block(popped, lid, diverged, hir_stmts, span)
    }

    /// The block `lid` whose scope `popped` ended, with statements
    /// `hir_stmts`: a sole `break` that leaves it with a known value is
    /// taken out, as Zig's `resolveAnalyzedBlock` takes the one merge.
    fn finish_block(
        &mut self,
        popped: Scope,
        lid: Option<u32>,
        diverged: bool,
        mut hir_stmts: Vec<HirStmt>,
        span: Span,
    ) -> HirExpr {
        if let Some(id) = lid.filter(|_| popped.breaks == 1) {
            self.sole_break_labels.insert(id);
        }
        // A `break` with no operand leaves the block with `{}`.
        let bty = if lid.is_some() {
            popped
                .break_ty
                .unwrap_or(if diverged && popped.breaks == 0 {
                    TypeId::NORETURN
                } else {
                    TypeId::VOID
                })
        } else if diverged {
            TypeId::NORETURN
        } else {
            TypeId::VOID
        };
        // Zig takes the operand of a sole trailing `break` as the block's
        // value; merged `break`s of a comptime-only type are an error.
        let comptime_ty = matches!(bty, TypeId::COMPTIME_INT | TypeId::COMPTIME_FLOAT);
        if let Some(id) = lid.filter(|_| popped.breaks == 1) {
            if comptime_ty && let Some(v) = sole_trailing_break(&mut hir_stmts, id) {
                let block = HirBlock {
                    label: None,
                    stmts: hir_stmts,
                    result: Some(Box::new(v)),
                    ty: bty,
                    span,
                };
                return HirExpr {
                    kind: HirExprKind::Block(block),
                    ty: bty,
                    span,
                };
            }
            // Elsewhere, the block yields `{}` and its known value follows it.
            if let Some(v) = self.take_sole_break(&mut hir_stmts, id) {
                return followed_by(labeled_void(hir_stmts, id, span), v, span);
            }
        }
        if popped.breaks > 1 && self.sema.comptime_only(bty) {
            self.err_runtime_merge(bty, span, None);
        }
        if let Some(id) = lid
            && bty != TypeId::VOID
            && bty != TypeId::NORETURN
        {
            self.coerce_breaks_in_stmts(&mut hir_stmts, id, bty);
        }
        HirExpr {
            kind: HirExprKind::Block(HirBlock {
                label: lid,
                stmts: hir_stmts,
                result: None,
                ty: bty,
                span,
            }),
            ty: bty,
            span,
        }
    }

    fn unwrap_rls_target(&self, mut ty: Option<TypeId>) -> Option<TypeId> {
        loop {
            match ty.map(|t| self.sema.types.get(t)) {
                Some(TypeKind::ErrorUnion { payload, .. }) => ty = Some(*payload),
                Some(TypeKind::Optional(inner)) => ty = Some(*inner),
                _ => return ty,
            }
        }
    }
}

/// `stmts` in a block labeled `id` that yields `{}`.
fn labeled_void(stmts: Vec<HirStmt>, id: u32, span: Span) -> HirExpr {
    let void_block = HirBlock {
        label: Some(id),
        stmts,
        result: None,
        ty: TypeId::VOID,
        span,
    };
    HirExpr {
        kind: HirExprKind::Block(void_block),
        ty: TypeId::VOID,
        span,
    }
}

/// `e`, which yields `{}`, followed by `v`.
fn followed_by(e: HirExpr, v: HirExpr, span: Span) -> HirExpr {
    let ty = v.ty;
    let block = HirBlock {
        label: None,
        stmts: vec![HirStmt::Expr(e)],
        result: Some(Box::new(v)),
        ty,
        span,
    };
    HirExpr {
        kind: HirExprKind::Block(block),
        ty,
        span,
    }
}

/// The operand of the `break` to `label` that ends `stmts`, taken out.
fn sole_trailing_break(stmts: &mut Vec<HirStmt>, label: u32) -> Option<HirExpr> {
    match stmts.last() {
        Some(HirStmt::Expr(HirExpr {
            kind:
                HirExprKind::Break {
                    label: l,
                    value: Some(_),
                },
            ..
        })) if *l == label => {}
        _ => return None,
    }
    match stmts.pop() {
        Some(HirStmt::Expr(HirExpr {
            kind: HirExprKind::Break { value: Some(v), .. },
            ..
        })) => Some(*v),
        _ => None,
    }
}

/// The value of the `bool` condition `e` when analysis folded it: a literal,
/// or a block that evaluates operands for their effects and yields one.
fn known_bool(e: &HirExpr) -> Option<bool> {
    match &e.kind {
        HirExprKind::Bool(b) => Some(*b),
        HirExprKind::Unary {
            op: HirUnaryOp::Not,
            operand,
        } => Some(!known_bool(operand)?),
        HirExprKind::Block(b) if b.label.is_none() => known_bool(b.result.as_deref()?),
        _ => None,
    }
}

/// `value` after the effects of the folded condition `cond`.
fn after_effects(cond: HirExpr, value: HirExpr) -> HirExpr {
    if matches!(cond.kind, HirExprKind::Bool(_)) {
        return value;
    }
    let (ty, span) = (value.ty, value.span);
    let block = HirBlock {
        label: None,
        stmts: vec![HirStmt::Expr(cond)],
        result: Some(Box::new(value)),
        ty,
        span,
    };
    HirExpr {
        kind: HirExprKind::Block(block),
        ty,
        span,
    }
}

/// The value of the number or `bool` literal `kind`.
/// Whether `ty` is `comptime_int` or `comptime_float`.
fn comptime_number(ty: TypeId) -> bool {
    matches!(ty, TypeId::COMPTIME_INT | TypeId::COMPTIME_FLOAT)
}

/// The comptime number literal `e` yields after its control flow: `e`
/// itself, or the result of an unlabeled block that yields one.
fn constant_of(e: &HirExpr) -> Option<&HirExpr> {
    match &e.kind {
        HirExprKind::Comptime(_) => Some(e),
        _ if !comptime_number(e.ty) && e.ty != TypeId::TYPE => None,
        HirExprKind::Int(_) | HirExprKind::WideInt(_) | HirExprKind::Float(_) => Some(e),
        HirExprKind::Block(b) if b.label.is_none() => constant_of(b.result.as_deref()?),
        _ => None,
    }
}

/// Takes out the comptime number `e` yields as its one result, as Zig's
/// block with one merge yields it after its control flow, and leaves `{}`:
/// a literal, an unlabeled block's result, or the one branch of an `if` or
/// `switch` that is not `noreturn`.
fn take_constant(e: &mut HirExpr) -> Option<HirExpr> {
    let span = e.span;
    let c = match &mut e.kind {
        HirExprKind::Comptime(_) => {
            let void = HirExpr {
                kind: HirExprKind::Void,
                ty: TypeId::VOID,
                span,
            };
            return Some(core::mem::replace(e, void));
        }
        _ if !comptime_number(e.ty) && e.ty != TypeId::TYPE => return None,
        HirExprKind::Int(_) | HirExprKind::WideInt(_) | HirExprKind::Float(_) => {
            let void = HirExpr {
                kind: HirExprKind::Void,
                ty: TypeId::VOID,
                span,
            };
            return Some(core::mem::replace(e, void));
        }
        HirExprKind::Block(b) if b.label.is_none() => {
            let c = take_constant(b.result.as_deref_mut()?)?;
            b.ty = TypeId::VOID;
            c
        }
        HirExprKind::If {
            then_expr,
            else_expr: Some(else_expr),
            ..
        } => take_sole_constant([&mut **then_expr, &mut **else_expr])?,
        HirExprKind::Switch {
            cases, else_expr, ..
        } => {
            let bodies = cases.iter_mut().map(|c| &mut c.body);
            take_sole_constant(bodies.chain(else_expr.as_deref_mut()))?
        }
        _ => return None,
    };
    e.ty = TypeId::VOID;
    Some(c)
}

/// `take_constant` over the one of `bodies` that is not `noreturn`.
fn take_sole_constant<'b>(bodies: impl IntoIterator<Item = &'b mut HirExpr>) -> Option<HirExpr> {
    let mut vals = bodies.into_iter().filter(|b| b.ty != TypeId::NORETURN);
    let v = vals.next()?;
    if vals.next().is_some() {
        return None;
    }
    take_constant(v)
}

/// `e` followed by the comptime number it yields as its one result.
fn hoist_constant(mut e: HirExpr) -> HirExpr {
    if constant_of(&e).is_some() {
        return e;
    }
    let Some(c) = take_constant(&mut e) else {
        return e;
    };
    let (ty, span) = (c.ty, e.span);
    let block = HirBlock {
        label: None,
        stmts: vec![HirStmt::Expr(e)],
        result: Some(Box::new(c)),
        ty,
        span,
    };
    HirExpr {
        kind: HirExprKind::Block(block),
        ty,
        span,
    }
}

fn literal_val(kind: &HirExprKind) -> Option<ComptimeVal> {
    Some(match kind {
        HirExprKind::Int(v) => ComptimeVal::Int(*v),
        HirExprKind::WideInt(v) => ComptimeVal::from_big(v.clone()),
        HirExprKind::Bool(b) => ComptimeVal::Bool(*b),
        HirExprKind::Float(f) => ComptimeVal::Float(*f),
        _ => return None,
    })
}
