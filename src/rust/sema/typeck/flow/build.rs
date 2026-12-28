//! The builder of the graph.

use core::ops::{Deref, DerefMut};

use alloc::vec::Vec;

use super::super::body::*;
use super::super::borrows::{Borrows, LoanId};
use super::super::capture::taken;
use super::super::defs::{Def, DefId, Res};
use super::super::extend::FinalBorrows;
use super::super::ty::*;
use super::constness::Evaluated;
use super::control::{Dest, Exit, Return, To, Try};
use super::scopes::{Kind, Scopes};
use super::values::{Guard, Guarded, Until};
use super::*;
use crate::hash::HashMap;
use crate::rust::ast::*;
use crate::rust::diag::Phase;
use crate::rust::span::{Edition, Origin};

pub(in super::super) struct Builder<'u, 'a> {
    /// The solver, and the lifetimes if this is the second pass.
    pub(super) borrows: Borrows<'u, 'a>,
    pub(super) out: &'u BodyTypes,
    /// The module that has the body.
    pub(super) mod_id: usize,
    pub(super) flow: Flow,
    pub(super) at: Point,
    pub(super) exits: Vec<Exit>,
    /// The `try` blocks around the current place.
    pub(super) tries: Vec<Try>,
    /// Where the function or closure returns to.
    pub(super) returns: Return,
    pub(super) scopes: Scopes,
    /// The first variable of the innermost closure or coroutine.
    pub(super) first_local: u32,
    pub(super) is_unsafe: bool,
    /// Whether this is the value of a constant, a static, or a constant block.
    pub(super) in_constant: bool,
    /// What the code is a part of, if that is evaluated at compile time.
    pub(super) evaluated: Option<Evaluated>,
    /// The variables there that got a value without anything to drop last.
    pub(super) plain: Vec<LocalId>,
    /// The places that `&raw` takes, with the unions that have them. They are not used.
    pub(super) raw_places: Vec<Key>,
    /// Whether the place is the target of an assignment, which can be a field of a union.
    pub(super) is_target: bool,
    /// Whether the place is borrowed as a raw pointer.
    pub(super) is_raw: bool,
    /// The values that others are evaluated after, up to the use of all.
    pub(super) in_flight: Vec<Operand>,
    /// How the names `x` of the patterns `x @ ..` around the current one bind, what type that
    /// has, and where they are.
    pub(super) around: Vec<(Option<bool>, Ty, Span)>,
    /// What the variables get that begin next.
    pub(super) bindings: Vec<(LocalId, Operand, Span)>,
    /// The variables that have begun in each alternative of a pattern.
    pub(super) begun: Vec<LocalId>,
    /// How long the temporaries live that a `let` extends.
    pub(super) extended: HashMap<Key, Until>,
    /// What the patterns of a `match` with guards have looked at.
    pub(super) examined: Option<Vec<(Place, Look)>>,
    /// What the variables of an arm with a guard bind at this point.
    pub(super) guard: Guard,
    /// The variables of the arms whose guards are evaluated. These only read them.
    pub(super) guarded: Vec<Guarded>,
    /// The parts that the variables of a pattern with a guard match, unless they bind references.
    pub(super) seen_parts: Vec<(LocalId, Place)>,
    /// Where the value of an expression goes.
    pub(super) expected: Option<(Key, Dest)>,
    /// For a value that several ways give, by the point where they meet, where each of them has
    /// made its own.
    pub(super) meets: HashMap<Point, Vec<Point>>,
    /// The closures of which the context can tell something: they have lifetimes in the types of
    /// parameters and of the result.
    pub(super) hinted: Vec<u32>,
    /// Whether the variables that begin are parameters.
    pub(super) is_given: bool,
    /// The values for the targets of a destructuring assignment.
    pub(super) taken: HashMap<Key, Operand>,
}

impl<'u, 'a> Deref for Builder<'u, 'a> {
    type Target = Borrows<'u, 'a>;
    fn deref(&self) -> &Borrows<'u, 'a> {
        &self.borrows
    }
}

impl<'u, 'a> DerefMut for Builder<'u, 'a> {
    fn deref_mut(&mut self) -> &mut Borrows<'u, 'a> {
        &mut self.borrows
    }
}

/// The flow of the body of `decl`, and what `borrows` has found on the way.
pub(in super::super) fn build<'u, 'a>(
    borrows: Borrows<'u, 'a>,
    out: &'u BodyTypes,
    decl: &BodyDecl<'_>,
) -> Res<(Flow, Borrows<'u, 'a>)> {
    let evaluated = Evaluated::of(borrows.cx, decl);
    let mut b = Builder {
        borrows,
        out,
        mod_id: decl.scope.mod_id,
        flow: Flow::default(),
        at: Point(0),
        exits: Vec::new(),
        tries: Vec::new(),
        returns: Return {
            to: Typed::from(decl.sig.ret),
            end: Point(0),
            depth: 0,
        },
        scopes: Scopes::default(),
        first_local: 0,
        is_unsafe: decl.sig.call.is_unsafe,
        in_constant: matches!(decl.body, Body::Value(_)),
        evaluated,
        plain: Vec::new(),
        raw_places: Vec::new(),
        is_target: false,
        is_raw: false,
        in_flight: Vec::new(),
        around: Vec::new(),
        bindings: Vec::new(),
        begun: Vec::new(),
        extended: HashMap::default(),
        examined: None,
        guard: Guard::None,
        guarded: Vec::new(),
        seen_parts: Vec::new(),
        hinted: Vec::new(),
        expected: None,
        meets: HashMap::default(),
        is_given: false,
        taken: HashMap::default(),
    };
    b.at = b.entry();
    if b.is_on() {
        for (id, info) in &out.closures {
            let mut params = info.params.iter();
            let has_lives = |b: &mut Borrows<'_, '_>, ty: Ty| b.count_if_on(ty) > 0;
            // The future that a call of an async closure gives has the parameters.
            let result = b.borrows.returned_by(*id);
            if has_lives(&mut b.borrows, result) && params.any(|&t| has_lives(&mut b.borrows, t)) {
                b.hinted.push(*id);
            }
        }
    }
    let to = b.result_of(decl);
    b.returns = b.new_return(to);
    b.enter(Kind::Block);
    b.params(decl)?;
    match decl.body {
        Body::Block(block) => {
            b.enter(Kind::Temporaries);
            b.block(block, To::Dest(Dest::Caller))?;
            b.leave();
        }
        Body::Asm(asm) => b.asm(&asm.operands)?,
        Body::Value(e) => {
            let is_static_mut = match decl.def.map(|id| b.cx.sema.def(id)) {
                Some(Def::Static(id)) => b.cx.sema.globals[id.0 as usize].is_mut,
                _ => false,
            };
            let through = decl.def.into_iter().collect();
            let mut borrows = FinalBorrows::new(&mut *b.borrows.cx, out, through);
            borrows.is_static_mut = is_static_mut;
            borrows.check(e)?;
            // What the value borrows lasts as long as the program.
            b.enter(Kind::Temporaries);
            b.extend_forever(e);
            let value = b.consume(e)?;
            b.returned(value, e.span);
            b.leave();
        }
    }
    b.leave();
    let (at, end) = (b.at, b.returns.end);
    b.edge(at, end);
    b.mark_last_calls();
    Ok((b.flow, b.borrows))
}

impl Builder<'_, '_> {
    /// A new point that nothing leads to yet.
    pub(super) fn point(&mut self) -> Point {
        self.flow.nodes.push(Node {
            event: Event::None,
            span: Span::DUMMY,
            is_reached: false,
        });
        Point(self.flow.nodes.len() as u32 - 1)
    }

    /// The first point of a body.
    pub(super) fn entry(&mut self) -> Point {
        let at = self.point();
        self.flow.nodes[at.0 as usize].is_reached = true;
        at
    }

    /// Whether something leads to the current point.
    pub(super) fn is_reached(&self) -> bool {
        self.flow.nodes[self.at.0 as usize].is_reached
    }

    /// The edges from a point are made after those that lead to it, but for the ways back to the
    /// head of a loop, which come from what the head leads to.
    pub(super) fn edge(&mut self, from: Point, to: Point) {
        self.flow.edges.push((from, to));
        let nodes = &mut self.flow.nodes;
        nodes[to.0 as usize].is_reached |= nodes[from.0 as usize].is_reached;
    }

    pub(super) fn event(&mut self, event: Event, span: Span) {
        let next = Point(self.flow.nodes.len() as u32);
        self.flow.nodes.push(Node {
            event,
            span,
            is_reached: false,
        });
        self.edge(self.at, next);
        self.at = next;
    }

    /// What happens here can panic.
    pub(super) fn can_panic(&mut self) {
        if self.is_on() && self.flow.panics.last() != Some(&self.at) {
            self.flow.panics.push(self.at);
        }
    }

    /// A new point after `from`.
    pub(super) fn after(&mut self, from: Point) -> Point {
        let next = self.point();
        self.edge(from, next);
        next
    }

    /// Goes on at a point that nothing leads to.
    pub(super) fn stop(&mut self) {
        self.at = self.point();
    }

    pub(super) fn goto(&mut self, to: Point) {
        self.edge(self.at, to);
        self.stop();
    }

    /// Goes on where the flows from `points` meet.
    pub(super) fn join(&mut self, points: &[Point]) {
        self.at = self.point();
        for &p in points {
            self.edge(p, self.at);
        }
    }

    pub(super) fn ty(&self, e: &Expr) -> Ty {
        let ty = self.out.exprs.get(&expr_key(e)).copied();
        ty.unwrap_or(self.cx.sema.tys.error)
    }

    /// A value that is made here.
    pub(super) fn made(&self, of: impl Into<Typed>) -> Operand {
        Operand {
            of: of.into(),
            made: self.at,
            reserved: None,
        }
    }

    pub(super) fn local(&mut self, id: LocalId) -> Place {
        let ty = self.out.locals[id.0 as usize].ty;
        let of = self.of_local(id, ty);
        Place::new(Root::Local(id), of)
    }

    pub(super) fn used(&mut self, place: Place, access: Access, span: Span) {
        let reference = match place.root {
            Root::Returned(_, made) => Some((place.of, made)),
            Root::Local(id) if self.is_guarded(id) => {
                self.changes_in_guard(&place, access, span);
                None
            }
            _ => None,
        };
        self.event(Event::Use(place, access), span);
        if let Some((of, made)) = reference {
            let value = self.made(of);
            self.arrives(Operand { made, ..value });
        }
    }

    /// Whether the place is a part of a packed struct or union that can need another alignment
    /// than it has there, so that no reference can point to it (Reference,
    /// `layout.repr.alignment`).
    fn is_unaligned(&mut self, place: &Place) -> bool {
        let mut packing: Option<u32> = None;
        for (i, (step, _)) in place.steps.iter().enumerate().rev() {
            if matches!(step, Step::Deref) {
                break;
            }
            if let TyKind::Adt(id, _) = self.cx.kind(place.before(i)) {
                let own = self.cx.sema.adt_decl(id).ok().and_then(|d| d.repr.packed);
                packing = own.into_iter().chain(packing).min();
            }
        }
        packing.is_some_and(|packing| {
            let extent = self.cx.extent(place.ty());
            extent.is_none_or(|e| e.align > u64::from(packing))
        })
    }

    /// Borrows the place. The result is the reference.
    pub(super) fn borrowed(&mut self, place: Place, mutable: bool, span: Span) -> Operand {
        self.lent(place, mutable, span).0
    }

    /// The same with the loan, if there has to be one.
    pub(super) fn lent(
        &mut self,
        place: Place,
        mutable: bool,
        span: Span,
    ) -> (Operand, Option<LoanId>) {
        let access = if mutable {
            Access::BorrowMut
        } else {
            Access::Borrow
        };
        if !self.is_on() && !self.is_raw && self.is_unaligned(&place) {
            let message = "reference to field of packed struct is unaligned";
            self.flow
                .errors
                .push(RustError::new(Phase::Sema, span, message));
        }
        self.used(place.clone(), access, span);
        self.arise(span);
        let (at, ty) = (self.at, place.ty());
        let ty = self.cx.sema.tys.reference(mutable, ty);
        let mut parts = self.borrowed_parts(&place).into_iter();
        let first = parts.next().unwrap_or(place);
        let (lives, loan) = self.borrow_of(&first, mutable, at, span);
        let of = Typed { ty, lives };
        for part in parts {
            let (lives, _) = self.borrow_of(&part, mutable, at, span);
            self.convert(Typed { ty, lives }, of);
        }
        (self.made(of), loan)
    }

    /// Takes the value of the place.
    pub(super) fn consumed(&mut self, place: Place, span: Span) -> Operand {
        let (of, is_value) = (place.typed(), place.is_value());
        self.used(place, Access::Take, span);
        // A value that is in no place of its own is only passed on.
        if self.is_on() && !is_value && taken(self.cx, Access::Take, of.ty) == Access::Read {
            self.arise(span);
            self.borrows.is_copied(of);
        }
        self.made(of)
    }

    fn params(&mut self, decl: &BodyDecl<'_>) -> Res<()> {
        let types = self.types_of_params(decl);
        self.borrows.name_parameters(decl);
        for (p, of) in decl.params.iter().zip(types) {
            match p {
                // It is the first variable.
                FnParam::SelfParam { span, .. } => {
                    let block = self.scopes.innermost(Kind::Block);
                    self.borrows.declare(LocalId(0), of);
                    self.begins(LocalId(0), Until::EndOf(block));
                    let place = self.local(LocalId(0));
                    let to = place.of;
                    self.used(place, Access::Init, *span);
                    let value = self.made(of);
                    self.given(value, to, *span);
                }
                FnParam::Typed { pat, .. } | FnParam::Variadic { pat, .. } => {
                    self.bind_param(pat, of)?;
                }
            }
        }
        Ok(())
    }

    /// Notes an operation that must be in an unsafe function or block. The macros of the
    /// library need none.
    pub(super) fn needs_unsafe(&mut self, what: &str, span: Span) {
        let sema = &self.cx.sema;
        let is_library = |k: &alloc::rc::Rc<super::super::super::CrateInfo>| sema.is_library(k);
        let of_macro = sema.sources.origin(span) == Origin::Library
            && !self.cx.krate.as_ref().is_some_and(is_library);
        if self.is_unsafe || of_macro {
            return;
        }
        let message = alloc::format!("{what} is unsafe and requires unsafe function or block");
        let error = RustError::new(Phase::Sema, span, message);
        self.flow.errors.push(error);
    }

    pub(super) fn use_static(&mut self, id: GlobalId, e: &Expr) {
        if self.raw_places.contains(&expr_key(e)) {
            return;
        }
        let decl = self.cx.sema.constants.static_decl(id);
        let what = match decl.map(|d| (d.is_mut, d.is_unsafe)) {
            Some((true, _)) => "use of mutable static",
            Some((_, true)) => "use of extern static",
            _ => return,
        };
        self.needs_unsafe(what, e.span);
    }

    /// Whether the function is safe in the edition of the code at `at`.
    pub(super) fn was_safe(&self, def: DefId, at: Span) -> bool {
        let sema = &*self.cx.sema;
        at.edition() < Edition::E2024
            && has_attr(sema.attrs_of(sema.def(def)), "rustc_deprecated_safe_2024")
    }
}
