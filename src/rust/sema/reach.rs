//! What the parts of a program refer to.

use super::typeck::instance::FnSource;
use super::*;

/// A set of numbers.
#[derive(Debug, Clone, Default)]
pub(crate) struct Bits(Vec<u64>);

impl Bits {
    pub fn has(&self, i: u32) -> bool {
        let word = self.0.get(i as usize / 64);
        word.is_some_and(|w| w >> (i % 64) & 1 != 0)
    }

    /// False if the number is in the set.
    pub fn insert(&mut self, i: u32) -> bool {
        let at = i as usize / 64;
        if at >= self.0.len() {
            self.0.resize(at + 1, 0);
        }
        let bit = 1 << (i % 64);
        let is_new = self.0[at] & bit == 0;
        self.0[at] |= bit;
        is_new
    }

    pub fn remove(&mut self, i: u32) {
        if let Some(word) = self.0.get_mut(i as usize / 64) {
            *word &= !(1 << (i % 64));
        }
    }

    /// Adds those in `other` that are not in `except`. True if one was not in the set.
    pub fn add(&mut self, other: &Bits, except: Option<&Bits>) -> bool {
        if self.0.len() < other.0.len() {
            self.0.resize(other.0.len(), 0);
        }
        let mut is_new = false;
        for (i, (word, other)) in self.0.iter_mut().zip(&other.0).enumerate() {
            let except = except.and_then(|e| e.0.get(i)).copied().unwrap_or(0);
            let more = other & !except & !*word;
            is_new |= more != 0;
            *word |= more;
        }
        is_new
    }

    pub fn count(&self) -> usize {
        self.0.iter().map(|w| w.count_ones() as usize).sum()
    }

    pub fn iter(&self) -> impl Iterator<Item = u32> {
        let words = self.0.iter().enumerate();
        words.flat_map(|(i, &w)| {
            let bits = (0..64).filter(move |b| w >> b & 1 != 0);
            bits.map(move |b| i as u32 * 64 + b)
        })
    }
}

/// Where to start.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Roots {
    /// All functions that are lowered.
    Lowered,
    /// What the program exports, its entry, and the lowered functions of the library.
    Program,
    /// The same, or all functions of a library, without the instances of generic functions and
    /// the functions that the compiler has made: something has to refer to them. What a panic
    /// drops on its way out of a block is listed apart.
    Finished,
    Nothing,
}

/// What was found, by the numbers.
#[derive(Default)]
pub(super) struct Reached {
    pub fns: Bits,
    pub types: Bits,
    pub vtables: Bits,
    pub globals: Bits,
    /// The functions among `fns` that are not lowered.
    pub waiting: Vec<FnId>,
    /// The functions that drop a value on its way out of a block after a panic, if they are
    /// listed apart.
    pub held: Vec<FnId>,
}

struct Walk<'a> {
    sema: &'a Sema,
    found: Reached,
    queue: Vec<FnId>,
    lists_held: bool,
}

impl Walk<'_> {
    fn function(&mut self, id: FnId) {
        if self.found.fns.insert(id.0) {
            self.queue.push(id);
        }
    }

    fn types(&mut self, types: impl IntoIterator<Item = TypeId>) {
        types.into_iter().for_each(|ty| self.visit_type(ty));
    }

    fn visit_type(&mut self, ty: TypeId) {
        if !self.found.types.insert(ty.0) {
            return;
        }
        let sema = self.sema;
        if let Some(future) = sema.future_fns.get(&ty) {
            self.function(future.poll);
            self.function(future.drop);
        }
        match sema.types.get(ty) {
            TypeKind::Ref { inner, .. } | TypeKind::Ptr { inner, .. } => self.visit_type(*inner),
            TypeKind::FnPtr(f) => self.types(f.params.iter().copied().chain([f.ret])),
            _ => self.types(sema.types.parts(ty)),
        }
    }

    fn visit_vtable(&mut self, id: VtableId) {
        if !self.found.vtables.insert(id.0) {
            return;
        }
        let sema = self.sema;
        let vtable = &sema.vtables[id.0 as usize];
        self.visit_type(vtable.ty);
        let methods = vtable.methods.iter().flatten().copied();
        for f in methods.chain(vtable.drop_fn) {
            self.function(f);
        }
        for &v in vtable.super_vtables.iter().flatten() {
            self.visit_vtable(v);
        }
    }

    fn visit_data(&mut self, data: &HirData) {
        data.each_address(&mut |address| match address {
            HirAddress::Fn(id) => self.function(*id),
            HirAddress::Vtable(id) => self.visit_vtable(*id),
            HirAddress::Global { id, .. } => self.visit_global(*id),
            HirAddress::ExternFn(_) | HirAddress::Object { .. } => {}
        });
    }

    fn visit_global(&mut self, id: GlobalId) {
        if !self.found.globals.insert(id.0) {
            return;
        }
        let sema = self.sema;
        if let Some(global) = sema.globals.get(id.0 as usize) {
            self.visit_type(global.ty);
            if let Some(HirGlobalInit::Value(object)) = global.init() {
                self.visit_data(&object.data);
            }
        }
    }

    fn visit_pat(&mut self, pat: &HirPat) {
        pat.walk(&mut |p| {
            self.visit_type(p.ty);
            if let HirPatKind::Overloaded { deref, .. } = p.kind {
                self.function(deref);
            }
        });
    }

    fn visit_part(&mut self, part: HirPart<'_>) {
        match part {
            HirPart::Expr(e) => self.visit_expr(e),
            HirPart::Block(b) => self.visit_block(b),
            HirPart::Pat(p) => self.visit_pat(p),
            HirPart::Held(held) => {
                if let Some(held) = held {
                    match self.lists_held {
                        true => self.found.held.push(held.drop_fn),
                        false => self.function(held.drop_fn),
                    }
                }
            }
        }
    }

    fn visit_block(&mut self, block: &HirBlock) {
        self.visit_type(block.ty);
        block.each_part(&mut |part| self.visit_part(part));
    }

    fn visit_expr(&mut self, expr: &HirExpr) {
        self.visit_type(expr.ty);
        match &expr.kind {
            HirExprKind::SizeOf(t) | HirExprKind::AlignOf(t) => self.visit_type(*t),
            HirExprKind::Global(gid) => self.visit_global(*gid),
            HirExprKind::FnRef(fid) => self.function(*fid),
            HirExprKind::Value(object) => self.visit_data(&object.data),
            HirExprKind::CallDirect { callee, .. } => self.function(*callee),
            HirExprKind::UnsizeToDyn { vtable, .. } => self.visit_vtable(*vtable),
            HirExprKind::DynMethodCall(dmc) => {
                self.visit_type(dmc.self_param_ty);
                dmc.param_tys.iter().for_each(|&t| self.visit_type(t));
                self.visit_type(dmc.ret_ty);
            }
            HirExprKind::Await(aw) => {
                self.visit_type(aw.fut_ty);
                self.visit_type(aw.poll_ret_ty);
                self.function(aw.poll_fn);
            }
            HirExprKind::NakedAsm(na) => {
                na.sym_fns.iter().for_each(|&f| self.function(f));
                na.sym_globals.iter().for_each(|&g| self.visit_global(g));
            }
            HirExprKind::InlineAsm(asm) => {
                for op in &asm.operands {
                    if let HirAsmOperand::Out { ty, .. } | HirAsmOperand::InOut { ty, .. } = op {
                        self.visit_type(*ty);
                    }
                }
                asm.sym_fns.iter().for_each(|&f| self.function(f));
                asm.sym_globals.iter().for_each(|&g| self.visit_global(g));
            }
            _ => {}
        }
        expr.each_part(&mut |part| self.visit_part(part));
    }

    fn visit_fn(&mut self, f: &HirFn) {
        self.types(f.params.iter().map(|p| p.1).chain([f.ret]));
        self.types(f.locals.iter().map(|l| l.ty));
        if let Some(meta) = &f.async_meta {
            self.function(meta.drop_fn);
            self.types([meta.state_ty, meta.poll_enum_ty, meta.output_ty]);
            for point in &meta.await_points {
                self.visit_type(point.fut_ty);
                point.drop_fn.into_iter().for_each(|f| self.function(f));
            }
        }
        f.each_part(&mut |part| self.visit_part(part));
    }
}

impl Sema {
    /// The functions to which `f` refers, also by way of data, and which `known` does not have.
    /// They come after what is known then.
    pub(super) fn reached_by(&self, f: &HirFn, known: Reached) -> (Reached, Vec<FnId>) {
        let mut walk = Walk {
            sema: self,
            found: known,
            queue: Vec::new(),
            lists_held: false,
        };
        walk.visit_fn(f);
        (walk.found, walk.queue)
    }

    /// What the program refers to, starting at `roots` and the functions `more`.
    pub(super) fn reached(&mut self, roots: Roots, more: &[FnId]) -> Reached {
        let sema = &*self;
        let mut walk = Walk {
            sema,
            found: Reached::default(),
            queue: Vec::new(),
            lists_held: roots == Roots::Finished,
        };
        let origin = |span: Span| sema.sources.origin(span);
        let is_for_others = sema.is_for_others();
        // Not an instance, and written in the source text.
        let is_item = |id| {
            let source = sema.defs.instances.sources.get(&id);
            matches!(source, Some(FnSource::Item(_, args)) if args.is_empty())
        };
        let mut lowered = HashMap::default();
        for f in sema.completed_hir_fns.iter() {
            lowered.insert(f.id, f);
            let is_exported = || f.head.link_name.is_exported();
            let is_of_library = || origin(f.span) == Origin::Library;
            let is_root = match roots {
                Roots::Lowered => true,
                Roots::Program => is_exported() || is_of_library(),
                Roots::Finished => {
                    is_exported() || (is_for_others || is_of_library()) && is_item(f.id)
                }
                Roots::Nothing => false,
            };
            if is_root {
                walk.function(f.id);
            }
        }
        more.iter().for_each(|&f| walk.function(f));
        if roots != Roots::Nothing {
            let fns = sema.entry_fn.into_iter().chain(sema.panic_handler);
            let asm = sema.file_asm.iter();
            let fns = fns.chain(asm.clone().flat_map(|a| a.sym_fns.iter().copied()));
            fns.for_each(|f| walk.function(f));
            let args = sema.args.iter().filter(|_| sema.entry_fn.is_some());
            args.flatten().for_each(|&g| walk.visit_global(g));
            let globals = asm.flat_map(|a| a.sym_globals.iter().copied());
            globals.for_each(|g| walk.visit_global(g));
            let has_own = roots == Roots::Lowered || roots == Roots::Finished && is_for_others;
            for global in &sema.globals {
                if global.is_root() || has_own && origin(global.span) == Origin::Own {
                    walk.visit_global(global.id);
                }
            }
        }
        while let Some(id) = walk.queue.pop() {
            if let Some(f) = lowered.get(&id) {
                walk.visit_fn(f);
            } else if sema.requests.is_unused(id) {
                walk.found.waiting.push(id);
            }
        }
        // In the order of their numbers, which does not depend on the walk.
        walk.found.waiting.sort();
        walk.found
    }
}
