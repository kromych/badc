//! Calls, struct literals, and the bodies of closures.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::super::body::*;
use super::super::borrows::{Named, Owner};
use super::super::defs::Res;
use super::super::ty::*;
use super::control::To;
use super::scopes::Kind;
use super::*;
use crate::rust::ast::*;
use crate::rust::sema::typeck::defs::DefId;
use crate::rust::span::Edition;

/// A value that is called.
pub(super) struct Called {
    /// The function, closure, or type parameter, behind the pointers to it.
    pub of: Typed,
    /// What the call takes: the value, or a borrow of it.
    pub value: Operand,
}

impl Builder<'_, '_> {
    /// What a call of `def` is, for the message that it is unsafe.
    fn call_of_item(&mut self, def: DefId) -> Res<String> {
        let name = self.cx.sema.path_of(def);
        let info = self.cx.sema.def_info(def)?;
        Ok(match info.sig.call.is_unsafe {
            true => format!("call to unsafe function `{name}`"),
            false => format!("call to function `{name}` with `#[target_feature]`"),
        })
    }

    /// If the callee is an unsafe function, what a call of it is.
    pub(super) fn unsafe_callee(&mut self, callee: &Expr) -> Option<String> {
        let calls = self.out.calls.get(&expr_key(callee));
        let derefs = calls.map_or(0, |c| c.derefs);
        let ty = self.ty(callee);
        let called = (0..derefs).fold(ty, |t, _| self.target(t));
        let (call, _) = self.cx.function(called)?;
        if !call.is_unsafe {
            return None;
        }
        match self.cx.kind(called) {
            TyKind::FnDef(def, _) if self.was_safe(def, callee.span) => None,
            TyKind::FnDef(def, _) => self.call_of_item(def).ok(),
            _ => Some("call to unsafe function".into()),
        }
    }

    pub(super) fn call(&mut self, e: &Expr, callee: &Expr, args: &[Expr]) -> Res<Operand> {
        let called = self.callee(callee)?;
        self.calls_value(called.of.ty, e.span);
        self.in_flight.push(called.value);
        let es = self.out.values_of(callee, args);
        let call = self.call_of(callee, &called);
        let values = self.arguments(es.iter().copied(), call.as_ref(), 0)?;
        self.in_flight.pop();
        Ok(self.call_with(e, Some(called.value), call, &values))
    }

    /// The callee, which the call takes by the kind of its function trait.
    fn callee(&mut self, callee: &Expr) -> Res<Called> {
        let Some(&ValueCall { derefs, by, kind }) = self.out.calls.get(&expr_key(callee)) else {
            let value = match &callee.kind {
                ExprKind::Path { .. } | ExprKind::QualifiedPath(_)
                    if !self.out.is_place(callee) =>
                {
                    let ty = self.ty(callee);
                    // The call itself demands the bounds if something leads to it.
                    let of = match self.is_reached() {
                        true => self.named(callee, ty),
                        false => self.mentioned(callee, ty),
                    };
                    self.made(of)
                }
                _ => self.consume(callee)?,
            };
            let of = value.of;
            return Ok(Called { of, value });
        };
        let ty = self.ty(callee);
        let called = (0..derefs).fold(ty, |t, _| self.target(t));
        // A reference to a callable value is used as the value is.
        let (mut target, mut inner) = (called, 0);
        while let TyKind::Ref(_, t) = self.cx.kind(target) {
            (target, inner) = (t, inner + 1);
        }
        if !self.is_on()
            && let TyKind::Closure(id, _) = self.cx.kind(target)
            && self.out.closures.contains_key(&id)
        {
            let place = self.place_or_value(callee, false)?;
            let place = self.derefs(place, derefs + inner, false, callee);
            let of = place.typed();
            let call = ClosureCall {
                callee: expr_key(callee),
                place,
                is_last: false,
            };
            self.event(Event::Call(call), callee.span);
            let value = self.made(of);
            return Ok(Called { of, value });
        }
        // The future that an async closure gives has borrows of the closure, also of one that is
        // no variable, unless the call takes it.
        let lends = by != CallBy::Trait(Family::Plain) && kind != FnKind::FnOnce;
        let is_plain = derefs + inner == 0 && !lends;
        if self.is_on() && is_plain && !self.out.is_place(callee) {
            let value = self.walk(callee)?;
            let of = value.of;
            return Ok(Called { of, value });
        }
        let mutable = kind == FnKind::FnMut;
        let is_function = matches!(self.cx.kind(called), TyKind::FnPtr(_) | TyKind::FnDef(..));
        let place = self.place_or_value(callee, mutable)?;
        let is_value = place.is_value();
        let place = self.derefs(place, derefs + inner, mutable, callee);
        let of = place.typed();
        let value = match kind {
            _ if is_value && is_plain => self.made(of),
            // The pointer is copied.
            _ if is_function => self.consumed(place, callee.span),
            FnKind::Fn => self.borrowed(place, false, callee.span),
            FnKind::FnMut => self.borrowed(place, true, callee.span),
            FnKind::FnOnce => self.consumed(place, callee.span),
        };
        Ok(Called { of, value })
    }

    pub(super) fn method_call(&mut self, e: &Expr, m: &MethodCallExpr) -> Res<Operand> {
        let key = expr_key(e);
        if let Some(callee) = self.out.callees.get(&key) {
            self.calls_function(callee.def, &callee.args, m.span);
        }
        if let Some(def) = self.out.callees.get(&key).map(|c| c.def) {
            let info = self.cx.sema.def_info(def)?;
            if self.cx.call_kind(&info.sig).is_unsafe && !self.was_safe(def, e.span) {
                let what = self.call_of_item(def)?;
                self.needs_unsafe(&what, e.span);
            }
        }
        let receiver = self.receiver(key, &m.receiver)?;
        let call = self.call_at(key, &m.ty_args, e.span);
        let first = call.as_ref().and_then(|c| c.params.first().copied());
        let receiver = self.called_with(receiver, first, m.receiver.span);
        self.in_flight.push(receiver);
        let mut values = alloc::vec![receiver];
        values.extend(self.arguments(&m.args, call.as_ref(), 1)?);
        self.in_flight.pop();
        Ok(self.call_with(e, None, call, &values))
    }

    /// The receiver of the method call with the results at `key`.
    fn receiver(&mut self, key: Key, recv: &Expr) -> Res<Operand> {
        let Some(adjust) = self.out.callees.get(&key).map(|c| c.adjust) else {
            return self.consume(recv);
        };
        let ty = self.ty(recv);
        let mutable = match adjust.autoref {
            Autoref::Ref(m) => m,
            // A mutable reference is reborrowed, which takes mutable access to its place.
            _ => {
                let target = (0..adjust.derefs).fold(ty, |t, _| self.target(t));
                matches!(self.cx.kind(target), TyKind::Ref(true, _))
            }
        };
        let is_adjusted = adjust.derefs > 0 || matches!(adjust.autoref, Autoref::Ref(_));
        if !self.out.is_place(recv) && !is_adjusted {
            return self.walk(recv);
        }
        let place = self.place_or_value(recv, mutable)?;
        if !self.is_on() && place.is_value() && adjust.derefs == 0 {
            return Ok(self.made(ty));
        }
        let place = self.derefs(place, adjust.derefs, mutable, recv);
        Ok(match adjust.autoref {
            Autoref::Ref(true) => self.reserved(place, recv.span),
            Autoref::Ref(false) => self.borrowed(place, false, recv.span),
            // A reference that is the receiver itself is reborrowed.
            Autoref::None | Autoref::ConstPtr => match self.cx.kind(place.ty()) {
                TyKind::Ref(m, _) => {
                    let place = self.deref_step(place);
                    match m {
                        true => self.reserved(place, recv.span),
                        false => self.borrowed(place, false, recv.span),
                    }
                }
                _ => self.consumed(place, recv.span),
            },
        })
    }

    pub(super) fn struct_literal(&mut self, e: &Expr, s: &StructLitExpr) -> Res<Operand> {
        let result = self.result(e);
        let owner = Owner {
            path: &s.path,
            args: s.args.adt_args(),
            span: e.span,
        };
        self.relate_adt(owner, Named::Type, result);
        let given = s.fields.iter().map(|(_, v)| v);
        let Some(variant) = self.out.variants.get(&expr_key(e)).copied() else {
            self.operands(given, |_, _| None)?;
            return Ok(self.made(result));
        };
        let info = self.cx.sema.adt_info(variant.adt)?;
        let fields = &info.variants[variant.index as usize].fields;
        let values = self.operands(given, |b, (i, _)| {
            let is_it =
                |f: &super::super::defs::FieldInfo| b.cx.sema.tys.name(f.name) == s.fields[i].0;
            let i = fields.iter().position(is_it)?;
            Some(b.field_in(result, variant.index, i, fields[i].ty))
        })?;
        values.iter().for_each(|v| self.arrives(*v));
        let Some(base) = &s.base else {
            return Ok(self.built(result, e.span));
        };
        self.in_flight.extend(&values);
        let place = self.place_or_value(base, false)?;
        self.in_flight.truncate(self.in_flight.len() - values.len());
        for (i, f) in fields.iter().enumerate() {
            let name = self.cx.sema.tys.name(f.name);
            if s.fields.iter().any(|(n, _)| name == n.as_str()) {
                continue;
            }
            let part = self.field_of(&place, variant.index, i, f.ty);
            let value = self.consumed(part, base.span);
            let to = self.field_in(result, variant.index, i, f.ty);
            self.pass(value, to, base.span);
        }
        Ok(self.built(result, e.span))
    }

    /// The value of a struct literal. Its destructor relies on a well-formed type.
    fn built(&mut self, of: Typed, span: Span) -> Operand {
        if self.is_on() {
            self.arise(span);
            self.is_well_formed(of);
        }
        self.made(of)
    }

    pub(super) fn asm(&mut self, operands: &[AsmOperandSpec]) -> Res<()> {
        let mut written = Vec::new();
        for o in operands {
            match &o.kind {
                AsmOperandKind::In { expr, .. } => {
                    self.consume(expr)?;
                }
                AsmOperandKind::Out { expr, .. } => written.extend(expr.iter()),
                AsmOperandKind::InOut {
                    in_expr, output, ..
                } => {
                    self.consume(in_expr)?;
                    match output {
                        AsmOutput::Same => written.push(in_expr),
                        AsmOutput::Place(e) => written.push(e),
                        AsmOutput::Discarded => {}
                    }
                }
                AsmOperandKind::Label(b) => {
                    let start = self.at;
                    self.at = self.after(start);
                    self.enter(Kind::Temporaries);
                    self.block(b, To::Type(self.cx.sema.tys.unit))?;
                    self.leave();
                    self.join(&[start, self.at]);
                }
                AsmOperandKind::Sym(e) => {
                    // The code gets the address of a static, not its value.
                    if let Some(Value::Fn(..)) = self.out.values.get(&expr_key(e)) {
                        self.consume(e)?;
                    }
                }
                AsmOperandKind::Const(_) => {}
            }
        }
        let mut written = written.into_iter();
        written.try_for_each(|e| self.assign(e, None, e.span))
    }

    /// Finds the calls that take the closure.
    pub(super) fn mark_last_calls(&mut self) {
        let mut next = None;
        for at in 0..self.flow.nodes.len() {
            let Event::Call(call) = &self.flow.nodes[at].event else {
                continue;
            };
            let place = call.place.clone();
            if !self.can_take(&place, at as u32) {
                continue;
            }
            let next = next.get_or_insert_with(|| self.flow.next());
            let is_last = !self.is_used_after(&place, at, next);
            if let Event::Call(call) = &mut self.flow.nodes[at].event {
                call.is_last = is_last;
            }
        }
    }

    /// Whether a call at the point `at` can take the closure in `place` that its context
    /// demands as `FnOnce`.
    fn can_take(&mut self, place: &Place, at: u32) -> bool {
        let TyKind::Closure(id, _) = self.cx.kind(place.ty()) else {
            return false;
        };
        let is_own = |i: usize| match place.steps[i].0 {
            Step::Deref => matches!(self.cx.kind(place.before(i)), TyKind::Adt(..)),
            Step::Field(_) | Step::Variant(_) | Step::Element(..) | Step::Elements(..) => true,
            Step::Overlap(_) | Step::Index | Step::FromEnd(..) | Step::Rest { .. } => false,
        };
        let once = Some(FnKind::FnOnce);
        if self.out.closures[&id].demanded != once || !(0..place.steps.len()).all(is_own) {
            return false;
        }
        let local = match place.root {
            Root::Local(local) => local,
            root => return root == Root::Temp,
        };
        // A closure around the call that others can call again keeps what it calls.
        let mut around = self.flow.regions.iter().filter(|r| r.points.contains(&at));
        around.all(|r| {
            let of = &self.out.closures[&r.id];
            of.locals.contains(&local.0) || matches!(of.demanded, None | Some(FnKind::FnOnce))
        })
    }

    /// Whether something after the point `at` can use the value that is in `place` there.
    fn is_used_after(&self, place: &Place, at: usize, next: &[Vec<u32>]) -> bool {
        let Root::Local(local) = place.root else {
            return false;
        };
        let is_part = |a: &Place, b: &Place| {
            let steps = b.steps.iter().zip(&a.steps);
            a.root == b.root
                && a.steps.len() <= b.steps.len()
                && steps.clone().all(|(x, y)| x.0 == y.0)
        };
        let mut seen = alloc::vec![false; next.len()];
        let mut open = next[at].clone();
        while let Some(i) = open.pop() {
            if core::mem::replace(&mut seen[i as usize], true) {
                continue;
            }
            let used = match &self.flow.nodes[i as usize].event {
                Event::Declare(id) if *id == local => continue,
                Event::Use(p, Access::Assign | Access::Init) if is_part(p, place) => continue,
                Event::Use(p, _) => p,
                Event::Call(call) => &call.place,
                Event::Capture(id) if self.out.closures[id].names.contains(&local) => return true,
                Event::Capture(_)
                | Event::Declare(_)
                | Event::Name(_)
                | Event::None
                | Event::Drop(_)
                | Event::End(_)
                | Event::Relocate(_)
                | Event::Activate(_) => {
                    open.extend(&next[i as usize]);
                    continue;
                }
            };
            if is_part(used, place) || is_part(place, used) {
                return true;
            }
            open.extend(&next[i as usize]);
        }
        false
    }

    /// The closure or coroutine `e`: its body, and then the captures that it takes. `body` gets
    /// the types of its parameters.
    pub(super) fn region(
        &mut self,
        e: &Expr,
        is_move: bool,
        owns_params: bool,
        body: impl FnOnce(&mut Self, &[Typed]) -> Res<()>,
    ) -> Res<Operand> {
        let Some(&id) = self.out.nested.get(&expr_key(e)) else {
            return Ok(self.nothing(e));
        };
        let own = self.out.closures[&id].locals.start;
        let first = core::mem::replace(&mut self.first_local, own);
        let outer = self.at;
        self.at = self.entry();
        let start = self.at.0;
        let first_edge = self.flow.edges.len();
        let written = match &e.kind {
            ExprKind::Closure(c) => c.params.iter().map(|p| p.ty.is_some()).collect(),
            _ => Vec::new(),
        };
        let signature = (self.borrows).enter_body(id, &written, first_edge);
        let outside = Outside {
            exits: core::mem::take(&mut self.exits),
            tries: core::mem::take(&mut self.tries),
            scopes: core::mem::take(&mut self.scopes),
            in_flight: core::mem::take(&mut self.in_flight),
            returns: self.returns,
            in_constant: core::mem::take(&mut self.in_constant),
            evaluated: self.evaluated.take(),
            guarded: core::mem::take(&mut self.guarded),
        };
        self.returns = self.new_return(signature.ret);
        self.enter(Kind::Block);
        self.begin_captures(id);
        body(self, &signature.params)?;
        self.leave();
        let (at, end) = (self.at, self.returns.end);
        self.edge(at, end);
        let points = start..self.flow.nodes.len() as u32;
        let Outside {
            exits,
            tries,
            scopes,
            in_flight,
            returns,
            in_constant,
            evaluated,
            guarded,
        } = outside;
        (self.in_constant, self.evaluated) = (in_constant, evaluated);
        self.guarded = guarded;
        (self.exits, self.tries, self.scopes) = (exits, tries, scopes);
        (self.in_flight, self.returns) = (in_flight, returns);
        (self.at, self.first_local) = (outer, first);
        if self.is_on() {
            self.borrows.leave_body(&self.flow, id, &signature, points);
            return Ok(self.capture(e, id));
        }
        let owned = if owns_params { first..own } else { own..own };
        self.flow.regions.push(Region {
            id,
            is_move,
            is_precise: e.span.edition() >= Edition::E2021,
            owned,
            points,
        });
        self.event(Event::Capture(id), e.span);
        let ty = self.ty(e);
        Ok(self.made(ty))
    }
}

/// The state of the body around a closure.
struct Outside {
    exits: Vec<super::control::Exit>,
    tries: Vec<super::control::Try>,
    scopes: super::scopes::Scopes,
    in_flight: Vec<Operand>,
    returns: super::control::Return,
    in_constant: bool,
    evaluated: Option<super::constness::Evaluated>,
    /// The closure sees what it captures of them.
    guarded: Vec<super::values::Guarded>,
}
