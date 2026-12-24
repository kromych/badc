//! Function bodies as Translator.zig writes them, from the unit's function
//! ASTs. A construct outside the translated set demotes the function to
//! `extern`, as upstream demotes one it cannot translate.

use alloc::borrow::Cow;
use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::decls::ZigMember;
use super::expr::E;
use super::types::{self, View, bounds, field_dims};
use super::{Tr, names};
use crate::badc_codegen::ir::BinOp;
use crate::badc_codegen::op::Intrinsic;
use crate::badc_codegen::program::VariableInfo;
use crate::badc_codegen::types as ct;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::integer_promote;
use crate::c5::ast::{
    CaseLabel, Decl, Expr, ExprId, FinishedFunction, LocalInit, RuntimeInitElement,
    RuntimeInitValue, ShortCircuitOp, Spelling, Stmt, StmtId, UnOp, UnionMembers,
};
use crate::c5::token::Token;

type R<T> = Result<T, ()>;

/// A parameter of a definition: its C name, symbol, type and Zig type.
pub(super) struct Param {
    pub name: String,
    pub sym: Option<u32>,
    pub ty: i64,
    pub zig_ty: String,
    pub noalias: bool,
    /// The typedef its base type was named through.
    pub td: Option<u32>,
}

/// A statement of a translated body.
enum S {
    Expr(E),
    /// `head init`: a declaration with its initializer.
    Var(String, E),
    Return(Option<E>),
    Block(Vec<S>),
    If(E, Box<S>, Option<Box<S>>),
    /// `while (c) : (cont) body`.
    While(E, Box<S>, Option<Box<S>>),
    /// `break`, to the labeled block of a `switch` when it names one.
    Break(Option<String>),
    Continue,
    /// A `switch` in its block, labeled when a `break` leaves it; prongs.
    Switch(Option<String>, E, Vec<Prong>),
    /// A declaration on lines of its own, its `;` included.
    Text(String),
}

type Prong = (Option<Vec<E>>, Vec<S>);

/// The elements of an initializer and the members it names of its unions.
type Inits<'a> = (&'a [RuntimeInitElement], &'a UnionMembers);

/// An initializer with no elements.
const NONE: Inits<'static> = (&[], &UnionMembers::new());

/// A type and the typedef its declaration names its base type through.
type Named = (i64, Option<u32>);

/// A block scope: the names it declares with their aliases, and its count
/// of renames (Scope.Block).
#[derive(Default)]
struct Block {
    vars: Vec<(String, String)>,
    count: u32,
}

/// Whether a conversion spells its destination type (`@as`).
#[derive(Clone, Copy, PartialEq)]
enum As {
    With,
    No,
}

struct Body<'b, 'c> {
    t: &'b mut Tr<'c>,
    f: &'c FinishedFunction,
    /// The function's parameters and locals as declared.
    vars: Vec<&'c VariableInfo>,
    blocks: Vec<Block>,
    /// The objects in scope by symbol and frame offset (any offset for a
    /// parameter, the storage offset for a static one), with their Zig names
    /// (a static one's as its reference) and the typedefs their base types
    /// were named through.
    objects: Vec<(u32, Option<i64>, String, Option<u32>)>,
    /// What a `break` leaves, innermost last: a loop, or a `switch` with its
    /// label and whether a `break` names it (Scope.Switch).
    breaks: Vec<Option<(String, bool)>>,
    /// Whether a `continue` names each enclosing loop, innermost last.
    continued: Vec<bool>,
    /// Whether a compound literal has static storage duration, outside
    /// a function body (C17 6.5.2.5p5).
    statics: bool,
    /// The declarations a statement needs before it, the variables of its
    /// compound literals; the blocks of the statements being translated;
    /// and the names declared so far, which those variables avoid, as they
    /// enclose the blocks of their statement.
    hoisted: Vec<S>,
    scopes: Vec<usize>,
    names: Vec<String>,
    /// The typedef the function's declaration names its return type through.
    ret_td: Option<u32>,
}

/// The parameter list and the statements of definition `f`. `Err` when a
/// construct has no translation carries the parameter list as renamed.
pub(super) fn translate<'c>(
    t: &mut Tr<'c>,
    f: &'c FinishedFunction,
    params: &[Param],
    (main, ret_td): (bool, Option<u32>),
) -> Result<(Vec<String>, String), Option<Vec<String>>> {
    let body = f.ast.body.ok_or(None)?;
    let vars = (t.c.variables.iter())
        .filter(|v| v.function_bc_pc == f.ent_pc as u64)
        .collect();
    let mut b = Body {
        t,
        f,
        vars,
        blocks: alloc::vec![Block::default()],
        objects: Vec::new(),
        breaks: Vec::new(),
        continued: Vec::new(),
        statics: false,
        hoisted: Vec::new(),
        scopes: Vec::new(),
        names: Vec::new(),
        ret_td,
    };
    let mut heads = Vec::new();
    let mut stmts = Vec::new();
    for p in params {
        let n = b.declare(&p.name, false);
        let id = names::id(&n);
        let noalias = if p.noalias { "noalias " } else { "" };
        if b.t.c.quals.is_const_object_ty(p.ty) {
            heads.push(format!("{noalias}{id}: {}", p.zig_ty));
        } else {
            let arg = names::id(&b.declare(&format!("arg_{n}"), false));
            heads.push(format!("{noalias}{arg}: {}", p.zig_ty));
            stmts.push(S::Expr(E::Atom(format!("var {id} = {arg}"))));
        }
        stmts.push(S::Expr(E::Atom(format!("_ = &{id}"))));
        b.objects.push((p.sym.ok_or(None)?, None, n, p.td));
    }
    if b.items(&mut stmts, body).is_err() {
        return Err(Some(heads));
    }
    if !stmts.last().is_some_and(noreturn)
        && let Some(r) = b.implicit_return(body, main)
    {
        stmts.push(r);
    }
    let mut out = String::new();
    for s in &stmts {
        render(&mut out, s, 4);
    }
    Ok((heads, out))
}

/// File-scope object `sym`'s initializer as written, and the type of the
/// object a string literal fills exactly (Translator.transInitListExpr).
pub(super) fn static_init(t: &mut Tr<'_>, sym: usize, zig_ty: &str) -> Option<(String, String)> {
    let c = t.c;
    let (f, init) = c.zig.as_ref()?.inits.get(&sym)?;
    if matches!(init, LocalInit::None) {
        return None;
    }
    let s = &c.symbols[sym];
    let dims = bounds(s.array_size, &s.array_dims, s.is_zero_len_array);
    let mut b = Body {
        t,
        f,
        vars: Vec::new(),
        blocks: alloc::vec![Block::default()],
        objects: Vec::new(),
        breaks: Vec::new(),
        continued: Vec::new(),
        statics: true,
        hoisted: Vec::new(),
        scopes: Vec::new(),
        names: Vec::new(),
        ret_td: None,
    };
    let mut ty = zig_ty.to_string();
    let td = s.binding.decl_spelling.typedef;
    let x = b.initializer(init, (s.type_, td), &dims, &mut ty).ok()?;
    Some((x.render(0), ty))
}

impl<'c> Body<'_, 'c> {
    /// Types equal but for qualifiers.
    fn same(&self, a: i64, b: i64) -> bool {
        self.t.c.quals.unqualified_version_ty(a) == self.t.c.quals.unqualified_version_ty(b)
    }

    /// Whether Aro takes integer types `a` and `b` as one type: an enumerated
    /// type is its integer type (QualType.eql).
    fn aro_eql(&self, a: i64, b: i64) -> bool {
        match (ct::enum_id_of(a), ct::enum_id_of(b)) {
            (Some(_), None) => self.same(ct::without_enum(a), b),
            (None, Some(_)) => self.same(a, ct::without_enum(b)),
            _ => self.same(a, b),
        }
    }

    /// Whether integer promotion changes type `ty`.
    fn promotes(&self, ty: i64) -> bool {
        self.aro_promote(ty).is_some_and(|p| !self.same(p, ty))
    }

    /// The promoted type of integer type `ty`, an enumerated type of `int`'s
    /// rank or above kept (QualType.promoteInt).
    fn aro_promote(&self, ty: i64) -> Option<i64> {
        let ty = self.t.c.quals.unqualified_version_ty(ty);
        if !int(ty) && !ct::is_bool_ty(ty) {
            return None;
        }
        Some(match integer_promote(ty) {
            p if ct::enum_id_of(ty).is_some() && p == ct::without_enum(ty) => ty,
            p => p,
        })
    }

    /// Whether element `el` initializes member `f` of the record at `base` as a
    /// whole.
    fn whole(
        &self,
        el: &RuntimeInitElement,
        f: &crate::badc_codegen::types::StructField,
        base: i64,
    ) -> bool {
        let at = base + f.offset as i64;
        matches!(el.value, RuntimeInitValue::Expr(_))
            && el.bitfield.is_none()
            && f.array_size == 0
            && el.offset == at
            && self.same(f.ty, el.ty)
    }

    /// `base`, suffixed `_N` while a scope declares it, added to the
    /// innermost block; a reservation keeps `base` as the alias
    /// (Scope.Block.createMangledName).
    fn declare(&mut self, base: &str, reservation: bool) -> String {
        self.declare_as(base, base, reservation)
    }

    /// [`Self::declare`] of `name` as `alias_base`, which a prefix makes
    /// distinct from `name`.
    fn declare_as(&mut self, name: &str, alias_base: &str, reservation: bool) -> String {
        let mut proposed = alias_base.to_string();
        while self.contains(&proposed) {
            let b = self.blocks.last_mut().expect("a block");
            b.count += 1;
            proposed = format!("{alias_base}_{}", b.count);
        }
        let alias = if reservation { name } else { &proposed };
        self.names.push(alias.to_string());
        let entry = (name.to_string(), alias.to_string());
        self.blocks.last_mut().expect("a block").vars.push(entry);
        proposed
    }

    /// [`Self::declare`] of a name the translation adds, in block `at`.
    fn declare_at(&mut self, at: usize, base: &str) -> String {
        let mut name = base.to_string();
        while self.contains(&name) || self.names.contains(&name) {
            self.blocks[at].count += 1;
            name = format!("{base}_{}", self.blocks[at].count);
        }
        self.blocks[at].vars.push((base.to_string(), name.clone()));
        name
    }

    fn contains(&self, name: &str) -> bool {
        self.blocks
            .iter()
            .any(|b| b.vars.iter().any(|v| v.1 == name))
            || self.t.contains_global(name)
    }

    fn node(&self, e: ExprId) -> &'c Expr {
        let ast = &self.f.ast;
        ast.source_forms.get(&e).unwrap_or(&ast.exprs[e as usize])
    }

    /// The type of `e` as Aro gives it: integer arithmetic takes Aro's usual
    /// arithmetic conversions of its operands' types, and a shift or unary
    /// operation on an enumerated operand Aro's promotion. Those count an
    /// enumerated type as signed and keep it where C17 6.3.1.8 gives its
    /// integer type. An array compound literal, whose node holds its element
    /// type, converts to a pointer to its first element (C17 6.3.2.1p3).
    fn ty(&self, e: ExprId) -> i64 {
        if let Some(&(Spelling::ArrayAddress { ty, .. } | Spelling::Row { ty })) =
            self.f.ast.spellings.get(&e)
        {
            return ty;
        }
        if let Some(lhs) = self.renormalized(e) {
            return self.ty(lhs);
        }
        let ty = expr_ty(self.node(e));
        let aro = match *self.node(e) {
            Expr::CompoundLiteral { array_size, .. } if array_size > 0 => {
                return match self.f.ast.spellings.get(&e) {
                    Some(&Spelling::Literal { row: Some(r), .. }) => ct::add_ptr_level(r),
                    _ => ct::add_ptr_level(ty),
                };
            }
            Expr::Binary { op, lhs, rhs, .. } if enum_arith(op) => {
                self.int_common(self.ty(lhs), self.ty(rhs))
            }
            Expr::Ternary {
                then_e,
                else_e,
                elvis: false,
                ..
            } => self.int_common(
                self.ty(self.written(then_e, ty)),
                self.ty(self.written(else_e, ty)),
            ),
            Expr::Binary {
                op: BinOp::Shl | BinOp::Shr | BinOp::Shru,
                lhs: child,
                ..
            }
            | Expr::Unary {
                op: UnOp::Neg | UnOp::BitNot,
                child,
                ..
            } => {
                let t = self.ty(child);
                self.aro_promote(t).filter(|_| ct::enum_id_of(t).is_some())
            }
            _ => return ty,
        };
        aro.unwrap_or(ty)
    }

    /// The usual arithmetic conversions of integer types `a` and `b`.
    fn int_common(&self, a: i64, b: i64) -> Option<i64> {
        let int = |t| int(t) || ct::is_bool_ty(t);
        (int(a) && int(b)).then(|| self.common(a, b))
    }

    /// The operation whose result `e` renormalizes to the width of its type
    /// (C17 6.2.5p9), as the front end masks an unsigned `+`, `-` or `*`.
    fn renormalized(&self, e: ExprId) -> Option<ExprId> {
        match (self.f.ast.spellings.get(&e), self.node(e)) {
            (Some(Spelling::Mask), &Expr::Binary { lhs, ty, .. })
                if self.aro_eql(expr_ty(self.node(lhs)), ty) =>
            {
                Some(lhs)
            }
            _ => None,
        }
    }

    /// The items of compound statement `s`, or `s` itself, onto `out`.
    fn items(&mut self, out: &mut Vec<S>, s: StmtId) -> R<()> {
        match &self.f.ast.stmts[s as usize] {
            Stmt::Compound(items) => {
                for &i in items {
                    self.stmt(out, i)?;
                    match out.last() {
                        // An empty block adds nothing (transCompoundStmtInline).
                        Some(S::Block(b)) if b.is_empty() => _ = out.pop(),
                        Some(s) if noreturn(s) => break,
                        _ => {}
                    }
                }
                Ok(())
            }
            _ => self.stmt(out, s),
        }
    }

    /// `s` in a block scope of its own.
    fn block(&mut self, s: StmtId) -> R<S> {
        self.blocks.push(Block::default());
        let depth = self.objects.len();
        let mut out = Vec::new();
        let r = self.items(&mut out, s);
        self.blocks.pop();
        self.objects.truncate(depth);
        r.map(|_| S::Block(out))
    }

    /// The body of an `if` or a loop: a block unless `s` is one of the
    /// statements upstream leaves bare (Translator.maybeBlockify).
    fn body(&mut self, s: StmtId) -> R<S> {
        match &self.f.ast.stmts[s as usize] {
            Stmt::Break
            | Stmt::Continue
            | Stmt::Return(_)
            | Stmt::If { .. }
            | Stmt::While { .. } => {
                let mut out = Vec::new();
                self.stmt(&mut out, s)?;
                match out.len() {
                    1 => out.pop().ok_or(()),
                    _ => Ok(S::Block(out)),
                }
            }
            _ => self.block(s),
        }
    }

    /// Statement `s` onto `out`, after the declarations it needs.
    fn stmt(&mut self, out: &mut Vec<S>, s: StmtId) -> R<()> {
        let (mark, held) = (out.len(), self.hoisted.len());
        self.scopes.push(self.blocks.len() - 1);
        let r = self.statement(out, s);
        self.scopes.pop();
        let decls = self.hoisted.split_off(held);
        out.splice(mark..mark, decls);
        r
    }

    fn statement(&mut self, out: &mut Vec<S>, s: StmtId) -> R<()> {
        let st = match &self.f.ast.stmts[s as usize] {
            Stmt::ScopeEnd(_) => return Ok(()),
            Stmt::Compound(_) => self.block(s)?,
            Stmt::Expr(e) => return self.effects(out, *e),
            Stmt::Return(None) => S::Return(None),
            Stmt::Return(Some(e)) => S::Return(Some(
                self.coerced_named(*e, (self.f.return_ty, self.ret_td))?,
            )),
            Stmt::If {
                cond,
                then_s,
                else_s,
            } => {
                let c = self.promoted_cond(*cond)?;
                let loop_then = matches!(
                    self.f.ast.stmts[*then_s as usize],
                    Stmt::While { .. } | Stmt::DoWhile { .. } | Stmt::For { .. }
                );
                let then = match else_s.is_some() && loop_then {
                    true => self.block(*then_s)?,
                    false => self.body(*then_s)?,
                };
                let els = match else_s {
                    Some(e) => Some(Box::new(self.body(*e)?)),
                    None => None,
                };
                S::If(c, Box::new(then), els)
            }
            Stmt::While { cond, body } => {
                let c = self.promoted_cond(*cond)?;
                S::While(c, Box::new(self.looped(|b| b.body(*body))?.0), None)
            }
            Stmt::DoWhile { body, cond } => {
                let c = self.promoted_cond(*cond)?;
                let (S::Block(mut b), continued) = self.looped(|b| b.block(*body))? else {
                    return Err(());
                };
                let check = !matches!(c, E::Atom(ref s) if s == "true");
                let stop = S::If(E::Prefix("!", Box::new(c)), Box::new(S::Break(None)), None);
                // A `continue` goes to the condition (C17 6.8.6.2p2), which the
                // continue expression evaluates; upstream tests it in the body.
                let cont = match check && continued {
                    true => Some(Box::new(stop)),
                    false => {
                        if check && !b.last().is_some_and(noreturn) {
                            b.push(stop);
                        }
                        None
                    }
                };
                S::While(E::atom("true"), Box::new(S::Block(b)), cont)
            }
            Stmt::For {
                init,
                cond,
                post,
                body,
            } => self.for_loop(*init, *cond, *post, *body)?,
            Stmt::Break => S::Break(self.break_label()),
            Stmt::Continue => {
                *self.continued.last_mut().ok_or(())? = true;
                S::Continue
            }
            Stmt::Switch { disc, body } => self.switch(*disc, *body)?,
            Stmt::Decl(d) => match self.f.ast.decls[*d as usize] {
                Decl::Tag { id } => return self.tag(out, id),
                Decl::StaticLocal { .. } => return self.static_local(out, *d),
                _ => return self.local(out, *d),
            },
            _ => return Err(()),
        };
        out.push(st);
        Ok(())
    }

    /// Translator.transForStmt: the initializer and the loop in a block.
    fn for_loop(
        &mut self,
        init: Option<StmtId>,
        cond: Option<ExprId>,
        post: Option<ExprId>,
        body: StmtId,
    ) -> R<S> {
        self.blocks.push(Block::default());
        let depth = self.objects.len();
        let r = (|| {
            let mut out = Vec::new();
            if let Some(i) = init {
                self.items(&mut out, i)?;
            }
            let c = match cond {
                Some(c) => self.promoted_cond(c)?,
                None => E::atom("true"),
            };
            let cont = match post {
                Some(p) => match self.unused(p)? {
                    s @ (S::Expr(_) | S::Block(_)) => Some(Box::new(s)),
                    _ => return Err(()),
                },
                None => None,
            };
            let w = S::While(c, Box::new(self.looped(|b| b.body(body))?.0), cont);
            Ok(match init.is_some() {
                true => {
                    out.push(w);
                    S::Block(out)
                }
                false => w,
            })
        })();
        self.blocks.pop();
        self.objects.truncate(depth);
        r
    }

    /// The `return` Aro adds where control may reach the end of body `s`, as
    /// Zig writes it (Parser.compoundStmt, Translator.transReturnStmt).
    fn implicit_return(&self, s: StmtId, main: bool) -> Option<S> {
        let f = self.f;
        let last = match &f.ast.stmts[s as usize] {
            Stmt::Compound(items) => (items.iter().rev())
                .find(|&&i| !matches!(f.ast.stmts[i as usize], Stmt::ScopeEnd(_)))
                .copied(),
            _ => Some(s),
        };
        let int = self.same(f.return_ty, Ty::Int as i64);
        match last.map_or(Some(false), |l| self.ends(l)) {
            Some(true) => None,
            Some(false) if main && int => Some(S::Return(Some(E::atom("0")))),
            _ if ct::is_void_ty(f.return_ty) => None,
            _ => Some(S::Return(Some(E::atom("undefined")))),
        }
    }

    /// Whether control cannot leave statement `s` at its end; `None` where Aro
    /// does not judge it (Parser.nodeIsNoreturn).
    fn ends(&self, s: StmtId) -> Option<bool> {
        match &self.f.ast.stmts[s as usize] {
            Stmt::Break | Stmt::Continue | Stmt::Return(_) => Some(true),
            Stmt::If {
                then_s,
                else_s: Some(e),
                ..
            } => match (self.ends(*then_s)?, self.ends(*e)?) {
                (true, true) => Some(true),
                _ => Some(false),
            },
            Stmt::Compound(items) => (items.iter().map(|&i| self.ends(i)))
                .find(|k| *k != Some(false))
                .unwrap_or(Some(false)),
            Stmt::Labeled { body, .. } | Stmt::Default { body } => self.ends(*body),
            Stmt::While { .. }
            | Stmt::DoWhile { .. }
            | Stmt::For { .. }
            | Stmt::Switch { .. }
            | Stmt::Goto(_)
            | Stmt::GotoIndirect(_) => None,
            _ => Some(false),
        }
    }

    /// `f` with a `break` leaving the loop whose body it translates, and
    /// whether a `continue` names the loop.
    fn looped<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<(T, bool)> {
        self.breaks.push(None);
        self.continued.push(false);
        let r = f(self);
        self.breaks.pop();
        let continued = self.continued.pop() == Some(true);
        Ok((r?, continued))
    }

    /// The innermost `switch`'s label, unless a loop is nearer (transBreakStmt).
    fn break_label(&mut self) -> Option<String> {
        let (label, used) = self.breaks.last_mut()?.as_mut()?;
        *used = true;
        Some(label.clone())
    }

    /// Translator.transSwitch: a prong per run of labels in the body, an
    /// empty `else` without a `default`, in a block a `break` leaves.
    fn switch(&mut self, disc: ExprId, body: StmtId) -> R<S> {
        let f = self.f;
        let Stmt::Compound(items) = &f.ast.stmts[body as usize] else {
            return Err(());
        };
        let ty = self.aro_promote(self.ty(disc)).ok_or(())?;
        self.blocks.push(Block::default());
        let label = self.declare("blk", false);
        self.breaks.push(Some((label.clone(), false)));
        let r = (|| {
            let cond = self.operand(disc, ty)?;
            let (mut prongs, mut i) = (Vec::new(), 0);
            while i < items.len() {
                let Some((cases, n)) = self.labels(&items[i..], ty)? else {
                    i += 1;
                    continue;
                };
                prongs.push((cases, self.prong(&items[i..])?));
                i += n;
            }
            if prongs.iter().all(|p| p.0.is_some()) {
                prongs.push((None, Vec::new()));
            }
            Ok((cond, prongs))
        })();
        let used = matches!(self.breaks.pop(), Some(Some((_, true))));
        self.blocks.pop();
        let (cond, prongs) = r?;
        Ok(S::Switch(used.then_some(label), cond, prongs))
    }

    /// The labels `items` starts with as prong items, `None` with a `default`,
    /// and their count (transCaseStmt); a label before another has no statement.
    fn labels(&mut self, items: &[StmtId], ty: i64) -> R<Option<(Option<Vec<E>>, usize)>> {
        let f = self.f;
        let mut cases = Some(Vec::new());
        for (n, &s) in items.iter().enumerate() {
            let body = match &f.ast.stmts[s as usize] {
                Stmt::Case { body, .. } => {
                    if let Some(c) = cases.as_mut() {
                        let &(lo, hi) = f.ast.case_labels.get(&s).ok_or(())?;
                        let lo = self.case_item(lo, ty)?;
                        c.push(match hi {
                            Some(hi) => {
                                let hi = self.case_item(hi, ty)?;
                                E::Atom(format!("{}...{}", lo.render(0), hi.render(0)))
                            }
                            None => lo,
                        });
                    }
                    *body
                }
                Stmt::Default { body } => {
                    cases = None;
                    *body
                }
                _ => return Ok(None),
            };
            let empty = matches!(&f.ast.stmts[body as usize], Stmt::Compound(b) if b.is_empty());
            let chained = items.get(n + 1).is_some_and(|&s| {
                matches!(
                    f.ast.stmts[s as usize],
                    Stmt::Case { .. } | Stmt::Default { .. }
                )
            });
            if !(empty && chained) {
                return Ok(Some((cases, n + 1)));
            }
        }
        Err(())
    }

    /// Case label `e` of value `val` converted to the controlling type `ty`.
    /// A label whose value `ty` holds coerces as written, as Aro's evaluated
    /// constant does (Translator.transCastExpr, `.int_cast`).
    fn case_item(&mut self, (e, val): CaseLabel, ty: i64) -> R<E> {
        let from = self.ty(e);
        let fits = i64::try_from(val).is_ok_and(|v| self.fits(v, ty));
        match int(from) && !self.aro_eql(from, ty) && self.literal(e).is_none() && fits {
            true => {
                let x = self.expr(e, As::No)?;
                self.wrap(x, ty, As::With)
            }
            false => self.operand(e, ty),
        }
    }

    /// A prong's statements, from its labels to the first that does not
    /// complete (transSwitchProngStmtInline).
    fn prong(&mut self, items: &[StmtId]) -> R<Vec<S>> {
        let f = self.f;
        self.blocks.push(Block::default());
        let depth = self.objects.len();
        let mut out = Vec::new();
        let r = (|| {
            for &s in items {
                let s = match f.ast.stmts[s as usize] {
                    Stmt::Case { body, .. } | Stmt::Default { body } => body,
                    _ => s,
                };
                self.stmt(&mut out, s)?;
                match out.last() {
                    Some(S::Block(b)) if b.is_empty() => _ = out.pop(),
                    Some(s) if noreturn(s) => break,
                    _ => {}
                }
            }
            Ok(())
        })();
        self.blocks.pop();
        self.objects.truncate(depth);
        r.map(|()| out)
    }

    /// A tag defined in the body, as the `const` its block declares
    /// (Translator.transRecordDecl below the root), and its discard.
    fn tag(&mut self, out: &mut Vec<S>, id: usize) -> R<()> {
        if self.t.containers.contains_key(&id) {
            return Ok(());
        }
        let base = self.t.block_tag_base(id);
        let name = self.declare(&base, false);
        if self.t.tag_keyword(id) == "enum" {
            return self.enumeration(out, id, name);
        }
        let text = self.t.block_record(id, &name).ok_or(())?;
        out.push(S::Text(text));
        out.push(S::Expr(E::Atom(format!("_ = &{}", names::id(&name)))));
        Ok(())
    }

    /// An enumeration defined in the body, named `name`: its constants,
    /// then its type, each with its discard (Translator.transEnumDecl).
    fn enumeration(&mut self, out: &mut Vec<S>, id: usize, name: String) -> R<()> {
        self.t.containers.insert(id, name.clone());
        let (enumerators, ty) = self.t.block_enum(id).ok_or(())?;
        for (n, t, v) in enumerators {
            let n = names::id(&self.declare(&n, false));
            out.push(S::Expr(E::Atom(format!("const {n}: {t} = {v}"))));
            out.push(S::Expr(E::Atom(format!("_ = &{n}"))));
        }
        let n = names::id(&name);
        out.push(S::Expr(E::Atom(format!("const {n} = {ty}"))));
        out.push(S::Expr(E::Atom(format!("_ = &{n}"))));
        Ok(())
    }

    /// A block-scope object, spelled as declared: `var name: T = init;`
    /// and its discard.
    fn local(&mut self, out: &mut Vec<S>, d: u32) -> R<()> {
        let Decl::Local {
            sym,
            ty,
            slot_off,
            ref init,
        } = self.f.ast.decls[d as usize]
        else {
            return Err(());
        };
        let c = self.t.c;
        let name = &c.symbols[sym as usize].name;
        let var = (self.vars.iter())
            .find(|v| v.fp_slot == slot_off && v.type_tag == ty && v.name == *name)
            .ok_or(())?;
        let fnp = match var.fn_ptr_indirection {
            0 => None,
            _ => self.f.ast.decl_fn_types.get(&d).map(|(f, n)| (f, *n)),
        };
        if var.fn_ptr_indirection > 0 && fnp.is_none() {
            return Err(());
        }
        let dims = bounds(var.array_size, &var.array_dims, false);
        let scalar = ct::is_integer_scalar_ty(ty) || ct::is_pointer_ty(ty) || fp(ty);
        if dims.is_empty() && self.t.record_id(ty).is_none() && !scalar {
            return Err(());
        }
        let td = var.decl_spelling.typedef;
        let td = td.filter(|&t| c.symbols[t as usize].class == Token::Typedef as i64);
        let v = View {
            ty,
            top: ct::ptr_depth_of(ty),
            fnp,
            td,
            dims: &dims,
            protos: &[],
        };
        let mut zig_ty = self.t.view_ty(&v).map_err(|_| ())?;
        let init = self.initializer(init, (ty, td), &dims, &mut zig_ty)?;
        let n = self.declare(name, false);
        self.objects.push((sym, Some(slot_off), n.clone(), td));
        let kw = if self.t.c.quals.is_const_object_ty(ty) {
            "const"
        } else {
            "var"
        };
        let id = names::id(&n);
        out.push(S::Var(format!("{kw} {id}: {zig_ty} = "), init));
        out.push(S::Expr(E::Atom(format!("_ = &{id}"))));
        Ok(())
    }

    /// A block-scope object of static storage, declared in a struct of its
    /// own: `const static_local_name = struct { var name: T = init; };` and
    /// its discard, its references `static_local_name.name`
    /// (Translator.transVarDecl). One without an initializer holds zero
    /// (C17 6.7.9p10).
    fn static_local(&mut self, out: &mut Vec<S>, d: u32) -> R<()> {
        let Decl::StaticLocal {
            sym,
            record,
            ref init,
        } = self.f.ast.decls[d as usize]
        else {
            return Err(());
        };
        let c = self.t.c;
        let s = &c.symbols[record as usize];
        let fnp = match s.fn_ptr_indirection {
            0 => None,
            _ => Some(
                self.f
                    .ast
                    .decl_fn_types
                    .get(&d)
                    .map(|(f, n)| (f, *n))
                    .ok_or(())?,
            ),
        };
        let dims = bounds(s.array_size, &s.array_dims, s.is_zero_len_array);
        let td = s.binding.decl_spelling.typedef;
        let td = td.filter(|&t| c.symbols[t as usize].class == Token::Typedef as i64);
        let v = View {
            ty: s.type_,
            top: ct::ptr_depth_of(s.type_),
            fnp,
            td,
            dims: &dims,
            protos: &[],
        };
        let mut zig_ty = self.t.view_ty(&v).map_err(|_| ())?;
        // An initializer that refers to its object has no translation: the
        // reference names no object yet.
        let at = self.objects.len();
        self.objects.push((record, Some(s.val), String::new(), td));
        let value = match init {
            LocalInit::None if s.implicit_zero => E::Atom(self.t.zero_value(&v, &zig_ty)),
            LocalInit::None => return Err(()),
            _ => self.initializer(init, (s.type_, td), &dims, &mut zig_ty)?,
        };
        let name = &c.symbols[sym as usize].name;
        let wrapper = names::id(&self.declare_as(name, &format!("static_local_{name}"), false));
        // A container's declaration may not shadow a local variable.
        let field = match self
            .blocks
            .iter()
            .any(|b| b.vars.iter().any(|v| v.1 == *name))
        {
            true => names::id(&self.declare(name, false)),
            false => names::id(name),
        };
        self.objects[at].2 = format!("{wrapper}.{field}");
        let tls = if s.is_thread_local {
            "threadlocal "
        } else {
            ""
        };
        let kw = if self.t.c.quals.is_const_object_ty(s.type_) {
            "const"
        } else {
            "var"
        };
        let decl = format!("{tls}{kw} {field}: {zig_ty} = {};", value.render(4));
        out.push(S::Text(format!(
            "const {wrapper} = struct {{\n    {decl}\n}};"
        )));
        out.push(S::Expr(E::Atom(format!("_ = &{wrapper}"))));
        Ok(())
    }

    /// Initializer `init` of an object of type `ty`, of bounds `dims`, spelled
    /// `zig_ty` through typedef `td`, which a string literal retypes.
    fn initializer(
        &mut self,
        init: &LocalInit,
        (ty, td): (i64, Option<u32>),
        dims: &[i64],
        zig_ty: &mut String,
    ) -> R<E> {
        Ok(match (init, self.t.record_id(ty)) {
            (LocalInit::None, _) => E::atom("undefined"),
            (
                LocalInit::Runtime {
                    elements, unions, ..
                },
                _,
            ) if !dims.is_empty() => {
                let (x, typed) =
                    self.array_init((ty, zig_ty, td), dims, (elements, unions), (0, true))?;
                if let Some(t) = typed {
                    *zig_ty = t;
                }
                x
            }
            (LocalInit::Fill { byte: 0, .. }, _) if !dims.is_empty() => {
                self.array_init((ty, zig_ty, td), dims, NONE, (0, true))?.0
            }
            _ if !dims.is_empty() => return Err(()),
            (LocalInit::Scalar(e), _) => self.coerced_named(*e, (ty, td))?,
            (
                LocalInit::Runtime {
                    elements, unions, ..
                },
                Some(id),
            ) => self.record_init(id, zig_ty, (elements, unions), 0)?,
            (LocalInit::Fill { byte: 0, .. }, Some(id)) => self.record_init(id, zig_ty, NONE, 0)?,
            _ => return Err(()),
        })
    }

    /// `T{ .f = v, ... }` for the elements of a brace initializer that fall
    /// in record `id` at offset `base`: each member of a struct in order, a
    /// member record from the elements within it, the zero value for one
    /// not given (C17 6.7.9p21), and the one member given of a union
    /// (Translator.transInitListExprRecord).
    fn record_init(&mut self, id: usize, zig_ty: &str, inits: Inits, base: i64) -> R<E> {
        let c = self.t.c;
        let s = &c.structs[id];
        if s.is_union {
            // The member the list names, else the one its only element
            // initializes as a whole.
            let i = match (inits.1.get(&(base, id as u32)), inits.0) {
                (Some(&i), _) => i as usize,
                (None, [el]) => {
                    let mut hits =
                        (0..s.fields.len()).filter(|&i| self.whole(el, &s.fields[i], base));
                    let (Some(i), None) = (hits.next(), hits.next()) else {
                        return Err(());
                    };
                    i
                }
                _ => return Err(()),
            };
            let m = (self.t.zig_members(id).into_iter())
                .find(|m| (m.index..m.index + m.count).contains(&i))
                .ok_or(())?;
            let v = self.member_init(id, &m, inits, base)?;
            return Ok(E::Init(zig_ty.to_string(), alloc::vec![(m.name, v)]));
        }
        let mut fields = Vec::new();
        for m in self.t.zig_members(id) {
            let v = self.member_init(id, &m, inits, base)?;
            fields.push((m.name, v));
        }
        Ok(E::Init(zig_ty.to_string(), fields))
    }

    /// The value of member `m` of record `id` at offset `base` from the
    /// elements within it, its zero value where none is; an anonymous
    /// member's is its record's.
    fn member_init(&mut self, id: usize, m: &ZigMember, inits: Inits, base: i64) -> R<E> {
        let c = self.t.c;
        let f = c.structs[id].fields.get(m.index).ok_or(())?;
        let (member_ty, zero) = self.t.member_spelling(id, m.index).ok_or(())?;
        if let Some(record) = m.anon {
            let run = c.structs[id]
                .anon_members
                .iter()
                .find(|a| a.first as usize == m.index);
            let (at, size) = run
                .map(|a| (base + a.offset as i64, a.size as i64))
                .ok_or(())?;
            let within: Vec<_> = (inits.0.iter())
                .filter(|el| (at..at + size).contains(&el.offset))
                .copied()
                .collect();
            return match within.is_empty() {
                true => Ok(E::Atom(zero)),
                false => self.record_init(record, &member_ty, (&within[..], inits.1), at),
            };
        }
        let at = base + f.offset as i64;
        let end = at + c.size_of_type(f.ty) as i64 * f.array_size.max(1);
        let within: Vec<_> = (inits.0.iter())
            .filter(|el| (at..end).contains(&el.offset))
            .copied()
            .collect();
        let inner = (&within[..], inits.1);
        let value = match &within[..] {
            [el] if self.whole(el, f, base) => match el.value {
                RuntimeInitValue::Expr(e) => Some(e),
                _ => None,
            },
            _ => None,
        };
        Ok(match (value, self.t.record_id(f.ty)) {
            (Some(e), _) => self.coerced_named(e, (f.ty, f.decl_spelling.typedef))?,
            _ if within.is_empty() => E::Atom(zero),
            _ if f.array_size > 0 && !f.zero_len => {
                let dims = field_dims(f);
                let elem = (f.ty, &member_ty[..], f.decl_spelling.typedef);
                self.array_init(elem, &dims, inner, (at, false))?.0
            }
            (None, Some(record)) if f.array_size == 0 => {
                self.record_init(record, &member_ty, inner, at)?
            }
            _ => return Err(()),
        })
    }

    /// The initializer of an array of type `zt`, spelled through typedef
    /// `td`, `dims` its bounds and `elem` its element type, from the
    /// `elements` at offset `base`: the string literal that initializes it,
    /// or the runs of the elements given as `[n]T{ v, ... }` and of those
    /// left out as zero fillers, concatenated, `T` as the declaration of the
    /// typedef that names the array spells it; with the array's type where a
    /// string gives it to the declared object, `own` (Translator.transArrayInit).
    fn array_init(
        &mut self,
        (elem, zt, td): (i64, &str, Option<u32>),
        dims: &[i64],
        (elements, unions): Inits,
        (base, own): (i64, bool),
    ) -> R<(E, Option<String>)> {
        let (len, sub) = (*dims.first().ok_or(())?, &dims[1..]);
        let prefix = format!("[{len}]");
        let (mut zt, mut td) = (Cow::Borrowed(zt), td);
        while !zt.starts_with(&prefix) {
            let t = td.ok_or(())? as usize;
            zt = Cow::Owned(self.t.typedef_body(t).map_err(|_| ())?);
            td = self.t.c.symbols[t].binding.decl_spelling.typedef;
        }
        let item_zt = zt.strip_prefix(&prefix).ok_or(())?;
        if sub.is_empty()
            && self.t.record_id(elem).is_none()
            && let Some(s) = self.string_init(elements, (base, own), len, item_zt)?
        {
            return Ok(s);
        }
        let span = self.t.c.size_of_type(elem) as i64 * sub.iter().product::<i64>();
        let zeroes = format!("@import(\"std\").mem.zeroes({item_zt})");
        let zero = match (sub.is_empty(), ct::ptr_depth_of(elem)) {
            (true, 0) if ct::enum_id_of(elem).is_some() => zeroes,
            (true, top) => {
                let v = View {
                    ty: elem,
                    top,
                    fnp: None,
                    td: None,
                    dims: &[],
                    protos: &[],
                };
                self.t.zero_value(&v, item_zt)
            }
            (false, _) => zeroes,
        };
        let (mut parts, mut items, mut gap) = (Vec::new(), Vec::new(), 0);
        for at in (0..len).map(|i| base + i * span) {
            let within: Vec<_> = (elements.iter())
                .filter(|el| (at..at + span).contains(&el.offset))
                .copied()
                .collect();
            if within.is_empty() {
                if !items.is_empty() {
                    parts.push(E::Array(format!("[{}]{item_zt}", items.len()), items));
                    items = Vec::new();
                }
                gap += 1;
                continue;
            }
            if gap > 0 {
                parts.push(filler(gap, item_zt, &zero));
                gap = 0;
            }
            items.push(
                match (sub.is_empty(), self.t.record_id(elem), &within[..]) {
                    (false, ..) => {
                        self.array_init((elem, item_zt, td), sub, (&within, unions), (at, false))?
                            .0
                    }
                    (true, Some(id), _) if ct::ptr_depth_of(elem) == 0 => {
                        self.record_init(id, item_zt, (&within, unions), at)?
                    }
                    (true, _, [el]) => match el.value {
                        RuntimeInitValue::Expr(e)
                            if el.offset == at
                                && el.bitfield.is_none()
                                && self.same(el.ty, elem) =>
                        {
                            self.coerced(e, elem)?
                        }
                        _ => return Err(()),
                    },
                    _ => return Err(()),
                },
            );
        }
        if !items.is_empty() {
            parts.push(E::Array(format!("[{}]{item_zt}", items.len()), items));
        }
        if gap > 0 {
            parts.push(filler(gap, item_zt, &zero));
        }
        let cat = |l, r| E::Cat(Box::new(l), Box::new(r));
        Ok((
            parts.into_iter().reduce(cat).unwrap_or(E::atom(".{}")),
            None,
        ))
    }

    /// The string literal that begins the `elements` at `base` and
    /// initializes the array of `len` elements of type `zt` from there:
    /// `"s".*`, cut to the array as `"s"[0..n].*`, padded with zeros, and
    /// the array's type, `[n:0]T` where it holds the literal and its
    /// terminator exactly (Translator.transStringLiteralInitializer,
    /// transTypeInit). A member or an element keeps its type, `[n + 1]T`,
    /// which `"s".*` of type `[n:0]T` does not coerce to, so its terminator
    /// is padded as a zero.
    fn string_init(
        &self,
        elements: &[RuntimeInitElement],
        (base, own): (i64, bool),
        len: i64,
        zt: &str,
    ) -> R<Option<(E, Option<String>)>> {
        let Some(lit) = self.string_init_literal(elements, base) else {
            return Ok(None);
        };
        let Some(&Spelling::String { bytes }) = self.f.ast.spellings.get(&lit) else {
            return Err(());
        };
        let s = self.string(lit).ok_or(())?;
        let chars = i64::from(bytes) - 1;
        let sentinel = own && len == chars + 1;
        let size = if sentinel { chars } else { len };
        let n = chars.min(size);
        let x = match n {
            _ if size == 0 => E::Array(
                format!("[0{}]{zt}", if sentinel { ":0" } else { "" }),
                Vec::new(),
            ),
            0 => filler(size, zt, "0"),
            _ if chars == size => E::Deref(Box::new(s)),
            _ => E::Deref(Box::new(E::Atom(format!("{}[0..{n}]", s.render(0))))),
        };
        let x = match n > 0 && n < size {
            true => E::Cat(Box::new(x), Box::new(filler(size - chars, zt, "0"))),
            false => x,
        };
        let typed = match sentinel {
            true => format!("[{chars}:0]{zt}"),
            false => format!("[{len}]{zt}"),
        };
        Ok(Some((x, Some(typed))))
    }

    /// The string literal whose elements begin with the one at `base`.
    fn string_init_literal(&self, elements: &[RuntimeInitElement], base: i64) -> Option<ExprId> {
        let el = elements.iter().find(|el| el.offset == base)?;
        let RuntimeInitValue::Expr(e) = el.value else {
            return None;
        };
        match self.f.ast.spellings.get(&e) {
            Some(&Spelling::StringInit(lit)) => Some(lit),
            _ => None,
        }
    }

    /// Expression statement `e` onto `out`: the operands of a comma
    /// expression each as one (Translator.transCommaExpr, unused).
    fn effects(&mut self, out: &mut Vec<S>, e: ExprId) -> R<()> {
        match *self.node(e) {
            Expr::Comma { lhs, rhs, .. } => {
                self.effects(out, lhs)?;
                self.effects(out, rhs)
            }
            Expr::Cast { child, to_ty } if ct::is_void_ty(to_ty) => self.effects(out, child),
            _ => {
                out.push(self.unused(e)?);
                Ok(())
            }
        }
    }

    /// `e` as an expression statement (Translator.transExpr, unused).
    fn unused(&mut self, e: ExprId) -> R<S> {
        if let Expr::Comma { .. } = self.node(e) {
            let mut out = Vec::new();
            self.effects(&mut out, e)?;
            return Ok(S::Block(out));
        }
        Ok(S::Expr(match *self.node(e) {
            Expr::Assign { lhs, rhs, .. } => {
                let lt = (self.ty(lhs), self.pointee_typedef(lhs));
                let l = self.expr(lhs, As::With)?;
                E::Assign("=", Box::new(l), Box::new(self.coerced_named(rhs, lt)?))
            }
            Expr::CompoundAssign {
                op,
                lhs,
                rhs,
                ty,
                op_ty,
                ..
            } => return self.compound(op, lhs, rhs, (ty, op_ty), false),
            Expr::PreInc { lvalue, by, ty, .. } | Expr::PostInc { lvalue, by, ty, .. } => {
                let l = self.expr(lvalue, As::With)?;
                E::Assign(step_op(by, ty), Box::new(l), Box::new(E::atom("1")))
            }
            Expr::Call { ty, .. } if ct::is_void_ty(ty) => self.expr(e, As::With)?,
            Expr::Cast { child, to_ty } if ct::is_void_ty(to_ty) => return self.unused(child),
            Expr::StmtExpr { block, .. } => return self.block(block),
            // An unused array does not decay (Translator.transExpr, .unused).
            _ => match self.array(e)? {
                Some(x) => E::Discard(Box::new(x)),
                None => E::Discard(Box::new(self.expr(e, As::With)?)),
            },
        }))
    }

    /// `lhs op= rhs` (Translator.transCompoundAssign): in place where the
    /// operation is done in the type of `lhs`, otherwise through a
    /// reference to it, as a labeled block where the value is `used`.
    fn compound(
        &mut self,
        op: BinOp,
        lhs: ExprId,
        rhs: ExprId,
        tys: (i64, i64),
        used: bool,
    ) -> R<S> {
        let shift = matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru);
        // Aro computes the operation in the type its usual arithmetic
        // conversions give the left operand and `rhs` (Parser.assignExpr).
        let (ty, op_ty) = match shift {
            true => tys,
            false => (tys.0, self.int_common(tys.0, self.ty(rhs)).unwrap_or(tys.1)),
        };
        if !int(ty) && !fp(ty) || !int(op_ty) && !fp(op_ty) {
            return Err(());
        }
        let signed_div = int(ty) && !unsigned(ty) && matches!(op, BinOp::Div | BinOp::Mod);
        let simple = (self.same(ty, op_ty) && !signed_div)
            .then(|| assign_op(op, wraps(ty)))
            .flatten();
        let rhs_value = |b: &mut Self| match shift {
            true => Ok(E::Builtin("intCast", alloc::vec![b.count(lhs, rhs)?])),
            false => b.arith_coerced(rhs, op_ty),
        };
        if let (false, Some(zop)) = (used, simple) {
            let l = self.expr(lhs, As::With)?;
            return Ok(S::Expr(E::Assign(
                zop,
                Box::new(l),
                Box::new(rhs_value(self)?),
            )));
        }
        self.blocks.push(Block::default());
        let label = used.then(|| self.declare("blk", false));
        let r = (|| {
            let r = self.declare("ref", true);
            let deref = E::Deref(Box::new(E::Ident(r.clone())));
            let place = E::AddrOf(Box::new(self.expr(lhs, As::No)?));
            let mut stmts = alloc::vec![E::Const(r.clone(), Box::new(place))];
            let effect = match simple {
                Some(zop) => E::Assign(zop, Box::new(deref), Box::new(rhs_value(self)?)),
                None => {
                    let l = match self.aro_eql(ty, op_ty) {
                        true => deref.clone(),
                        false => self.conversion(deref.clone(), ty, op_ty, As::With)?,
                    };
                    let r = match shift {
                        true => rhs_value(self)?,
                        false => self.arith_operand(rhs, (op_ty, None))?,
                    };
                    let v = self.arith(op, l, r, op_ty)?;
                    let v = from_bool(self.conversion(v, op_ty, ty, As::No)?);
                    E::Assign("=", Box::new(deref), Box::new(v))
                }
            };
            stmts.push(effect);
            Ok((r, stmts))
        })();
        self.blocks.pop();
        let (r, mut stmts) = r?;
        Ok(match label {
            Some(l) => {
                stmts.push(E::Atom(format!("break :{l} {r}.*")));
                S::Expr(E::labeled(l, &stmts))
            }
            None => S::Block(stmts.into_iter().map(S::Expr).collect()),
        })
    }

    /// `e` as a condition (Translator.transBoolExpr).
    fn cond(&mut self, e: ExprId) -> R<E> {
        if let Some(val) = self.literal(e) {
            return Ok(E::atom(if val == 0 { "false" } else { "true" }));
        }
        if let Some(s) = self.string(e) {
            let addr = E::Builtin("intFromPtr", alloc::vec![s]);
            return Ok(E::bin("!=", addr, E::atom("0")));
        }
        let ty = self.ty(e);
        let x = self.expr(e, As::With)?;
        Ok(to_bool(x, ty))
    }

    /// Controlling expression or `!`, `&&` or `||` operand `e` as a condition,
    /// after the integer promotion Aro gives it (Result.usualUnaryConversion).
    fn promoted_cond(&mut self, e: ExprId) -> R<E> {
        let ty = self.ty(e);
        match self.aro_promote(ty) {
            Some(p) if !self.same(p, ty) && !ct::is_bool_ty(ty) && self.literal(e).is_none() => {
                Ok(to_bool(self.operand(e, p)?, p))
            }
            _ => self.cond(e),
        }
    }

    /// `e` converted to `to` where C coerces it: a return value, the right
    /// operand of an assignment, an argument or an initializer
    /// (Translator.transExprCoercing).
    fn coerced(&mut self, e: ExprId, to: i64) -> R<E> {
        self.coerced_named(e, (to, None))
    }

    /// [`Self::coerced`] to type `to` declared through typedef `td`.
    fn coerced_named(&mut self, e: ExprId, (to, td): (i64, Option<u32>)) -> R<E> {
        let x = match *self.node(e) {
            Expr::Cast { child, to_ty } if self.same(to_ty, to) && !self.pointee(e) => {
                self.cast(e, child, to_ty, As::No)?
            }
            _ => self.convert_named(e, (to, td), As::No)?,
        };
        Ok(match ct::is_bool_ty(to) {
            true => x,
            false => from_bool(x),
        })
    }

    /// `e` converted to `to` as C converts it implicitly.
    fn convert(&mut self, e: ExprId, to: i64, a: As) -> R<E> {
        self.convert_named(e, (to, None), a)
    }

    /// [`Self::convert`] to type `to` spelled through typedef `td`.
    fn convert_named(&mut self, e: ExprId, (to, td): (i64, Option<u32>), a: As) -> R<E> {
        let from = self.ty(e);
        let named = ((from, self.pointee_typedef(e)), (to, td));
        // An operand of the type it converts to is not converted, and is
        // spelled as its own type.
        let td = td.filter(|_| !self.aro_eql(from, to));
        if ct::is_pointer_ty(to) && self.null_const(e) {
            return self.wrap(E::atom("null"), to, a);
        }
        // A string literal converts to a pointer to its element type, as
        // qualified there, as an array converts (Translator.transImplicitCast).
        if let Some(s) = self.string(e)
            && ct::is_pointer_ty(to)
            && self.same(
                self.t.c.quals.pointee_ty(to),
                self.t.c.quals.pointee_ty(from),
            )
            && self
                .t
                .c
                .quals
                .level_qualifiers(to, ct::ptr_depth_of(to) - 1)
                .0
        {
            return Ok(s);
        }
        // A pointer converted to one to the same type with more qualifiers
        // is no cast, and a cast so converted is one to the destination
        // (Result.castToPointer, Translator.transCastExpr).
        if self.adds_qualifiers(named.0, named.1) {
            return match *self.node(e) {
                Expr::Cast { child, to_ty } if !ct::is_void_ty(to_ty) && !self.pointee(e) => {
                    self.cast(e, child, to, a)
                }
                _ => self.expr(e, a),
            };
        }
        if let Some(val) = self.literal(e)
            && int(to)
            && (self.same(from, to) || self.fits(val, to))
            && val >= 0
        {
            return match self.named(e) {
                Some(name) if self.aro_eql(from, to) => Ok(E::Ident(name)),
                Some(name) => self.wrap_named(E::Ident(name), (to, td), a),
                // Aro inserts no conversion between an enumerated type and
                // its integer type (Result.castToInt).
                None if self.aro_eql(from, to) => {
                    self.wrap(E::Atom(self.literal_text(e, val as u64)), from, a)
                }
                None => self.wrap_named(E::Atom(self.literal_text(e, val as u64)), (to, td), a),
            };
        }
        if self.eql(from, to) && !self.discards(named.0, named.1) {
            return self.expr(e, a);
        }
        let x = self.expr(e, As::With)?;
        self.conversion_named(x, named.0, named.1, a)
    }

    /// Integer literal `e`'s value; a `sizeof` is a value (Translator.transTypeInfo),
    /// and a parenthesized literal an expression (Parser.primaryExpr).
    fn literal(&self, e: ExprId) -> Option<i64> {
        if self.f.ast.grouped.contains(&e) {
            return None;
        }
        match (self.node(e), self.f.ast.spellings.get(&e)) {
            (_, Some(Spelling::SizeofType { .. } | Spelling::SizeofExpr(_))) => None,
            (&Expr::IntLit { val, .. }, _) => Some(val),
            _ => None,
        }
    }

    /// Whether `val` is a value of integer type `ty`.
    fn fits(&self, val: i64, ty: i64) -> bool {
        let bits = self.bits(ty);
        match unsigned(ty) {
            true => val >= 0 && (bits >= 63 || val < 1i64 << bits),
            false => bits >= 64 || (-(1i64 << (bits - 1))..1i64 << (bits - 1)).contains(&val),
        }
    }

    /// The value of integer constant expression `e` (C17 6.6p6), which Aro
    /// keeps for the node (Result.saveValue).
    fn value(&self, e: ExprId) -> Option<i64> {
        use crate::badc_codegen::ir::{eval_int_binop, is_int_comparison_op};
        let v = match *self.node(e) {
            Expr::IntLit { val, .. } => val,
            Expr::Binary { op, lhs, rhs, .. }
                if is_int_comparison_op(op)
                    || enum_arith(op)
                    || matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru) =>
            {
                eval_int_binop(op, self.value(lhs)?, self.value(rhs)?).ok()?
            }
            Expr::Unary { op, child, .. } => match op {
                UnOp::Neg => self.value(child)?.wrapping_neg(),
                UnOp::BitNot => !self.value(child)?,
                UnOp::Renormalize { .. } => self.value(child)?,
                _ => return None,
            },
            Expr::Cast { child, to_ty } if int(to_ty) || ct::is_bool_ty(to_ty) => {
                self.value(child)?
            }
            Expr::Ternary {
                cond,
                then_e,
                else_e,
                elvis: false,
                ..
            } => self.value(if self.value(cond)? != 0 {
                then_e
            } else {
                else_e
            })?,
            Expr::ShortCircuit { op, lhs, rhs, .. } => {
                let l = self.value(lhs)? != 0;
                match (op, l) {
                    (ShortCircuitOp::Lan, false) | (ShortCircuitOp::Lor, true) => l as i64,
                    _ => (self.value(rhs)? != 0) as i64,
                }
            }
            _ => return None,
        };
        let ty = expr_ty(self.node(e));
        Some(match (ct::is_bool_ty(ty), self.bits(ty)) {
            (true, _) => (v != 0) as i64,
            (false, b @ 1..64) if unsigned(ty) => v & ((1u64 << b) - 1) as i64,
            (false, b @ 1..64) => v << (64 - b) >> (64 - b),
            _ => v,
        })
    }

    fn bits(&self, ty: i64) -> u32 {
        (self.t.c.size_of_type(ty) * 8) as u32
    }

    /// Aro's integer rank: the width, then the kind (QualType.intRank).
    fn rank(&self, ty: i64) -> u32 {
        self.bits(ty) * 8 + kind(ty) as u32
    }

    /// `@as(T, x)` unless `a` leaves the type out.
    fn wrap(&mut self, x: E, ty: i64, a: As) -> R<E> {
        self.wrap_named(x, (ty, None), a)
    }

    /// [`Self::wrap`] in type `ty` spelled through typedef `td`.
    fn wrap_named(&mut self, x: E, (ty, td): (i64, Option<u32>), a: As) -> R<E> {
        Ok(match (a, td) {
            (As::With, Some(td)) => {
                E::Builtin("as", alloc::vec![E::Atom(self.typedef_ty(td, ty, &[])?), x])
            }
            (As::With, None) => E::Builtin("as", alloc::vec![E::Atom(self.zig_ty(ty)?), x]),
            (As::No, _) => x,
        })
    }

    /// Value `x` of type `from` converted to `to` (Translator.transCastExpr).
    fn conversion(&mut self, x: E, from: i64, to: i64, a: As) -> R<E> {
        self.conversion_named(x, (from, None), (to, None), a)
    }

    /// [`Self::conversion`] from type `from` and to type `to`, each named
    /// through a typedef, which spells `to`.
    fn conversion_named(&mut self, x: E, from: Named, (to, td): Named, a: As) -> R<E> {
        let (from, ftd) = from;
        let v = if ct::is_bool_ty(to) {
            return Ok(to_bool(x, from));
        } else if ct::is_bool_ty(from) && int(to) {
            E::Builtin("intFromBool", alloc::vec![x])
        } else if int(from) && int(to) {
            self.int_cast(x, from, to)
        } else if ct::is_pointer_ty(from) && ct::is_pointer_ty(to) {
            self.ptr_cast(x, (from, ftd), (to, td), false)
        } else if fp(from) && fp(to) {
            E::Builtin("floatCast", alloc::vec![x])
        } else if int(from) && fp(to) {
            E::Builtin("floatFromInt", alloc::vec![x])
        } else if fp(from) && int(to) {
            E::Builtin("intFromFloat", alloc::vec![x])
        } else if ct::is_pointer_ty(from) && int(to) {
            E::Builtin(
                "intCast",
                alloc::vec![E::Builtin("intFromPtr", alloc::vec![x])],
            )
        } else if int(from) && ct::is_pointer_ty(to) {
            let x = match !unsigned(from) || self.bits(from) > 64 {
                true => E::Builtin("as", alloc::vec![E::atom("usize"), int_cast(x)]),
                false => from_bool(x),
            };
            E::Builtin("ptrFromInt", alloc::vec![x])
        } else {
            return Err(());
        };
        self.wrap_named(v, (to, td), a)
    }

    /// Translator.transIntCast: a narrowing truncates, a change of sign
    /// bit-casts through the source's signedness at the destination width.
    fn int_cast(&self, x: E, from: i64, to: i64) -> E {
        use core::cmp::Ordering::{Equal, Greater, Less};
        let order = self.rank_order(from, to);
        let bitcast = unsigned(from) != unsigned(to) && !(unsigned(from) && order == Less);
        let mut x = match x.is_bool() {
            true => E::Builtin("intFromBool", alloc::vec![x]),
            false if order == Greater => E::Builtin("truncate", alloc::vec![x]),
            false => x,
        };
        if bitcast {
            if order != Equal {
                let w = int_width_ty(kind(to), !unsigned(from));
                x = E::Builtin("as", alloc::vec![E::atom(w), x]);
            }
            x = E::Builtin("bitCast", alloc::vec![x]);
        }
        x
    }

    /// Translator.transCastExpr's `bitcast` of a pointer: aligned to the
    /// destination, with the qualifiers the destination drops cast off, a
    /// function's `const` among them where the source leads to one (`func`),
    /// nested in the order `zig fmt` gives a chain of casts.
    fn ptr_cast(&self, x: E, from: Named, to: Named, func: bool) -> E {
        let ((fc, fv), (tc, tv)) = (self.pointee_quals(from), self.pointee_quals(to));
        let kept = self.same(from.0, to.0) || self.arrays_eql(from.0, to.0);
        if kept && (fc, fv) == (tc, tv) && !func {
            return x;
        }
        let mut x = x;
        if fv && !tv {
            x = E::Builtin("volatileCast", alloc::vec![x]);
        }
        if (fc || func) && !tc {
            x = E::Builtin("constCast", alloc::vec![x]);
        }
        let aligned = E::Builtin("alignCast", alloc::vec![x]);
        E::Builtin("ptrCast", alloc::vec![aligned])
    }

    /// The cast of `child` to `to` (Translator.transCastExpr).
    fn cast(&mut self, e: ExprId, child: ExprId, to: i64, a: As) -> R<E> {
        if ct::is_void_ty(to) {
            return self.expr(child, a);
        }
        let (from, fns) = (self.ty(child), (self.value_fn(e), self.value_fn(child)));
        let kept = fns.0 == fns.1 && (fns.0.is_none() || self.same(from, to));
        // An explicit cast that adds qualifiers is a bitcast (Result.castType),
        // and one of an integer constant converts it as written: only an
        // implicit conversion takes its value (Translator.transCastExpr).
        let literal =
            int(from) && int(to) && !self.aro_eql(from, to) && self.literal(child).is_some();
        let named = (
            (from, self.pointee_typedef(child)),
            (to, self.pointee_typedef(e)),
        );
        if kept && !self.adds_qualifiers(named.0, named.1) && !literal
            || ct::is_pointer_ty(to) && self.null_const(child)
        {
            return self.convert(child, to, a);
        }
        // A function pointer cast to another pointer type, or a pointer to
        // one (C17 6.3.2.3p7-8): a function designator is taken by its
        // address (Translator.transPointerCastExpr).
        let func = matches!(fns.1, Some((_, 1)));
        let v = match *self.node(child) {
            _ if !ct::is_pointer_ty(from) || !ct::is_pointer_ty(to) => {
                let x = self.expr(child, As::With)?;
                self.conversion(x, from, to, As::No)?
            }
            Expr::Ident {
                sym, class, val, ..
            } if class == Token::Fun as i64 || class == Token::Sys as i64 => {
                let x = E::AddrOf(Box::new(self.ident(sym, class, val)?));
                self.ptr_cast(x, named.0, named.1, func)
            }
            _ => {
                let x = self.expr(child, As::With)?;
                self.ptr_cast(x, named.0, named.1, func)
            }
        };
        Ok(match a {
            As::With => E::Builtin("as", alloc::vec![E::Atom(self.value_ty(e, to)?), v]),
            As::No => v,
        })
    }

    /// Type `ty` of value `e`, spelled with the function type it leads to
    /// and through the typedef its declaration names, which Aro's type of
    /// `e` keeps.
    fn value_ty(&mut self, e: ExprId, ty: i64) -> R<String> {
        let v = View {
            ty,
            top: ct::ptr_depth_of(ty),
            fnp: self.value_fn(e),
            td: self.base_name(e),
            dims: &[],
            protos: &[],
        };
        self.t.view_ty(&v).map_err(|_| ())
    }

    /// The function type value `e` leads to and its pointer levels, a
    /// designator's as the pointer it converts to (C17 6.3.2.1p4), through
    /// the loads `*` makes (Compiler::expr_fn).
    fn value_fn(&self, e: ExprId) -> Option<(&'c crate::badc_codegen::symbol::FnType, i64)> {
        let f: &'c FinishedFunction = self.f;
        let (t, n) = match (f.ast.fn_types.get(&e), self.node(e)) {
            (Some((t, n)), _) => (t, *n),
            (
                None,
                &Expr::Unary {
                    op: UnOp::Deref,
                    child,
                    ..
                },
            ) => {
                let (t, n) = self.value_fn(child)?;
                (t, n - 1)
            }
            _ => return None,
        };
        Some((t, n.max(1)))
    }

    /// Type `ty` of bounds `dims` spelled with typedef `td`.
    fn typedef_ty(&mut self, td: u32, ty: i64, dims: &[i64]) -> R<String> {
        let v = View {
            ty,
            top: ct::ptr_depth_of(ty),
            fnp: None,
            td: Some(td),
            dims,
            protos: &[],
        };
        self.t.view_ty(&v).map_err(|_| ())
    }

    fn zig_ty(&mut self, ty: i64) -> R<String> {
        let v = View {
            ty,
            top: ct::ptr_depth_of(ty),
            fnp: None,
            td: None,
            dims: &[],
            protos: &[],
        };
        self.t.view_ty(&v).map_err(|_| ())
    }

    /// `e` as an operand of an operator computed in type `to`.
    fn operand(&mut self, e: ExprId, to: i64) -> R<E> {
        self.operand_named(e, (to, None))
    }

    /// [`Self::operand`] in type `to` spelled through typedef `td`.
    fn operand_named(&mut self, e: ExprId, to: (i64, Option<u32>)) -> R<E> {
        Ok(from_bool(self.convert_named(e, to, As::With)?))
    }

    /// The promoted type of operand `e` of the usual arithmetic conversions
    /// to `to`, where it is a further type (Parser.usualArithmeticConversion).
    fn promotion(&self, e: ExprId, to: i64) -> Option<i64> {
        let from = self.ty(e);
        let p = self.aro_promote(from).filter(|&p| !self.same(p, from))?;
        (!self.aro_eql(p, to)).then_some(p)
    }

    /// Operand `e` of the usual arithmetic conversions to `to`, promoted
    /// first.
    fn arith_operand(&mut self, e: ExprId, to: (i64, Option<u32>)) -> R<E> {
        let Some(p) = self.promotion(e, to.0) else {
            return self.operand_named(e, to);
        };
        let x = self.convert(e, p, As::With)?;
        Ok(from_bool(self.conversion_named(
            x,
            (p, None),
            to,
            As::With,
        )?))
    }

    /// The right operand of a compound assignment converted to the
    /// operation's type `to`, promoted first (Translator.transCompoundAssign).
    fn arith_coerced(&mut self, e: ExprId, to: i64) -> R<E> {
        let Some(p) = self.promotion(e, to) else {
            return self.coerced(e, to);
        };
        let x = self.convert(e, p, As::With)?;
        Ok(from_bool(self.conversion(x, p, to, As::No)?))
    }

    /// The name of the enumeration constant literal `e` spells, as this
    /// body declares it or as the file scope does, or of the macro it
    /// came from.
    fn named(&self, e: ExprId) -> Option<String> {
        let Some(&Spelling::Enumerator(sym)) = self.f.ast.spellings.get(&e) else {
            // A constant a macro gave, unless a declaration so far takes
            // the name (Translator.checkLiteralMacro).
            let m = self.f.ast.literal_macros.get(&e)?;
            let free = self.t.literal_macros.contains(m) && !self.t.sym_table.contains(m);
            return free.then(|| names::id(m));
        };
        let name = &self.t.c.symbols[sym as usize].name;
        let mut declared = self.blocks.iter().rev().flat_map(|b| b.vars.iter().rev());
        let alias = declared.find(|(base, _)| base == name).map(|v| &v.1);
        Some(names::id(alias.unwrap_or(name)))
    }

    /// Literal `e` of value `val`: a character constant as Zig writes one
    /// (Translator.transCharLiteral), else the number.
    fn literal_text(&self, e: ExprId, val: u64) -> String {
        let Some(&Spelling::Char { wide }) = self.f.ast.spellings.get(&e) else {
            return val.to_string();
        };
        match u8::try_from(val) {
            Ok(c) if !wide => format!("'{}'", char_escape(c)),
            _ if !wide => val.to_string(),
            _ => format!("'\\u{{{val:x}}}'"),
        }
    }

    fn expr(&mut self, e: ExprId, a: As) -> R<E> {
        // A parenthesized expression is translated as it is where no type
        // is coerced (Translator.transExprCoercing).
        let a = match self.f.ast.grouped.contains(&e) {
            true => As::With,
            false => a,
        };
        match self.f.ast.spellings.get(&e) {
            Some(Spelling::ArrayAddress { .. }) => {
                return Ok(E::AddrOf(Box::new(self.array_object(e)?.ok_or(())?)));
            }
            Some(&Spelling::SizeofType { ty, .. }) if self.t.demoted_to_opaque(ty) => {
                return Err(());
            }
            Some(&Spelling::SizeofType { ty, typedef, alone }) => {
                let t = match typedef {
                    Some(td) if alone => {
                        let dims = types::sym_dims(&self.t.c.symbols[td as usize]);
                        self.typedef_ty(td, ty, &dims)?
                    }
                    Some(td) => self.typedef_ty(td, ty, &[])?,
                    None => self.zig_ty(ty)?,
                };
                return Ok(E::Builtin("sizeOf", alloc::vec![E::Atom(t)]));
            }
            Some(&Spelling::SizeofExpr(x)) => {
                let v = match (self.array_object(x)?, self.string(x)) {
                    (Some(v), _) => v,
                    (None, Some(s)) => E::Deref(Box::new(s)),
                    (None, None) => self.expr(x, As::With)?,
                };
                let t = E::Builtin("TypeOf", alloc::vec![v]);
                return Ok(E::Builtin("sizeOf", alloc::vec![t]));
            }
            _ => {}
        }
        if let Some(x) = self.array(e)? {
            let aligned = E::Builtin("alignCast", alloc::vec![E::AddrOf(Box::new(x))]);
            let x = E::Builtin("ptrCast", alloc::vec![aligned]);
            return Ok(match a {
                As::With => {
                    E::Builtin("as", alloc::vec![E::Atom(self.value_ty(e, self.ty(e))?), x])
                }
                As::No => x,
            });
        }
        if let Some(name) = self.named(e) {
            return Ok(E::Ident(name));
        }
        if let Some(lhs) = self.renormalized(e) {
            return self.expr(lhs, As::With);
        }
        match (self.f.ast.spellings.get(&e), self.node(e)) {
            (Some(Spelling::LogicalNot), &Expr::Binary { lhs, .. }) => {
                return Ok(E::Prefix("!", Box::new(self.promoted_cond(lhs)?)));
            }
            (Some(Spelling::BitNot), &Expr::Binary { lhs, ty, .. }) => {
                return Ok(E::Prefix("~", Box::new(self.operand(lhs, ty)?)));
            }
            _ => {}
        }
        Ok(match *self.node(e) {
            Expr::IntLit { val, ty } if unsigned(ty) => {
                let mask = u64::MAX >> 64u32.saturating_sub(self.bits(ty));
                let text = self.literal_text(e, val as u64 & mask);
                self.wrap(E::Atom(text), ty, a)?
            }
            Expr::IntLit { val, ty } => match val < 0 {
                true => {
                    let magnitude = E::Atom(val.unsigned_abs().to_string());
                    E::Prefix("-", Box::new(self.wrap(magnitude, ty, As::With)?))
                }
                false => self.wrap(E::Atom(self.literal_text(e, val as u64)), ty, a)?,
            },
            Expr::FloatLit { bits, ty } => {
                let (text, negative) = float_text(bits, ty).ok_or(())?;
                match negative {
                    true => E::Prefix("-", Box::new(self.wrap(E::Atom(text), ty, As::With)?)),
                    false => self.wrap(E::Atom(text), ty, a)?,
                }
            }
            Expr::Ident {
                sym, class, val, ..
            } => match self.f.ast.spellings.get(&e) {
                Some(Spelling::FunctionAddress) => {
                    E::AddrOf(Box::new(self.ident(sym, class, val)?))
                }
                _ => self.ident(sym, class, val)?,
            },
            Expr::Unary { op, child, ty } => match op {
                UnOp::Renormalize { .. } => return self.expr(child, a),
                UnOp::Neg if fp(ty) => E::Prefix("-", Box::new(self.operand(child, ty)?)),
                UnOp::Neg if int(ty) => {
                    let x = self.operand(child, ty)?;
                    E::Prefix(if unsigned(ty) { "-%" } else { "-" }, Box::new(x))
                }
                UnOp::BitNot if int(ty) => E::Prefix("~", Box::new(self.operand(child, ty)?)),
                UnOp::Deref if self.t.demoted_to_opaque(ty) => return Err(()),
                UnOp::Deref => E::Deref(Box::new(self.expr(child, As::With)?)),
                UnOp::AddrOf => match self.node(child) {
                    Expr::CompoundLiteral { .. } => self.literal_address(child)?,
                    _ => E::AddrOf(Box::new(self.expr(child, As::With)?)),
                },
                _ => return Err(()),
            },
            Expr::Binary { op, lhs, rhs, ty } => self.binary(op, lhs, rhs, ty)?,
            Expr::ShortCircuit { op, lhs, rhs, .. } => {
                let (l, r) = (self.promoted_cond(lhs)?, self.promoted_cond(rhs)?);
                let zop = match op {
                    ShortCircuitOp::Lan => "and",
                    ShortCircuitOp::Lor => "or",
                };
                E::bin(zop, l, r)
            }
            Expr::Ternary {
                cond,
                then_e,
                else_e,
                ty,
                elvis: false,
            } => {
                let c = self.cond(cond)?;
                let (x, y) = match int(ty) || fp(ty) {
                    true => {
                        let (t, f) = (self.written(then_e, ty), self.written(else_e, ty));
                        let ty = self.ty(e);
                        let to = (ty, self.common_name(t, f, ty));
                        (self.arith_operand(t, to)?, self.arith_operand(f, to)?)
                    }
                    false => (self.operand(then_e, ty)?, self.operand(else_e, ty)?),
                };
                E::If(Box::new(c), Box::new(x), Box::new(y))
            }
            Expr::Cast { child, to_ty } => match self.f.ast.spellings.get(&e) {
                Some(&Spelling::Typedef(td)) if a == As::With && !ct::is_void_ty(to_ty) => {
                    let x = self.cast(e, child, to_ty, As::No)?;
                    let td_ty = self.typedef_ty(td, to_ty, &[])?;
                    E::Builtin("as", alloc::vec![E::Atom(td_ty), x])
                }
                _ => self.cast(e, child, to_ty, a)?,
            },
            Expr::Call {
                callee, ref args, ..
            } => self.call(callee, args)?,
            Expr::Member { bitfield: None, .. } => self.member(e)?,
            Expr::Intrinsic { kind, ref args, .. } => self.intrinsic(kind, args)?,
            Expr::Index { array, idx, ty } => {
                let i = self.unscale(idx, ty).ok_or(())?;
                // An array is indexed itself (Translator.transArrayAccess).
                let base = match (self.string(array), self.node(array)) {
                    (Some(s), _) => s,
                    (None, &Expr::CompoundLiteral { array_size, .. }) if array_size > 0 => {
                        self.array_literal(array)?
                    }
                    _ => match self.array(array)? {
                        Some(x) => x,
                        None => self.expr(array, As::With)?,
                    },
                };
                E::Index(Box::new(base), Box::new(self.index(i)?))
            }
            Expr::PreInc { lvalue, by, ty, .. } => self.inc_dec(lvalue, by, ty, true)?,
            Expr::PostInc { lvalue, by, ty, .. } => self.inc_dec(lvalue, by, ty, false)?,
            Expr::Assign { lhs, rhs, .. } => self.assign_value(lhs, rhs)?,
            Expr::CompoundAssign {
                op,
                lhs,
                rhs,
                ty,
                op_ty,
                ..
            } => match self.compound(op, lhs, rhs, (ty, op_ty), true)? {
                S::Expr(e) => e,
                _ => return Err(()),
            },
            Expr::StmtExpr {
                block, value_item, ..
            } => self.stmt_expr(block, value_item)?,
            Expr::CompoundLiteral {
                ty,
                array_size,
                ref init,
                ..
            } => self.compound_literal(e, (ty, array_size), init, a)?,
            // A string literal's elements are `const` in Zig.
            Expr::StrLit { .. } => E::Builtin("constCast", alloc::vec![self.string(e).ok_or(())?]),
            _ => return Err(()),
        })
    }

    /// Compound literal `e` of type `ty`, or of an array of `len` elements
    /// of it where `len` is not 0: `@as(T, v)`, without the `@as` where the
    /// value is coerced, and an array taken by the address of its first
    /// element (Translator.transCompoundLiteral, transCastExpr). One of
    /// static storage duration is an object (C17 6.5.2.5p5): its address
    /// is the address of a variable, where Zig's `&@as(T, v)` would point
    /// to a constant.
    fn compound_literal(
        &mut self,
        e: ExprId,
        (ty, len): (i64, i64),
        init: &LocalInit,
        a: As,
    ) -> R<E> {
        if len > 0 {
            let x = self.literal_address(e)?;
            let aligned = E::Builtin("alignCast", alloc::vec![x]);
            let x = E::Builtin("ptrCast", alloc::vec![aligned]);
            return Ok(match a {
                As::With => {
                    E::Builtin("as", alloc::vec![E::Atom(self.value_ty(e, self.ty(e))?), x])
                }
                As::No => x,
            });
        }
        let (zt, x) = self.literal_value(e, ty, init)?;
        Ok(match a {
            As::With => E::Builtin("as", alloc::vec![E::Atom(zt), x]),
            As::No => x,
        })
    }

    /// The address of the object compound literal `e` designates (C17
    /// 6.5.2.5p5): of static storage duration, a container-level variable;
    /// of automatic, a variable of the block of the statement it is in,
    /// which each evaluation assigns.
    fn literal_address(&mut self, e: ExprId) -> R<E> {
        if self.statics {
            let (zt, x) = self.literal_parts(e)?;
            return Ok(E::AddrOf(Box::new(E::Static(zt, Box::new(x)))));
        }
        let at = *self.scopes.last().ok_or(())?;
        // The value is translated in the labeled block, whose label the
        // blocks of the literals within it then do not repeat.
        self.labeled(|b| {
            let (zt, x) = b.literal_parts(e)?;
            let name = b.declare_at(at, "compound_literal");
            b.hoisted
                .push(S::Var(format!("var {name}: {zt} = "), E::atom("undefined")));
            let set = E::Assign("=", Box::new(E::Ident(name.clone())), Box::new(x));
            Ok((alloc::vec![set], E::AddrOf(Box::new(E::Ident(name)))))
        })
    }

    /// The type and the value of compound literal `e`.
    fn literal_parts(&mut self, e: ExprId) -> R<(String, E)> {
        match *self.node(e) {
            Expr::CompoundLiteral {
                array_size: 0,
                ty,
                ref init,
                ..
            } => self.literal_value(e, ty, init),
            Expr::CompoundLiteral { .. } => self.array_value(e),
            _ => Err(()),
        }
    }

    /// The type and the value of compound literal `e` of type `ty`, not an
    /// array, initialized by `init`.
    fn literal_value(&mut self, e: ExprId, ty: i64, init: &LocalInit) -> R<(String, E)> {
        let zt = self.literal_ty(e, (ty, 0))?.0;
        let x = match (init, self.t.record_id(ty)) {
            (LocalInit::Scalar(v), _) => self.coerced(*v, ty)?,
            (
                LocalInit::Runtime {
                    elements, unions, ..
                },
                Some(id),
            ) => self.record_init(id, &zt, (elements, unions), 0)?,
            (LocalInit::Fill { byte: 0, .. }, Some(id)) => self.record_init(id, &zt, NONE, 0)?,
            _ => return Err(()),
        };
        Ok((zt, x))
    }

    /// The type compound literal `e` of `len` elements of type `ty` spells,
    /// of an array where `len` is not 0: through the typedef its type name
    /// names (Translator.transCompoundLiteral), with its bounds.
    fn literal_ty(
        &mut self,
        e: ExprId,
        (ty, len): (i64, i64),
    ) -> R<(String, Option<u32>, Vec<i64>)> {
        let (td, row) = match self.f.ast.spellings.get(&e) {
            None => (None, None),
            Some(&Spelling::Literal { typedef, row }) => (typedef, row),
            Some(_) => return Err(()),
        };
        let c = self.t.c;
        let td = td.filter(|&t| c.symbols[t as usize].class == Token::Typedef as i64);
        let mut dims = Vec::new();
        if let Some(r) = row {
            let id = c.ptr_array_id_depth1(ct::add_ptr_level(r)).ok_or(())?;
            let inner = field_dims(&c.structs[id].fields[0]);
            dims.push(len / inner.iter().product::<i64>().max(1));
            dims.extend(inner);
        } else if len > 0 {
            dims.push(len);
        }
        let zt = match td {
            Some(_) => {
                let v = View {
                    ty,
                    top: ct::ptr_depth_of(ty),
                    fnp: None,
                    td,
                    dims: &dims,
                    protos: &[],
                };
                self.t.view_ty(&v).map_err(|_| ())?
            }
            None => {
                let bounds: String = dims.iter().map(|d| format!("[{d}]")).collect();
                bounds + &self.zig_ty(ty)?
            }
        };
        Ok((zt, td, dims))
    }

    /// Compound literal `e` of an array as the array, `@as([n]T, v)`.
    fn array_literal(&mut self, e: ExprId) -> R<E> {
        let (zt, x) = self.array_value(e)?;
        Ok(E::Builtin("as", alloc::vec![E::Atom(zt), x]))
    }

    /// The type and the value of compound literal `e` of an array.
    fn array_value(&mut self, e: ExprId) -> R<(String, E)> {
        let &Expr::CompoundLiteral {
            ty,
            array_size,
            ref init,
            ..
        } = self.node(e)
        else {
            return Err(());
        };
        let (zt, td, dims) = self.literal_ty(e, (ty, array_size))?;
        let (elements, unions) = match init {
            LocalInit::Runtime {
                elements, unions, ..
            } => (&elements[..], unions),
            LocalInit::Fill { byte: 0, .. } => NONE,
            _ => return Err(()),
        };
        // A string is spelled as the array it fills, as for a member: Zig's
        // `@as([n]T, "s")` converts the pointer a string literal is.
        let x = self.array_init((ty, &zt, td), &dims, (elements, unions), (0, false))?;
        Ok((zt, x.0))
    }

    /// Narrow string literal `e` (Translator.transNarrowStringLiteral).
    fn string(&self, e: ExprId) -> Option<E> {
        let (&Expr::StrLit { data_off, ty }, Some(&Spelling::String { bytes })) =
            (self.node(e), self.f.ast.spellings.get(&e))
        else {
            return None;
        };
        if self.t.c.size_of_type(ct::remove_ptr_level(ty)) != 1 {
            return None;
        }
        let start = data_off as usize;
        let text = self
            .t
            .c
            .data
            .get(start..start + (bytes as usize).checked_sub(1)?)?;
        Some(E::Atom(format!("\"{}\"", super::expr::string_escape(text))))
    }

    fn ident(&mut self, sym: u32, class: i64, val: i64) -> R<E> {
        if class == Token::Loc as i64 {
            return Ok(E::Ident(names::id(&self.object(sym, val).ok_or(())?.2)));
        }
        if let Some(o) = self.object(sym, val).filter(|_| class == Token::Glo as i64) {
            return (!o.2.is_empty()).then(|| E::Ident(o.2.clone())).ok_or(());
        }
        let global = [Token::Glo, Token::Fun, Token::Sys].map(|t| t as i64);
        if !global.contains(&class) {
            return Err(());
        }
        Ok(E::Ident(names::id(&self.t.c.symbols[sym as usize].name)))
    }

    /// The local object `sym` at frame offset `val` names.
    fn object(&self, sym: u32, val: i64) -> Option<&(u32, Option<i64>, String, Option<u32>)> {
        (self.objects.iter().rev()).find(|(s, slot, ..)| *s == sym && slot.is_none_or(|v| v == val))
    }

    /// The typedef Aro's type of `e` carries: the one the declaration of
    /// what `e` designates or calls named its base type through, where that
    /// is `e`'s type, or the one a conversion of its operands keeps
    /// (Parser.usualArithmeticConversion).
    fn type_name(&self, e: ExprId) -> Option<u32> {
        let ty = self.ty(e);
        let td = match *self.node(e) {
            Expr::Cast { .. } => match self.f.ast.spellings.get(&e) {
                Some(&Spelling::Typedef(td)) => return Some(td),
                _ => None,
            },
            Expr::Binary { op, lhs, rhs, .. } if !crate::badc_codegen::ir::is_comparison_op(op) => {
                let (lt, rt) = (self.ty(lhs), self.ty(rhs));
                return match matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru) {
                    true => {
                        (self.shift_count_ty(lt, rt)).and_then(|c| self.common_name(lhs, rhs, c))
                    }
                    false => {
                        let c = self.common(lt, rt);
                        self.common_name(self.written(lhs, c), self.written(rhs, c), c)
                    }
                };
            }
            Expr::Unary {
                op: UnOp::Neg | UnOp::BitNot,
                child,
                ..
            } => {
                return self
                    .type_name(child)
                    .filter(|_| !self.promotes(self.ty(child)));
            }
            Expr::Assign { lhs, .. } | Expr::CompoundAssign { lhs, .. } => {
                return self.type_name(lhs);
            }
            Expr::Ternary {
                then_e, else_e, ty, ..
            } if int(ty) || fp(ty) => {
                let (t, f) = (self.written(then_e, ty), self.written(else_e, ty));
                return self.common_name(t, f, ty);
            }
            Expr::Comma { rhs, .. } => return self.type_name(rhs),
            _ => self.base_name(e),
        };
        let c = self.t.c;
        td.filter(|&t| c.symbols[t as usize].class == Token::Typedef as i64)
            .filter(|&t| self.same(c.symbols[t as usize].type_, ty))
    }

    /// Operand `e` as the source wrote it: without the cast to `to` the
    /// parse adds for the usual arithmetic conversions, which the caller
    /// spells (Parser.usualArithmeticConversion).
    fn written(&self, e: ExprId, to: i64) -> ExprId {
        let explicit = matches!(
            self.f.ast.spellings.get(&e),
            Some(Spelling::Cast | Spelling::Typedef(_))
        );
        match *self.node(e) {
            Expr::Cast { child, to_ty } if !explicit && self.aro_eql(to_ty, to) => child,
            _ => e,
        }
    }

    /// The typedef the type of pointer `e` names what it points to through,
    /// which keeps the qualifiers written on it.
    fn pointee_typedef(&self, e: ExprId) -> Option<u32> {
        match *self.node(e) {
            Expr::Cast { .. } => match self.f.ast.spellings.get(&e) {
                Some(&Spelling::Typedef(td)) => Some(td),
                _ => None,
            },
            Expr::Binary { lhs, rhs, .. } => match ct::is_pointer_ty(self.ty(lhs)) {
                true => self.pointee_typedef(lhs),
                false => self.pointee_typedef(rhs),
            },
            Expr::Unary {
                op: UnOp::AddrOf,
                child,
                ..
            } => self.base_name(child),
            Expr::Assign { lhs, .. }
            | Expr::CompoundAssign { lhs, .. }
            | Expr::PreInc { lvalue: lhs, .. }
            | Expr::PostInc { lvalue: lhs, .. } => self.pointee_typedef(lhs),
            Expr::Comma { rhs, .. } => self.pointee_typedef(rhs),
            _ => self.base_name(e),
        }
    }

    /// The `const` and `volatile` of what a pointer of type `ty` named
    /// through typedef `td` points to, those Aro keeps on an array typedef
    /// among them.
    fn pointee_quals(&self, (ty, td): Named) -> (bool, bool) {
        let depth = ct::ptr_depth_of(ty);
        let (c, v, _) = self.t.c.quals.level_qualifiers(ty, depth - 1);
        let (tc, tv) = match depth {
            1 => self.t.typedef_quals(ty, td),
            _ => (false, false),
        };
        (c || tc, v || tv)
    }

    /// Whether a conversion of a pointer of `from` to one of `to` drops a
    /// qualifier of what it points to.
    fn discards(&self, from: Named, to: Named) -> bool {
        let ((fc, fv), (tc, tv)) = (self.pointee_quals(from), self.pointee_quals(to));
        fc && !tc || fv && !tv
    }

    /// Whether pointer type `to` points to the type `from` points to, with
    /// more of `const` and `volatile` there (Result.castToPointer).
    fn adds_qualifiers(&self, from: Named, to: Named) -> bool {
        let ((fc, fv), (tc, tv)) = (self.pointee_quals(from), self.pointee_quals(to));
        let pointee = |t| self.t.c.quals.unqualified_pointee_ty(t);
        ct::is_pointer_ty(from.0)
            && ct::is_pointer_ty(to.0)
            && self.eql(pointee(from.0), pointee(to.0))
            && (tc || !fc)
            && (tv || !fv)
            && (tc, tv) != (fc, fv)
    }

    /// Whether Aro takes types `a` and `b` as one type: as [`aro_eql`], and
    /// with the qualifiers of arrays' elements aside (QualType.eql).
    fn eql(&self, a: i64, b: i64) -> bool {
        self.aro_eql(a, b) || self.arrays_eql(a, b)
    }

    /// Whether types `a` and `b` derive alike from arrays of one bound and of
    /// elements that differ in their own qualifiers alone.
    fn arrays_eql(&self, a: i64, b: i64) -> bool {
        let (Some(x), Some(y)) = (self.t.array_field(a), self.t.array_field(b)) else {
            return false;
        };
        let tag = |t: i64| types::tag_id(ct::strip_ptr_levels(t)).map(ct::struct_ty_for);
        let (Some(i), Some(j)) = (tag(a), tag(b)) else {
            return false;
        };
        field_dims(x) == field_dims(y)
            && (self.same(x.ty, y.ty) || self.arrays_eql(x.ty, y.ty))
            && self.same(a - i + j, b)
    }

    /// The typedef the declaration of what `e` designates or calls named
    /// its base type through.
    fn base_name(&self, e: ExprId) -> Option<u32> {
        let c = self.t.c;
        match *self.node(e) {
            Expr::Ident {
                sym, class, val, ..
            } if class == Token::Loc as i64 => self.object(sym, val)?.3,
            Expr::Ident { sym, .. } => c.symbols[sym as usize].binding.decl_spelling.typedef,
            Expr::CompoundLiteral { .. } => match self.f.ast.spellings.get(&e) {
                Some(&Spelling::Literal { typedef, .. }) => typedef,
                _ => None,
            },
            Expr::Unary {
                op: UnOp::Deref,
                child,
                ..
            } => self.base_name(child),
            Expr::Index { array, .. } => self.base_name(array),
            Expr::Call { callee, .. } => self.base_name(callee),
            Expr::Member { .. } => self.field_of(e)?.1.decl_spelling.typedef,
            _ => None,
        }
    }

    /// Aro converts both operands of a shift to their common type
    /// (Parser.adjustTypes `.integer`), C17 6.5.7p3 each to its promoted
    /// type: the common type where it is the promoted left one, which
    /// gives the shift's type in both.
    fn shift_count_ty(&self, lt: i64, rt: i64) -> Option<i64> {
        let common = self.common(lt, rt);
        self.aro_eql(common, integer_promote(lt)).then_some(common)
    }

    /// Shift count `rhs` of left operand `lhs`, in the type
    /// [`Self::shift_count_ty`] gives, else in its promoted type.
    fn count(&mut self, lhs: ExprId, rhs: ExprId) -> R<E> {
        let (lt, rt) = (self.ty(lhs), self.ty(rhs));
        match self.shift_count_ty(lt, rt) {
            Some(c) => self.arith_operand(rhs, (c, self.common_name(lhs, rhs, c))),
            None => self.operand(rhs, integer_promote(rt)),
        }
    }

    /// The typedef of `common`, the type operands `lhs` and `rhs` convert
    /// to: that of the operand that keeps its type, as Aro converts the
    /// other one to it.
    fn common_name(&self, lhs: ExprId, rhs: ExprId, common: i64) -> Option<u32> {
        let kept = |e: ExprId| !self.promotes(self.ty(e)) && self.aro_eql(self.ty(e), common);
        match (kept(lhs), kept(rhs)) {
            (true, _) => self.type_name(lhs),
            (false, true) => self.type_name(rhs),
            _ => None,
        }
    }

    fn binary(&mut self, op: BinOp, lhs: ExprId, rhs: ExprId, ty: i64) -> R<E> {
        let (lt, rt) = (self.ty(lhs), self.ty(rhs));
        let compared = crate::badc_codegen::ir::is_comparison_op(op);
        if compared && (ct::is_pointer_ty(lt) || ct::is_pointer_ty(rt)) {
            return self.ptr_compare(op, lhs, rhs);
        }
        let pointers = (ct::is_pointer_ty(lt), ct::is_pointer_ty(rt));
        match (op, pointers) {
            (BinOp::Add | BinOp::Sub, (true, false)) => return self.ptr_arith(op, lhs, rhs),
            (BinOp::Sub, (true, true)) if self.t.c.size_of_type(ct::remove_ptr_level(lt)) == 1 => {
                return self.ptr_diff(lhs, rhs, ty);
            }
            (BinOp::Shr, (false, false)) => {
                if let Expr::Binary {
                    op: BinOp::Sub,
                    lhs: a,
                    rhs: b,
                    ..
                } = *self.node(lhs)
                    && ct::is_pointer_ty(self.ty(a))
                    && ct::is_pointer_ty(self.ty(b))
                    && let Expr::IntLit { val, .. } = *self.node(rhs)
                    && (0..63).contains(&val)
                    && self.t.c.size_of_type(ct::remove_ptr_level(self.ty(a))) == 1 << val
                {
                    return self.ptr_diff(a, b, ty);
                }
            }
            _ => {}
        }
        let arithmetic = |t| int(t) || ct::is_bool_ty(t) || fp(t);
        if !arithmetic(lt) || !arithmetic(rt) {
            return Err(());
        }
        if matches!(op, BinOp::Shl | BinOp::Shr | BinOp::Shru) {
            let l = self.operand(lhs, integer_promote(lt))?;
            let r = self.count(lhs, rhs)?;
            return self.arith(op, l, E::Builtin("intCast", alloc::vec![r]), ty);
        }
        let common = self.common(lt, rt);
        let (lhs, rhs) = (self.written(lhs, common), self.written(rhs, common));
        let to = (common, self.common_name(lhs, rhs, common));
        let (l, r) = (self.arith_operand(lhs, to)?, self.arith_operand(rhs, to)?);
        self.arith(op, l, r, common)
    }

    /// Comparison `lhs op rhs` of a pointer, its operands converted as Aro
    /// converts them (Parser.adjustTypes `.equality`, `.relational`): an
    /// integer to the pointer's type, and a pointer to the other one's type
    /// where that is `void *` or points to a distinct type.
    fn ptr_compare(&mut self, op: BinOp, lhs: ExprId, rhs: ExprId) -> R<E> {
        let (lt, rt) = (self.ty(lhs), self.ty(rhs));
        let void = ct::is_void_ptr_ty;
        let distinct = |a: i64, b: i64| {
            !self.eql(
                self.t.c.quals.unqualified_pointee_ty(a),
                self.t.c.quals.unqualified_pointee_ty(b),
            )
        };
        let distinct = distinct(lt, rt);
        let (l, r) = match (ct::is_pointer_ty(lt), ct::is_pointer_ty(rt)) {
            (true, true) if void(rt) && !void(lt) => {
                (self.compared_pointer(lhs, rhs)?, self.expr(rhs, As::With)?)
            }
            (true, true) if !void(lt) && !distinct => {
                (self.expr(lhs, As::With)?, self.expr(rhs, As::With)?)
            }
            (true, _) => (self.expr(lhs, As::With)?, self.compared_pointer(rhs, lhs)?),
            (false, true) => (self.compared_pointer(lhs, rhs)?, self.expr(rhs, As::With)?),
            (false, false) => return Err(()),
        };
        self.arith(op, l, r, Ty::Int as i64)
    }

    /// Operand `e` of a pointer comparison converted to the type of the
    /// other one, `other` (Result.castToPointer): an integer by its value, a
    /// pointer to a distinct type by a bitcast, and one that gains
    /// qualifiers as it is.
    fn compared_pointer(&mut self, e: ExprId, other: ExprId) -> R<E> {
        let (from, to) = (self.ty(e), self.ty(other));
        let named = (
            (from, self.pointee_typedef(e)),
            (to, self.pointee_typedef(other)),
        );
        let x = self.expr(e, As::With)?;
        let v = match ct::is_pointer_ty(from) {
            false => self.conversion(x, from, to, As::No)?,
            true if self.eql(from, to) || self.adds_qualifiers(named.0, named.1) => return Ok(x),
            true => {
                let func = matches!(self.value_fn(e), Some((_, 1)));
                self.ptr_cast(x, named.0, named.1, func)
            }
        };
        let t = self.value_ty(other, to)?;
        Ok(E::Builtin("as", alloc::vec![E::Atom(t), v]))
    }

    /// QualType.intRankOrder: by rank, an unsigned type above a signed one
    /// of its rank, with Aro's signedness.
    fn rank_order(&self, a: i64, b: i64) -> core::cmp::Ordering {
        use core::cmp::Ordering::{Greater, Less};
        let (ra, rb) = (self.rank(a), self.rank(b));
        match (aro_unsigned(a), aro_unsigned(b)) {
            (true, false) if ra >= rb => Greater,
            (false, true) if rb >= ra => Less,
            (true, false) => Less,
            (false, true) => Greater,
            _ => ra.cmp(&rb),
        }
    }

    /// Aro's usual arithmetic conversions of integer types `a` and `b` where
    /// one is enumerated, else none (Parser.usualArithmeticConversion).
    fn enum_common(&self, a: i64, b: i64) -> Option<i64> {
        use core::cmp::Ordering::{Greater, Less};
        if !int(a) || !int(b) || ct::enum_id_of(a).or(ct::enum_id_of(b)).is_none() {
            return None;
        }
        let (a, b) = (self.aro_promote(a)?, self.aro_promote(b)?);
        let (sa, sb) = (!aro_unsigned(a), !aro_unsigned(b));
        let order = self.rank_order(a, b);
        Some(match () {
            _ if self.aro_eql(a, b) => a,
            _ if sa == sb && order == Less => b,
            _ if sa == sb => a,
            _ if order != if sa { Greater } else { Less } => {
                if sb {
                    a
                } else {
                    b
                }
            }
            _ if self.bits(a) != self.bits(b) => {
                if sa {
                    a
                } else {
                    b
                }
            }
            _ => ct::unsigned_ty(ct::without_enum(if sa { a } else { b })),
        })
    }

    /// The usual arithmetic conversions (C17 6.3.1.8), as Aro makes them
    /// of an enumerated type.
    fn common(&self, a: i64, b: i64) -> i64 {
        if let Some(t) = self.enum_common(a, b) {
            return t;
        }
        let rank = |t: i64| {
            let t = self.t.c.quals.unqualified_version_ty(t);
            match fp(t) {
                false => 0,
                true if ct::is_long_double_scalar(t) => 3,
                true if ct::is_float_ty(t) => 1,
                true => 2,
            }
        };
        match rank(a).cmp(&rank(b)) {
            _ if rank(a).max(rank(b)) == 0 => self.t.c.arith_common_ty(a, b),
            core::cmp::Ordering::Less => self.t.c.quals.unqualified_version_ty(b),
            _ => self.t.c.quals.unqualified_version_ty(a),
        }
    }

    /// Whether `e` is a null pointer constant (C17 6.3.2.3p3).
    fn null_const(&self, e: ExprId) -> bool {
        match *self.node(e) {
            Expr::Cast { child, to_ty } if ct::is_pointer_ty(to_ty) || int(to_ty) => {
                !self.pointee(e) && self.null_const(child)
            }
            Expr::IntLit { val: 0, .. } => true,
            _ => false,
        }
    }

    /// `l op r` computed in type `ty`, the right operand of a shift
    /// already cast.
    fn arith(&self, op: BinOp, l: E, r: E, ty: i64) -> R<E> {
        let u = unsigned(ty);
        Ok(match op {
            BinOp::Add if fp(ty) => E::bin("+", l, r),
            BinOp::Sub if fp(ty) => E::bin("-", l, r),
            BinOp::Mul if fp(ty) => E::bin("*", l, r),
            BinOp::Div if fp(ty) => E::bin("/", l, r),
            BinOp::Add => E::bin(if u { "+%" } else { "+" }, l, r),
            BinOp::Sub => E::bin(if u { "-%" } else { "-" }, l, r),
            BinOp::Mul => E::bin(if u { "*%" } else { "*" }, l, r),
            BinOp::Div | BinOp::Divu if u => E::bin("/", l, r),
            BinOp::Mod | BinOp::Modu if u => E::bin("%", l, r),
            BinOp::Div | BinOp::Divu => E::Builtin("divTrunc", alloc::vec![l, r]),
            BinOp::Mod | BinOp::Modu => E::Helper("signedRemainder", alloc::vec![l, r]),
            BinOp::Shl => E::bin("<<", l, r),
            BinOp::Shr | BinOp::Shru => E::bin(">>", l, r),
            BinOp::And => E::bin("&", l, r),
            BinOp::Or => E::bin("|", l, r),
            BinOp::Xor => E::bin("^", l, r),
            BinOp::Eq => E::bin("==", l, r),
            BinOp::Ne => E::bin("!=", l, r),
            BinOp::Lt | BinOp::Ult => E::bin("<", l, r),
            BinOp::Gt | BinOp::Ugt => E::bin(">", l, r),
            BinOp::Le | BinOp::Ule => E::bin("<=", l, r),
            BinOp::Ge | BinOp::Uge => E::bin(">=", l, r),
            BinOp::Fadd => E::bin("+", l, r),
            BinOp::Fsub => E::bin("-", l, r),
            BinOp::Fmul | BinOp::FmulContractible => E::bin("*", l, r),
            BinOp::Fdiv => E::bin("/", l, r),
            BinOp::Feq => E::bin("==", l, r),
            BinOp::Fne => E::bin("!=", l, r),
            BinOp::Flt | BinOp::FltQuiet => E::bin("<", l, r),
            BinOp::Fgt | BinOp::FgtQuiet => E::bin(">", l, r),
            BinOp::Fle | BinOp::FleQuiet => E::bin("<=", l, r),
            BinOp::Fge | BinOp::FgeQuiet => E::bin(">=", l, r),
            _ => return Err(()),
        })
    }

    /// A call naming a function, or one through a pointer, which it unwraps
    /// (Translator.transCall).
    fn call(&mut self, callee: ExprId, args: &[ExprId]) -> R<E> {
        let c = self.t.c;
        let f: &'c FinishedFunction = self.f;
        let (target, ft, protos) = match *self.node(callee) {
            Expr::Ident { sym, class, .. }
                if class == Token::Fun as i64 || class == Token::Sys as i64 =>
            {
                let s = &c.symbols[sym as usize];
                let protos = self.t.sym_protos(sym as usize);
                (E::Ident(names::id(&s.name)), &s.fn_type, protos)
            }
            _ => {
                let ft = f.ast.callee_types.get(&callee).ok_or(())?;
                let target = self.expr(callee, As::With)?;
                (E::Unwrap(Box::new(target)), ft, &[][..])
            }
        };
        let types = &ft.params.types;
        if args.len() != types.len() || ft.params.variadic {
            return Err(());
        }
        let spelled = protos.iter().find(|(p, _)| *p == ft.params);
        let spelled = spelled.map_or(&[][..], |(_, s)| s.as_slice());
        let mut out = Vec::new();
        for (i, (&a, &pt)) in args.iter().zip(types).enumerate() {
            let td = spelled.get(i).and_then(|p| p.spelling.typedef);
            out.push(self.coerced_named(a, (pt, td))?);
        }
        Ok(E::Call(Box::new(target), out))
    }

    /// `obj.f`, or `p.*.f` through a pointer, through the anonymous members
    /// `f` is promoted from (`obj.unnamed_0.f`), and whether it is a
    /// flexible array member. An array member's type is the pointer its
    /// first element decays to, qualified as `obj` is (C17 6.5.2.3p3).
    fn field(&mut self, e: ExprId) -> R<(E, bool)> {
        let Expr::Member { obj, .. } = *self.node(e) else {
            return Err(());
        };
        let (path, f, flexible) = self.field_of(e).ok_or(())?;
        let name = f.name.clone();
        let base = self.expr(obj, As::With)?;
        let base = match ct::ptr_depth_of(self.ty(obj)) {
            1 => E::Deref(Box::new(base)),
            _ => base,
        };
        let base = (path.into_iter()).fold(base, |x, n| E::Field(Box::new(x), n));
        Ok((E::Field(Box::new(base), name), flexible))
    }

    /// The member member node `e` accesses, after the anonymous members it
    /// is promoted from, by name, and whether it is a flexible array member:
    /// the one the parse recorded, else the one at its offset and of its
    /// type in a record with no anonymous members.
    fn field_of(
        &self,
        e: ExprId,
    ) -> Option<(
        Vec<String>,
        &'c crate::badc_codegen::types::StructField,
        bool,
    )> {
        let Expr::Member {
            obj,
            field_off: off,
            ty,
            array_size: len,
            bitfield: None,
        } = *self.node(e)
        else {
            return None;
        };
        let ot = self.ty(obj);
        let depth = ct::ptr_depth_of(ot);
        let base_ty = ct::strip_ptr_levels(ot);
        if !ct::is_struct_ty(base_ty) || depth > 1 {
            return None;
        }
        let id = ct::struct_id_of(base_ty);
        let c = self.t.c;
        let s = &c.structs[id];
        if self.t.opaque_demotes.contains(&id) {
            return None;
        }
        if let Some(&i) = self.f.ast.members.get(&e) {
            let (path, id, i) = self.promoted(id, i as usize)?;
            let s = &c.structs[id];
            let f = s.fields.get(i)?;
            let flexible = (i + 1 == s.fields.len() || self.t.tag_keyword(id) == "union")
                && field_dims(f).first().is_some_and(|&d| d <= 0);
            return Some((path, f, flexible));
        }
        if !s.anon_members.is_empty() {
            return None;
        }
        let row = c.ptr_array_id_depth1(ty).map(|id| &c.structs[id].fields[0]);
        let decays_to = |f: &crate::badc_codegen::types::StructField| {
            self.same(f.ty, self.t.c.quals.pointee_ty(ty))
                || matches!((row, &f.array_dims[..]), (Some(r), [_, inner @ ..])
                    if self.same(r.ty, f.ty) && field_dims(r) == inner)
        };
        let mut hits = (s.fields.iter().enumerate())
            .filter(|(_, f)| f.offset as i64 == off && f.array_size == len)
            .filter(|(_, f)| self.same(f.ty, ty) || len != 0 && decays_to(f));
        let (Some((i, f)), None) = (hits.next(), hits.next()) else {
            return None;
        };
        let flexible = (i + 1 == s.fields.len() || self.t.tag_keyword(id) == "union")
            && field_dims(f).first().is_some_and(|&d| d <= 0);
        Some((Vec::new(), f, flexible))
    }

    /// Entry `i` of the fields of record `id` as the anonymous members it is
    /// promoted from name it, outermost first, with the record that declares
    /// it and its position there (C17 6.7.2.1p13).
    fn promoted(&self, mut id: usize, mut i: usize) -> Option<(Vec<String>, usize, usize)> {
        let mut path = Vec::new();
        loop {
            let m = (self.t.zig_members(id).into_iter())
                .find(|m| (m.index..m.index + m.count).contains(&i))?;
            match m.anon {
                Some(inner) => {
                    (id, i) = (inner, i - m.index);
                    path.push(m.name);
                }
                None => return Some((path, id, i)),
            }
        }
    }

    fn member(&mut self, e: ExprId) -> R<E> {
        Ok(match self.field(e)? {
            (field, true) => E::Call(Box::new(field), Vec::new()),
            (field, false) => field,
        })
    }

    /// The declared array or array member `e` designates, which converts to
    /// a pointer unless indexed or the operand of `&` (C17 6.3.2.1p3).
    fn array(&mut self, e: ExprId) -> R<Option<E>> {
        if let Some(Spelling::ArrayAddress { .. }) = self.f.ast.spellings.get(&e) {
            return Ok(None);
        }
        self.array_object(e)
    }

    /// Whether `e` is the array `*p` that pointer `p` to an array points to.
    fn pointee(&self, e: ExprId) -> bool {
        self.f.ast.spellings.get(&e) == Some(&Spelling::Pointee)
    }

    /// The array `e` designates: an object, a member, a row of an array of
    /// arrays, or the array a pointer points to (Translator.transArrayAccess).
    fn array_object(&mut self, e: ExprId) -> R<Option<E>> {
        Ok(match *self.node(e) {
            Expr::Ident {
                sym,
                class,
                val,
                array_size,
                ..
            } if array_size > 0 => Some(self.ident(sym, class, val)?),
            Expr::Member {
                bitfield: None,
                array_size,
                ..
            } if array_size != 0 => match self.field(e)? {
                (field, false) => Some(field),
                (_, true) => None,
            },
            Expr::Binary { lhs, rhs, ty, .. }
                if matches!(
                    self.f.ast.spellings.get(&e),
                    Some(Spelling::Row { .. } | Spelling::ArrayAddress { row: true, .. })
                ) =>
            {
                let (a, i) = match ct::is_pointer_ty(self.ty(lhs)) {
                    true => (lhs, rhs),
                    false => (rhs, lhs),
                };
                let i = self.unscale(i, ct::remove_ptr_level(ty)).ok_or(())?;
                let base = match self.array(a)? {
                    Some(x) => x,
                    None => self.expr(a, As::With)?,
                };
                Some(E::Index(Box::new(base), Box::new(self.index(i)?)))
            }
            Expr::Cast { child, .. } if self.pointee(e) => {
                Some(E::Deref(Box::new(self.expr(child, As::With)?)))
            }
            _ => None,
        })
    }

    /// A call of a builtin the front end recognizes (Translator.transBuiltinCall):
    /// a Zig operation where there is one, else a `__builtin` function.
    fn intrinsic(&mut self, kind: i64, args: &[ExprId]) -> R<E> {
        let &[arg] = args else {
            return Err(());
        };
        let name = match Intrinsic::from_i64(kind).ok_or(())? {
            Intrinsic::Bswap16 | Intrinsic::Bswap32 | Intrinsic::Bswap64 => {
                return self.unary_builtin("byteSwap", arg);
            }
            Intrinsic::Sqrt | Intrinsic::Sqrtf => return self.unary_builtin("sqrt", arg),
            Intrinsic::Fabs | Intrinsic::Fabsf => return self.unary_builtin("abs", arg),
            Intrinsic::Floor | Intrinsic::Floorf => return self.unary_builtin("floor", arg),
            Intrinsic::Ceil | Intrinsic::Ceilf => return self.unary_builtin("ceil", arg),
            Intrinsic::Trunc | Intrinsic::Truncf => return self.unary_builtin("trunc", arg),
            Intrinsic::Clz => "clz",
            Intrinsic::Ctz => "ctz",
            Intrinsic::Popcount => "popcount",
            _ => return Err(()),
        };
        let x = self.expr(arg, As::With)?;
        Ok(E::Call(
            Box::new(E::Atom(format!("__builtin.{name}"))),
            alloc::vec![x],
        ))
    }

    /// `@name(@as(T, arg))` for the builtins Zig has an operation for.
    fn unary_builtin(&mut self, name: &'static str, arg: ExprId) -> R<E> {
        let ty = self.ty(arg);
        let x = self.coerced(arg, ty)?;
        Ok(E::Builtin(name, alloc::vec![self.wrap(x, ty, As::With)?]))
    }

    /// The element index of byte offset `e` into elements of type `elem`:
    /// the front end scales an index by the element's size.
    fn unscale(&self, e: ExprId, elem: i64) -> Option<ExprId> {
        let size = self.t.c.size_of_type(elem) as i64;
        match *self.node(e) {
            _ if size == 1 => Some(e),
            Expr::Binary {
                op: BinOp::Mul,
                lhs,
                rhs,
                ..
            } => matches!(*self.node(rhs), Expr::IntLit { val, .. } if val == size).then_some(lhs),
            _ => None,
        }
    }

    /// Index `i` as a subscript (Translator.transArrayAccess).
    fn index(&mut self, i: ExprId) -> R<E> {
        let ty = self.ty(i);
        let x = self.expr(i, As::With)?;
        let literal = self.value(i).is_some_and(|v| v >= 0);
        Ok(if ct::is_bool_ty(ty) {
            E::Builtin("intFromBool", alloc::vec![x])
        } else if !unsigned(ty) && !literal {
            E::Builtin(
                "bitCast",
                alloc::vec![E::Builtin("as", alloc::vec![E::atom("isize"), int_cast(x)])],
            )
        } else if kind(ty) == 5 {
            int_cast(x)
        } else {
            x
        })
    }

    /// `p + i` and `p - i` for pointer `p` (Translator.transExpr, and
    /// transPointerArithmeticSignedOp for a signed `i`).
    fn ptr_arith(&mut self, op: BinOp, p: ExprId, i: ExprId) -> R<E> {
        let pt = self.ty(p);
        let i = self.unscale(i, ct::remove_ptr_level(pt)).ok_or(())?;
        let (l, x) = (self.expr(p, As::With)?, self.expr(i, As::With)?);
        let x = match unsigned(self.ty(i)) {
            true => from_bool(x),
            false => usize_cast(x),
        };
        Ok(E::bin(if op == BinOp::Add { "+" } else { "-" }, l, x))
    }

    /// `a - b` of two pointers in elements of `ty` (Translator.transPtrDiffExpr).
    fn ptr_diff(&mut self, a: ExprId, b: ExprId, ty: i64) -> R<E> {
        let pt = self.ty(a);
        let (l, r) = (self.expr(a, As::With)?, self.expr(b, As::With)?);
        let diff = E::bin(
            "-%",
            E::Builtin("intFromPtr", alloc::vec![l]),
            E::Builtin("intFromPtr", alloc::vec![r]),
        );
        let w = int_width_ty(kind(ty), true);
        let v = E::Builtin(
            "as",
            alloc::vec![E::atom(w), E::Builtin("bitCast", alloc::vec![diff])],
        );
        let elem = ct::remove_ptr_level(pt);
        if ct::is_void_ty(elem) {
            return Ok(v);
        }
        let size = E::Builtin("sizeOf", alloc::vec![E::Atom(self.zig_ty(elem)?)]);
        Ok(E::Builtin("divExact", alloc::vec![v, size]))
    }

    /// A labeled block of statements `body` that breaks with `last`.
    fn labeled(&mut self, body: impl FnOnce(&mut Self) -> R<(Vec<E>, E)>) -> R<E> {
        self.blocks.push(Block::default());
        let label = self.declare("blk", false);
        let r = body(self);
        self.blocks.pop();
        let (mut stmts, last) = r?;
        stmts.push(E::Atom(format!("break :{label} {}", last.render(0))));
        Ok(E::labeled(label, &stmts))
    }

    /// The value of statement expression `block`: its statements up to
    /// item `value`, an expression statement, in a labeled block that breaks
    /// with that expression (Translator.transStmtExpr).
    fn stmt_expr(&mut self, block: StmtId, value: u32) -> R<E> {
        let f: &'c FinishedFunction = self.f;
        let items = match &f.ast.stmts[block as usize] {
            Stmt::Compound(items) => items.as_slice(),
            _ => core::slice::from_ref(&block),
        };
        let Some((&Stmt::Expr(v), [])) = (items.get(value as usize))
            .map(|&i| (&f.ast.stmts[i as usize], &items[value as usize + 1..]))
        else {
            return Err(());
        };
        self.blocks.push(Block::default());
        let depth = self.objects.len();
        let label = self.declare("blk", false);
        let r = (|| {
            let mut out = Vec::new();
            for &i in &items[..value as usize] {
                self.stmt(&mut out, i)?;
                if matches!(out.last(), Some(S::Block(b)) if b.is_empty()) {
                    out.pop();
                }
            }
            Ok((out, self.expr(v, As::With)?))
        })();
        self.blocks.pop();
        self.objects.truncate(depth);
        let (out, last) = r?;
        let mut body = String::new();
        for s in &out {
            render(&mut body, s, 0);
        }
        body.push_str(&format!("break :{label} {};\n", last.render(0)));
        Ok(E::Labeled(label, body))
    }

    /// `++x`, `x++` and their decrements as values
    /// (Translator.transIncDecExpr, used).
    fn inc_dec(&mut self, lv: ExprId, by: i64, ty: i64, pre: bool) -> R<E> {
        let op = step_op(by, ty);
        let x = self.expr(lv, As::No)?;
        self.labeled(|b| {
            let r = b.declare("ref", true);
            let deref = || E::Deref(Box::new(E::Ident(r.clone())));
            let mut stmts = alloc::vec![E::Const(r.clone(), Box::new(E::AddrOf(Box::new(x))))];
            let effect = E::Assign(op, Box::new(deref()), Box::new(E::atom("1")));
            if pre {
                stmts.push(effect);
                return Ok((stmts, deref()));
            }
            let tmp = b.declare("tmp", true);
            stmts.push(E::Const(tmp.clone(), Box::new(deref())));
            stmts.push(effect);
            Ok((stmts, E::Ident(tmp)))
        })
    }

    /// `x = v` as a value (Translator.transAssignExpr, used).
    fn assign_value(&mut self, lhs: ExprId, rhs: ExprId) -> R<E> {
        let lt = self.ty(lhs);
        self.labeled(|b| {
            let tmp = b.declare("tmp", true);
            let v = from_bool(b.convert(rhs, lt, As::With)?);
            let l = b.expr(lhs, As::No)?;
            let stmts = alloc::vec![
                E::Const(tmp.clone(), Box::new(v)),
                E::Assign("=", Box::new(l), Box::new(E::Ident(tmp.clone()))),
            ];
            Ok((stmts, E::Ident(tmp)))
        })
    }
}

/// Statement `s` at indentation `ind`, onto `out`.
fn render(out: &mut String, s: &S, ind: usize) {
    out.push_str(&" ".repeat(ind));
    let (text, block) = inline(s, ind);
    out.push_str(&text);
    if !block {
        out.push(';');
    }
    out.push('\n');
}

/// Statements `items` as a block.
fn block(items: &[S], ind: usize) -> String {
    if items.is_empty() {
        return "{}".to_string();
    }
    let mut t = "{\n".to_string();
    for i in items {
        render(&mut t, i, ind + 4);
    }
    t.push_str(&" ".repeat(ind));
    t.push('}');
    t
}

/// Whether control does not continue past `s` (Node.isNoreturn).
fn noreturn(s: &S) -> bool {
    match s {
        S::Return(_) | S::Break(_) | S::Continue => true,
        S::Block(b) => b.last().is_some_and(noreturn),
        S::Switch(None, _, prongs) => prongs.iter().all(|p| p.1.last().is_some_and(noreturn)),
        _ => false,
    }
}

/// Whether body `s` is an `if` or a loop, which Zig parses as an expression.
fn nested(s: &S) -> bool {
    matches!(s, S::If(..) | S::While(..))
}

/// Statement `s` from its first token, and whether it ends with a block.
fn inline(s: &S, ind: usize) -> (String, bool) {
    match s {
        S::Expr(e) => (e.render(ind), false),
        S::Var(head, e) => (format!("{head}{}", e.render(ind)), false),
        S::Return(None) => ("return".to_string(), false),
        S::Return(Some(e)) => (format!("return {}", e.render(ind)), false),
        S::Break(None) => ("break".to_string(), false),
        S::Break(Some(l)) => (format!("break :{l}"), false),
        S::Continue => ("continue".to_string(), false),
        S::Text(t) => {
            let pad = alloc::format!("\n{}", " ".repeat(ind));
            (t.trim_end().replace('\n', &pad), true)
        }
        S::Block(items) => (block(items, ind), true),
        S::Switch(label, c, prongs) => {
            let (p1, p2) = (" ".repeat(ind + 4), " ".repeat(ind + 8));
            let mut t = match label {
                Some(l) => format!("{l}: {{\n"),
                None => "{\n".to_string(),
            };
            t.push_str(&format!("{p1}switch ({}) {{\n", c.render(ind + 4)));
            for (cases, body) in prongs {
                let head = match cases {
                    Some(c) => c
                        .iter()
                        .map(|e| e.render(ind + 8))
                        .collect::<Vec<_>>()
                        .join(", "),
                    None => "else".to_string(),
                };
                t.push_str(&format!("{p2}{head} => {},\n", block(body, ind + 8)));
            }
            t.push_str(&format!("{p1}}}\n{}}}", " ".repeat(ind)));
            (t, true)
        }
        S::If(c, then, els) => {
            let (th, tb) = inline(then, ind);
            let mut t = format!("if ({}) {th}", c.render(ind));
            // Without `else`, only a block body ends the statement (Zig's
            // IfStatement); a nested `if` is an expression and takes `;`.
            let Some(e) = els else {
                return (t, tb && !nested(then));
            };
            let (et, eb) = inline(e, ind);
            t.push_str(&format!(" else {et}"));
            (t, eb)
        }
        S::While(c, body, cont) => {
            let cont = match cont {
                Some(s) => format!(" : ({})", inline(s, ind).0),
                None => String::new(),
            };
            let (b, bb) = inline(body, ind);
            (
                format!("while ({}){cont} {b}", c.render(ind)),
                bb && !nested(body),
            )
        }
    }
}

/// The assignment `++` and `--` step by.
fn step_op(by: i64, ty: i64) -> &'static str {
    match (by > 0, wraps(ty)) {
        (true, true) => "+%=",
        (true, false) => "+=",
        (false, true) => "-%=",
        (false, false) => "-=",
    }
}

/// The compound assignment operator of `op`.
fn assign_op(op: BinOp, wrapping: bool) -> Option<&'static str> {
    Some(match op {
        BinOp::Add => {
            if wrapping {
                "+%="
            } else {
                "+="
            }
        }
        BinOp::Sub => {
            if wrapping {
                "-%="
            } else {
                "-="
            }
        }
        BinOp::Mul => {
            if wrapping {
                "*%="
            } else {
                "*="
            }
        }
        BinOp::Fadd => "+=",
        BinOp::Fsub => "-=",
        BinOp::Fmul | BinOp::FmulContractible => "*=",
        BinOp::Div | BinOp::Divu | BinOp::Fdiv => "/=",
        BinOp::Mod | BinOp::Modu => "%=",
        BinOp::Shl => "<<=",
        BinOp::Shr | BinOp::Shru => ">>=",
        BinOp::And => "&=",
        BinOp::Or => "|=",
        BinOp::Xor => "^=",
        _ => return None,
    })
}

/// An integer type other than `_Bool`.
fn int(ty: i64) -> bool {
    ct::is_integer_scalar_ty(ty) && !ct::is_bool_ty(ty)
}

/// Whether `ty` is unsigned as translated: plain `char` is `u8`
/// (Translator.signedness).
fn unsigned(ty: i64) -> bool {
    ct::is_unsigned_ty(ty) || ct::is_bool_ty(ty) || ct::is_plain_char_ty(ty)
}

/// Whether integer type `ty` is unsigned as Aro orders ranks: an
/// enumerated type counts as signed, plain `char` as the target's
/// (QualType.signedness).
fn aro_unsigned(ty: i64) -> bool {
    ct::is_bool_ty(ty) || ct::is_unsigned_ty(ty) && ct::enum_id_of(ty).is_none()
}

/// The operators whose operands take the usual arithmetic conversions and
/// whose result has their type.
fn enum_arith(op: BinOp) -> bool {
    use BinOp::*;
    matches!(
        op,
        Add | Sub | Mul | Div | Divu | Mod | Modu | And | Or | Xor
    )
}

/// A real floating type.
fn fp(ty: i64) -> bool {
    ct::is_floating_scalar(ty) || ct::is_long_double_scalar(ty)
}

/// The magnitude of a finite floating literal as Aro prints it, shortest
/// in its type and with a fraction, and whether it is negative.
fn float_text(bits: u64, ty: i64) -> Option<(String, bool)> {
    let v = f64::from_bits(bits);
    if !v.is_finite() {
        return None;
    }
    let single = ct::is_float_ty(ty);
    let mut t = match single {
        true => format!("{}", (v as f32).abs()),
        false => format!("{}", v.abs()),
    };
    if !t.contains('.') {
        t.push_str(".0");
    }
    Some((t, v.is_sign_negative()))
}

/// Whether arithmetic in `ty` wraps: an unsigned integer or a pointer.
fn wraps(ty: i64) -> bool {
    unsigned(ty) && !ct::is_pointer_ty(ty)
}

/// The type of an expression node, `void` for the forms the translation rejects.
fn expr_ty(e: &Expr) -> i64 {
    match *e {
        Expr::IntLit { ty, .. }
        | Expr::FloatLit { ty, .. }
        | Expr::StrLit { ty, .. }
        | Expr::Ident { ty, .. }
        | Expr::Unary { ty, .. }
        | Expr::Binary { ty, .. }
        | Expr::Ternary { ty, .. }
        | Expr::Call { ty, .. }
        | Expr::Member { ty, .. }
        | Expr::Index { ty, .. }
        | Expr::Assign { ty, .. }
        | Expr::BitfieldAssign { ty, .. }
        | Expr::CompoundAssign { ty, .. }
        | Expr::PreInc { ty, .. }
        | Expr::PostInc { ty, .. }
        | Expr::Comma { ty, .. }
        | Expr::ShortCircuit { ty, .. }
        | Expr::Intrinsic { ty, .. }
        | Expr::Atomic { ty, .. }
        | Expr::CompoundLiteral { ty, .. }
        | Expr::VlaBase { ty, .. }
        | Expr::StmtExpr { ty, .. }
        | Expr::CheckedArith { ty, .. }
        | Expr::Simd { ty, .. }
        | Expr::ShuffleVector { ty, .. }
        | Expr::MemTransfer { ty, .. }
        | Expr::MemLoop { ty, .. }
        | Expr::MsIntrinsic { ty, .. } => ty,
        Expr::Cast { to_ty, .. } => to_ty,
        Expr::LabelAddr(_) | Expr::InlineAsm(_) | Expr::VlaSizeof { .. } => ct::void_ty(),
    }
}

/// The kind of integer type `ty`, `_Bool` through `long long`.
fn kind(ty: i64) -> u8 {
    let b = ct::strip_unsigned(ty);
    match () {
        _ if ct::is_bool_ty(b) => 0,
        _ if ct::is_char_value_ty(b) => 1,
        _ if ct::is_short_ty(b) => 2,
        _ if ct::is_long_long_ty(b) => 5,
        _ if ct::is_long_ty(b) => 4,
        _ => 3,
    }
}

/// The C integer type of kind `kind`, signed or not
/// (Translator.transTypeIntWidthOf).
fn int_width_ty(kind: u8, signed: bool) -> &'static str {
    let (s, u) = match kind {
        1 => ("i8", "u8"),
        2 => ("c_short", "c_ushort"),
        3 => ("c_int", "c_uint"),
        4 => ("c_long", "c_ulong"),
        _ => ("c_longlong", "c_ulonglong"),
    };
    if signed { s } else { u }
}

fn int_cast(x: E) -> E {
    E::Builtin("intCast", alloc::vec![x])
}

/// `x` as a `usize` of the same bits (usizeCastForWrappingPtrArithmetic).
fn usize_cast(x: E) -> E {
    let isize = E::Builtin("as", alloc::vec![E::atom("isize"), int_cast(x)]);
    E::Builtin(
        "as",
        alloc::vec![E::atom("usize"), E::Builtin("bitCast", alloc::vec![isize])],
    )
}

/// `@as([n]T, @splat(zero))`, `n` elements of type `zt` left out of an
/// array's initializer.
fn filler(n: i64, zt: &str, zero: &str) -> E {
    let splat = E::Builtin("splat", alloc::vec![E::atom(zero)]);
    E::Builtin("as", alloc::vec![E::Atom(format!("[{n}]{zt}")), splat])
}

/// `x` as an integer where it is a `bool` (Translator.toNonBool).
fn from_bool(x: E) -> E {
    match x.is_bool() {
        true => E::Builtin("intFromBool", alloc::vec![x]),
        false => x,
    }
}

/// `x`, of C type `ty`, as a `bool` (Translator.finishBoolExpr).
fn to_bool(x: E, ty: i64) -> E {
    if x.is_bool() || ct::is_bool_ty(ty) {
        return x;
    }
    let zero = if ct::is_pointer_ty(ty) { "null" } else { "0" };
    E::bin("!=", x, E::atom(zero))
}

/// Byte `c` in a Zig character literal (std.zig.charEscape).
fn char_escape(c: u8) -> String {
    match c {
        b'\n' => "\\n".to_string(),
        b'\r' => "\\r".to_string(),
        b'\t' => "\\t".to_string(),
        b'\\' => "\\\\".to_string(),
        b'\'' => "\\'".to_string(),
        b' '..=b'~' => (c as char).to_string(),
        _ => format!("\\x{c:02x}"),
    }
}
