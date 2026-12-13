//! AstGen's checks on the locals a body declares (Zig's `checkUsed`): a
//! local, parameter or capture neither used nor discarded with `_ = x`, one
//! both used and discarded, and a `var` never evaluated by reference.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{AssignOp, BinaryOp, Capture};
use super::ast::{
    AstFile, ContainerMember, DeclKind, DestructureTarget, ExprId, ExprKind, FnDecl, ForInput,
    ParamType, StmtId, StmtKind, SwitchCase, UnaryOp,
};
use super::diag::{Phase, ZigError, ZigNote};
use super::span::Span;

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

enum Frame<'a> {
    Local(Local<'a>),
    /// A container's declarations, which hide the locals outside it.
    Namespace(BTreeSet<&'a str>),
    /// A labeled block, a loop, or a labeled switch: how its result and a
    /// `continue` operand are taken.
    Target {
        label: Option<&'a str>,
        is_loop: bool,
        rl: Rl,
        cont: Rl,
    },
}

/// The errors AstGen reports for the locals of every body in `ast`.
pub(crate) fn check(ast: &AstFile) -> Vec<ZigError> {
    let mut w = Walker {
        ast,
        frames: Vec::new(),
        errors: Vec::new(),
    };
    w.members(&ast.root_members);
    w.errors.sort_by_key(|e| e.span.start);
    w.errors
}

struct Walker<'a> {
    ast: &'a AstFile,
    frames: Vec<Frame<'a>>,
    errors: Vec<ZigError>,
}

fn note(span: Span, message: &str) -> ZigNote {
    ZigNote {
        span,
        file: None,
        message: message.into(),
    }
}

impl<'a> Walker<'a> {
    fn declare(&mut self, name: &'a str, span: Span, cat: Cat) {
        if name != "_" {
            self.frames.push(Frame::Local(Local {
                name,
                span,
                cat,
                used: None,
                discarded: None,
                by_ref: false,
            }));
        }
    }

    fn capture(&mut self, c: &'a Option<Capture>, cat: Cat) {
        if let Some(c) = c {
            self.declare(&c.name, c.span, cat);
        }
    }

    /// Closes the scopes above `mark`, reporting each local they declared.
    fn close(&mut self, mark: usize) {
        while self.frames.len() > mark {
            if let Some(Frame::Local(l)) = self.frames.pop() {
                self.report(&l);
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

    fn ident(&mut self, name: &str, span: Span, rl: Rl) {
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
                Frame::Namespace(decls) if decls.contains(name) => return,
                _ => {}
            }
        }
    }

    /// The result locations of a `break` and a `continue` to `label`, or to
    /// the innermost loop.
    fn jump_rl(&self, label: Option<&str>) -> (Rl, Rl) {
        for f in self.frames.iter().rev() {
            match f {
                Frame::Target {
                    label: l,
                    is_loop,
                    rl,
                    cont,
                } if if label.is_some() {
                    *l == label
                } else {
                    *is_loop
                } =>
                {
                    return (*rl, *cont);
                }
                Frame::Namespace(_) => break,
                _ => {}
            }
        }
        (Rl::Val, Rl::Val)
    }

    fn target(&mut self, label: &'a Option<String>, is_loop: bool, rl: Rl, cont: Rl) {
        if label.is_some() || is_loop {
            let label = label.as_deref();
            self.frames.push(Frame::Target {
                label,
                is_loop,
                rl,
                cont,
            });
        }
    }

    fn exprs(&mut self, ids: impl IntoIterator<Item = Option<ExprId>>) {
        for e in ids.into_iter().flatten() {
            self.expr(e, Rl::Val);
        }
    }

    fn expr(&mut self, id: ExprId, rl: Rl) {
        let ast = self.ast;
        let e = ast.expr(id);
        match &e.kind {
            ExprKind::Ident(name) => self.ident(name, e.span, rl),
            ExprKind::Block { label, stmts } => {
                let mark = self.frames.len();
                self.target(label, false, rl.place(), Rl::Val);
                for &s in stmts {
                    self.stmt(s);
                }
                self.close(mark);
            }
            ExprKind::Unary {
                op: UnaryOp::AddrOf,
                operand,
            } => self.expr(*operand, Rl::Ref),
            ExprKind::Field { base, .. }
            | ExprKind::UnwrapOptional(base)
            | ExprKind::Try(base)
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
                op: BinaryOp::Orelse,
                lhs,
                rhs,
            } => {
                self.expr(*lhs, rl.place());
                self.expr(*rhs, rl.place());
            }
            ExprKind::Catch { lhs, capture, rhs } => {
                self.expr(*lhs, rl.place());
                let mark = self.frames.len();
                self.capture(capture, Cat::Capture);
                self.expr(*rhs, rl.place());
                self.close(mark);
            }
            ExprKind::Call { callee, args } => {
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
            ExprKind::If {
                cond,
                capture,
                then_expr,
                else_capture,
                else_expr,
            } => {
                let by_ref = capture.as_ref().is_some_and(|c| c.is_ptr);
                self.expr(*cond, if by_ref { Rl::Ref } else { Rl::Val });
                self.branch(capture, *then_expr, rl);
                if let Some(e) = else_expr {
                    self.branch(else_capture, *e, rl);
                }
            }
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
                self.target(label, true, rl.place(), Rl::Val);
                self.capture(capture, Cat::Capture);
                self.exprs([*cont, Some(*body)]);
                self.close(mark);
                if let Some(e) = else_expr {
                    self.branch(else_capture, *e, rl);
                }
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
                self.target(label, true, rl.place(), Rl::Val);
                for c in captures {
                    self.declare(&c.name, c.span, Cat::Capture);
                }
                self.expr(*body, Rl::Val);
                self.close(mark);
                if let Some(e) = else_expr {
                    self.expr(*e, rl.place());
                }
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
                self.target(label, false, rl.place(), operand);
                for p in prongs {
                    for c in &p.cases {
                        match c {
                            SwitchCase::Single(e) => self.expr(*e, Rl::Val),
                            SwitchCase::Range(a, b) => self.exprs([Some(*a), Some(*b)]),
                            SwitchCase::Unnamed => {}
                        }
                    }
                    let mark = self.frames.len();
                    self.capture(&p.capture, Cat::Capture);
                    self.capture(&p.tag_capture, Cat::TagCapture);
                    self.expr(p.body, rl.place());
                    self.close(mark);
                }
                self.close(outer);
            }
            ExprKind::Break { label, value } => {
                if let Some(v) = value {
                    let (rl, _) = self.jump_rl(label.as_deref());
                    self.expr(*v, rl);
                }
            }
            ExprKind::Continue { label, value } => {
                if let Some(v) = value {
                    let (_, rl) = self.jump_rl(label.as_deref());
                    self.expr(*v, rl);
                }
            }
            ExprKind::Container {
                backing_ty,
                union_tag,
                members,
                ..
            } => {
                self.exprs([*backing_ty]);
                if let super::ast::UnionTag::Explicit(t) = union_tag {
                    self.expr(*t, Rl::Val);
                }
                self.members(members);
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

    /// A branch of an `if`, a `while`'s `else`, with its capture in scope.
    fn branch(&mut self, capture: &'a Option<Capture>, body: ExprId, rl: Rl) {
        let mark = self.frames.len();
        self.capture(capture, Cat::Capture);
        self.expr(body, rl.place());
        self.close(mark);
    }

    fn stmt(&mut self, id: StmtId) {
        let ast = self.ast;
        match &ast.stmt(id).kind {
            StmtKind::VarDecl(v) => {
                self.exprs([v.ty, v.align, v.addrspace, v.linksection, v.init]);
                let cat = if v.is_const { Cat::Const } else { Cat::Var };
                self.declare(&v.name, v.name_span, cat);
            }
            StmtKind::Destructure { targets, value, .. } => {
                self.expr(*value, Rl::Val);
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
                        DestructureTarget::Expr(e) => self.expr(*e, Rl::Ref),
                    }
                }
            }
            StmtKind::Assign { lhs, op, rhs } => {
                let discard = *op == AssignOp::Assign
                    && matches!(&ast.expr(*lhs).kind, ExprKind::Ident(n) if n == "_");
                if discard {
                    self.expr(*rhs, Rl::Discard);
                } else {
                    self.expr(*lhs, Rl::Ref);
                    self.expr(*rhs, Rl::Val);
                }
            }
            StmtKind::Expr(e)
            | StmtKind::Defer { body: e }
            | StmtKind::Comptime(e)
            | StmtKind::NoSuspend(e) => self.expr(*e, Rl::Val),
            StmtKind::ErrDefer { capture, body } => {
                let mark = self.frames.len();
                self.capture(capture, Cat::Capture);
                self.expr(*body, Rl::Val);
                self.close(mark);
            }
        }
    }

    fn members(&mut self, members: &'a [ContainerMember]) {
        let ast = self.ast;
        let names = members
            .iter()
            .filter_map(|m| match m {
                ContainerMember::Decl(d) => match &ast.decl(*d).kind {
                    DeclKind::Var(v) => Some(v.name.as_str()),
                    DeclKind::Fn(f) => f.proto.name.as_deref(),
                },
                _ => None,
            })
            .collect();
        let mark = self.frames.len();
        self.frames.push(Frame::Namespace(names));
        for m in members {
            match m {
                ContainerMember::Decl(d) => match &ast.decl(*d).kind {
                    DeclKind::Var(v) => {
                        self.exprs([v.ty, v.align, v.addrspace, v.linksection, v.init])
                    }
                    DeclKind::Fn(f) => self.function(f),
                },
                ContainerMember::Field(f) => self.exprs([f.ty, f.align, f.default]),
                ContainerMember::Test(t) => self.expr(t.body, Rl::Val),
                ContainerMember::ComptimeBlock { body, .. } => self.expr(*body, Rl::Val),
            }
        }
        self.close(mark);
    }

    /// A function's parameters are in scope for the later parameters' types,
    /// the return type, and the body; one with no body is not checked.
    fn function(&mut self, f: &'a FnDecl) {
        let p = &f.proto;
        let mark = self.frames.len();
        for param in &p.params {
            if let ParamType::Expr(t) = param.ty {
                self.expr(t, Rl::Val);
            }
            if let Some(name) = &param.name {
                self.declare(name, param.name_span, Cat::Param);
            }
        }
        self.exprs([
            p.align,
            p.addrspace,
            p.linksection,
            p.callconv,
            Some(p.ret_ty),
        ]);
        match f.body {
            Some(body) => {
                self.expr(body, Rl::Val);
                self.close(mark);
            }
            None => self.frames.truncate(mark),
        }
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
    fn a_discard_of_a_used_local_is_pointless() {
        let src = "fn f() u8 {\n    const k = 1;\n    _ = k;\n    const d = 2;\n    _ = d;\n    return k;\n}\n";
        assert_eq!(
            errors(src),
            ["pointless discard of local constant @ k", "  used here @ k"]
        );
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
}
