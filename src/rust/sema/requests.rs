//! The functions that the program needs, and the order in which their bodies are lowered.

use super::constant::{Now, Queries};
use super::reach::{Reached, Roots};
use super::typeck::defs::Res;
use super::typeck::instance::FnSource;
use super::typeck::ty::TyKind;
use super::*;

/// The functions whose bodies are not lowered.
#[derive(Default)]
pub(crate) struct Requests {
    /// The program refers to them. The last one is next, so that instances which need others
    /// without end reach the limit of nested types first.
    queue: Vec<FnId>,
    /// Constants that were evaluated refer to them. That can be all.
    unused: BTreeSet<FnId>,
    /// Those among them that have no source.
    made: HashMap<FnId, HirFn>,
    /// What the lowered functions refer to, as far as it was known then.
    followed: Reached,
    /// The functions that are lowered or are being lowered, and the number of the latter.
    lowered: Queries<FnId, ()>,
    running: usize,
    /// The functions that the program has although nothing in it refers to them.
    pub without_users: Vec<FnId>,
}

impl Requests {
    pub fn add(&mut self, id: FnId, is_used: bool) {
        if is_used {
            self.queue.push(id);
        } else {
            self.unused.insert(id);
        }
    }

    /// The program refers to the function, too. False if it did before.
    pub fn use_function(&mut self, id: FnId) -> bool {
        let is_new = self.unused.remove(&id);
        if is_new {
            self.queue.push(id);
        }
        is_new
    }

    pub fn is_unused(&self, id: FnId) -> bool {
        self.unused.contains(&id)
    }

    /// Whether no function is being lowered.
    pub fn is_idle(&self) -> bool {
        self.running == 0
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

impl Sema {
    /// Lowers the requested functions and those that they need, and computes the first values of
    /// the statics.
    pub(crate) fn lower_requested(&mut self) {
        loop {
            while let Some(id) = self.requests.queue.pop() {
                let Err(e) = self.lower_function(id) else {
                    continue;
                };
                if self.nests_too_deep {
                    self.errors.push(e);
                    return self.requests.queue.clear();
                }
                if !self.refused.iter().any(|(other, _)| *other == id) {
                    self.refused.push((id, e));
                }
            }
            self.initialize_statics();
            if self.requests.is_empty() {
                return;
            }
        }
    }

    /// Has the function `id` lowered when the worklist reaches it.
    pub(super) fn request(&mut self, id: FnId) {
        // The program has a function that a constant calls only if its value refers to it.
        let is_used = !self.constants.are_evaluated();
        self.requests.add(id, is_used);
    }

    /// Adds the function `f`, which the compiler has made.
    pub(super) fn add_made(&mut self, f: HirFn) {
        match self.constants.are_evaluated() {
            true => {
                self.requests.add(f.id, false);
                self.requests.made.insert(f.id, f);
            }
            false => self.completed_hir_fns.push(f),
        }
    }

    /// The body of a function that the compiler has made.
    pub(super) fn made(&self, id: FnId) -> Option<&HirFn> {
        let waiting = self.requests.made.get(&id);
        waiting.or_else(|| self.completed_hir_fns.find(id))
    }

    /// Lowers the function `id` for the program, unless that is done.
    pub(super) fn lower_function(&mut self, id: FnId) -> Res<()> {
        let cycle = |s: &Self| s.needs_own_layout(id);
        let lower = |s: &mut Self| {
            if let Some(f) = s.requests.made.remove(&id) {
                s.follow(&f);
                s.completed_hir_fns.push(f);
                return Ok(());
            }
            let source = s.defs.instances.sources[&id].clone();
            s.requests.running += 1;
            let f = s.for_program(|s| s.lower(id, &source));
            s.requests.running -= 1;
            let f = f.map_err(|e| e.or_at(s.span_of(&source)))?;
            s.follow(&f);
            s.completed_hir_fns.push(f);
            Ok(())
        };
        let done = self.query(|s| &mut s.requests.lowered, id, cycle, lower);
        if done.is_err() && !self.is_final() {
            self.requests.lowered.remove(&id);
        }
        done
    }

    /// The error for a coroutine whose function `id` depends on the size of its state.
    pub(super) fn needs_own_layout(&self, id: FnId) -> RustError {
        self.is_premature.set(true);
        let source = self.defs.instances.sources.get(&id);
        let span = source.map_or(Span::DUMMY, |s| self.span_of(s));
        let message = "cycle detected when computing the layout of a future";
        RustError::new(Phase::Sema, span, message)
    }

    /// Runs `f`, whose functions the program needs, even if a constant is being evaluated.
    pub(super) fn for_program<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = self.constants.switch(Now::Program);
        let r = f(self);
        self.constants.switch(outer);
        r
    }

    /// The body of the function `id`, which comes from `source`.
    pub(super) fn lower(&mut self, id: FnId, source: &FnSource) -> Res<HirFn> {
        match source {
            FnSource::Item(def, args) => self.lower_fn(id, *def, args),
            FnSource::Nested(ty) => self.lower_nested(id, *ty),
        }
    }

    fn span_of(&self, source: &FnSource) -> Span {
        match source {
            FnSource::Item(def, _) => self.item_name(self.def(*def)).1,
            FnSource::Nested(ty) => match self.tys.kind(*ty) {
                TyKind::Closure(id, _) | TyKind::Coroutine(id, _) => {
                    self.defs.unnamed[*id as usize].span
                }
                _ => Span::DUMMY,
            },
        }
    }

    /// Requests the functions to which the constants in `f` refer.
    fn follow(&mut self, f: &HirFn) {
        if self.requests.unused.is_empty() {
            return;
        }
        let known = core::mem::take(&mut self.requests.followed);
        let (known, found) = self.reached_by(f, known);
        self.requests.followed = known;
        for id in found {
            self.requests.use_function(id);
        }
    }

    /// Lowers all that the program needs.
    pub(super) fn lower_program(&mut self) {
        self.lower_requested();
        while self.request_reached() {
            self.lower_requested();
        }
    }

    /// Requests the functions to which only constants referred before the last functions were
    /// lowered. False if there are none.
    pub(crate) fn request_reached(&mut self) -> bool {
        if self.requests.unused.is_empty() {
            return false;
        }
        let waiting = self.reached(Roots::Lowered, &[]).waiting;
        self.request_all(&waiting)
    }

    fn request_all(&mut self, waiting: &[FnId]) -> bool {
        for &id in waiting {
            self.requests.use_function(id);
        }
        !waiting.is_empty()
    }

    /// Whether the crate is no program, so that others can refer to what it has.
    pub(super) fn is_for_others(&self) -> bool {
        self.entry_fn.is_none()
            && !self.config.test_mode
            && !self.config.freestanding
            && self.panic_handler.is_none()
    }

    /// Reports the errors of the functions without a body to which the program refers. That a
    /// type has a destructor is no reference: only a value that some path drops needs it. A
    /// panic that would drop such a value on its way out of a block leaks it.
    pub(super) fn report_refused(&mut self) {
        if self.refused.is_empty() {
            return;
        }
        let is_refused = |id: &FnId| self.refused.iter().any(|(other, _)| other == id);
        let without_users = self.requests.without_users.iter().copied();
        let mut more: Vec<FnId> = without_users.filter(is_refused).collect();
        more.extend(self.checks.values());
        let reached = self.reached(Roots::Finished, &more);
        let found = core::mem::take(&mut self.refused).into_iter();
        let (errors, rest): (Vec<_>, _) = found.partition(|(id, _)| reached.fns.has(id.0));
        self.refused = rest;
        for (_, e) in errors {
            // The size of a future can have needed the function before.
            let is_same = |other: &RustError| (other.span, &other.message) == (e.span, &e.message);
            if !self.errors.iter().any(is_same) {
                self.errors.push(e);
            }
        }
        let mut leaked = reached.held;
        leaked.sort();
        leaked.dedup();
        leaked.retain(|&f| {
            let reached = self.reached(Roots::Nothing, &[f]);
            self.refused.iter().any(|(id, _)| reached.fns.has(id.0))
        });
        if !leaked.is_empty() {
            for f in self.completed_hir_fns.iter_mut() {
                f.each_part_mut(&mut |part| leak(part, &leaked));
            }
        }
    }

    /// Removes the functions, vtables, and values that nothing in the program refers to. A
    /// library keeps all of them.
    pub(super) fn prune(&mut self) -> Res<()> {
        if self.is_for_others() {
            return Ok(());
        }
        let reached = self.reached_with_destructors()?;
        if !self.errors.is_empty() {
            return Ok(());
        }
        let total = (self.completed_hir_fns.len(), self.vtables.len());
        self.completed_hir_fns.retain(|f| reached.fns.has(f.id.0));
        for (id, global) in self.globals.iter_mut().enumerate() {
            if !reached.globals.has(id as u32)
                && let Some(init) = global.init_mut()
            {
                *init = HirGlobalInit::Missing;
            }
        }
        let fns = (self.completed_hir_fns.len(), total.0);
        let vtables = (reached.vtables.count(), total.1);
        self.used_vtables = Some((total.1, reached.vtables));
        super::super::process::trim_heap();
        self.log_phase(&format!(
            "pruned to {}/{} functions and {}/{} vtables",
            fns.0, fns.1, vtables.0, vtables.1
        ));
        Ok(())
    }

    /// What the program refers to, with the destructors of the types in it.
    fn reached_with_destructors(&mut self) -> Res<Reached> {
        let mut roots: Vec<FnId> = self.checks.values().copied().collect();
        let mut seen = reach::Bits::default();
        loop {
            let reached = self.reached(Roots::Program, &roots);
            let mut is_done = !self.request_all(&reached.waiting);
            is_done &= self.requests.is_empty();
            self.lower_requested();
            for ty in reached.types.iter().filter(|&ty| seen.insert(ty)) {
                let ty = TypeId(ty);
                if self.type_needs_drop(ty)
                    && let Some(f) = self.get_or_create_drop_glue(ty, Span::DUMMY)?
                {
                    roots.push(f);
                    is_done = false;
                }
            }
            is_done &= self.requests.is_empty();
            self.lower_requested();
            if is_done || !self.errors.is_empty() {
                return Ok(reached);
            }
        }
    }

    /// The lowered functions by their numbers. Those that only constants use have a body that
    /// says so.
    pub(super) fn all_functions(&mut self) -> Vec<HirFn> {
        let count = self.fn_sigs.len();
        let mut fns: Vec<Option<HirFn>> = (0..count).map(|_| None).collect();
        for f in self.completed_hir_fns.take() {
            let place = f.id.0 as usize;
            fns[place] = Some(f);
        }
        let fns = fns.into_iter().enumerate();
        fns.map(|(i, f)| f.unwrap_or_else(|| self.unused_function(FnId(i as u32))))
            .collect()
    }

    fn unused_function(&self, id: FnId) -> HirFn {
        let span = Span::DUMMY;
        let sig = &self.fn_sigs[id.0 as usize];
        let params = sig.params.iter().zip(0..);
        let locals = params.map(|(&ty, i)| HirLocal::param(LocalId(i), "p", ty));
        let locals: Vec<HirLocal> = locals.collect();
        let message = format!(
            "the function `{}` is not a part of the program",
            sig.head.name
        );
        let body = HirBlock {
            stmts: Vec::new(),
            tail: Some(Box::new(HirExpr {
                kind: HirExprKind::Panic(message),
                ty: TY_NEVER,
                span,
            })),
            ty: TY_NEVER,
            span,
        };
        let params = locals.iter().map(|l| l.id).collect();
        self.hir_fn(id, params, locals, body, span)
    }
}

/// Has no panic in `part` drop a value with one of the functions `leaked`.
fn leak(part: HirPartMut<'_>, leaked: &[FnId]) {
    match part {
        HirPartMut::Expr(e) => e.each_part_mut(&mut |part| leak(part, leaked)),
        HirPartMut::Block(b) => b.each_part_mut(&mut |part| leak(part, leaked)),
        HirPartMut::Pat(_) => {}
        HirPartMut::Held(held) => *held = held.filter(|held| !leaked.contains(&held.drop_fn)),
    }
}
