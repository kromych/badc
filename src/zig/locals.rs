//! AstGen's checks on the names, locals and labels of a file: a name that
//! names no local, declaration or primitive (`identifier`, `testDecl`); a
//! local, parameter or capture neither used nor discarded with `_ = x`, one
//! both used and discarded, and a `var` never evaluated by reference
//! (`checkUsed`); a name declared again (`detectLocalShadowing`,
//! `scanContainer`); an unused or redefined label; a discarded switch or
//! error capture; a jump out of a deferred expression; and code after an
//! expression that never yields a value (`reachableExpr`, `blockExprStmts`).

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{AssignOp, BinaryOp, Capture, Label};
use super::ast::{
    AstFile, ContainerMember, DeclKind, DestructureTarget, ExprId, ExprKind, FnDecl, ForInput,
    ParamType, StmtId, StmtKind, SwitchCase, SwitchProng, TestDecl, UnaryOp,
};
use super::diag::{Phase, ZigError, ZigNote};
use super::span::Span;
use super::types::{int_type_name_error, is_primitive_name};

/// How an expression is evaluated, as AstGen's result location.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rl {
    Val,
    /// By reference: the operand of `&`, an assignment's target, the object
    /// of a method call, a pointer capture's operand, or a slice's base.
    Ref,
    /// The right side of `_ = x`.
    Discard,
}

impl Rl {
    /// The result location an operand of a place expression inherits.
    fn place(self) -> Rl {
        if self == Rl::Ref { Rl::Ref } else { Rl::Val }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cat {
    Param,
    Const,
    Var,
    Capture,
    TagCapture,
}

impl Cat {
    fn name(self) -> &'static str {
        match self {
            Cat::Param => "function parameter",
            Cat::Const => "local constant",
            Cat::Var => "local variable",
            Cat::Capture => "capture",
            Cat::TagCapture => "switch tag capture",
        }
    }
}

struct Local<'a> {
    name: &'a str,
    span: Span,
    cat: Cat,
    used: Option<Span>,
    discarded: Option<Span>,
    by_ref: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Block,
    While,
    For,
    Switch,
}

/// A block, loop or switch: its label, and how its result and a `continue`
/// operand are taken.
struct Target<'a> {
    label: Option<&'a Label>,
    kind: Kind,
    used: bool,
    /// An unlabeled `break` or `continue` reaches it: a loop's body, not its
    /// `else`.
    unlabeled: bool,
    rl: Rl,
    cont: Rl,
}

enum Frame<'a> {
    Local(Local<'a>),
    /// The start of a branch or prong: a local named as one before it
    /// shadows that local rather than redeclares it, as past a `Target`.
    Scope,
    /// A container's declarations, which hide the locals outside it.
    Namespace(BTreeMap<&'a str, Span>),
    /// The `defer` or `errdefer` at this place, whose expression is checked.
    Defer(Span),
    Target(Target<'a>),
}

/// Zig 0.17.1's builtins (`BuiltinFn.list`), each with its operand count;
/// `*` for any number.
const BUILTINS: &str = "Enum:4 EnumLiteral:0 FieldType:2 Fn:4 Frame:1 Int:2 Pointer:4 \
    SpirvType:1 Struct:5 This:0 Tuple:1 TypeOf:* Union:5 Vector:2 abs:1 addWithOverflow:2 \
    addrSpaceCast:1 alignCast:1 alignOf:1 as:2 atomicLoad:3 atomicRmw:5 atomicStore:4 \
    backingInt:1 bitCast:1 bitOffsetOf:2 bitReverse:1 bitSizeOf:1 branchHint:1 breakpoint:0 \
    byteSwap:1 cVaArg:2 cVaCopy:1 cVaEnd:1 cVaStart:0 call:3 ceil:1 clz:1 cmpxchgStrong:6 \
    cmpxchgWeak:6 compileError:1 compileLog:* constCast:1 cos:1 ctz:1 \
    disableInstrumentation:0 disableIntrinsics:0 divCeil:2 divExact:2 divFloor:2 divTrunc:2 \
    embedFile:1 enumFromInt:1 errorCast:1 errorFromInt:1 errorName:1 errorReturnTrace:0 exp:1 \
    exp2:1 export:2 extern:2 field:2 fieldParentPtr:2 floatCast:1 floatFromInt:1 floor:1 \
    frame:0 frameAddress:0 fromBackingInt:1 hasDecl:2 hasField:2 import:1 inComptime:0 \
    intCast:1 intFromBool:1 intFromEnum:1 intFromError:1 intFromFloat:1 intFromPtr:1 log:1 \
    log10:1 log2:1 max:* memcpy:2 memmove:2 memset:2 min:* mod:2 mulAdd:4 mulWithOverflow:2 \
    offsetOf:2 panic:1 popCount:1 prefetch:2 ptrCast:1 ptrFromInt:1 reduce:2 rem:2 \
    returnAddress:0 round:1 select:4 setEvalBranchQuota:1 setFloatMode:1 setRuntimeSafety:1 \
    shlExact:2 shlWithOverflow:2 shrExact:2 shuffle:4 sin:1 sizeOf:1 splat:1 sqrt:1 src:0 \
    subWithOverflow:2 tagName:1 tan:1 trap:0 trunc:1 truncate:1 typeInfo:1 typeName:1 \
    unionInit:3 volatileCast:1 wasmMemoryGrow:2 wasmMemorySize:1 workGroupId:1 \
    workGroupSize:1 workItemId:1";

/// AstGen's error for a call of the builtin `name` with `n` operands.
fn builtin_call_error(name: &str, n: usize) -> Option<String> {
    let Some(count) =
        (BUILTINS.split_whitespace()).find_map(|e| e.strip_prefix(name)?.strip_prefix(':'))
    else {
        return Some(format!("invalid builtin function: '@{name}'"));
    };
    let expected: usize = count.parse().ok()?;
    let s = if expected == 1 { "" } else { "s" };
    (expected != n).then(|| format!("expected {expected} argument{s}, found {n}"))
}

/// The errors AstGen reports for the locals of every body in `ast`.
pub(crate) fn check(ast: &AstFile) -> Vec<ZigError> {
    let mut w = Walker {
        ast,
        frames: Vec::new(),
        errors: Vec::new(),
        hint_slot: None,
        failed: false,
    };
    w.members(&ast.root_members, [None, None]);
    w.errors.sort_by_key(|e| e.span.start);
    w.errors
}

struct Walker<'a> {
    ast: &'a AstFile,
    frames: Vec<Frame<'a>>,
    errors: Vec<ZigError>,
    hint_slot: Option<ExprId>,
    /// AstGen stopped at an error that ends the container member it is in.
    failed: bool,
}

fn note(span: Span, message: &str) -> ZigNote {
    ZigNote {
        span,
        file: None,
        message: message.into(),
    }
}

impl<'a> Walker<'a> {
    fn error(&mut self, span: Span, message: String, notes: &[(Span, &str)]) {
        let mut e = ZigError::new(Phase::Parse, span, message);
        e.notes.extend(notes.iter().map(|&(s, m)| note(s, m)));
        self.errors.push(e);
    }

    fn fail(&mut self, span: Span, message: String, notes: &[(Span, &str)]) {
        self.error(span, message, notes);
        self.failed = true;
    }

    fn declare(&mut self, name: &'a str, span: Span, cat: Cat) {
        if name != "_" && !self.failed {
            self.shadowing(name, span, cat);
            self.push_local(name, span, cat);
        }
    }

    fn push_local(&mut self, name: &'a str, span: Span, cat: Cat) {
        self.frames.push(Frame::Local(Local {
            name,
            span,
            cat,
            used: None,
            discarded: None,
            by_ref: false,
        }));
    }

    /// A local named as a local in scope or as a declaration of an
    /// enclosing container.
    fn shadowing(&mut self, name: &str, span: Span, cat: Cat) {
        let mut outer = false;
        let mut found = None;
        for f in self.frames.iter().rev() {
            match f {
                Frame::Local(l) if l.name == name => {
                    let msg = if outer {
                        format!(
                            "{} '{name}' shadows {} from outer scope",
                            cat.name(),
                            l.cat.name()
                        )
                    } else {
                        format!("redeclaration of {} '{name}'", l.cat.name())
                    };
                    found = Some((msg, l.span, "previous declaration here"));
                    break;
                }
                Frame::Namespace(decls) => {
                    if let Some(&decl) = decls.get(name) {
                        let msg = format!("{} shadows declaration of '{name}'", cat.name());
                        found = Some((msg, decl, "declared here"));
                        break;
                    }
                    outer = true;
                }
                Frame::Scope | Frame::Target(_) => outer = true,
                Frame::Local(_) | Frame::Defer(_) => {}
            }
        }
        if let Some((msg, prev, what)) = found {
            self.fail(span, msg, &[(prev, what)]);
        }
    }

    fn capture(&mut self, c: &'a Option<Capture>, cat: Cat) {
        if let Some(c) = c {
            self.declare(&c.name, c.span, cat);
        }
    }

    /// Closes the scopes above `mark`, reporting each local and label they
    /// declared.
    fn close(&mut self, mark: usize) {
        if self.failed {
            self.frames.truncate(mark);
        }
        while self.frames.len() > mark {
            match self.frames.pop() {
                Some(Frame::Local(l)) => self.report(&l),
                Some(Frame::Target(Target {
                    label: Some(l),
                    used: false,
                    kind,
                    ..
                })) => {
                    let kind = match kind {
                        Kind::Block => "block",
                        Kind::While => "while loop",
                        Kind::For => "for loop",
                        Kind::Switch => "switch",
                    };
                    self.error(l.span, format!("unused {kind} label"), &[]);
                }
                _ => {}
            }
        }
    }

    fn report(&mut self, l: &Local) {
        let cat = l.cat.name();
        match (l.used, l.discarded) {
            (None, None) => {
                let msg = format!("unused {cat}");
                self.errors.push(ZigError::new(Phase::Parse, l.span, msg));
                return;
            }
            (Some(used), Some(discard)) => {
                let msg = format!("pointless discard of {cat}");
                let mut e = ZigError::new(Phase::Parse, discard, msg);
                e.notes.push(note(used, "used here"));
                self.errors.push(e);
            }
            _ => {}
        }
        if l.cat == Cat::Var && !l.by_ref {
            let msg = "local variable is never mutated";
            let mut e = ZigError::new(Phase::Parse, l.span, msg);
            e.notes.push(note(l.span, "consider using 'const'"));
            self.errors.push(e);
        }
    }

    /// A bare primitive name names the primitive; any other name, the
    /// innermost local or a declaration of an enclosing container, as
    /// AstGen's `identifier` and `localVarRef`.
    fn ident(&mut self, id: ExprId, name: &str, span: Span, rl: Rl) {
        let bare = !self.ast.quoted_idents.contains(&id);
        if bare && name == "_" {
            let msg = "'_' used as an identifier without @\"_\" syntax";
            return self.fail(span, msg.into(), &[]);
        }
        if bare && is_primitive_name(name) {
            if let Some(msg) = int_type_name_error(name) {
                self.unresolved(span, msg);
            }
            return;
        }
        for f in self.frames.iter_mut().rev() {
            match f {
                Frame::Local(l) if l.name == name => {
                    match rl {
                        Rl::Discard => l.discarded = Some(span),
                        Rl::Val => l.used = Some(span),
                        Rl::Ref => {
                            l.used = Some(span);
                            l.by_ref = true;
                        }
                    }
                    return;
                }
                Frame::Namespace(decls) if decls.contains_key(name) => return,
                _ => {}
            }
        }
        self.unresolved(span, format!("undeclared identifier `{name}`"));
    }

    /// A name that names nothing: an error of name resolution, not syntax.
    fn unresolved(&mut self, span: Span, message: String) {
        self.errors.push(ZigError::new(Phase::Sema, span, message));
        self.failed = true;
    }

    /// Reports `what`, which may not leave a deferred expression, at `span`
    /// inside of one.
    fn in_defer(&mut self, span: Span, what: &str) {
        let outer = self.frames.iter().rev().find_map(|f| match f {
            Frame::Defer(at) => Some(Some(*at)),
            Frame::Namespace(_) => Some(None),
            _ => None,
        });
        if let Some(Some(at)) = outer {
            self.fail_in_defer(span, what, at);
        }
    }

    fn fail_in_defer(&mut self, span: Span, what: &str, at: Span) {
        let msg = format!("{what} defer expression");
        self.fail(span, msg, &[(at, "defer expression here")]);
    }

    /// The result locations of a `break` and a `continue` to `label`, which
    /// is used then, or to the innermost loop. The jump `what` at `span` is
    /// reported when it leaves a deferred expression.
    fn jump(&mut self, label: Option<&str>, span: Span, what: &str) -> (Rl, Rl) {
        for f in self.frames.iter_mut().rev() {
            match f {
                Frame::Defer(at) => {
                    let at = *at;
                    self.fail_in_defer(span, what, at);
                    break;
                }
                Frame::Target(t) => {
                    let hit = match label {
                        Some(name) => t.label.is_some_and(|l| l.name == name),
                        None => t.unlabeled,
                    };
                    if hit {
                        t.used |= label.is_some();
                        return (t.rl, t.cont);
                    }
                }
                Frame::Namespace(_) => break,
                _ => {}
            }
        }
        (Rl::Val, Rl::Val)
    }

    fn target(&mut self, label: &'a Option<Label>, kind: Kind, rl: Rl, cont: Rl) {
        if let Some(l) = label {
            let prev = self.frames.iter().rev().find_map(|f| match f {
                Frame::Target(t) => t.label.filter(|p| p.name == l.name).map(Some),
                Frame::Namespace(_) => Some(None),
                _ => None,
            });
            if let Some(Some(p)) = prev {
                let msg = format!("redefinition of label '{}'", l.name);
                self.fail(l.span, msg, &[(p.span, "previous definition here")]);
            }
        }
        self.frames.push(Frame::Target(Target {
            label: label.as_ref(),
            unlabeled: matches!(kind, Kind::While | Kind::For),
            kind,
            used: false,
            rl,
            cont,
        }));
    }

    /// Whether the syntax of `id` says that it yields no value, as AstGen's
    /// `refIsNoReturn`.
    fn diverts(&self, id: ExprId) -> bool {
        match &self.ast.expr(id).kind {
            ExprKind::Return(_)
            | ExprKind::Break { .. }
            | ExprKind::Continue { .. }
            | ExprKind::Unreachable => true,
            ExprKind::NoSuspend(e) => self.diverts(*e),
            ExprKind::BuiltinCall { name, .. } => {
                matches!(name.as_str(), "panic" | "trap" | "compileError")
            }
            _ => false,
        }
    }

    /// Reports the code at `next`, which only runs after `id`, when `id`
    /// yields no value.
    fn reaches(&mut self, id: ExprId, next: Span) {
        if !self.failed && self.diverts(id) {
            let at = self.ast.expr(id).span;
            let msg = "unreachable code".into();
            self.error(next, msg, &[(at, "control flow is diverted here")]);
        }
    }

    /// Checks that the operands whose value the expression `id` needs yield one.
    fn check_operands(&mut self, id: ExprId) {
        let e = self.ast.expr(id);
        let arg = |args: &[ExprId], i: usize| [args.get(i).copied(), None];
        let (operands, next) = match &e.kind {
            ExprKind::Return(v)
            | ExprKind::Break { value: v, .. }
            | ExprKind::Continue { value: v, .. } => ([*v, None], id),
            ExprKind::Try(v) if !matches!(self.ast.expr(*v).kind, ExprKind::Call { .. }) => {
                ([Some(*v), None], id)
            }
            ExprKind::Catch { lhs, rhs, .. }
            | ExprKind::Binary {
                op: BinaryOp::Orelse,
                lhs,
                rhs,
                ..
            } => ([Some(*lhs), None], *rhs),
            ExprKind::Binary { op, lhs, rhs, .. }
                if !matches!(
                    op,
                    BinaryOp::And | BinaryOp::Or | BinaryOp::Shl | BinaryOp::Shr
                ) =>
            {
                ([Some(*lhs), Some(*rhs)], id)
            }
            ExprKind::BuiltinCall { name, args } => match name.as_str() {
                "as" => (arg(args, 1), id),
                "bitCast" => (arg(args, 0), id),
                "unionInit" => (arg(args, 2), id),
                _ => return,
            },
            _ => return,
        };
        let next = self.ast.expr(next).span;
        for operand in operands.into_iter().flatten() {
            self.reaches(operand, next);
        }
    }

    fn exprs(&mut self, ids: impl IntoIterator<Item = Option<ExprId>>) {
        for e in ids.into_iter().flatten() {
            self.expr(e, Rl::Val);
        }
    }

    fn branch_body(&mut self, id: ExprId, rl: Rl) {
        let first = match &self.ast.expr(id).kind {
            ExprKind::Block { stmts, .. } => {
                stmts.first().and_then(|s| match self.ast.stmt(*s).kind {
                    StmtKind::Expr(e) => Some(e),
                    _ => None,
                })
            }
            _ => None,
        };
        let outer = core::mem::replace(&mut self.hint_slot, first);
        self.expr(id, rl);
        self.hint_slot = outer;
    }

    fn expr(&mut self, id: ExprId, rl: Rl) {
        if self.failed {
            return;
        }
        let ast = self.ast;
        let e = ast.expr(id);
        if let ExprKind::BuiltinCall { name, args } = &e.kind {
            if let Some(msg) = builtin_call_error(name, args.len()) {
                return self.fail(e.span, msg, &[]);
            }
            if name == "branchHint" && self.hint_slot != Some(id) {
                let msg = "'@branchHint' must appear as the first statement in a function or conditional branch";
                return self.fail(e.span, msg.into(), &[]);
            }
        }
        self.check_operands(id);
        match &e.kind {
            ExprKind::Ident(name) => self.ident(id, name, e.span, rl),
            ExprKind::Block { label, stmts } => {
                let mark = self.frames.len();
                self.target(label, Kind::Block, rl.place(), Rl::Val);
                for (i, &s) in stmts.iter().enumerate() {
                    self.stmt(s);
                    let (StmtKind::Expr(e) | StmtKind::NoSuspend(e)) = &ast.stmt(s).kind else {
                        continue;
                    };
                    if let Some(&next) = stmts.get(i + 1) {
                        self.reaches(*e, ast.stmt(next).span);
                    }
                }
                self.close(mark);
            }
            ExprKind::Unary {
                op: UnaryOp::AddrOf,
                operand,
            } => self.expr(*operand, Rl::Ref),
            ExprKind::Return(value) => {
                self.in_defer(e.span, "cannot return from");
                self.exprs([*value]);
            }
            ExprKind::Try(base) => {
                self.in_defer(e.span, "'try' not allowed inside");
                self.expr(*base, rl.place());
            }
            ExprKind::Field { base, .. }
            | ExprKind::UnwrapOptional(base)
            | ExprKind::Comptime(base)
            | ExprKind::NoSuspend(base) => self.expr(*base, rl.place()),
            ExprKind::Index { base, index } => {
                self.expr(*base, rl.place());
                self.expr(*index, Rl::Val);
            }
            ExprKind::Slice {
                base,
                start,
                end,
                sentinel,
            } => {
                self.expr(*base, Rl::Ref);
                self.exprs([Some(*start), *end, *sentinel]);
            }
            ExprKind::Binary {
                op: BinaryOp::And | BinaryOp::Or,
                lhs,
                rhs,
                ..
            } => {
                self.expr(*lhs, Rl::Val);
                self.branch_body(*rhs, Rl::Val);
            }
            ExprKind::Binary {
                op: BinaryOp::Orelse,
                lhs,
                rhs,
                ..
            } => {
                self.expr(*lhs, rl.place());
                self.branch_body(*rhs, rl.place());
            }
            ExprKind::Catch { lhs, capture, rhs } => {
                self.expr(*lhs, rl.place());
                if let Some(c) = capture.as_ref().filter(|c| c.name == "_") {
                    let msg = "discard of error capture; omit it instead".into();
                    self.error(c.span, msg, &[]);
                }
                let mark = self.frames.len();
                self.capture(capture, Cat::Capture);
                self.branch_body(*rhs, rl.place());
                self.close(mark);
            }
            ExprKind::Call { callee, args, .. } => {
                match &ast.expr(*callee).kind {
                    ExprKind::Field { base, .. } => self.expr(*base, Rl::Ref),
                    _ => self.expr(*callee, Rl::Val),
                }
                self.exprs(args.iter().map(|a| Some(*a)));
            }
            ExprKind::BuiltinCall { name, args } if name == "field" && !args.is_empty() => {
                self.expr(args[0], rl.place());
                self.exprs(args[1..].iter().map(|a| Some(*a)));
            }
            ExprKind::If { .. } => self.if_chain(id, rl),
            ExprKind::While {
                label,
                cond,
                capture,
                cont,
                body,
                else_capture,
                else_expr,
                ..
            } => {
                let by_ref = capture.as_ref().is_some_and(|c| c.is_ptr);
                self.expr(*cond, if by_ref { Rl::Ref } else { Rl::Val });
                let mark = self.frames.len();
                self.target(label, Kind::While, rl.place(), Rl::Val);
                let inner = self.frames.len();
                self.capture(capture, Cat::Capture);
                self.exprs([*cont]);
                self.branch_body(*body, Rl::Val);
                self.close(inner);
                if let Some(e) = else_expr {
                    self.loop_else(mark);
                    self.branch(else_capture, *e, rl);
                }
                self.close(mark);
            }
            ExprKind::For {
                label,
                inputs,
                captures,
                body,
                else_expr,
                ..
            } => {
                for input in inputs {
                    match input {
                        ForInput::Expr(e) => self.expr(*e, Rl::Val),
                        ForInput::Range { start, end } => self.exprs([Some(*start), *end]),
                    }
                }
                let mark = self.frames.len();
                self.target(label, Kind::For, rl.place(), Rl::Val);
                let inner = self.frames.len();
                for c in captures {
                    self.declare(&c.name, c.span, Cat::Capture);
                }
                self.branch_body(*body, Rl::Val);
                self.close(inner);
                if let Some(e) = else_expr {
                    self.loop_else(mark);
                    self.branch_body(*e, rl.place());
                }
                self.close(mark);
            }
            ExprKind::Switch {
                label,
                cond,
                prongs,
            } => {
                let by_ref = prongs
                    .iter()
                    .any(|p| p.capture.as_ref().is_some_and(|c| c.is_ptr));
                let operand = if by_ref { Rl::Ref } else { Rl::Val };
                self.expr(*cond, operand);
                let outer = self.frames.len();
                self.target(label, Kind::Switch, rl.place(), operand);
                for p in prongs {
                    for c in &p.cases {
                        match c {
                            SwitchCase::Single(e) => self.expr(*e, Rl::Val),
                            SwitchCase::Range(a, b) => self.exprs([Some(*a), Some(*b)]),
                            SwitchCase::Unnamed => {}
                        }
                    }
                    self.prong_discards(p);
                    let mark = self.frames.len();
                    self.frames.push(Frame::Scope);
                    self.capture(&p.capture, Cat::Capture);
                    self.capture(&p.tag_capture, Cat::TagCapture);
                    self.branch_body(p.body, rl.place());
                    self.close(mark);
                }
                self.close(outer);
            }
            ExprKind::Break { label, value } => {
                let (rl, _) = self.jump(label.as_deref(), e.span, "cannot break out of");
                if let Some(v) = value {
                    self.expr(*v, rl);
                }
            }
            ExprKind::Continue { label, value } => {
                let (_, rl) = self.jump(label.as_deref(), e.span, "cannot continue out of");
                if let Some(v) = value {
                    self.expr(*v, rl);
                }
            }
            ExprKind::Container {
                backing_ty,
                union_tag,
                members,
                ..
            } => {
                let tag = match union_tag {
                    super::ast::UnionTag::Explicit(t) => Some(*t),
                    _ => None,
                };
                self.members(members, [*backing_ty, tag]);
            }
            ExprKind::Asm(a) => {
                self.expr(a.template, Rl::Val);
                for o in &a.outputs {
                    if let Some(t) = o.target {
                        self.expr(t, Rl::Ref);
                    }
                    self.exprs([o.ret_ty]);
                }
                self.exprs(a.inputs.iter().map(|i| Some(i.expr)));
            }
            _ => {
                let mut kids = Vec::new();
                ast.child_exprs(id, &mut kids);
                self.exprs(kids.into_iter().map(Some));
            }
        }
    }

    /// The parser accepts arbitrarily long `else if` chains. Keep the
    /// enclosing `else` captures on the scope stack until the last arm,
    /// without a recursive call for each link.
    fn if_chain(&mut self, mut id: ExprId, rl: Rl) {
        let mark = self.frames.len();
        while !self.failed {
            let ExprKind::If {
                cond,
                capture,
                then_expr,
                else_capture,
                else_expr,
            } = &self.ast.expr(id).kind
            else {
                self.branch_body(id, rl.place());
                break;
            };
            let by_ref = capture.as_ref().is_some_and(|c| c.is_ptr);
            self.expr(*cond, if by_ref { Rl::Ref } else { Rl::Val });
            self.branch(capture, *then_expr, rl);
            let Some(next) = else_expr else { break };
            self.open_branch(else_capture);
            id = *next;
        }
        self.close(mark);
    }

    /// The loop target at `mark` while its `else` is analyzed: a `break` to
    /// its label reaches it, an unlabeled one the loop around it, as
    /// AstGen's `whileExpr` and `forExpr` scope the `else`.
    fn loop_else(&mut self, mark: usize) {
        if let Some(Frame::Target(t)) = self.frames.get_mut(mark) {
            t.unlabeled = false;
        }
    }

    fn open_branch(&mut self, capture: &'a Option<Capture>) {
        self.frames.push(Frame::Scope);
        self.capture(capture, Cat::Capture);
    }

    /// A branch of an `if` or a `while`'s `else`, with its capture in scope.
    fn branch(&mut self, capture: &'a Option<Capture>, body: ExprId, rl: Rl) {
        let mark = self.frames.len();
        self.open_branch(capture);
        self.branch_body(body, rl.place());
        self.close(mark);
    }

    fn stmt(&mut self, id: StmtId) {
        if self.failed {
            return;
        }
        let ast = self.ast;
        match &ast.stmt(id).kind {
            StmtKind::VarDecl(v) => {
                self.exprs([v.ty, v.align, v.addrspace, v.linksection, v.init]);
                if let Some(e) = v.init {
                    self.reaches(e, ast.stmt(id).span);
                }
                let cat = if v.is_const { Cat::Const } else { Cat::Var };
                self.declare(&v.name, v.name_span, cat);
            }
            StmtKind::Destructure { targets, value, .. } => {
                self.expr(*value, Rl::Val);
                self.reaches(*value, ast.stmt(id).span);
                for t in targets {
                    match t {
                        DestructureTarget::VarDecl {
                            is_const,
                            name,
                            name_span,
                            ty,
                            align,
                            ..
                        } => {
                            self.exprs([*ty, *align]);
                            let cat = if *is_const { Cat::Const } else { Cat::Var };
                            self.declare(name, *name_span, cat);
                        }
                        DestructureTarget::Expr(e) if self.is_discard(*e) => {}
                        DestructureTarget::Expr(e) => self.expr(*e, Rl::Ref),
                    }
                }
            }
            StmtKind::Assign { lhs, op, rhs } => {
                if *op == AssignOp::Assign && self.is_discard(*lhs) {
                    self.expr(*rhs, Rl::Discard);
                } else {
                    self.expr(*lhs, Rl::Ref);
                    self.expr(*rhs, Rl::Val);
                }
            }
            StmtKind::Expr(e) | StmtKind::Comptime(e) | StmtKind::NoSuspend(e) => {
                self.expr(*e, Rl::Val)
            }
            StmtKind::Defer { body } => {
                let mark = self.frames.len();
                self.frames.push(Frame::Defer(ast.stmt(id).span));
                self.expr(*body, Rl::Val);
                self.close(mark);
            }
            StmtKind::ErrDefer { capture, body } => {
                let mark = self.frames.len();
                self.frames.push(Frame::Defer(ast.stmt(id).span));
                if let Some(c) = capture.as_ref().filter(|c| c.name != "_") {
                    self.push_local(&c.name, c.span, Cat::Capture);
                }
                self.expr(*body, Rl::Val);
                self.close(mark);
            }
        }
    }

    /// Whether `e` is a bare `_`, an assignment's discarded target.
    fn is_discard(&self, e: ExprId) -> bool {
        matches!(&self.ast.expr(e).kind, ExprKind::Ident(n) if n == "_")
            && !self.ast.quoted_idents.contains(&e)
    }

    /// A switch prong's `|_|` without a tag capture, and a `_` tag capture.
    fn prong_discards(&mut self, p: &SwitchProng) {
        let msg = match (&p.capture, &p.tag_capture) {
            (Some(c), None) if c.name == "_" => (c.span, "discard of capture; omit it instead"),
            (_, Some(t)) if t.name == "_" => (t.span, "discard of tag capture; omit it instead"),
            _ => return,
        };
        self.fail(msg.0, msg.1.into(), &[]);
    }

    /// A container's declarations hide the names outside it; one named as
    /// a local outside the container is an error. Its backing or tag type
    /// `heads` is in its scope. An error ends the declaration it is in, and
    /// one in a field, or the container's type, ends the container, as
    /// AstGen's `structDeclInner` and `containerMember`.
    fn members(&mut self, members: &'a [ContainerMember], heads: [Option<ExprId>; 2]) {
        let ast = self.ast;
        let mut names = BTreeMap::new();
        for m in members {
            let ContainerMember::Decl(d) = m else {
                continue;
            };
            let (name, span) = match &ast.decl(*d).kind {
                DeclKind::Var(v) => (v.name.as_str(), v.name_span),
                DeclKind::Fn(f) => match &f.proto.name {
                    Some(n) => (n.as_str(), f.proto.name_span),
                    None => continue,
                },
            };
            let outer = self.frames.iter().rev().find_map(|f| match f {
                Frame::Local(l) if l.name == name => Some((l.cat, l.span)),
                _ => None,
            });
            if let Some((cat, prev)) = outer {
                let msg = format!(
                    "declaration '{name}' shadows {} from outer scope",
                    cat.name()
                );
                self.error(span, msg, &[(prev, "previous declaration here")]);
            }
            names.insert(name, ast.decl(*d).span);
        }
        let mark = self.frames.len();
        self.frames.push(Frame::Namespace(names));
        self.exprs(heads);
        for m in members {
            if self.failed {
                break;
            }
            match m {
                ContainerMember::Decl(d) => match &ast.decl(*d).kind {
                    DeclKind::Var(v) => {
                        self.exprs([v.ty, v.align, v.addrspace, v.linksection, v.init])
                    }
                    DeclKind::Fn(f) => self.function(f),
                },
                ContainerMember::Field(f) => {
                    self.exprs([f.ty, f.align, f.default]);
                    continue;
                }
                ContainerMember::Test(t) => {
                    self.tested_decl(t);
                    self.expr(t.body, Rl::Val);
                }
                ContainerMember::ComptimeBlock { body, .. } => self.expr(*body, Rl::Val),
            }
            self.failed = false;
        }
        self.close(mark);
    }

    /// The declaration `test name {}` names, as AstGen's `testDecl` finds
    /// it: not a primitive or a local.
    fn tested_decl(&mut self, t: &TestDecl) {
        let (Some(name), true) = (&t.name, t.is_decltest) else {
            return;
        };
        let span = t.name_span;
        if (span.end - span.start) as usize == name.len() && is_primitive_name(name) {
            return self.fail(span, "cannot test a primitive".into(), &[]);
        }
        let found = self.frames.iter_mut().rev().find_map(|f| match f {
            Frame::Local(l) if l.name == *name => {
                l.used = Some(span);
                Some(Some((l.cat, l.span)))
            }
            Frame::Namespace(decls) if decls.contains_key(name.as_str()) => Some(None),
            _ => None,
        });
        match found {
            Some(None) => {}
            Some(Some((cat, at))) => {
                let note = format!("{} declared here", cat.name());
                self.fail(
                    span,
                    format!("cannot test a {}", cat.name()),
                    &[(at, &note)],
                );
            }
            None => self.unresolved(span, format!("undeclared identifier `{name}`")),
        }
    }

    /// A function's parameters are in scope for the later parameters' types,
    /// the return type, and the body; those of one with no body, as of a
    /// function type, are not locals.
    fn function(&mut self, f: &'a FnDecl) {
        let p = &f.proto;
        self.exprs([p.align, p.addrspace, p.linksection, p.callconv]);
        let mark = self.frames.len();
        for param in &p.params {
            if let ParamType::Expr(t) = param.ty {
                self.expr(t, Rl::Val);
            }
            if let Some(name) = param.name.as_ref().filter(|_| f.body.is_some()) {
                self.declare(name, param.name_span, Cat::Param);
            }
        }
        self.expr(p.ret_ty, Rl::Val);
        if let Some(body) = f.body {
            self.branch_body(body, Rl::Val);
        }
        self.close(mark);
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::String;
    use alloc::vec::Vec;

    /// Each error as `message @ text-at-span`, and its notes the same way.
    fn errors(src: &str) -> Vec<String> {
        let ast = crate::zig::parse(src).expect(src);
        let at = |s: super::Span| &src[s.start as usize..s.end as usize];
        let mut out = Vec::new();
        for e in &ast.astgen_errors {
            out.push(alloc::format!("{} @ {}", e.message, at(e.span)));
            for n in &e.notes {
                out.push(alloc::format!("  {} @ {}", n.message, at(n.span)));
            }
        }
        out
    }

    /// AstGen rejects a builtin Zig 0.17.1 does not define, `@cImport`
    /// among them, and a call with another operand count than the
    /// builtin's, in every declaration, referenced or not.
    #[test]
    fn an_undefined_builtin_or_a_wrong_operand_count_is_an_error() {
        let src = "const a = @cImport({});\nconst b = @sizeOf(u8, u16);\n\
                   const c = @compileLog(1, 2, 3);\nconst d = @log10(@log(1.0));\n\
                   fn f() void { _ = @This(0); }\n";
        assert_eq!(
            errors(src),
            [
                "invalid builtin function: '@cImport' @ @cImport({})",
                "expected 1 argument, found 2 @ @sizeOf(u8, u16)",
                "expected 0 arguments, found 1 @ @This(0)",
            ]
        );
    }

    #[test]
    fn unused_locals_parameters_and_captures_are_errors() {
        let src = r#"
fn f(p: u8, _: u8) void {
    const c = 1;
    for (xs) |v, i| {}
    while (it.next()) |w| {} else |e| {}
    if (opt) |o| {} else |e2| {}
    const r = g() catch |err| 0;
    errdefer |ee| {}
    switch (u) { .a => |pa, tag| {}, else => {} }
}
extern fn h(x: u8) void;
const F = *const fn (y: u8) void;
const xs = 0;
const it = 0;
const opt = 0;
const g = 0;
const u = 0;
"#;
        assert_eq!(
            errors(src),
            [
                "unused function parameter @ p",
                "unused local constant @ c",
                "unused capture @ v",
                "unused capture @ i",
                "unused capture @ w",
                "unused capture @ e",
                "unused capture @ o",
                "unused capture @ e2",
                "unused local constant @ r",
                "unused capture @ err",
                "unused capture @ ee",
                "unused capture @ pa",
                "unused switch tag capture @ tag",
            ]
        );
    }

    #[test]
    fn an_else_capture_scopes_over_the_rest_of_the_chain_only() {
        let src = r#"
fn f(a: anyerror!u8, b: anyerror!u8) u8 {
    const r = if (a) |v| v else |first| if (b) |v| v else |last| @intFromBool(first == last);
    const first = r;
    return first;
}
fn g(a: anyerror!u8, b: anyerror!u8) u8 {
    return if (a) |v| v else |unused| if (b) |v| v else |last| @intFromError(last);
}
"#;
        assert_eq!(errors(src), ["unused capture @ unused"]);
    }

    #[test]
    fn a_name_must_name_a_local_a_declaration_or_a_primitive() {
        let src = r#"
fn ok(comptime T: type, x: [@sizeOf(T)]T) [x.len]T {
    const E = enum(Tag) { a, const Tag = u8; };
    var y: u8 = 0;
    _, y = .{ 1, 2 };
    for (x) |v| _ = v;
    const @"u8" = 3;
    return .{ @intFromEnum(E.a), @"u8", y };
}
const A = struct { a: Nope1, b: Nope2 };
fn cc(n: u8) callconv(n) void {}
const FT = fn (n: usize, b: [n]u8) void;
extern fn ef(n: usize, b: [n]u8) void;
fn us() u8 {
    return _;
}
fn q() void {
    _ = @"u8";
}
fn lz() void {
    _ = u08;
}
test nope {}
test u8 {}
test ok {}
fn loc() void {
    const t = 1;
    _ = t;
    const S = struct {
        test t {}
    };
    _ = S;
}
"#;
        assert_eq!(
            errors(src),
            [
                "undeclared identifier `Nope1` @ Nope1",
                "undeclared identifier `n` @ n",
                "undeclared identifier `n` @ n",
                "undeclared identifier `n` @ n",
                "'_' used as an identifier without @\"_\" syntax @ _",
                "undeclared identifier `u8` @ @\"u8\"",
                "primitive integer type `u08` has leading zero @ u08",
                "undeclared identifier `nope` @ nope",
                "cannot test a primitive @ u8",
                "pointless discard of local constant @ t",
                "  used here @ t",
                "cannot test a local constant @ t",
                "  local constant declared here @ t",
            ]
        );
    }

    #[test]
    fn a_discard_of_a_used_local_is_pointless() {
        let src = "fn f() u8 {\n    const k = 1;\n    _ = k;\n    const d = 2;\n    _ = d;\n    return k;\n}\n";
        assert_eq!(
            errors(src),
            ["pointless discard of local constant @ k", "  used here @ k"]
        );
    }

    /// The expression of a `defer` or `errdefer` ends where it began: no
    /// `return`, `try`, `break`, or `continue` leaves it.
    #[test]
    fn a_deferred_expression_is_not_left() {
        for (body, message) in [
            ("defer return;", "cannot return from defer expression"),
            ("errdefer return;", "cannot return from defer expression"),
            (
                "defer { if (b) return; }",
                "cannot return from defer expression",
            ),
            (
                "defer h() catch return;",
                "cannot return from defer expression",
            ),
            (
                "defer { defer return; }",
                "cannot return from defer expression",
            ),
            (
                "defer try h();",
                "'try' not allowed inside defer expression",
            ),
            (
                "while (b) { defer break; }",
                "cannot break out of defer expression",
            ),
            (
                "l: { defer break :l; }",
                "cannot break out of defer expression",
            ),
            (
                "while (b) { defer continue; }",
                "cannot continue out of defer expression",
            ),
            ("defer { while (b) { break; } }", ""),
            ("defer { while (b) { continue; } }", ""),
            ("defer { l: { break :l; } }", ""),
            ("defer h() catch {};", ""),
            ("defer { _ = struct { fn q() u8 { return 1; } }.q(); }", ""),
        ] {
            let src = format!("fn h() !void {{}}\nfn f(b: bool) !void {{ _ = &b; {body} }}\n");
            let errs = errors(&src);
            match message {
                "" => assert_eq!(errs, Vec::<String>::new(), "{src}"),
                _ => {
                    assert!(errs[0].starts_with(message), "{src}{errs:?}");
                    assert!(
                        errs[1].starts_with("  defer expression here"),
                        "{src}{errs:?}"
                    );
                }
            }
        }
    }

    /// Only the syntax counts: a loop with no end, a block that returns, or
    /// a call of a function of type `noreturn` diverts nothing.
    #[test]
    fn code_after_a_diverting_expression_is_unreachable() {
        for body in [
            "return; _ = 1;",
            "while (true) { break; _ = 1; }",
            "while (true) { continue; _ = 1; }",
            "if (b) { unreachable; _ = 1; }",
            "if (b) { @panic(\"\"); _ = 1; }",
            "if (b) { @trap(); _ = 1; }",
            "if (b) { nosuspend return; _ = 1; }",
            "const x: u8 = return; _ = x;",
            "const x, const y = return; _ = .{ x, y };",
            "return return;",
            "_ = 1 + return;",
            "_ = 1 <<| return;",
            "_ = @as(u8, return);",
            "_ = (return) orelse 1;",
            "_ = switch (@as(u8, 1)) { else => l: { break :l return; } };",
        ] {
            let src = format!("fn f(b: bool) void {{ _ = &b; {body} }}\n");
            let errs = errors(&src);
            assert!(
                errs.iter().any(|e| e.starts_with("unreachable code")),
                "{src}{errs:?}"
            );
        }
        for body in [
            "return;",
            "while (true) {} _ = 1;",
            "{ return; } _ = 1;",
            "if (b) { comptime unreachable; _ = 1; }",
            "g(); _ = 1;",
            "if (b) return else return; _ = 1;",
            "if (b) return; _ = 1;",
            "g(return);",
            "_ = 1 << return;",
            "_ = 1 >> return;",
            "switch (return) { else => {} }",
        ] {
            let src = format!(
                "fn g() noreturn {{ unreachable; }}\nfn f(b: bool) void {{ _ = &b; {body} }}\n"
            );
            assert_eq!(errors(&src), Vec::<String>::new(), "{src}");
        }
    }

    #[test]
    fn a_var_is_mutated_only_when_evaluated_by_reference() {
        let never = "fn f(p: *u8) u8 {\n    var a: u8 = 1;\n    var b: *u8 = p;\n    b.* = 2;\n    var c = .{ .x = 1 };\n    var d: u8 = 0;\n    _ = d;\n    return a + c.x;\n}\n";
        assert_eq!(
            errors(never),
            [
                "local variable is never mutated @ a",
                "  consider using 'const' @ a",
                "local variable is never mutated @ b",
                "  consider using 'const' @ b",
                "local variable is never mutated @ c",
                "  consider using 'const' @ c",
                "local variable is never mutated @ d",
                "  consider using 'const' @ d",
            ]
        );
        let mutated = r#"
const U = union(enum) { a: u8, b: u8 };
fn f() u8 {
    var a: u8 = 0;
    a = 1;
    var b: u8 = 0;
    b += 1;
    var c: struct { x: u8 } = .{ .x = 0 };
    c.x = 1;
    var d: [2]u8 = .{ 0, 0 };
    d[0] = 1;
    var e: u8 = 0;
    _ = &e;
    var g = List{};
    g.append(1);
    var h: ?u8 = 1;
    if (h) |*p| p.* += 1;
    var k: U = .{ .a = 1 };
    var m: U = .{ .b = 2 };
    s: switch (k) {
        .a => |*p| {
            p.* += 1;
            continue :s m;
        },
        .b => {},
    }
    var n: [4]u8 = undefined;
    const sl = n[0..2];
    var q: u8 = 0;
    var r: u8 = 0;
    q, r = .{ 1, 2 };
    var t: struct { x: u8 } = .{ .x = 0 };
    @field(t, "x") = 1;
    var w: u8 = 0;
    asm volatile ("" : [w] "=r" (w));
    var o: ?u8 = 0;
    o.? = 1;
    var z: u8 = 0;
    const pz = &(if (a == 1) z else w);
    return a + b + c.x + d[0] + e + h.? + sl[0] + q + r + t.x + w + o.? + pz.*;
}
const List = 0;
"#;
        assert_eq!(errors(mutated), Vec::<String>::new());
    }

    #[test]
    fn a_name_resolves_to_the_innermost_local_or_declaration() {
        let src = r#"
fn f(comptime n: usize, a: [n]u8) u8 {
    const k = a[0];
    const S = struct {
        fn get() u8 {
            return k;
        }
    };
    return S.get();
}
fn g() void {
    const T = struct {
        const k = 1;
        fn get() u8 {
            return k;
        }
    };
    const k = 2;
    _ = T;
}
"#;
        assert_eq!(errors(src), ["unused local constant @ k"]);
    }

    #[test]
    fn a_name_declared_again_is_a_redeclaration_or_shadows() {
        let src = r#"
const g = 1;
fn f1(p: u8, p: u8) void {}
fn f2() void {
    const a = 1;
    const a = 2;
}
fn f3(p: u8) void {
    {
        const p = 3;
    }
}
fn f4() void {
    const g = 4;
}
fn f5() void {
    for (xs) |x, x| {}
}
fn f6() void {
    const e = 5;
    _ = h() catch |e| 0;
}
fn f7() void {
    const a = 1;
    errdefer |a| {}
    const S = struct {
        const a = 6;
        fn m(q: u8) void {}
    };
    _ = .{ a, S };
}
extern fn k(g: u8) void;
const xs = 0;
const h = 0;
"#;
        assert_eq!(
            errors(src),
            [
                "redeclaration of function parameter 'p' @ p",
                "  previous declaration here @ p",
                "redeclaration of local constant 'a' @ a",
                "  previous declaration here @ a",
                "local constant 'p' shadows function parameter from outer scope @ p",
                "  previous declaration here @ p",
                "local constant shadows declaration of 'g' @ g",
                "  declared here @ const g = 1;",
                "redeclaration of capture 'x' @ x",
                "  previous declaration here @ x",
                "redeclaration of local constant 'e' @ e",
                "  previous declaration here @ e",
                "unused capture @ a",
                "declaration 'a' shadows local constant from outer scope @ a",
                "  previous declaration here @ a",
                "unused function parameter @ q",
            ]
        );
    }

    #[test]
    fn a_label_must_be_used_and_unique() {
        let src = r#"
fn f() void {
    a: {}
    b: while (true) {}
    c: for (xs) |_| {}
    d: switch (x) { else => {} }
    f: for (xs) |_| continue :f;
    g: switch (x) { else => continue :g 1 }
    h: {
        break :h;
    }
    i: while (true) {} else break :i;
    j: for (xs) |_| {} else {
        break :j;
    }
}
fn r() void {
    e: {
        e: while (true) break :e;
        break :e;
    }
}
const xs = 0;
const x = 0;
"#;
        assert_eq!(
            errors(src),
            [
                "unused block label @ a",
                "unused while loop label @ b",
                "unused for loop label @ c",
                "unused switch label @ d",
                "redefinition of label 'e' @ e",
                "  previous definition here @ e",
            ]
        );
    }

    #[test]
    fn a_discarded_switch_or_error_capture_is_an_error() {
        let src = r#"
fn f() void {
    _ = g() catch |_| 0;
    switch (u) {
        .a => |_| {},
        else => {},
    }
}
fn f2() void {
    switch (u) {
        .b => |_, t| { _ = t; },
        .c => |v, _| { _ = v; },
        else => {},
    }
}
const g = 0;
const u = 0;
"#;
        assert_eq!(
            errors(src),
            [
                "discard of error capture; omit it instead @ _",
                "discard of capture; omit it instead @ _",
                "discard of tag capture; omit it instead @ _",
            ]
        );
    }
}
