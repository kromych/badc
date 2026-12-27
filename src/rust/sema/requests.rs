//! The functions that the program needs, and the order in which their bodies are lowered.

use super::reach::{Reached, Roots};
use super::typeck::defs::Res;
use super::*;

/// The functions whose bodies are not lowered.
#[derive(Default)]
pub(crate) struct Requests {
    /// The program refers to them. The last one is next, so that instances which need others
    /// without end reach the limit of nested types first.
    queue: Vec<FnId>,
    /// Constants that were evaluated refer to them. That can be all.
    unused: BTreeSet<FnId>,
    /// What the lowered functions refer to, as far as it was known then.
    followed: Reached,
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
                let key = self.defs.instances.keys[&id].clone();
                match self.lower_fn(id, &key) {
                    Ok(f) => {
                        self.follow(&f);
                        self.completed_hir_fns.push(f);
                    }
                    Err(e) => {
                        let span = self.item_name(self.def(key.0)).1;
                        self.errors.push(e.or_at(span));
                        if self.nests_too_deep {
                            return self.requests.queue.clear();
                        }
                    }
                }
            }
            self.initialize_statics();
            if self.requests.is_empty() {
                return;
            }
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
        if self.requests.unused.is_empty() && self.constants.closures.is_empty() {
            return false;
        }
        let waiting = self.reached(Roots::Lowered, &[]).waiting;
        self.request(&waiting)
    }

    fn request(&mut self, waiting: &[FnId]) -> bool {
        for &id in waiting {
            if !self.requests.use_function(id)
                && let Err(e) = self.lower_waiting_closures(id)
            {
                self.errors.push(e);
            }
        }
        !waiting.is_empty()
    }

    /// Removes the functions, vtables, and values that nothing in the program refers to. A
    /// library keeps all of them.
    pub(super) fn prune(&mut self) -> Res<()> {
        let is_library = self.entry_fn.is_none()
            && !self.config.test_mode
            && !self.config.freestanding
            && self.panic_handler.is_none();
        if is_library {
            return Ok(());
        }
        let reached = self.reached_with_destructors()?;
        if !self.errors.is_empty() {
            return Ok(());
        }
        let total = (self.completed_hir_fns.len(), self.vtables.len());
        // A constant that is evaluated again can call one of them, which is lowered again.
        self.completed_hir_fns.retain(|f| reached.fns.has(f.id.0));
        // And it can read data that only constants use.
        if !self.has_late_constants() {
            for (id, global) in self.globals.iter_mut().enumerate() {
                if !reached.globals.has(id as u32)
                    && let Some(init) = global.init_mut()
                {
                    *init = HirGlobalInit::Missing;
                }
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
            let mut is_done = !self.request(&reached.waiting);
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
        let locals = sig.params.iter().enumerate().map(|(i, &ty)| HirLocal {
            id: LocalId(i as u32),
            name: LocalName::temp("p"),
            ty,
            is_mut: false,
            is_param: true,
            lives: Lives::Block,
            span,
        });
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
