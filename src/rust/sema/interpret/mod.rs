//! Evaluation of constants: an interpreter of HIR.
//!
//! A value is what it is in memory, so an operator reads its operands from their bytes. An
//! address keeps what it belongs to. Destructors do not run.

mod memory;
mod scalar;
mod validity;

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::hash::HashMap;

use super::typeck::defs::Res;
use super::typeck::instance::FnSource;
use super::value::ConstVal;
use super::{CrateInfo, FnId, GlobalId, Sema};
use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::lints::Lint;
use crate::rust::span::{Origin, Span};
use crate::rust::types::*;
pub(crate) use memory::Objects;
use memory::{Address, AllocationId, Base, Image, Memory, NotFinal, ObjectId, Unreadable};
use scalar::Scalar;

/// The number of expressions that one constant evaluates.
const MAX_STEPS: u64 = 400_000_000;

/// The number of calls and rounds of loops in one constant, unless a crate allows more.
const MAX_ROUNDS: u64 = 2_000_000;

/// The bytes that one constant has in memory at a time.
const MAX_MEMORY: usize = 1 << 30;

/// Why the evaluation of an expression ends without its value.
enum Stop {
    /// Jumps with the values, and with the parts of the ways out that they run first.
    Break(LabelId, Image, Option<ExitId>),
    Continue(LabelId, Option<ExitId>),
    Return(Image, Option<ExitId>),
    Error(Box<Failure>),
}

struct Failure {
    /// The error is at the place in the constant itself.
    error: RustError,
    /// The function of the program that failed, and the place in it.
    inside: Option<(String, Span)>,
}

impl From<RustError> for Stop {
    fn from(error: RustError) -> Self {
        let inside = None;
        Self::Error(Box::new(Failure { error, inside }))
    }
}

type Eval<T> = Result<T, Stop>;

/// What a pointer has besides the address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Meta {
    None,
    /// The number of elements.
    Length(u64),
    Vtable(Address),
}

/// Memory with a value of a type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Place {
    address: Address,
    /// What pointers to the type have.
    meta: Meta,
}

impl Place {
    fn thin(address: Address) -> Self {
        let meta = Meta::None;
        Self { address, meta }
    }

    /// The pointer to the place.
    fn pointer(self, word: Word) -> Image {
        let address = Image::address(self.address, word);
        let meta = match self.meta {
            Meta::None => return address,
            Meta::Length(len) => Image::number(len.into(), word.size()),
            Meta::Vtable(vtable) => Image::address(vtable, word),
        };
        let mut wide = address.resized(2 * word.size());
        wide.put(word.size(), &meta);
        wide
    }
}

struct Frame {
    /// The function, none for the constant itself.
    id: Option<FnId>,
    is_library: bool,
    /// Whether its operators report overflows.
    is_checked: bool,
    types: Vec<TypeId>,
    /// The memory of the variables that have been used.
    locals: Vec<Option<AllocationId>>,
    /// The values without a name that end with their statement.
    temporaries: Vec<AllocationId>,
    /// Those that end with the block of a `let`, or not before the constant.
    extended: Vec<AllocationId>,
}

/// Where the bytes at an address are.
#[derive(Clone, Copy)]
enum Found {
    Memory(AllocationId),
    Object(ObjectId),
}

pub(crate) struct Machine<'s> {
    sema: &'s mut Sema,
    memory: Memory,
    frames: Vec<Frame>,
    steps: u64,
    /// The calls and the rounds of loops that are left.
    rounds: u64,
    /// The memory of literals, by the address of their expression, which lives as long as its
    /// function.
    literals: HashMap<*const HirExpr, AllocationId>,
    callees: HashMap<FnId, Callee>,
}

/// What a call of a function does.
#[derive(Clone)]
enum Callee {
    Body(Rc<HirFn>),
    /// Reports a panic with the message that it gets: format arguments, or a text.
    Panic {
        is_text: bool,
    },
    /// Its argument has to be true.
    Assume,
}

/// What only some values of a type can have.
#[derive(Clone, Copy)]
enum Quality {
    /// A part can change behind a shared reference.
    Changes,
    /// Dropping the value has an effect.
    Drops,
}

impl Sema {
    /// The value of a lowered expression with these variables. Errors about the whole value are
    /// at `whole`.
    pub(crate) fn interpret(
        &mut self,
        locals: &[HirLocal],
        e: &HirExpr,
        whole: Span,
    ) -> Res<ConstVal> {
        let data = self.interpret_with(locals, e, |machine, value| {
            machine.end();
            machine.check_valid(value, e.ty, whole)?;
            machine.export(value, whole)
        })?;
        Ok(ConstVal::of(&self.types, e.ty, data))
    }

    /// The value of `e` if one static can stand for all its evaluations: nothing changes it
    /// behind a shared reference, and dropping it does nothing.
    pub(super) fn interpret_shareable(&mut self, e: &HirExpr) -> Res<Option<Arc<HirObject>>> {
        let data = self.interpret_with(&[], e, |machine, value| {
            let place = Place::thin(machine.temporary(value.clone(), e.ty, false));
            for quality in [Quality::Changes, Quality::Drops] {
                if machine.has(quality, e.ty, place, e.span)? {
                    return Ok(None);
                }
            }
            machine.check_valid(value, e.ty, e.span)?;
            machine.export(value, e.span).map(Some)
        })?;
        Ok(data.map(|data| HirObject::fixed(&self.types, e.ty, data)))
    }

    fn interpret_with<T>(
        &mut self,
        locals: &[HirLocal],
        e: &HirExpr,
        finish: impl FnOnce(&mut Machine<'_>, &Image) -> Eval<T>,
    ) -> Res<T> {
        let span = e.span;
        let allows_all = |k: &Rc<CrateInfo>| k.allowed_lints.has(Lint::LongRunningConstEval);
        let rounds = match self.crates.values().any(allows_all) {
            true => u64::MAX,
            false => MAX_ROUNDS,
        };
        let mut machine = Machine {
            sema: self,
            memory: Memory::default(),
            frames: Vec::new(),
            steps: 0,
            rounds,
            literals: HashMap::default(),
            callees: HashMap::default(),
        };
        let types = locals.iter().map(|l| l.ty).collect();
        let is_library = machine.sema.sources.origin(span) == Origin::Library;
        let entered = machine.enter(None, is_library, types, span);
        let value = match entered.and_then(|()| machine.expr(e)) {
            Err(Stop::Return(value, None)) => Ok(value),
            value => value,
        };
        match value.and_then(|value| finish(&mut machine, &value)) {
            Ok(result) => Ok(result),
            Err(Stop::Error(failure)) => {
                let mut error = failure.error.or_at(span);
                if let Some((name, at)) = failure.inside {
                    let place = self.sources.place(at).unwrap_or_default();
                    error.message += &format!(" (inside `{name}`, at {place})");
                }
                Err(error)
            }
            Err(Stop::Break(..) | Stop::Continue(..) | Stop::Return(..)) => {
                let message = "a constant leaves a loop that it is not in";
                Err(RustError::new(Phase::Sema, span, message))
            }
        }
    }
}

impl Machine<'_> {
    fn fail<T>(&self, span: Span, message: impl Into<String>) -> Eval<T> {
        Err(RustError::new(Phase::Sema, span, message).into())
    }

    fn unsupported<T>(&self, what: &str, span: Span) -> Eval<T> {
        self.fail(span, format!("a constant cannot use {what}"))
    }

    fn step(&mut self, span: Span) -> Eval<()> {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return self.fail(span, "constant evaluation is taking a long time");
        }
        if self.memory.size() > MAX_MEMORY {
            return self.fail(span, "constant evaluation needs too much memory");
        }
        Ok(())
    }

    /// A call or another round of a loop.
    fn round(&mut self, span: Span) -> Eval<()> {
        let Some(left) = self.rounds.checked_sub(1) else {
            return self.fail(span, "constant evaluation is taking a long time");
        };
        self.rounds = left;
        self.step(span)
    }

    fn enter(
        &mut self,
        id: Option<FnId>,
        is_library: bool,
        types: Vec<TypeId>,
        call: Span,
    ) -> Eval<()> {
        self.round(call)?;
        // The code of a function does what it does at run time.
        let is_checked = id.is_none_or(|id| {
            let inherits = self.sema.inherit_overflow_fns.contains(&id);
            self.sema.config.overflow_checks && (!is_library || inherits)
        });
        if !self.sema.limit().allows(self.frames.len() + 1) {
            return self.fail(
                call,
                "reached the configured maximum number of stack frames",
            );
        }
        self.frames.push(Frame {
            id,
            is_library,
            is_checked,
            locals: alloc::vec![None; types.len()],
            types,
            temporaries: Vec::new(),
            extended: Vec::new(),
        });
        Ok(())
    }

    /// Ends the current function, and the memory of its variables with it.
    fn leave(&mut self) {
        if let Some(frame) = self.frames.pop() {
            let locals = frame.locals.into_iter().flatten();
            self.release(locals.chain(frame.temporaries).chain(frame.extended));
        }
    }

    /// Ends the variables of the constant itself. The memory that is left can be a part of it.
    fn end(&mut self) {
        let frame = self.frame();
        let locals = core::mem::take(&mut frame.locals).into_iter().flatten();
        let temporaries = core::mem::take(&mut frame.temporaries);
        self.release(locals.chain(temporaries));
    }

    fn release(&mut self, ended: impl IntoIterator<Item = AllocationId>) {
        for id in ended {
            self.memory.release(id);
        }
    }

    /// Runs `f`, with which the temporaries end that it makes.
    fn scoped<T>(&mut self, f: impl FnOnce(&mut Self) -> Eval<T>) -> Eval<T> {
        let before = self.frame().temporaries.len();
        let result = f(self);
        let ended = self.frame().temporaries.split_off(before);
        self.release(ended);
        result
    }

    fn frame(&mut self) -> &mut Frame {
        self.frames.last_mut().expect("a constant has a frame")
    }

    fn size(&self, ty: TypeId) -> usize {
        self.sema.types.size_of(ty) as usize
    }

    fn word(&self) -> Word {
        self.sema.types.word()
    }

    /// Makes sure that the layout of a type is known, on which the constant may depend.
    fn demand(&mut self, ty: TypeId, span: Span) -> Eval<()> {
        self.sema.demand_layout(ty, span)?;
        if self.size(ty) > MAX_MEMORY {
            return self.fail(span, "constant evaluation needs too much memory");
        }
        Ok(())
    }

    fn is_wide(&self, pointer: TypeId) -> bool {
        self.sema.types.is_fat_ptr(pointer)
    }

    // Memory

    fn local(&mut self, id: LocalId) -> AllocationId {
        let index = id.0 as usize;
        if let Some(memory) = self.frame().locals[index] {
            return memory;
        }
        let ty = self.frame().types[index];
        let (size, align) = (self.size(ty), self.sema.types.align_of(ty));
        let memory = self.memory.add(Image::unset(size), align, true);
        self.frame().locals[index] = Some(memory);
        memory
    }

    fn set_local(&mut self, id: LocalId, value: Image) {
        let memory = self.local(id);
        self.memory[memory].image = value;
    }

    /// Memory for a value that has none. That of the constant itself becomes a part of it.
    fn new_memory(&mut self, value: Image, ty: TypeId, is_mutable: bool) -> AllocationId {
        let is_mutable = is_mutable || self.sema.types.has_interior_mutability(ty);
        self.memory
            .add(value, self.sema.types.align_of(ty), is_mutable)
    }

    fn temporary(&mut self, value: Image, ty: TypeId, is_mutable: bool) -> Address {
        let memory = self.new_memory(value, ty, is_mutable);
        self.frame().temporaries.push(memory);
        Address::of(Base::Memory(memory))
    }

    /// New memory of the heap, which exists until it is freed.
    fn allocate(&mut self, len: usize, span: Span) -> Eval<Address> {
        if len > MAX_MEMORY {
            return self.fail(span, "constant evaluation needs too much memory");
        }
        let memory = self.memory.add(Image::unset(len), 16, true);
        Ok(Address::of(Base::Memory(memory)))
    }

    fn literal(&mut self, e: &HirExpr, bytes: &[u8]) -> Address {
        let key: *const HirExpr = e;
        let memory = match self.literals.get(&key) {
            Some(memory) => *memory,
            None => {
                let memory = self.memory.add(Image::bytes(bytes.to_vec()), 1, false);
                self.literals.insert(key, memory);
                memory
            }
        };
        Address::of(Base::Memory(memory))
    }

    /// What is in the memory, unless that has ended.
    fn image(&self, found: Found) -> Option<&Image> {
        match found {
            Found::Memory(id) => self.memory.get(id).map(|a| &a.image),
            Found::Object(id) => Some(self.sema.constants.objects.image(id)),
        }
    }

    /// The memory that has the bytes from `at` to `at + len`, and where in it they are.
    fn find(&mut self, at: Address, len: usize, span: Span) -> Eval<(Found, usize)> {
        let found = match at.base {
            Some(Base::Memory(id)) => Found::Memory(id),
            Some(Base::Object(id)) => Found::Object(id),
            Some(Base::Global(id)) => Found::Object(self.global(id, span)?),
            Some(Base::Fn(_) | Base::ExternFn(_)) => {
                return self.fail(span, "a constant reads the code of a function");
            }
            Some(Base::Vtable(_)) => return self.fail(span, "a constant changes a vtable"),
            None => {
                let found = match at.offset {
                    0 => "null pointer".into(),
                    n => format!("the number {n:#x} as a pointer"),
                };
                return self.fail(span, format!("{}, but got {found}", access(len)));
            }
        };
        let Some(image) = self.image(found) else {
            let found = "a pointer to memory that has been freed";
            return self.fail(span, format!("{}, but got {found}", access(len)));
        };
        let size = image.len();
        let start = usize::try_from(at.offset).unwrap_or(usize::MAX);
        match start.checked_add(len) {
            Some(end) if end <= size => Ok((found, start)),
            _ => {
                let (offset, size) = (self.distance(at), bytes(size));
                let found = format!("an address at the offset {offset} of an allocation of {size}");
                self.fail(span, format!("{}, but got {found}", access(len)))
            }
        }
    }

    fn load(&mut self, at: Address, len: usize, span: Span) -> Eval<Image> {
        // A static has no value yet that is being evaluated, also if it has no size.
        if len == 0 && !matches!(at.base, Some(Base::Global(_))) {
            return Ok(Image::default());
        }
        if let Some(Base::Vtable(id)) = at.base {
            return self.vtable_word(id, at.offset, len, span);
        }
        // Reference, `const-eval.const-expr.path-static`.
        if let Some(Base::Global(id)) = at.base
            && len > 0
            && !self.sema.constants.is_of_static()
            && self.can_change(id)
        {
            return self.fail(span, "constant accesses mutable global memory");
        }
        let (found, start) = self.find(at, len, span)?;
        let image = self.image(found).map(|image| image.part(start, len));
        Ok(image.unwrap_or_default())
    }

    fn store(&mut self, at: Address, value: &Image, span: Span) -> Eval<()> {
        if value.len() == 0 {
            return Ok(());
        }
        if let Some(Base::Global(_)) = at.base {
            let message = "modifying a static's initial value from another static's initializer";
            return self.fail(span, message);
        }
        match self.find(at, value.len(), span)? {
            (Found::Memory(id), start) => self.memory[id].image.put(start, value),
            (Found::Object(_), _) => {
                return self.fail(span, "writing to memory which is read-only");
            }
        }
        Ok(())
    }

    /// Whether the static `id` can change while the program runs.
    fn can_change(&self, id: GlobalId) -> bool {
        let global = &self.sema.globals[id.0 as usize];
        let has_cell = || self.sema.types.has_interior_mutability(global.ty);
        self.sema.is_static(id) && (global.is_mut || has_cell())
    }

    /// The first value of a static.
    fn global(&mut self, id: GlobalId, span: Span) -> Eval<ObjectId> {
        if let Some(object) = self.sema.constants.objects.globals.get(&id) {
            return Ok(*object);
        }
        if self.sema.is_initializing(id) {
            let message = "encountered static that tried to access itself during initialization";
            return self.fail(span, message);
        }
        self.sema.initialize(id)?;
        let global = &self.sema.globals[id.0 as usize];
        let object = match global.init() {
            Some(HirGlobalInit::Zero) => {
                let data = HirData::zero(self.size(global.ty));
                HirObject::fixed(&self.sema.types, global.ty, data)
            }
            Some(HirGlobalInit::Value(object)) => Arc::clone(object),
            Some(HirGlobalInit::Missing) => {
                let message = format!("the value of the static `{}` is not known yet", global.name);
                return self.fail(span, message);
            }
            None => {
                let message = format!("a constant reads the extern static `{}`", global.name);
                return self.fail(span, message);
            }
        };
        let word = self.word();
        let objects = &mut self.sema.constants.objects;
        let object = objects.add(&object, word);
        objects.globals.insert(id, object);
        Ok(object)
    }

    /// A word of a vtable: the destructor, the size, the alignment, and the methods.
    fn vtable_word(&mut self, id: VtableId, offset: u64, len: usize, span: Span) -> Eval<Image> {
        let vtable = &self.sema.vtables[id.0 as usize];
        let word = self.word();
        let number = |n: u64| Image::number(n.into(), word.size());
        let function = |f: Option<FnId>| match f {
            Some(f) => Image::address(Address::of(Base::Fn(f)), word),
            None => number(0),
        };
        if len != word.size() || !offset.is_multiple_of(word.bytes()) {
            return self.fail(span, "a constant reads a part of an address");
        }
        Ok(match offset / word.bytes() {
            0 => function(vtable.drop_fn),
            1 => number(self.sema.types.size_of(vtable.ty)),
            2 => number(self.sema.types.align_of(vtable.ty)),
            index => {
                let methods = vtable.methods.len();
                let index = index as usize - 3;
                if let Some(method) = vtable.methods.get(index) {
                    function(*method)
                } else if let Some(Some(other)) = vtable.super_vtables.get(index - methods) {
                    Image::address(Address::of(Base::Vtable(*other)), word)
                } else {
                    return self.fail(span, "a constant reads behind the end of a vtable");
                }
            }
        })
    }

    // Statements

    fn block(&mut self, b: &HirBlock) -> Eval<Image> {
        let before = self.frame().extended.len();
        let mut stmts = b.stmts.iter();
        let done = stmts.try_for_each(|stmt| self.scoped(|machine| machine.statement(stmt)));
        let extended = self.frame().extended.split_off(before);
        let value = match (done, &b.tail) {
            (Err(stop), _) => Err(stop),
            (Ok(()), Some(tail)) => self.expr(tail),
            (Ok(()), None) => Ok(Image::unset(self.size(b.ty))),
        };
        self.release(extended);
        value
    }

    /// Runs the ways out from the part `at` on. The variables that they drop live as long as the
    /// function runs.
    fn exit(&mut self, exits: &HirExits, mut at: Option<ExitId>) -> Eval<()> {
        while let Some(exit) = at.map(|id| &exits.list[id.0 as usize]) {
            self.block(&exit.block)?;
            at = exit.next;
        }
        Ok(())
    }

    fn statement(&mut self, stmt: &HirStmt) -> Eval<()> {
        match stmt {
            HirStmt::Let { pat, init, span } => match init {
                Some(init) => self.bind_new(pat, init, *span),
                None => Ok(()),
            },
            HirStmt::Expr { expr, .. } => self.expr(expr).map(|_| ()),
            // A panic is an error of the constant.
            HirStmt::Cleanup(_) => Ok(()),
            HirStmt::LetElse(l) => {
                let place = self.scrutinee(&l.init, &[&l.pat])?;
                if self.matches(&l.pat, place)? {
                    return Ok(());
                }
                self.block(&l.otherwise)?;
                self.fail(l.span, "the block after `else` does not leave")
            }
        }
    }

    fn bind_new(&mut self, pat: &HirPat, init: &HirExpr, span: Span) -> Eval<()> {
        if let HirPatKind::Binding {
            local,
            by: BindBy::Value,
            subpat: None,
        } = &pat.kind
        {
            let value = self.expr(init)?;
            self.set_local(*local, value);
            return Ok(());
        }
        let place = self.scrutinee(init, &[pat])?;
        match self.matches(pat, place)? {
            true => Ok(()),
            false => self.fail(span, "a value does not match its pattern"),
        }
    }

    // Places

    /// The place that the patterns `pats` take apart. They can change a value that they refer to.
    fn scrutinee(&mut self, e: &HirExpr, pats: &[&HirPat]) -> Eval<Place> {
        let value = match &e.kind {
            HirExprKind::Extended(inner) => inner,
            _ => e,
        };
        self.place_of(
            e,
            is_value(value) && pats.iter().any(|p| refers_to_parts(p)),
        )
    }

    /// The place of an expression, or memory with its value. `is_mutable` if the place can be
    /// changed.
    fn place_of(&mut self, e: &HirExpr, is_mutable: bool) -> Eval<Place> {
        let (is_extended, e) = match &e.kind {
            HirExprKind::Extended(inner) => (true, &**inner),
            _ if e.is_place() => return self.place(e, is_mutable),
            _ => (false, e),
        };
        // All evaluations of a constant can have one place.
        if let HirExprKind::Value(object) = &e.kind
            && !is_mutable
            && !self.sema.types.has_interior_mutability(e.ty)
        {
            let word = self.word();
            let object = self.sema.constants.objects.add(object, word);
            return Ok(Place::thin(Address::of(Base::Object(object))));
        }
        let value = self.expr(e)?;
        if !is_extended {
            return Ok(Place::thin(self.temporary(value, e.ty, is_mutable)));
        }
        let memory = self.new_memory(value, e.ty, is_mutable);
        self.frame().extended.push(memory);
        Ok(Place::thin(Address::of(Base::Memory(memory))))
    }

    fn place(&mut self, e: &HirExpr, is_mutable: bool) -> Eval<Place> {
        Ok(match &e.kind {
            HirExprKind::Local(id) => {
                let memory = self.local(*id);
                Place::thin(Address::of(Base::Memory(memory)))
            }
            HirExprKind::Global(id) => Place::thin(Address::of(match self.sema.is_static(*id) {
                true => Base::Global(*id),
                // The compiler made it for a value, of which it becomes a part.
                false => Base::Object(self.global(*id, e.span)?),
            })),
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            }
            | HirExprKind::PtrRead { src: expr, .. } => {
                let pointer = self.expr(expr)?;
                self.behind(&pointer, e.ty, e.span)?
            }
            HirExprKind::Field { base, field_idx } => {
                let place = self.place_of(base, is_mutable)?;
                let mut offset = self.sema.types.field_offset(base.ty, *field_idx);
                if self.sema.types.unsized_tail_is_dyn(e.ty) {
                    // The field of an object has the alignment of its type.
                    let align = self.vtable_number(place, 2, e.span)?;
                    offset = offset.next_multiple_of(align.max(1));
                }
                self.part(place, offset, e.ty)
            }
            HirExprKind::UnionField { base, .. } => self.place_of(base, is_mutable)?,
            HirExprKind::Index { base, index } => {
                let (elements, len, elem) = self.elements(base, is_mutable)?;
                let index_value = self.expr(index)?;
                let index = self.number(&index_value, index.span)? as u64;
                if index >= len {
                    let message = format!(
                        "index out of bounds: the length is {len} but the index is {index}"
                    );
                    return self.fail(e.span, message);
                }
                match index.checked_mul(self.size(elem) as u64) {
                    Some(offset) => Place::thin(elements.plus(offset)),
                    None => {
                        let message = "overflowing pointer arithmetic: the total offset in bytes \
                                       does not fit in an `isize`";
                        return self.fail(e.span, message);
                    }
                }
            }
            _ => self.place_of(e, is_mutable)?,
        })
    }

    /// The part of the type `ty` that begins `offset` bytes after the start of `place`.
    fn part(&self, place: Place, offset: u64, ty: TypeId) -> Place {
        let meta = match self.sema.types.is_unsized(ty) {
            true => place.meta,
            false => Meta::None,
        };
        let address = place.address.plus(offset);
        Place { address, meta }
    }

    /// The place of the type `ty` that a pointer points to.
    fn behind(&self, pointer: &Image, ty: TypeId, span: Span) -> Eval<Place> {
        let address = self.address(pointer, 0, span)?;
        let word = self.word().size();
        let meta = match self.sema.types.metadata(ty) {
            Metadata::None => Meta::None,
            Metadata::Length => {
                let len = self.number(&pointer.part(word, word), span)?;
                Meta::Length(len as u64)
            }
            Metadata::Vtable => Meta::Vtable(self.address(pointer, word, span)?),
        };
        Ok(Place { address, meta })
    }

    /// The word number `index` of the vtable of an object.
    fn vtable_number(&mut self, object: Place, index: u64, span: Span) -> Eval<u64> {
        let Meta::Vtable(vtable) = object.meta else {
            return self.fail(span, "the value has no vtable");
        };
        let word = self.word();
        let word = self.load(vtable.plus(index * word.bytes()), word.size(), span)?;
        Ok(self.number(&word, span)? as u64)
    }

    /// The address of the elements of an array or a slice, their number, and their type.
    fn elements(&mut self, base: &HirExpr, is_mutable: bool) -> Eval<(Address, u64, TypeId)> {
        let place = self.place_of(base, is_mutable)?;
        self.elements_at(place, base.ty, base.span)
    }

    fn elements_at(&self, place: Place, ty: TypeId, span: Span) -> Eval<(Address, u64, TypeId)> {
        match (self.sema.types.get(ty), place.meta) {
            (&TypeKind::Array { elem, len }, _) => Ok((place.address, len, elem)),
            (&TypeKind::Slice(elem), Meta::Length(len)) => Ok((place.address, len, elem)),
            _ => self.fail(span, "the value has no elements"),
        }
    }

    // Expressions

    fn number(&self, value: &Image, span: Span) -> Eval<u128> {
        let number = value.as_number(self.word());
        number.or_else(|why| self.fail(span, why.message()))
    }

    /// The address at the place `at` of a value.
    fn address(&self, value: &Image, at: usize, span: Span) -> Eval<Address> {
        let address = value.address_at(at, self.word());
        address.or_else(|why| self.fail(span, why.message()))
    }

    /// Whether a value is the number that has the low bits of `number`.
    fn is_number(&self, value: &Image, number: u128, span: Span) -> Eval<bool> {
        self.number(value, span)?;
        Ok(*value == Image::number(number, value.len()))
    }

    /// The number that `value` is as an integer of the type `kind`.
    fn integer(&self, value: &Image, kind: IntKind, span: Span) -> Eval<i128> {
        let number = self.number(value, span)? as i128;
        Ok(kind.fixed(self.word()).wrap(number))
    }

    fn float(&self, value: &Image, span: Span) -> Eval<f64> {
        let bits = self.number(value, span)?;
        Ok(match value.len() {
            4 => f64::from(f32::from_bits(bits as u32)),
            _ => f64::from_bits(bits as u64),
        })
    }

    fn of_float(value: f64, len: usize) -> Image {
        match len {
            4 => Image::number((value as f32).to_bits().into(), 4),
            _ => Image::number(value.to_bits().into(), len),
        }
    }

    /// The number that a value of the type `ty` is. Not each one is a `bool` or a `char`.
    fn scalar(&self, value: &Image, ty: TypeId, kind: IntKind, span: Span) -> Eval<i128> {
        let number = self.integer(value, kind, span)?;
        match self.sema.types.get(ty) {
            TypeKind::Bool => self.truth_of(value, span).map(i128::from),
            TypeKind::Char if char::from_u32(number as u32).is_none() => {
                let message =
                    format!("interpreting an invalid 32-bit value as a char: {number:#010x}");
                self.fail(span, message)
            }
            _ => Ok(number),
        }
    }

    fn truth(&mut self, e: &HirExpr) -> Eval<bool> {
        let value = self.expr(e)?;
        self.truth_of(&value, e.span)
    }

    fn truth_of(&self, value: &Image, span: Span) -> Eval<bool> {
        match self.number(value, span)? {
            0 => Ok(false),
            1 => Ok(true),
            n => {
                let message = format!("interpreting an invalid 8-bit value as a bool: {n:#04x}");
                self.fail(span, message)
            }
        }
    }

    fn expr(&mut self, e: &HirExpr) -> Eval<Image> {
        self.step(e.span)?;
        self.demand(e.ty, e.span)?;
        let size = self.size(e.ty);
        let address = |address, machine: &Self| Image::address(address, machine.word());
        let word = self.word().size();
        Ok(match &e.kind {
            HirExprKind::Unit => Image::unset(size),
            HirExprKind::IntLit(v) => Image::number(*v as u128, size),
            HirExprKind::FloatLit(v) => Self::of_float(*v, size),
            HirExprKind::BoolLit(v) => Image::number(u128::from(*v), size),
            HirExprKind::CharLit(v) => Image::number(u128::from(*v), size),
            HirExprKind::SizeOf(ty) => {
                self.demand(*ty, e.span)?;
                Image::number(self.size(*ty) as u128, size)
            }
            HirExprKind::AlignOf(ty) => {
                self.demand(*ty, e.span)?;
                let align = self.sema.types.align_of(*ty).max(1);
                Image::number(align.into(), size)
            }
            HirExprKind::StrLit(text) => self.text(e, text.as_bytes()),
            HirExprKind::ByteStrLit(bytes) => self.text(e, bytes),
            HirExprKind::Local(id) => {
                let memory = self.local(*id);
                self.memory[memory].image.clone()
            }
            HirExprKind::Value(object) => {
                let word = self.word();
                self.sema.constants.objects.import(&object.data, word)
            }
            HirExprKind::Field { base, field_idx } if !base.is_place() && !is_value(base) => {
                let offset = self.sema.types.field_offset(base.ty, *field_idx);
                self.expr(base)?.part(offset as usize, size)
            }
            HirExprKind::Global(_)
            | HirExprKind::Field { .. }
            | HirExprKind::UnionField { .. }
            | HirExprKind::Index { .. }
            | HirExprKind::Unary {
                op: UnaryOp::Deref, ..
            }
            | HirExprKind::PtrRead {
                how: ReadBy::Unaligned,
                ..
            } => {
                let place = self.place(e, false)?;
                let value = self.load(place.address, size, e.span)?;
                if self.sema.types.is_uninhabited(e.ty) {
                    self.check_valid(&value, e.ty, e.span)?;
                }
                value
            }
            HirExprKind::FnRef(id) if size == word => address(Address::of(Base::Fn(*id)), self),
            HirExprKind::ExternFnRef(id) if size == word => {
                address(Address::of(Base::ExternFn(*id)), self)
            }
            HirExprKind::FnRef(_) | HirExprKind::ExternFnRef(_) => Image::unset(size),
            HirExprKind::CallerLocation => self.caller_location(e.span)?,
            HirExprKind::Block(block) => self.block(block)?,
            HirExprKind::Labeled(l) => match self.block(&l.block) {
                Err(Stop::Break(label, value, exit)) if label == l.label => {
                    self.exit(&l.breaks, exit)?;
                    value
                }
                result => result?,
            },
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => match (self.truth(cond)?, else_expr) {
                (true, _) => self.block(then_blk)?,
                (false, Some(other)) => self.expr(other)?,
                (false, None) => Image::unset(size),
            },
            HirExprKind::Match(m) => self.match_expr(m, e.span)?,
            HirExprKind::Let(l) => {
                let place = self.scrutinee(&l.scrutinee, &[&l.pat])?;
                let matches = self.matches(&l.pat, place)?;
                if matches {
                    self.block(&l.then)?;
                }
                Image::number(u128::from(matches), size)
            }
            HirExprKind::Scope(e) => self.scoped(|machine| machine.expr(e))?,
            HirExprKind::Extended(e) | HirExprKind::Move(e) => self.expr(e)?,
            HirExprKind::Then(t) => {
                let value = self.expr(&t.value)?;
                self.block(&t.last)?;
                value
            }
            HirExprKind::Loop(l) => loop {
                self.round(e.span)?;
                match self.block(&l.body) {
                    Ok(_) => {}
                    Err(Stop::Continue(label, exit)) if label == l.label => {
                        self.exit(&l.continues, exit)?;
                    }
                    Err(Stop::Break(label, value, exit)) if label == l.label => {
                        self.exit(&l.breaks, exit)?;
                        break value;
                    }
                    Err(stop) => return Err(stop),
                }
            },
            HirExprKind::Break { label, value, exit } => {
                let value = match value {
                    Some(value) => self.expr(value)?,
                    None => Image::default(),
                };
                return Err(Stop::Break(*label, value, *exit));
            }
            HirExprKind::Continue { label, exit } => return Err(Stop::Continue(*label, *exit)),
            HirExprKind::Return { value, exit } => {
                let value = match value {
                    Some(value) => self.expr(value)?,
                    None => Image::default(),
                };
                return Err(Stop::Return(value, *exit));
            }
            HirExprKind::Unary { op, expr } => self.unary(*op, expr, e)?,
            HirExprKind::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs, e)?,
            HirExprKind::Assign { lhs, rhs } => {
                let value = self.expr(rhs)?;
                let place = self.place(lhs, true)?;
                self.store(place.address, &value, e.span)?;
                Image::unset(size)
            }
            HirExprKind::CompoundAssign { op, lhs, rhs } => {
                let right = self.expr(rhs)?;
                let place = self.place(lhs, true)?;
                let left = self.load(place.address, self.size(lhs.ty), e.span)?;
                let types = (lhs.ty, rhs.ty, lhs.ty);
                let value = self.operate(*op, &left, &right, types, e.span)?;
                self.store(place.address, &value, e.span)?;
                Image::unset(size)
            }
            HirExprKind::Cast { expr } => {
                let value = self.expr(expr)?;
                self.cast(value, expr.ty, e.ty, e.span)?
            }
            HirExprKind::CallDirect { callee, args } => {
                let args = self.values(args)?;
                self.call(*callee, args, e.span)?
            }
            HirExprKind::CallExtern { callee, args } => {
                let args = self.values(args)?;
                self.call_extern(*callee, &args, size, e.span)?
            }
            HirExprKind::CallIndirect(call) => {
                let callee = self.expr(&call.callee)?;
                let args = self.values(&call.args)?;
                let callee = self.address(&callee, 0, e.span)?;
                self.call_address(callee, args, size, e.span)?
            }
            HirExprKind::DynMethodCall(call) => {
                let receiver = self.expr(&call.receiver)?;
                let object = self.address(&receiver, 0, e.span)?;
                let vtable = self.address(&receiver, word, e.span)?;
                if !matches!(vtable.base, Some(Base::Vtable(_))) {
                    return self.fail(e.span, "the vtable pointer does not point to a vtable");
                }
                let mut args = alloc::vec![address(object, self)];
                args.extend(self.values(&call.args)?);
                let method = 3 + call.slot as u64;
                let callee = self.load(vtable.plus(method * word as u64), word, e.span)?;
                let callee = self.address(&callee, 0, e.span)?;
                self.call_address(callee, args, size, e.span)?
            }
            HirExprKind::UnsizeToDyn { expr, vtable } => {
                let mut value = self.expr(expr)?.resized(2 * word);
                let vtable = Address::of(Base::Vtable(*vtable));
                value.put(word, &address(vtable, self));
                value
            }
            HirExprKind::DynUpcast { expr, vtable_slot } => {
                let mut value = self.expr(expr)?;
                let vtable = self.address(&value, word, e.span)?;
                let at = vtable.plus((*vtable_slot * word) as u64);
                let vtable = self.load(at, word, e.span)?;
                value.put(word, &vtable);
                value
            }
            HirExprKind::Transmute(expr) => self.expr(expr)?.resized(size),
            HirExprKind::StructInit { fields } => {
                let offsets = self.field_offsets(e.ty);
                self.assemble(fields, &offsets, size)?
            }
            HirExprKind::UnionInit(value) => self.expr(value)?.resized(size),
            HirExprKind::EnumInit(init) => {
                let TypeKind::Enum(en) = self.sema.types.get(e.ty).clone() else {
                    return self.fail(e.span, "the value is not an enum");
                };
                let variant = &en.variants[init.variant_idx];
                let offsets: Vec<u64> = variant.fields.iter().map(|f| f.offset).collect();
                let mut value = self.assemble(&init.fields, &offsets, size)?;
                let bits = en.tag_bits(init.variant_idx);
                if let (Some((offset, kind)), Some(bits)) = (en.tag_place(), bits) {
                    let tag = Image::number(bits, kind.bytes() as usize);
                    value.put(offset as usize, &tag);
                }
                value
            }
            HirExprKind::TupleInit(elems) => {
                let offsets = match self.sema.types.get(e.ty) {
                    TypeKind::Tuple(t) => t.offsets.clone(),
                    _ => Vec::new(),
                };
                let mut value = Image::unset(size);
                for (elem, offset) in elems.iter().zip(offsets) {
                    let part = self.expr(elem)?;
                    value.put(offset as usize, &part);
                }
                value
            }
            HirExprKind::ArrayInit(elems) => {
                let mut value = Image::unset(size);
                let mut at = 0;
                for elem in elems {
                    let part = self.expr(elem)?;
                    value.put(at, &part);
                    at += part.len();
                }
                value
            }
            HirExprKind::ArrayRepeat { value, len } => {
                let elem = self.expr(value)?;
                self.repeated(&elem, *len, e.span)?
            }
            HirExprKind::ArrayToSlice { array_ptr, len } => {
                let mut value = self.expr(array_ptr)?.resized(2 * word);
                value.put(word, &Image::number((*len).into(), word));
                value
            }
            HirExprKind::MakeSlice { ptr, len } => {
                let mut value = self.expr(ptr)?.resized(2 * word);
                let len = self.expr(len)?;
                value.put(word, &len);
                value
            }
            HirExprKind::PtrWrite { dst, val, .. } => {
                let at = self.expr(dst)?;
                let at = self.address(&at, 0, e.span)?;
                let value = self.expr(val)?;
                self.store(at, &value, e.span)?;
                Image::unset(size)
            }
            HirExprKind::SliceLen(pointer) => self.expr(pointer)?.part(word, word),
            HirExprKind::SlicePtr(pointer) => self.expr(pointer)?.part(0, word),
            HirExprKind::Discriminant(pointer) => {
                let value = self.expr(pointer)?;
                let ty = self.sema.types.deref_inner(pointer.ty);
                let ty = ty.unwrap_or(pointer.ty);
                let place = self.behind(&value, ty, e.span)?;
                self.discriminant_at(place, ty, size, e.span)?
            }
            HirExprKind::BuiltinInt { op, lhs, rhs } => {
                self.builtin_int(*op, lhs, rhs.as_deref(), e)?
            }
            HirExprKind::BuiltinFloat { op, value } => {
                let image = self.expr(value)?;
                if matches!(op, BuiltinFloatOp::ToBits | BuiltinFloatOp::FromBits) {
                    return Ok(image);
                }
                let kind = if size == 4 {
                    FloatKind::F32
                } else {
                    FloatKind::F64
                };
                let x = self.float(&image, value.span)?;
                Self::of_float(scalar::builtin_float(*op, kind, x), size)
            }
            HirExprKind::DropDyn(ptr) => {
                self.expr(ptr)?;
                Image::unset(size)
            }
            HirExprKind::Panic(message) => return self.fail(e.span, message.clone()),
            HirExprKind::Atomic { .. } | HirExprKind::CompilerFence | HirExprKind::SpinLoop => {
                return self.unsupported("atomic operations", e.span);
            }
            HirExprKind::CompareBytes(args) => {
                let [left, right, len] = &**args;
                let args = [self.expr(left)?, self.expr(right)?, self.expr(len)?];
                self.compare_bytes(&args, size, e.span)?
            }
            HirExprKind::Observe(pointer) => {
                self.expr(pointer)?;
                Image::unset(size)
            }
            HirExprKind::PtrRead {
                how: ReadBy::Volatile,
                ..
            } => return self.unsupported("volatile reads", e.span),
            HirExprKind::MemoryPages(_) => return self.unsupported("the size of memory", e.span),
            HirExprKind::Await(_) => return self.unsupported("`.await`", e.span),
            HirExprKind::Catch(_) => return self.unsupported("`catch_unwind`", e.span),
            HirExprKind::NakedAsm(_) | HirExprKind::InlineAsm(_) => {
                return self.unsupported("assembly", e.span);
            }
            HirExprKind::Simd(_) => return self.unsupported("vector instructions", e.span),
            HirExprKind::VaStart | HirExprKind::VaArg(_) => {
                return self.fail(e.span, "variable arguments are not allowed in constants");
            }
        })
    }

    fn values(&mut self, args: &[HirExpr]) -> Eval<Vec<Image>> {
        args.iter().map(|a| self.expr(a)).collect()
    }

    /// The pointer to the text of a literal, with its length if the pointer is wide.
    fn text(&mut self, e: &HirExpr, bytes: &[u8]) -> Image {
        // An array has the bytes themselves.
        if matches!(self.sema.types.get(e.ty), TypeKind::Array { .. }) {
            return Image::bytes(bytes.to_vec());
        }
        let address = self.literal(e, bytes);
        let meta = match self.is_wide(e.ty) {
            true => Meta::Length(bytes.len() as u64),
            false => Meta::None,
        };
        Place { address, meta }.pointer(self.word())
    }

    fn field_offsets(&self, ty: TypeId) -> Vec<u64> {
        match self.sema.types.get(ty) {
            TypeKind::Struct(s) => s.fields.iter().map(|f| f.offset).collect(),
            TypeKind::Union(u) => u.fields.iter().map(|_| 0).collect(),
            _ => Vec::new(),
        }
    }

    /// Evaluates fields in the given order and puts them at their offsets.
    fn assemble(
        &mut self,
        fields: &[(usize, HirExpr)],
        offsets: &[u64],
        size: usize,
    ) -> Eval<Image> {
        let mut value = Image::unset(size);
        for (index, field) in fields {
            let part = self.expr(field)?;
            let Some(&offset) = offsets.get(*index) else {
                return self.fail(field.span, "the field is not known");
            };
            if part.len() > 0 {
                value.put(offset as usize, &part);
            }
        }
        Ok(value)
    }

    fn repeated(&mut self, elem: &Image, len: u64, span: Span) -> Eval<Image> {
        let count = usize::try_from(len).unwrap_or(usize::MAX);
        let size = count.saturating_mul(elem.len());
        if size > MAX_MEMORY {
            return self.fail(span, "constant evaluation needs too much memory");
        }
        Ok(elem.repeated(count))
    }

    fn caller_location(&mut self, span: Span) -> Eval<Image> {
        let frame = self.frame();
        if let Some(id) = frame.id
            && self.sema.is_tracked(id)
        {
            // The last parameter.
            let last = self.sema.fn_sigs[id.0 as usize].params.len() - 1;
            let memory = self.local(LocalId(last as u32));
            return Ok(self.memory[memory].image.clone());
        }
        if let Some(object) = self.sema.constants.objects.locations.get(&span) {
            return Ok(Image::address(
                Address::of(Base::Object(*object)),
                self.word(),
            ));
        }
        let (Some(ty), Some(place)) = (self.sema.location_ty(), self.sema.sources.location(span))
        else {
            return self.fail(span, "the place of the call is not known");
        };
        let types = &self.sema.types;
        let object = HirObject::location(types, ty, &place.file, place.at.line, place.at.col);
        let word = self.word();
        let objects = &mut self.sema.constants.objects;
        let object = objects.add(&object, word);
        objects.locations.insert(span, object);
        Ok(Image::address(
            Address::of(Base::Object(object)),
            self.word(),
        ))
    }

    // Operators

    /// A number as an expression, in the way of the messages about overflows.
    fn show_number(&self, kind: IntKind, value: i128) -> String {
        let name = kind.name();
        let (least, most) = kind.fixed(self.word()).limits();
        if value == most {
            format!("{name}::MAX")
        } else if kind.signed() && value == least {
            format!("{name}::MIN")
        } else if kind == IntKind::U128 {
            format!("{}_{name}", value as u128)
        } else {
            format!("{value}_{name}")
        }
    }

    fn is_checked(&mut self) -> bool {
        self.frame().is_checked
    }

    fn unary(&mut self, op: UnaryOp, operand: &HirExpr, e: &HirExpr) -> Eval<Image> {
        let size = self.size(e.ty);
        match op {
            UnaryOp::AddrOf
            | UnaryOp::AddrOfMut
            | UnaryOp::RawAddrOfConst
            | UnaryOp::RawAddrOfMut => {
                let is_mutable = matches!(op, UnaryOp::AddrOfMut | UnaryOp::RawAddrOfMut);
                return Ok(self.place_of(operand, is_mutable)?.pointer(self.word()));
            }
            UnaryOp::Deref => {
                let place = self.place(e, false)?;
                return self.load(place.address, size, e.span);
            }
            UnaryOp::Neg | UnaryOp::Not => {}
        }
        let value = self.expr(operand)?;
        let scalar = Scalar::of(&self.sema.types, operand.ty);
        Ok(match (op, scalar) {
            (UnaryOp::Neg, Some(Scalar::Float(kind))) => {
                let sign = 1 << (kind.bits() - 1);
                Image::number(self.number(&value, e.span)? ^ sign, size)
            }
            (UnaryOp::Neg, Some(Scalar::Int(kind))) => {
                let n = self.integer(&value, kind, e.span)?;
                let result = scalar::int(BinOpKind::Sub, kind.fixed(self.word()), 0, n);
                let (negated, is_cut) = result.unwrap_or_default();
                if is_cut && self.is_checked() {
                    let what = self.show_number(kind, n);
                    let message = format!("attempt to negate `{what}`, which would overflow");
                    return self.fail(e.span, message);
                }
                Image::number(negated as u128, size)
            }
            (UnaryOp::Not, Some(Scalar::Bool)) => {
                Image::number(u128::from(!self.truth_of(&value, e.span)?), size)
            }
            (UnaryOp::Not, Some(Scalar::Int(kind))) => {
                let n = self.integer(&value, kind, e.span)?;
                Image::number(!n as u128, size)
            }
            _ => return self.unsupported("this operator", e.span),
        })
    }

    fn binary(&mut self, op: BinOpKind, lhs: &HirExpr, rhs: &HirExpr, e: &HirExpr) -> Eval<Image> {
        if matches!(op, BinOpKind::LogAnd | BinOpKind::LogOr) {
            let left = self.truth(lhs)?;
            let value = match (op, left) {
                (BinOpKind::LogAnd, true) | (BinOpKind::LogOr, false) => self.truth(rhs)?,
                _ => left,
            };
            return Ok(Image::number(u128::from(value), 1));
        }
        let left = self.expr(lhs)?;
        let right = self.expr(rhs)?;
        self.operate(op, &left, &right, (lhs.ty, rhs.ty, e.ty), e.span)
    }

    /// `left op right`, whose types and the type of the result are `types`.
    fn operate(
        &mut self,
        op: BinOpKind,
        left: &Image,
        right: &Image,
        types: (TypeId, TypeId, TypeId),
        span: Span,
    ) -> Eval<Image> {
        let (lhs, rhs, result) = types;
        let size = self.size(result);
        let truth = |b: bool| Image::number(u128::from(b), 1);
        if !left.is_plain() || !right.is_plain() || left.len() > 16 {
            return self.operate_on_addresses(op, left, right, size, span);
        }
        let Some(scalar) = Scalar::of(&self.sema.types, lhs) else {
            // Wide pointers without memory, units, and enums without fields.
            let is_equal = left == right;
            return match op {
                BinOpKind::Eq => Ok(truth(is_equal)),
                BinOpKind::Ne => Ok(truth(!is_equal)),
                _ => self.unsupported("this operator", span),
            };
        };
        if let Scalar::Float(kind) = scalar {
            let (a, b) = (self.float(left, span)?, self.float(right, span)?);
            if let Some(b) = scalar::holds(op, a.partial_cmp(&b)) {
                return Ok(truth(b));
            }
            return match scalar::float(op, kind, a, b) {
                Some(value) => Ok(Self::of_float(value, size)),
                None => self.unsupported("this operator", span),
            };
        }
        let own = scalar.kind();
        let kind = own.fixed(self.word());
        let a = self.scalar(left, lhs, own, span)?;
        if matches!(op, BinOpKind::Shl | BinOpKind::Shr) {
            let by_kind = match Scalar::of(&self.sema.types, rhs) {
                Some(scalar) => scalar.kind(),
                None => IntKind::U32,
            };
            let by = self.integer(right, by_kind, span)?;
            let (value, is_cut) = scalar::shift(op, kind, a, by);
            if is_cut && self.is_checked() {
                let direction = match op {
                    BinOpKind::Shl => "left",
                    _ => "right",
                };
                let by = self.show_number(by_kind, by);
                let message =
                    format!("attempt to shift {direction} by `{by}`, which would overflow");
                return self.fail(span, message);
            }
            return Ok(Image::number(value as u128, size));
        }
        let b = self.scalar(right, rhs, own, span)?;
        if let Some(b) = scalar::holds(op, Some(scalar::compare(kind, a, b))) {
            return Ok(truth(b));
        }
        let (x, y) = (self.show_number(own, a), self.show_number(own, b));
        match scalar::int(op, kind, a, b) {
            Some((value, false)) => Ok(Image::number(value as u128, size)),
            Some((value, true)) => {
                // A division that overflows has no result in any mode.
                let is_division = matches!(op, BinOpKind::Div | BinOpKind::Rem);
                if !is_division && !self.is_checked() {
                    return Ok(Image::number(value as u128, size));
                }
                let sign = match op {
                    BinOpKind::Add => "+",
                    BinOpKind::Sub => "-",
                    BinOpKind::Mul => "*",
                    BinOpKind::Div => "/",
                    _ => "%",
                };
                let message = format!("attempt to compute `{x} {sign} {y}`, which would overflow");
                self.fail(span, message)
            }
            None if op == BinOpKind::Div => {
                self.fail(span, format!("attempt to divide `{x}` by zero"))
            }
            None if op == BinOpKind::Rem => {
                let what = "attempt to calculate the remainder of";
                self.fail(span, format!("{what} `{x}` with a divisor of zero"))
            }
            None => self.unsupported("this operator", span),
        }
    }

    /// An operator on operands of which one is an address, perhaps with the type of a number.
    fn operate_on_addresses(
        &mut self,
        op: BinOpKind,
        left: &Image,
        right: &Image,
        size: usize,
        span: Span,
    ) -> Eval<Image> {
        let truth = |b: bool| Ok(Image::number(u128::from(b), 1));
        for value in [left, right] {
            let why = value.plain(0, value.len(), self.word()).err();
            if let Some(why) = why.filter(|&why| why != Unreadable::Address) {
                return self.fail(span, why.message());
            }
        }
        let word = self.word().size();
        if left.len() != word || right.len() != word {
            return match op {
                BinOpKind::Eq => truth(left == right),
                BinOpKind::Ne => truth(left != right),
                _ => self.unsupported("this operator", span),
            };
        }
        let (a, b) = (self.address(left, 0, span)?, self.address(right, 0, span)?);
        let is_null = |x: Address| (x.base, x.offset) == (None, 0);
        let is_open = |x, y| is_null(x) && !is_null(y) && self.can_be_null(y);
        if is_open(a, b) || is_open(b, a) {
            let message = "null-ness of this pointer cannot be determined in const context";
            return self.fail(span, message);
        }
        match op {
            BinOpKind::Eq => return truth(a == b),
            BinOpKind::Ne => return truth(a != b),
            _ => {}
        }
        if a.base == b.base {
            if let Some(b) = scalar::holds(op, Some(a.offset.cmp(&b.offset))) {
                return truth(b);
            }
            if op == BinOpKind::Sub {
                let distance = a.offset.wrapping_sub(b.offset);
                return Ok(Image::number(distance.into(), size));
            }
        }
        let moved = match (op, a.base, b.base) {
            (BinOpKind::Add, _, None) => a.plus(b.offset),
            (BinOpKind::Add, None, _) => b.plus(a.offset),
            (BinOpKind::Sub, _, None) => a.plus(b.offset.wrapping_neg()),
            // The low bits of an address are those of its offset.
            (BinOpKind::BitAnd | BinOpKind::Rem, Some(base), None) => {
                let align = self.align_of_base(base);
                let mask = match op {
                    BinOpKind::Rem => b.offset.wrapping_sub(1),
                    _ => b.offset,
                };
                if mask.wrapping_add(1).is_power_of_two() && mask < align {
                    return Ok(Image::number((a.offset & mask).into(), size));
                }
                return self.fail(span, Unreadable::Address.message());
            }
            _ => return self.fail(span, Unreadable::Address.message()),
        };
        Ok(Image::address(moved, self.word()))
    }

    /// How far the address is from the start of what it belongs to.
    fn distance(&self, address: Address) -> i64 {
        self.word().signed().wrap(address.offset.into()) as i64
    }

    fn align_of_base(&self, base: Base) -> u64 {
        let align = match base {
            Base::Memory(id) => self.memory.get(id).map_or(1, |allocation| allocation.align),
            Base::Object(id) => self.sema.constants.objects.get(id).align as u64,
            Base::Global(id) => {
                let ty = self.sema.globals[id.0 as usize].ty;
                self.sema.types.align_of(ty)
            }
            Base::Vtable(_) => self.word().bytes(),
            Base::Fn(_) | Base::ExternFn(_) => 1,
        };
        align.max(1)
    }

    fn builtin_int(
        &mut self,
        op: BuiltinIntOp,
        lhs: &HirExpr,
        rhs: Option<&HirExpr>,
        e: &HirExpr,
    ) -> Eval<Image> {
        let size = self.size(e.ty);
        let left = self.expr(lhs)?;
        let right = match rhs {
            Some(rhs) => self.expr(rhs)?,
            None => Image::zero(size.min(16)),
        };
        let binary = match op {
            BuiltinIntOp::WrappingAdd | BuiltinIntOp::OffsetAdd => Some(BinOpKind::Add),
            BuiltinIntOp::WrappingSub | BuiltinIntOp::OffsetSub => Some(BinOpKind::Sub),
            _ => None,
        };
        if matches!(op, BuiltinIntOp::OffsetAdd | BuiltinIntOp::OffsetSub) {
            let from = self.address(&left, 0, e.span)?;
            let by = self.integer(&right, IntKind::Isize, e.span)?;
            self.check_offset(from, by as i64, op == BuiltinIntOp::OffsetSub, e.span)?;
        }
        if let Some(binary) = binary
            && !(left.is_plain() && right.is_plain())
        {
            return self.operate_on_addresses(binary, &left, &right, size, e.span);
        }
        let kind = Scalar::of(&self.sema.types, lhs.ty).map_or(IntKind::Usize, Scalar::kind);
        let right_kind = rhs.and_then(|r| Scalar::of(&self.sema.types, r.ty));
        let right_kind = right_kind.map_or(kind, Scalar::kind);
        let a = self.integer(&left, kind, e.span)?;
        let b = self.integer(&right, right_kind, e.span)?;
        let value = scalar::builtin_int(op, kind.fixed(self.word()), a, b);
        Ok(Image::number(value as u128, size))
    }

    /// An error unless the address can move by `by` bytes without leaving what it belongs to.
    fn check_offset(&self, from: Address, by: i64, is_back: bool, span: Span) -> Eval<()> {
        let to = match is_back {
            true => from.offset.wrapping_sub(by as u64),
            false => from.offset.wrapping_add(by as u64),
        };
        let size = from.base.map(|base| self.size_of_base(base));
        let found = match size {
            _ if by == 0 => return Ok(()),
            // An extern static, of which no more is known.
            Some(None) => return Ok(()),
            Some(Some(size)) if from.offset.max(to) <= size as u64 => return Ok(()),
            Some(Some(size)) => format!(
                "a pointer at the offset {} of an allocation of {}",
                self.distance(from),
                bytes(size)
            ),
            None => self.show_address(from),
        };
        let by = if is_back { by.wrapping_neg() } else { by };
        let sign = if by < 0 { "-" } else { "" };
        let by = bytes(by.unsigned_abs() as usize);
        let message = format!(
            "in-bounds pointer arithmetic failed: attempting to offset pointer by {sign}{by}, but \
             got {found}"
        );
        self.fail(span, message)
    }

    fn cast(&mut self, value: Image, from: TypeId, to: TypeId, span: Span) -> Eval<Image> {
        let size = self.size(to);
        if from == to {
            return Ok(value);
        }
        if self.is_wide(from) {
            return Ok(value.resized(size));
        }
        let types = &self.sema.types;
        if matches!(types.get(from), TypeKind::Enum(_)) {
            let place = Place::thin(self.temporary(value, from, false));
            return self.discriminant_at(place, from, size, span);
        }
        let (Some(source), Some(target)) = (Scalar::of(types, from), Scalar::of(types, to)) else {
            return Ok(value.resized(size));
        };
        let word = self.word();
        if size == word.size() && value.as_number(word) == Err(Unreadable::Address) {
            return Ok(value);
        }
        Ok(match (source, target) {
            (Scalar::Float(_), Scalar::Float(_)) => {
                Self::of_float(scalar::one_nan(self.float(&value, span)?), size)
            }
            (Scalar::Float(_), _) => {
                let f = self.float(&value, span)?;
                let kind = target.kind().fixed(word);
                let n = match kind {
                    FixedInt::U128 => f as u128 as i128,
                    _ => {
                        let (min, max) = kind.limits();
                        (f as i128).clamp(min, max)
                    }
                };
                Image::number(n as u128, size)
            }
            (_, Scalar::Float(kind)) => {
                let source = source.kind();
                let n = self.integer(&value, source, span)?;
                let f = match (source, kind) {
                    (IntKind::U128, FloatKind::F32) => f64::from(n as u128 as f32),
                    (IntKind::U128, _) => n as u128 as f64,
                    (_, FloatKind::F32) => f64::from(n as f32),
                    _ => n as f64,
                };
                Self::of_float(f, size)
            }
            _ => {
                let n = self.scalar(&value, from, source.kind(), span)?;
                Image::number(n as u128, size)
            }
        })
    }

    fn export(&self, value: &Image, span: Span) -> Eval<HirData> {
        let what = match self.sema.constants.is_of_static() {
            true => "static",
            false => "constant",
        };
        let objects = &self.sema.constants.objects;
        let data = self.memory.export(value, objects, self.word());
        data.or_else(|why| match why {
            NotFinal::Dangling => self.fail(
                span,
                format!("encountered dangling pointer in final value of {what}"),
            ),
            NotFinal::Parts => self.fail(
                span,
                format!("encountered partial pointer in final value of {what}"),
            ),
            NotFinal::Endless => self.unsupported("a pointer to itself", span),
        })
    }

    fn has(&mut self, quality: Quality, ty: TypeId, place: Place, span: Span) -> Eval<bool> {
        let sema = &mut *self.sema;
        let (of_values, of_type) = match quality {
            Quality::Changes => (
                sema.types.has_interior_mutability(ty),
                matches!(sema.types.get(ty), TypeKind::Struct(s) if s.repr.is_cell),
            ),
            Quality::Drops => (
                sema.type_needs_drop(ty),
                sema.has_explicit_drop_impl(ty) || sema.box_inner_ty(ty).is_some(),
            ),
        };
        if !of_values || of_type {
            return Ok(of_values);
        }
        let of_fields = |fields: &[StructFieldInfo]| -> Vec<(u64, TypeId)> {
            fields.iter().map(|f| (f.offset, f.ty)).collect()
        };
        let parts = match sema.types.get(ty).clone() {
            TypeKind::Struct(s) => of_fields(&s.fields),
            TypeKind::Tuple(t) => {
                let offsets = t.offsets.iter().copied();
                offsets.zip(t.elems.iter().copied()).collect()
            }
            TypeKind::Array { elem, len } => {
                let size = self.size(elem) as u64;
                (0..len).map(|i| (i * size, elem)).collect()
            }
            TypeKind::Enum(en) => {
                let variant = self.variant_at(&en, place, span)?;
                of_fields(&en.variants[variant].fields)
            }
            _ => return Ok(true),
        };
        for (offset, ty) in parts {
            if self.has(quality, ty, self.part(place, offset, ty), span)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    // Enums and patterns

    fn variant_at(&mut self, en: &EnumType, place: Place, span: Span) -> Eval<usize> {
        let bits = match en.tag_place() {
            None => Some(0),
            Some((offset, kind)) => {
                let at = place.address.plus(offset);
                let tag = self.load(at, kind.bytes() as usize, span)?;
                match tag.as_number(self.word()) {
                    Err(Unreadable::Address) => None,
                    _ => Some(self.number(&tag, span)?),
                }
            }
        };
        match (en.variant_with(bits), bits, en.tag_place()) {
            (Some(index), ..) => Ok(index),
            (None, Some(tag), Some((_, kind))) => {
                let width = 2 + 2 * kind.bytes() as usize;
                self.fail(span, format!("enum value has invalid tag: {tag:#0width$x}"))
            }
            _ => self.fail(span, "a constant has an invalid value of an enum"),
        }
    }

    /// The discriminant of the enum at `place` as a number of `size` bytes.
    fn discriminant_at(
        &mut self,
        place: Place,
        ty: TypeId,
        size: usize,
        span: Span,
    ) -> Eval<Image> {
        let TypeKind::Enum(en) = self.sema.types.get(ty).clone() else {
            return self.fail(span, "the value is not an enum");
        };
        let variant = self.variant_at(&en, place, span)?;
        Ok(Image::number(
            en.variants[variant].discriminant as u128,
            size,
        ))
    }

    fn match_expr(&mut self, m: &HirMatch, span: Span) -> Eval<Image> {
        let pats: Vec<&HirPat> = m.arms.iter().map(|arm| &arm.pat).collect();
        let place = self.scrutinee(&m.scrutinee, &pats)?;
        for arm in &m.arms {
            if !self.matches(&arm.pat, place)? {
                continue;
            }
            if let Some(guard) = &arm.guard
                && !self.truth(guard)?
            {
                continue;
            }
            for (seen, value) in arm.pat.clone().take_guarded() {
                let ty = self.frame().types[value.0 as usize];
                let (size, seen) = (self.size(ty), self.local(seen));
                let part = self.address(&self.memory[seen].image, 0, arm.span)?;
                let part = self.load(part, size, arm.span)?;
                self.set_local(value, part);
            }
            return self.expr(&arm.body);
        }
        self.fail(span, "a constant enters unreachable code")
    }

    /// Whether the value at `place` matches. Its parts are bound as they are found.
    fn matches(&mut self, pat: &HirPat, place: Place) -> Eval<bool> {
        self.step(pat.span)?;
        let (size, span) = (self.size(pat.ty), pat.span);
        Ok(match &pat.kind {
            HirPatKind::Wildcard => true,
            HirPatKind::Binding { local, by, subpat } => {
                let value = if by.is_ref() {
                    place.pointer(self.word())
                } else {
                    self.load(place.address, size, span)?
                };
                self.set_local(*local, value);
                match subpat {
                    Some(sub) => self.matches(sub, place)?,
                    None => true,
                }
            }
            HirPatKind::IntLit(n) => {
                let value = self.load(place.address, size, span)?;
                self.is_number(&value, *n as u128, span)?
            }
            HirPatKind::BoolLit(b) => {
                let value = self.load(place.address, size, span)?;
                self.truth_of(&value, span)? == *b
            }
            HirPatKind::FloatLit(f) => {
                let value = self.load(place.address, size, span)?;
                self.float(&value, span)? == *f
            }
            HirPatKind::IntRange(range) => {
                let scalar = Scalar::of(&self.sema.types, pat.ty);
                let kind = scalar.map_or(IntKind::U32, Scalar::kind);
                let value = self.load(place.address, size, span)?;
                let n = self.integer(&value, kind, span)?;
                let kind = kind.fixed(self.word());
                let above = scalar::compare(kind, range.lo, n).is_le();
                let end = scalar::compare(kind, n, range.hi);
                above && (end.is_lt() || range.inclusive && end.is_eq())
            }
            HirPatKind::FloatRange { lo, hi, inclusive } => {
                let value = self.load(place.address, size, span)?;
                let f = self.float(&value, span)?;
                *lo <= f && (f < *hi || *inclusive && f == *hi)
            }
            HirPatKind::StrLit(text) => self.has_text(pat.ty, place, text.as_bytes(), span)?,
            HirPatKind::ByteStrLit(bytes) => self.has_text(pat.ty, place, bytes, span)?,
            HirPatKind::EnumVariant(variant) => {
                let TypeKind::Enum(en) = self.sema.types.get(pat.ty).clone() else {
                    return self.fail(span, "the value is not an enum");
                };
                if self.variant_at(&en, place, span)? != variant.variant_idx {
                    return Ok(false);
                }
                let fields = &en.variants[variant.variant_idx].fields;
                self.parts_match(&variant.fields, place, |i| fields[i].offset)?
            }
            HirPatKind::Struct { fields } => {
                let offsets = self.field_offsets(pat.ty);
                self.parts_match(fields, place, |i| offsets[i])?
            }
            HirPatKind::Tuple { elems } => {
                let offsets: Vec<u64> = match self.sema.types.get(pat.ty) {
                    TypeKind::Tuple(t) => t.offsets.clone(),
                    _ => Vec::new(),
                };
                self.parts_match(elems, place, |i| offsets[i])?
            }
            HirPatKind::Array { elems } => {
                let elem = match self.sema.types.get(pat.ty) {
                    TypeKind::Array { elem, .. } => self.size(*elem) as u64,
                    _ => 0,
                };
                self.parts_match(elems, place, |i| i as u64 * elem)?
            }
            HirPatKind::Slice(slice) => self.slice_matches(slice, pat, place)?,
            HirPatKind::Deref(inner) => {
                let pointer = self.load(place.address, size, span)?;
                let target = self.behind(&pointer, inner.ty, span)?;
                self.matches(inner, target)?
            }
            HirPatKind::Overloaded { deref, pat } => {
                let args = alloc::vec![place.pointer(self.word())];
                let target = self.call(*deref, args, span)?;
                let target = self.behind(&target, pat.ty, span)?;
                self.matches(pat, target)?
            }
            HirPatKind::Or(pats) => {
                for pat in pats {
                    if self.matches(pat, place)? {
                        return Ok(true);
                    }
                }
                false
            }
        })
    }

    fn parts_match(
        &mut self,
        parts: &[(usize, HirPat)],
        place: Place,
        offset: impl Fn(usize) -> u64,
    ) -> Eval<bool> {
        for (index, part) in parts {
            if !self.matches(part, self.part(place, offset(*index), part.ty))? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn slice_matches(&mut self, slice: &HirSlicePat, pat: &HirPat, place: Place) -> Eval<bool> {
        let (ty, span) = (pat.ty, pat.span);
        let (elements, len, elem) = self.elements_at(place, ty, span)?;
        let (len, elem) = (len as usize, self.size(elem) as u64);
        let ends = slice.prefix.len() + slice.suffix.len();
        if len < ends || len > ends && slice.rest == HirRest::Absent {
            return Ok(false);
        }
        let at = |i: usize| Place::thin(elements.plus(i as u64 * elem));
        for (i, part) in slice.prefix.iter().enumerate() {
            if !self.matches(part, at(i))? {
                return Ok(false);
            }
        }
        let after = len - slice.suffix.len();
        for (i, part) in slice.suffix.iter().enumerate() {
            if !self.matches(part, at(after + i))? {
                return Ok(false);
            }
        }
        if let HirRest::Named { local, by } = slice.rest {
            let mut middle = at(slice.prefix.len());
            let ty = self.frame().types[local.0 as usize];
            if self.is_wide(ty) {
                middle.meta = Meta::Length((after - slice.prefix.len()) as u64);
            }
            let value = match by.is_ref() {
                true => middle.pointer(self.word()),
                false => self.load(middle.address, self.size(ty), span)?,
            };
            self.set_local(local, value);
        }
        Ok(true)
    }

    /// Whether a string, an array of bytes, or a reference to one has these bytes.
    fn has_text(&mut self, ty: TypeId, place: Place, text: &[u8], span: Span) -> Eval<bool> {
        let place = match self.sema.types.deref_inner(ty) {
            Some(inner) => {
                let pointer = self.load(place.address, self.size(ty), span)?;
                self.behind(&pointer, inner, span)?
            }
            None => place,
        };
        if matches!(place.meta, Meta::Length(len) if len != text.len() as u64) {
            return Ok(false);
        }
        let found = self.load(place.address, text.len(), span)?;
        Ok(self.text_of(&found, span)? == text)
    }

    /// The bytes of a value that has no addresses.
    fn text_of<'v>(&self, value: &'v Image, span: Span) -> Eval<&'v [u8]> {
        let bytes = value.plain(0, value.len(), self.word());
        bytes.or_else(|why| self.fail(span, why.message()))
    }

    // Calls

    fn callee(&mut self, id: FnId, span: Span) -> Eval<Callee> {
        if let Some(callee) = self.callees.get(&id) {
            return Ok(callee.clone());
        }
        // The interpreter finds out itself what an operation cannot do.
        if self.sema.checked_fns.contains(&id)
            && let Some(FnSource::Item(def, args)) = self.sema.defs.instances.sources.get(&id)
        {
            let (def, args) = (*def, Rc::clone(args));
            let trusted = self.sema.fn_instance(def, &args)?;
            let callee = self.callee(trusted, span)?;
            self.callees.insert(id, callee.clone());
            return Ok(callee);
        }
        // The allocator of the program is not there yet.
        let mut fns = ["alloc", "alloc_zeroed", "realloc", "dealloc"].iter();
        if let Some(name) = fns.find(|name| self.sema.is_library_fn(id, "alloc", name))
            && let Some(own) = self.sema.library_fn("alloc", &format!("$system_{name}"))?
        {
            let callee = self.callee(own, span)?;
            self.callees.insert(id, callee.clone());
            return Ok(callee);
        }
        let callee = if self.sema.is_library_fn(id, "panicking", "panic_fmt") {
            Callee::Panic { is_text: false }
        } else if self.sema.is_library_fn(id, "rt", "begin_panic") {
            Callee::Panic { is_text: true }
        } else if self.sema.is_library_fn(id, "intrinsics", "assume") {
            Callee::Assume
        } else if let Some(body) = self.sema.constant_function(id)? {
            Callee::Body(body)
        } else {
            let name = &self.sema.fn_sigs[id.0 as usize].head.name;
            return self.fail(
                span,
                format!("a constant calls `{name}`, which has no body"),
            );
        };
        self.callees.insert(id, callee.clone());
        Ok(callee)
    }

    /// Calls a function that the constant names.
    fn call(&mut self, id: FnId, args: Vec<Image>, span: Span) -> Eval<Image> {
        if !self.frame().is_library
            && let Some(name) = self.sema.not_const(id)
        {
            return self.fail(span, format!("cannot call non-const {name} in constants"));
        }
        self.run(id, args, span)
    }

    fn run(&mut self, id: FnId, args: Vec<Image>, span: Span) -> Eval<Image> {
        let body = match self.callee(id, span)? {
            Callee::Body(body) => body,
            Callee::Assume => {
                return match self.truth_of(&args[0], span)? {
                    true => Ok(Image::default()),
                    false => self.fail(span, "`assume` called with `false`"),
                };
            }
            Callee::Panic { is_text } => {
                let of = self.sema.fn_sigs[id.0 as usize].params[0];
                let is_str = matches!(self.sema.types.get(of), TypeKind::Ref { inner: TY_STR, .. });
                if is_text && !is_str {
                    let message = "argument to `panic!()` in a const context must have type `&str`";
                    return self.fail(span, message);
                }
                let text = self.panic_text(args, is_text, span);
                return self.fail(span, format!("evaluation panicked: {text}"));
            }
        };
        let is_library = self.sema.sources.origin(body.span) == Origin::Library;
        let types = body.locals.iter().map(|l| l.ty).collect();
        self.enter(Some(id), is_library, types, span)?;
        for (&(param, _), value) in body.params.iter().zip(args) {
            self.set_local(param, value);
        }
        let result = match self.block(&body.body) {
            Err(Stop::Return(value, exit)) => self.exit(&body.returns, exit).map(|()| value),
            result => result,
        };
        self.leave();
        match result {
            Ok(value) => Ok(value),
            Err(Stop::Break(..) | Stop::Continue(..) | Stop::Return(..)) => {
                self.fail(span, "a function leaves a loop that it is not in")
            }
            Err(Stop::Error(mut failure)) => {
                if !is_library && failure.inside.is_none() {
                    let name = self.sema.fn_sigs[id.0 as usize].head.name.clone();
                    failure.inside = Some((name, failure.error.span));
                }
                failure.error.span = span;
                Err(Stop::Error(failure))
            }
        }
    }

    fn call_address(
        &mut self,
        callee: Address,
        args: Vec<Image>,
        size: usize,
        span: Span,
    ) -> Eval<Image> {
        match callee.base {
            Some(Base::Fn(id)) => self.call(id, args, span),
            Some(Base::ExternFn(id)) => self.call_extern(id, &args, size, span),
            _ => self.fail(span, "a constant calls an address that is no function"),
        }
    }

    /// The order of the bytes at two pointers.
    fn compare_bytes(&mut self, args: &[Image], size: usize, span: Span) -> Eval<Image> {
        let len = self.number(&args[2], span)? as usize;
        let a = self.address(&args[0], 0, span)?;
        let b = self.address(&args[1], 0, span)?;
        let (a, b) = (self.load(a, len, span)?, self.load(b, len, span)?);
        let order = self.text_of(&a, span)?.cmp(self.text_of(&b, span)?) as i32;
        Ok(Image::number(order as u32 as u128, size))
    }

    /// The functions of the C library that the bundled library uses for memory.
    fn call_extern(
        &mut self,
        id: ExternFnId,
        args: &[Image],
        size: usize,
        span: Span,
    ) -> Eval<Image> {
        let name = self.sema.extern_fns[id.0 as usize].import.symbol.clone();
        match (name.as_str(), args.len()) {
            ("memcmp" | "bcmp", 3) => self.compare_bytes(args, size, span),
            ("memcpy" | "memmove", 3) => {
                let len = self.number(&args[2], span)? as usize;
                let to = self.address(&args[0], 0, span)?;
                let from = self.address(&args[1], 0, span)?;
                let value = self.load(from, len, span)?;
                self.store(to, &value, span)?;
                Ok(args[0].clone())
            }
            ("memset", 3) => {
                let len = self.number(&args[2], span)? as usize;
                let byte = self.number(&args[1], span)? as u8;
                let to = self.address(&args[0], 0, span)?;
                let value = Image::bytes(alloc::vec![byte; len.min(MAX_MEMORY)]);
                self.store(to, &value, span)?;
                Ok(args[0].clone())
            }
            // The text of a panic is made with a `String`.
            ("malloc", 1) => {
                let len = self.number(&args[0], span)? as usize;
                let memory = self.allocate(len, span)?;
                Ok(Image::address(memory, self.word()))
            }
            ("realloc", 2) => {
                let len = self.number(&args[1], span)? as usize;
                let old = self.address(&args[0], 0, span)?;
                let (found, _) = self.find(old, 0, span)?;
                let value = self.image(found).map(|image| image.resized(len));
                let value = value.unwrap_or_default();
                if let Found::Memory(id) = found {
                    self.memory.release(id);
                }
                let memory = self.allocate(len, span)?;
                self.store(memory, &value, span)?;
                Ok(Image::address(memory, self.word()))
            }
            ("free", 1) => {
                if let Some(Base::Memory(id)) = self.address(&args[0], 0, span)?.base {
                    self.memory.release(id);
                }
                Ok(Image::unset(size))
            }
            ("strlen", 1) => {
                let text = self.address(&args[0], 0, span)?;
                let mut len = 0u64;
                loop {
                    let byte = self.load(text.plus(len), 1, span)?;
                    if self.number(&byte, span)? == 0 {
                        return Ok(Image::number(len.into(), size));
                    }
                    self.round(span)?;
                    len += 1;
                }
            }
            _ => self.fail(
                span,
                format!("a constant calls the extern function `{name}`"),
            ),
        }
    }

    /// The text of the message of a panic.
    fn panic_text(&mut self, mut args: Vec<Image>, is_text: bool, span: Span) -> String {
        args.truncate(1);
        let text = match self.sema.library_fn("panicking", "constant_message") {
            _ if is_text => Ok(args.remove(0)),
            Ok(Some(format)) => self.run(format, args, span),
            Ok(None) => self.fail(span, "the library has no formatting"),
            Err(e) => Err(e.into()),
        };
        let text = text.and_then(|text| {
            let text = self.behind(&text, TY_STR, span)?;
            let len = match text.meta {
                Meta::Length(len) => len as usize,
                _ => 0,
            };
            let text = self.load(text.address, len, span)?;
            let text = String::from_utf8_lossy(self.text_of(&text, span)?);
            Ok(text.into_owned())
        });
        match text {
            Ok(text) => text,
            Err(Stop::Error(failure)) => {
                let why = failure.error.message;
                format!("with a message that cannot be shown: {why}")
            }
            Err(_) => "with a message that cannot be shown".into(),
        }
    }
}

/// Whether `e` is a constant, which is read where it is.
fn is_value(e: &HirExpr) -> bool {
    matches!(e.kind, HirExprKind::Value(_))
}

/// Whether the pattern makes references to parts of what it matches.
fn refers_to_parts(pat: &HirPat) -> bool {
    let mut found = false;
    pat.walk(&mut |p| {
        found |= match &p.kind {
            HirPatKind::Binding { by, .. } => by.is_ref(),
            HirPatKind::Slice(slice) => {
                matches!(slice.rest, HirRest::Named { by, .. } if by.is_ref())
            }
            _ => false,
        };
    });
    found
}

fn bytes(n: usize) -> String {
    match n {
        1 => "1 byte".into(),
        n => format!("{n} bytes"),
    }
}

/// The start of a message about an address where there are not `len` bytes.
fn access(len: usize) -> String {
    let len = bytes(len);
    format!("memory access failed: attempting to access {len}")
}
