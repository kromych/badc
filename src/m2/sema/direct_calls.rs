//! Bind direct calls once, before propagating static links through the call graph.

use super::{
    BTreeMap, Callee, ErrorKind, OpenArraySource, ProcId, Sema, Span, TypedArg, TypedAsmArg,
    TypedExpr, TypedExprKind, TypedLValue, TypedLValueKind, TypedSetElem, TypedStmt, TypedStmtKind,
    Vec, format,
};

/// A PIM VAR ADDRESS may refer to a smaller CARDINAL. Such a call needs
/// the procedure's usual ADDRESS operations but four-byte loads and stores
/// on the caller's storage. A widened temporary would break aliasing.
struct DirectCalls<'a> {
    sema: &'a mut Sema,
    originals: usize,
    versions: BTreeMap<(usize, Vec<usize>), ProcId>,
    pending: Vec<(ProcId, Vec<usize>)>,
    narrow: Vec<usize>,
    callees: Vec<ProcId>,
}

impl Sema {
    pub(super) fn bind_direct_calls(&mut self) -> Vec<Vec<ProcId>> {
        let originals = self.procs.len();
        let mut graph = DirectCalls {
            sema: self,
            originals,
            versions: BTreeMap::new(),
            pending: Vec::new(),
            narrow: Vec::new(),
            callees: Vec::new(),
        };
        let mut calls = Vec::with_capacity(originals);
        for i in 0..originals {
            let p = &mut graph.sema.procs[i];
            let mut body = core::mem::take(&mut p.body);
            let mut handler = p.except_body.take();
            graph.statements(&mut body);
            if let Some(block) = &mut handler {
                graph.statements(block);
            }
            let p = &mut graph.sema.procs[i];
            p.body = body;
            p.except_body = handler;
            calls.push(core::mem::take(&mut graph.callees));
        }

        // Queue by original procedure and positions. This handles recursive
        // calls and forwarding without cloning an unfinished procedure.
        while calls.len() - originals < graph.pending.len() {
            let (source, narrow) = &graph.pending[calls.len() - originals];
            let mut p = graph.sema.procs[source.index()].clone();
            graph.narrow.clone_from(narrow);
            p.name = format!("{}.cardinal.{}", p.name, calls.len());
            p.exported = false;
            for &pos in &graph.narrow {
                p.params[pos].ty = graph.sema.types.ty_cardinal;
            }
            graph.statements(&mut p.body);
            if let Some(block) = &mut p.except_body {
                graph.statements(block);
            }
            graph.sema.alloc_proc(p);
            calls.push(core::mem::take(&mut graph.callees));
        }
        calls
    }
}

impl DirectCalls<'_> {
    fn version(&mut self, source: ProcId, positions: Vec<usize>, span: Span) -> ProcId {
        let key = (source.index(), positions);
        if let Some(&id) = self.versions.get(&key) {
            return id;
        }
        // A cycle that permutes parameters can demand exponentially many
        // storage combinations. Bound the number of generated bodies.
        if self.pending.len() >= self.originals.saturating_mul(8).max(256) {
            self.sema.error(
                ErrorKind::Type,
                span,
                "too many distinct VAR ADDRESS storage combinations",
            );
            return source;
        }
        let id = ProcId((self.originals + self.pending.len()) as u32);
        self.pending.push((source, key.1.clone()));
        self.versions.insert(key, id);
        id
    }

    fn is_narrow(&self, lv: &TypedLValue) -> bool {
        matches!(lv.kind, TypedLValueKind::Param { id, is_var: true } if self.narrow.binary_search(&id.index()).is_ok())
    }

    /// Only the lvalue's storage type changes. Its enclosing expression
    /// keeps the declared ADDRESS type for arithmetic and conversions.
    fn scalar(&mut self, lv: &mut TypedLValue) {
        if self.is_narrow(lv) {
            lv.ty = self.sema.types.ty_cardinal;
        } else {
            self.lvalue(lv);
        }
    }

    fn call(&mut self, callee: &mut Callee, args: &mut [TypedArg]) {
        let source = match callee {
            Callee::Direct { proc, .. } if proc.index() >= self.originals => {
                // A call already bound in the template may need yet
                // another parameter narrowed when it forwards a VAR.
                Some(self.pending[proc.index() - self.originals].0)
            }
            Callee::Direct { proc, .. } => Some(*proc),
            Callee::Indirect(e) => {
                self.expression(e);
                None
            }
            _ => None,
        };
        let mut positions = Vec::new();
        let mut site = None;
        for (i, arg) in args.iter_mut().enumerate() {
            match arg {
                TypedArg::Value(e) => self.expression(e),
                TypedArg::Var(lv) => {
                    let Some(id) = source else {
                        self.lvalue(lv);
                        continue;
                    };
                    let proc = &self.sema.procs[id.index()];
                    let formal = &proc.params[i];
                    let t = &self.sema.types;
                    if formal.ty != t.ty_cardinal && formal.ty != t.ty_address {
                        self.lvalue(lv);
                        continue;
                    }
                    let specialize = formal.ty == t.ty_address
                        && (self.is_narrow(lv) || t.narrow_address_var(formal.ty, lv.ty));
                    if specialize {
                        if !proc.defined || formal.captured {
                            self.sema.error(
                                ErrorKind::Type,
                                lv.span,
                                "VAR ADDRESS needs a known, noncaptured parameter to alias CARDINAL storage",
                            );
                        } else {
                            positions.push(i);
                            site = Some((id, lv.span));
                        }
                    }
                    self.scalar(lv);
                }
                TypedArg::OpenArray { source, .. } => match source {
                    OpenArraySource::LValue(lv) | OpenArraySource::OpenParam(lv) => self.lvalue(lv),
                    OpenArraySource::TempExpr(e) => self.expression(e),
                    OpenArraySource::StringLit(_) => {}
                },
            }
        }
        if let Callee::Direct { proc, .. } = callee {
            if let Some((source, span)) = site {
                *proc = self.version(source, positions, span);
            }
            self.callees.push(*proc);
        }
    }

    fn statements(&mut self, stmts: &mut [TypedStmt]) {
        for s in stmts {
            match &mut s.kind {
                TypedStmtKind::Assign { target, value } => {
                    self.scalar(target);
                    self.expression(value);
                }
                TypedStmtKind::Call { callee, args, .. } => {
                    self.call(callee, args);
                }
                TypedStmtKind::If {
                    cond,
                    then_body,
                    elsifs,
                    else_body,
                } => {
                    self.expression(cond);
                    self.statements(then_body);
                    for (c, b) in elsifs {
                        self.expression(c);
                        self.statements(b);
                    }
                    if let Some(eb) = else_body {
                        self.statements(eb);
                    }
                }
                TypedStmtKind::Case {
                    expr,
                    branches,
                    else_body,
                } => {
                    self.expression(expr);
                    for br in branches {
                        self.statements(&mut br.body);
                    }
                    if let Some(eb) = else_body {
                        self.statements(eb);
                    }
                }
                TypedStmtKind::While { cond, body } => {
                    self.expression(cond);
                    self.statements(body);
                }
                TypedStmtKind::Repeat { body, until } => {
                    self.statements(body);
                    self.expression(until);
                }
                TypedStmtKind::Loop { body } => self.statements(body),
                TypedStmtKind::For {
                    var,
                    start,
                    end,
                    body,
                    ..
                } => {
                    self.lvalue(var);
                    self.expression(start);
                    self.expression(end);
                    self.statements(body);
                }
                TypedStmtKind::With { target, body, .. } => {
                    self.lvalue(target);
                    self.statements(body);
                }
                TypedStmtKind::Return(Some(e)) | TypedStmtKind::Halt(Some(e)) => {
                    self.expression(e);
                }
                TypedStmtKind::Inc { target, amount } | TypedStmtKind::Dec { target, amount } => {
                    self.scalar(target);
                    if let Some(a) = amount {
                        self.expression(a);
                    }
                }
                TypedStmtKind::Incl { target, elem, .. }
                | TypedStmtKind::Excl { target, elem, .. } => {
                    self.lvalue(target);
                    self.expression(elem);
                }
                TypedStmtKind::MemFill { addr, val, len } => {
                    self.expression(addr);
                    self.expression(val);
                    self.expression(len);
                }
                TypedStmtKind::Seq(stmts) => {
                    self.statements(stmts);
                }
                TypedStmtKind::Asm { args, .. } => {
                    for a in args {
                        match a {
                            TypedAsmArg::Address(lv) => self.lvalue(lv),
                            TypedAsmArg::Value(e) => self.expression(e),
                        }
                    }
                }
                TypedStmtKind::Exit
                | TypedStmtKind::Retry
                | TypedStmtKind::Return(None)
                | TypedStmtKind::Halt(None) => {}
            }
        }
    }

    fn lvalue(&mut self, lv: &mut TypedLValue) {
        if self.is_narrow(lv) {
            self.sema.error(
                ErrorKind::Type,
                lv.span,
                "the address of a VAR ADDRESS bound to CARDINAL storage cannot escape",
            );
            return;
        }
        match &mut lv.kind {
            TypedLValueKind::Field { base, .. } => self.lvalue(base),
            TypedLValueKind::Index { base, index, .. }
            | TypedLValueKind::OpenIndex { base, index, .. } => {
                self.lvalue(base);
                self.expression(index);
            }
            TypedLValueKind::Deref(e) => self.expression(e),
            _ => {}
        }
    }

    fn expression(&mut self, e: &mut TypedExpr) {
        match &mut e.kind {
            TypedExprKind::Load(lv) => self.scalar(lv),
            TypedExprKind::AddrOf(lv) => self.lvalue(lv),
            TypedExprKind::Call { callee, args } => {
                self.call(callee, args);
            }
            TypedExprKind::Unary { operand, .. }
            | TypedExprKind::Convert { expr: operand, .. }
            | TypedExprKind::BitCast { expr: operand, .. }
            | TypedExprKind::ComplexRe(operand)
            | TypedExprKind::ComplexIm(operand)
            | TypedExprKind::Abs(operand)
            | TypedExprKind::Cap(operand)
            | TypedExprKind::Odd(operand) => self.expression(operand),
            TypedExprKind::ComplexCtor { re, im } => {
                self.expression(re);
                self.expression(im);
            }
            TypedExprKind::SetShift { set, shift, .. } => {
                self.expression(set);
                self.expression(shift);
            }
            TypedExprKind::Binary { lhs, rhs, .. } => {
                self.expression(lhs);
                self.expression(rhs);
            }
            TypedExprKind::SetCtor { elements, .. } => {
                for el in elements {
                    match el {
                        TypedSetElem::Single(x) => self.expression(x),
                        TypedSetElem::Range(a, b) => {
                            self.expression(a);
                            self.expression(b);
                        }
                    }
                }
            }
            TypedExprKind::RecordCtor { fields } => {
                for (_, _, _, v) in fields {
                    self.expression(v);
                }
            }
            TypedExprKind::ArrayCtor { elements, .. } => {
                for (v, _) in elements {
                    self.expression(v);
                }
            }
            TypedExprKind::Length { source, .. } => match source {
                OpenArraySource::LValue(lv) | OpenArraySource::OpenParam(lv) => {
                    self.lvalue(lv);
                }
                OpenArraySource::TempExpr(e) => self.expression(e),
                OpenArraySource::StringLit(_) => {}
            },
            TypedExprKind::Int(_)
            | TypedExprKind::Real(_)
            | TypedExprKind::Char(_)
            | TypedExprKind::Bool(_)
            | TypedExprKind::Nil
            | TypedExprKind::String(_)
            | TypedExprKind::ConstAggregate(_)
            | TypedExprKind::ProcAddr(_)
            | TypedExprKind::ForeignProcAddr(_)
            | TypedExprKind::OpenHigh(_) => {}
        }
    }
}
