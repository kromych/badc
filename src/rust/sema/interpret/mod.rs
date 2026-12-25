//! Evaluation of constants: an interpreter of HIR.
//!
//! A value is what it is in memory, so an operator reads its operands from their bytes. An
//! address keeps what it belongs to. Destructors do not run.

mod memory;
mod scalar;

use alloc::boxed::Box;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use hashbrown::HashMap;

use super::typeck::defs::Res;
use super::value::{ConstVal, Data};
use super::{FnId, GlobalId, Sema};
use crate::rust::ast::{BinOpKind, UnaryOp};
use crate::rust::diag::{Phase, RustError};
use crate::rust::hir::*;
use crate::rust::span::{Origin, Span};
use crate::rust::types::*;
use memory::{Address, Base, Image, Memory, WORD};
use scalar::Scalar;

/// The number of calls inside one another. The functions of the library need more of them than
/// a program is allowed to have.
const MAX_DEPTH: usize = 256;

/// The number of expressions that one constant evaluates.
const MAX_STEPS: u64 = 400_000_000;

/// The bytes that one constant has in memory at a time.
const MAX_MEMORY: usize = 1 << 30;

/// Why the evaluation of an expression ends without its value.
enum Stop {
    Break(u32, Image),
    Continue(u32),
    Return(Image),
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

/// Memory with a value of a type, and the length or the vtable if the type has no size.
#[derive(Clone)]
struct Place {
    address: Address,
    meta: Option<Image>,
}

impl Place {
    fn thin(address: Address) -> Self {
        Self {
            address,
            meta: None,
        }
    }

    fn plus(&self, bytes: u64) -> Self {
        Self {
            address: self.address.plus(bytes),
            meta: self.meta.clone(),
        }
    }

    /// The pointer to the place, wide if the place has no size.
    fn pointer(&self, is_wide: bool) -> Image {
        let address = Image::address(self.address);
        if !is_wide {
            return address;
        }
        let mut wide = address.resized(2 * WORD);
        if let Some(meta) = &self.meta {
            wide.put(WORD, meta);
        }
        wide
    }

    /// The place that a pointer points to.
    fn behind(pointer: &Image) -> Self {
        Self {
            address: pointer.address_at(0),
            meta: (pointer.len() == 2 * WORD).then(|| pointer.part(WORD, WORD)),
        }
    }

    fn len(&self) -> u64 {
        let meta = self.meta.as_ref().and_then(Image::as_number);
        meta.map_or(0, |n| n as u64)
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
    locals: Vec<Option<usize>>,
    temporaries: Vec<usize>,
}

pub(crate) struct Machine<'s> {
    sema: &'s mut Sema,
    memory: Memory,
    frames: Vec<Frame>,
    steps: u64,
    /// The memory of statics.
    globals: HashMap<GlobalId, usize>,
    /// The memory of literals, by the address of their expression, which lives as long as its
    /// function.
    literals: HashMap<*const HirExpr, usize>,
    callees: HashMap<FnId, Callee>,
}

/// What a call of a function does.
#[derive(Clone)]
enum Callee {
    Body(Rc<HirFn>),
    /// Reports a panic with the message that it gets.
    Panic,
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
    /// The value of a lowered expression with these variables.
    pub(crate) fn interpret(&mut self, locals: &[HirLocal], e: &HirExpr) -> Res<ConstVal> {
        let data = self.interpret_data(locals, e)?;
        Ok(ConstVal::of(&self.types, e.ty, data))
    }

    pub(crate) fn interpret_data(&mut self, locals: &[HirLocal], e: &HirExpr) -> Res<Data> {
        self.interpret_with(locals, e, |machine, value| Ok(machine.export(value)))
    }

    /// The value of `e` if one static can stand for all its evaluations: nothing changes it
    /// behind a shared reference, and dropping it does nothing.
    pub(super) fn interpret_shareable(&mut self, e: &HirExpr) -> Res<Option<Data>> {
        self.interpret_with(&[], e, |machine, value| {
            let place = Place::thin(machine.temporary(value.clone(), e.ty, false));
            for quality in [Quality::Changes, Quality::Drops] {
                if machine.has(quality, e.ty, &place, e.span)? {
                    return Ok(None);
                }
            }
            Ok(Some(machine.export(value)))
        })
    }

    fn interpret_with<T>(
        &mut self,
        locals: &[HirLocal],
        e: &HirExpr,
        finish: impl FnOnce(&mut Machine<'_>, &Image) -> Eval<T>,
    ) -> Res<T> {
        let span = e.span;
        let mut machine = Machine {
            sema: self,
            memory: Memory::default(),
            frames: Vec::new(),
            steps: 0,
            globals: HashMap::new(),
            literals: HashMap::new(),
            callees: HashMap::new(),
        };
        let types = locals.iter().map(|l| l.ty).collect();
        let is_library = machine.sema.sources.origin(span) == Origin::Library;
        let entered = machine.enter(None, is_library, types, span);
        let value = match entered.and_then(|()| machine.expr(e)) {
            Err(Stop::Return(value)) => Ok(value),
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
            Err(Stop::Break(..) | Stop::Continue(_) | Stop::Return(_)) => {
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

    fn enter(
        &mut self,
        id: Option<FnId>,
        is_library: bool,
        types: Vec<TypeId>,
        call: Span,
    ) -> Eval<()> {
        let inherits = id.is_some_and(|id| self.sema.inherit_overflow_fns.contains(&id));
        if self.frames.len() > MAX_DEPTH {
            return self.fail(
                call,
                "reached the configured maximum number of stack frames",
            );
        }
        self.frames.push(Frame {
            id,
            is_library,
            is_checked: !is_library || inherits,
            locals: alloc::vec![None; types.len()],
            types,
            temporaries: Vec::new(),
        });
        Ok(())
    }

    /// Ends the current function. Nothing refers to its variables any more.
    fn leave(&mut self) {
        if let Some(frame) = self.frames.pop() {
            let locals = frame.locals.into_iter().flatten();
            for index in locals.chain(frame.temporaries) {
                self.memory.release(index);
            }
        }
    }

    fn frame(&mut self) -> &mut Frame {
        self.frames.last_mut().expect("a constant has a frame")
    }

    fn size(&self, ty: TypeId) -> usize {
        self.sema.types.size_of(ty) as usize
    }

    /// Makes sure that the layout of a type is known, on which the constant may depend.
    fn demand(&mut self, ty: TypeId, span: Span) -> Eval<()> {
        self.sema.demand_layout(ty, span)?;
        if !self.sema.async_layouts_finalized && self.sema.type_contains_async_future(ty) {
            self.sema.const_eval_touched_async = true;
        }
        Ok(())
    }

    fn is_wide(&self, pointer: TypeId) -> bool {
        self.sema.types.is_fat_ptr(pointer)
    }

    // Memory

    fn local(&mut self, id: LocalId) -> usize {
        let index = id.0 as usize;
        if let Some(memory) = self.frame().locals[index] {
            return memory;
        }
        let ty = self.frame().types[index];
        let (size, align) = (self.size(ty), self.sema.types.align_of(ty));
        let memory = self.memory.add(Image::zero(size), align, true);
        self.frame().locals[index] = Some(memory);
        memory
    }

    fn set_local(&mut self, id: LocalId, value: Image) {
        let memory = self.local(id);
        self.memory.get_mut(memory).image = value;
    }

    /// Memory for a value that has none. That of the constant itself becomes a part of it.
    fn temporary(&mut self, value: Image, ty: TypeId, is_mutable: bool) -> Address {
        let is_mutable = is_mutable || self.sema.types.has_interior_mutability(ty);
        let align = self.sema.types.align_of(ty);
        let memory = self.memory.add(value, align, is_mutable);
        self.frame().temporaries.push(memory);
        Address::of(Base::Memory(memory))
    }

    /// New memory of the heap, which exists until the end of the evaluation.
    fn allocate(&mut self, len: usize, span: Span) -> Eval<Address> {
        if len > MAX_MEMORY {
            return self.fail(span, "constant evaluation needs too much memory");
        }
        let memory = self.memory.add(Image::zero(len), 16, true);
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

    /// The memory that has the bytes from `at` to `at + len`, and where in it they are.
    fn find(&mut self, at: Address, len: usize, span: Span) -> Eval<(usize, usize)> {
        let memory = match at.base {
            Some(Base::Memory(index)) => index,
            Some(Base::Global(id)) => self.global(id, span)?,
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
        let size = self.memory.get(memory).image.len();
        let start = usize::try_from(at.offset).unwrap_or(usize::MAX);
        match start.checked_add(len) {
            Some(end) if end <= size => Ok((memory, start)),
            _ => {
                let (offset, size) = (at.offset as i64, bytes(size));
                let found = format!("an address at the offset {offset} of an allocation of {size}");
                self.fail(span, format!("{}, but got {found}", access(len)))
            }
        }
    }

    fn load(&mut self, at: Address, len: usize, span: Span) -> Eval<Image> {
        if len == 0 {
            return Ok(Image::default());
        }
        if let Some(Base::Vtable(id)) = at.base {
            return self.vtable_word(id, at.offset, len, span);
        }
        let (memory, start) = self.find(at, len, span)?;
        Ok(self.memory.get(memory).image.part(start, len))
    }

    fn store(&mut self, at: Address, value: &Image, span: Span) -> Eval<()> {
        if value.len() == 0 {
            return Ok(());
        }
        if let Some(Base::Global(_)) = at.base {
            return self.fail(span, "a constant changes a static");
        }
        let (memory, start) = self.find(at, value.len(), span)?;
        self.memory.get_mut(memory).image.put(start, value);
        Ok(())
    }

    /// The memory of a static with its first value.
    fn global(&mut self, id: GlobalId, span: Span) -> Eval<usize> {
        if let Some(memory) = self.globals.get(&id) {
            return Ok(*memory);
        }
        if self.sema.is_initializing(id) {
            let message = "encountered static that tried to access itself during initialization";
            return self.fail(span, message);
        }
        self.sema.initialize(id)?;
        self.sema.const_eval_touched_async |= self.sema.constants.is_late(id);
        let global = &self.sema.globals[id.0 as usize];
        let size = self.size(global.ty);
        let align = self.sema.types.align_of(global.ty);
        let image = match global.init() {
            Some(HirGlobalInit::Zero) => Image::zero(size),
            Some(HirGlobalInit::Bytes { bytes, relocs }) => {
                let (bytes, relocs) = (bytes.clone(), relocs.clone());
                self.memory.import(&bytes, &relocs)
            }
            Some(HirGlobalInit::Missing) => {
                let message = format!("the value of the static `{}` is not known yet", global.name);
                return self.fail(span, message);
            }
            None => {
                let message = format!("a constant reads the extern static `{}`", global.name);
                return self.fail(span, message);
            }
        };
        let memory = self.memory.add(image, align, self.sema.is_static(id));
        self.globals.insert(id, memory);
        Ok(memory)
    }

    /// A word of a vtable: the destructor, the size, the alignment, and the methods.
    fn vtable_word(&mut self, id: VtableId, offset: u64, len: usize, span: Span) -> Eval<Image> {
        let vtable = &self.sema.vtables[id.0 as usize];
        let word = (offset / WORD as u64) as usize;
        let function = |f: Option<FnId>| match f {
            Some(f) => Image::address(Address::of(Base::Fn(f))),
            None => Image::zero(WORD),
        };
        if len != WORD || !offset.is_multiple_of(WORD as u64) {
            return self.fail(span, "a constant reads a part of an address");
        }
        Ok(match word {
            0 => function(vtable.drop_fn),
            1 => Image::number(self.sema.types.size_of(vtable.ty).into(), WORD),
            2 => Image::number(self.sema.types.align_of(vtable.ty).into(), WORD),
            _ => {
                let methods = vtable.methods.len();
                let index = word - 3;
                if let Some(method) = vtable.methods.get(index) {
                    function(*method)
                } else if let Some(Some(other)) = vtable.super_vtables.get(index - methods) {
                    Image::address(Address::of(Base::Vtable(*other)))
                } else {
                    return self.fail(span, "a constant reads behind the end of a vtable");
                }
            }
        })
    }

    // Statements

    fn block(&mut self, b: &HirBlock) -> Eval<Image> {
        for stmt in &b.stmts {
            match stmt {
                HirStmt::Let { pat, init, span } => {
                    if let Some(init) = init {
                        self.bind_new(pat, init, *span)?;
                    }
                }
                HirStmt::Expr { expr, .. } => {
                    self.expr(expr)?;
                }
                HirStmt::LetElse(l) => {
                    let place = self.place_of(&l.init, false)?;
                    if !self.matches(&l.pat, &place)? {
                        self.block(&l.otherwise)?;
                        return self.fail(l.span, "the block after `else` does not leave");
                    }
                }
                HirStmt::StorageDead { .. } => {}
            }
        }
        match &b.tail {
            Some(tail) => self.expr(tail),
            None => Ok(Image::zero(self.size(b.ty))),
        }
    }

    fn bind_new(&mut self, pat: &HirPat, init: &HirExpr, span: Span) -> Eval<()> {
        if let HirPatKind::Binding {
            local,
            by_ref: false,
            subpat: None,
        } = &pat.kind
        {
            let value = self.expr(init)?;
            self.set_local(*local, value);
            return Ok(());
        }
        let place = self.place_of(init, false)?;
        match self.matches(pat, &place)? {
            true => Ok(()),
            false => self.fail(span, "a value does not match its pattern"),
        }
    }

    // Places

    /// The place of an expression, or memory with its value.
    fn place_of(&mut self, e: &HirExpr, is_mutable: bool) -> Eval<Place> {
        if e.is_place() {
            return self.place(e);
        }
        let value = self.expr(e)?;
        Ok(Place::thin(self.temporary(value, e.ty, is_mutable)))
    }

    fn place(&mut self, e: &HirExpr) -> Eval<Place> {
        Ok(match &e.kind {
            HirExprKind::Local(id) => {
                let memory = self.local(*id);
                Place::thin(Address::of(Base::Memory(memory)))
            }
            HirExprKind::Global(id) => Place::thin(Address::of(match self.sema.is_static(*id) {
                true => Base::Global(*id),
                // The compiler made it for a value, of which it becomes a part.
                false => Base::Memory(self.global(*id, e.span)?),
            })),
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } => Place::behind(&self.expr(expr)?),
            HirExprKind::Field { base, field_idx } => {
                let place = self.place_of(base, true)?;
                let mut offset = self.sema.types.field_offset(base.ty, *field_idx);
                if self.sema.types.unsized_tail_is_dyn(e.ty) {
                    // The field of an object has the alignment of its type.
                    let align = self.meta_word(&place, 2, e.span)?;
                    offset = offset.next_multiple_of(align.max(1));
                }
                place.plus(offset)
            }
            HirExprKind::UnionField { base, .. } => self.place_of(base, true)?,
            HirExprKind::Index { base, index } => {
                let (place, elem) = self.elements(base)?;
                let index_value = self.expr(index)?;
                let index = self.number(&index_value, index.span)? as u64;
                let len = place.len();
                if index >= len {
                    let message = format!(
                        "index out of bounds: the length is {len} but the index is {index}"
                    );
                    return self.fail(e.span, message);
                }
                let size = self.size(elem) as u64;
                Place::thin(place.address.plus(index * size))
            }
            _ => self.place_of(e, true)?,
        })
    }

    /// The word number `index` of the vtable of an object.
    fn meta_word(&mut self, place: &Place, index: u64, span: Span) -> Eval<u64> {
        let Some(meta) = &place.meta else {
            return self.fail(span, "the value has no vtable");
        };
        let word = meta.address_at(0).plus(index * WORD as u64);
        let word = self.load(word, WORD, span)?;
        Ok(self.number(&word, span)? as u64)
    }

    /// The elements of an array, a slice, or a string, with their number, and their type.
    fn elements(&mut self, base: &HirExpr) -> Eval<(Place, TypeId)> {
        let count = |n: u64| Some(Image::number(n.into(), WORD));
        if let TypeKind::Array { elem, len } = *self.sema.types.get(base.ty) {
            let mut place = self.place_of(base, true)?;
            place.meta = count(len);
            return Ok((place, elem));
        }
        let pointer = self.expr(base)?;
        let mut place = Place::behind(&pointer);
        let inner = self.sema.types.deref_inner(base.ty).unwrap_or(base.ty);
        match *self.sema.types.get(inner) {
            TypeKind::Array { elem, len } => {
                place.meta = count(len);
                Ok((place, elem))
            }
            TypeKind::Slice(elem) => Ok((place, elem)),
            TypeKind::Str => Ok((place, TY_U8)),
            _ => self.fail(base.span, "the value has no elements"),
        }
    }

    // Expressions

    fn number(&self, value: &Image, span: Span) -> Eval<u128> {
        match value.as_number() {
            Some(n) => Ok(n),
            None => self.fail(span, "a constant uses an address as a number"),
        }
    }

    /// The number that `value` is as an integer of the type `kind`.
    fn integer(&self, value: &Image, kind: IntKind, span: Span) -> Eval<i128> {
        Ok(scalar::wrap(kind, self.number(value, span)? as i128))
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

    fn truth(&mut self, e: &HirExpr) -> Eval<bool> {
        let value = self.expr(e)?;
        Ok(self.number(&value, e.span)? != 0)
    }

    fn expr(&mut self, e: &HirExpr) -> Eval<Image> {
        self.step(e.span)?;
        self.demand(e.ty, e.span)?;
        let size = self.size(e.ty);
        Ok(match &e.kind {
            HirExprKind::Unit => Image::zero(size),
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
                self.memory.get(memory).image.clone()
            }
            HirExprKind::Field { base, field_idx } if !base.is_place() => {
                let offset = self.sema.types.field_offset(base.ty, *field_idx);
                self.expr(base)?.part(offset as usize, size)
            }
            HirExprKind::Global(_)
            | HirExprKind::Field { .. }
            | HirExprKind::UnionField { .. }
            | HirExprKind::Index { .. }
            | HirExprKind::Unary {
                op: UnaryOp::Deref, ..
            } => {
                let place = self.place(e)?;
                self.load(place.address, size, e.span)?
            }
            HirExprKind::FnRef(id) if size == WORD => Image::address(Address::of(Base::Fn(*id))),
            HirExprKind::ExternFnRef(id) if size == WORD => {
                Image::address(Address::of(Base::ExternFn(*id)))
            }
            HirExprKind::FnRef(_) | HirExprKind::ExternFnRef(_) => Image::zero(size),
            HirExprKind::ConstBytes(data) => {
                self.memory.import(&data.bytes, &data.relocs).resized(size)
            }
            HirExprKind::CallerLocation => self.caller_location(e.span)?,
            HirExprKind::Block { label_id, block } => match (self.block(block), label_id) {
                (Err(Stop::Break(label, value)), Some(own)) if label == *own => value,
                (result, _) => result?,
            },
            HirExprKind::If {
                cond,
                then_blk,
                else_expr,
            } => match (self.truth(cond)?, else_expr) {
                (true, _) => self.block(then_blk)?,
                (false, Some(other)) => self.expr(other)?,
                (false, None) => Image::zero(size),
            },
            HirExprKind::Match(m) => self.match_expr(m, e.span)?,
            HirExprKind::Let(l) => {
                let place = self.place_of(&l.scrutinee, false)?;
                let matches = self.matches(&l.pat, &place)?;
                if matches {
                    self.block(&l.then)?;
                }
                Image::number(u128::from(matches), size)
            }
            HirExprKind::Scope(e) | HirExprKind::Extended(e) => self.expr(e)?,
            HirExprKind::Loop { label_id, body } => loop {
                self.step(e.span)?;
                match self.block(body) {
                    Ok(_) => {}
                    Err(Stop::Continue(label)) if label == *label_id => {}
                    Err(Stop::Break(label, value)) if label == *label_id => break value,
                    Err(stop) => return Err(stop),
                }
            },
            HirExprKind::Break { label_id, value } => {
                let value = match value {
                    Some(value) => self.expr(value)?,
                    None => Image::default(),
                };
                return Err(Stop::Break(*label_id, value));
            }
            HirExprKind::Continue { label_id } => return Err(Stop::Continue(*label_id)),
            HirExprKind::Return { value } => {
                let value = match value {
                    Some(value) => self.expr(value)?,
                    None => Image::default(),
                };
                return Err(Stop::Return(value));
            }
            HirExprKind::Unary { op, expr } => self.unary(*op, expr, e)?,
            HirExprKind::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs, e)?,
            HirExprKind::Assign { lhs, rhs } => {
                let value = self.expr(rhs)?;
                let place = self.place(lhs)?;
                self.store(place.address, &value, e.span)?;
                Image::zero(size)
            }
            HirExprKind::CompoundAssign { op, lhs, rhs } => {
                let right = self.expr(rhs)?;
                let place = self.place(lhs)?;
                let left = self.load(place.address, self.size(lhs.ty), e.span)?;
                let types = (lhs.ty, rhs.ty, lhs.ty);
                let value = self.operate(*op, &left, &right, types, e.span)?;
                self.store(place.address, &value, e.span)?;
                Image::zero(size)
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
                self.call_address(callee.address_at(0), args, size, e.span)?
            }
            HirExprKind::DynMethodCall(call) => {
                let receiver = self.expr(&call.receiver)?;
                let place = Place::behind(&receiver.part(0, 2 * WORD));
                let mut args = alloc::vec![Image::address(place.address)];
                args.extend(self.values(&call.args)?);
                let method = 3 + call.slot as u64;
                let Some(vtable) = &place.meta else {
                    return self.fail(e.span, "the receiver has no vtable");
                };
                let at = vtable.address_at(0).plus(method * WORD as u64);
                let callee = self.load(at, WORD, e.span)?;
                self.call_address(callee.address_at(0), args, size, e.span)?
            }
            HirExprKind::UnsizeToDyn { expr, vtable } => {
                let mut value = self.expr(expr)?.resized(2 * WORD);
                let vtable = Address::of(Base::Vtable(*vtable));
                value.put(WORD, &Image::address(vtable));
                value
            }
            HirExprKind::DynUpcast { expr, vtable_slot } => {
                let mut value = self.expr(expr)?;
                let at = value.address_at(WORD).plus((*vtable_slot * WORD) as u64);
                let vtable = self.load(at, WORD, e.span)?;
                value.put(WORD, &vtable);
                value
            }
            HirExprKind::Transmute(expr) => self.expr(expr)?.resized(size),
            HirExprKind::StructInit { fields } => {
                let offsets = self.field_offsets(e.ty);
                self.assemble(fields, &offsets, size)?
            }
            HirExprKind::UnionInit { value, .. } => self.expr(value)?.resized(size),
            HirExprKind::EnumInit(init) => {
                let TypeKind::Enum(en) = self.sema.types.get(e.ty).clone() else {
                    return self.fail(e.span, "the value is not an enum");
                };
                let variant = &en.variants[init.variant_idx];
                let offset = |f: &StructFieldInfo| en.payload_offset + f.offset;
                let offsets: Vec<u64> = variant.fields.iter().map(offset).collect();
                let mut value = self.assemble(&init.fields, &offsets, size)?;
                if let Some((at, tag, kind)) = self.tag_of(&en, init.variant_idx) {
                    value.put(at, &Image::number(tag as u128, kind));
                }
                value
            }
            HirExprKind::TupleInit(elems) => {
                let offsets = match self.sema.types.get(e.ty) {
                    TypeKind::Tuple(t) => t.offsets.iter().map(|&o| o as u64).collect(),
                    _ => Vec::new(),
                };
                let mut value = Image::zero(size);
                for (elem, offset) in elems.iter().zip(offsets) {
                    let part = self.expr(elem)?;
                    value.put(offset as usize, &part);
                }
                value
            }
            HirExprKind::ArrayInit(elems) => {
                let mut value = Image::zero(size);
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
                let mut value = self.expr(array_ptr)?.resized(2 * WORD);
                value.put(WORD, &Image::number((*len).into(), WORD));
                value
            }
            HirExprKind::MakeSlice { ptr, len } => {
                let mut value = self.expr(ptr)?.resized(2 * WORD);
                let len = self.expr(len)?;
                value.put(WORD, &len);
                value
            }
            HirExprKind::PtrWrite { dst, val, .. } => {
                let at = self.expr(dst)?.address_at(0);
                let value = self.expr(val)?;
                self.store(at, &value, e.span)?;
                Image::zero(size)
            }
            HirExprKind::SliceLen(pointer) => self.expr(pointer)?.part(WORD, WORD),
            HirExprKind::SlicePtr(pointer) => self.expr(pointer)?.part(0, WORD),
            HirExprKind::BuiltinInt { op, lhs, rhs } => {
                self.builtin_int(*op, lhs, rhs.as_deref(), e)?
            }
            HirExprKind::BuiltinFloat { op, lhs, rhs } => {
                let left = self.expr(lhs)?;
                if matches!(op, BuiltinFloatOp::ToBits | BuiltinFloatOp::FromBits) {
                    return Ok(left);
                }
                let right = match rhs {
                    Some(rhs) => {
                        let value = self.expr(rhs)?;
                        self.float(&value, rhs.span)?
                    }
                    None => 0.0,
                };
                let kind = if size == 4 {
                    FloatKind::F32
                } else {
                    FloatKind::F64
                };
                let left = self.float(&left, lhs.span)?;
                Self::of_float(scalar::builtin_float(*op, kind, left, right), size)
            }
            HirExprKind::DropBoxDyn { ptr, .. } => {
                self.expr(ptr)?;
                Image::zero(size)
            }
            HirExprKind::Panic(p) => {
                let text = p.fmt.as_deref().unwrap_or("explicit panic");
                return self.fail(e.span, format!("evaluation panicked: {text}"));
            }
            HirExprKind::AtomicOp(_) => return self.unsupported("atomic operations", e.span),
            HirExprKind::Await(_) => return self.unsupported("`.await`", e.span),
            HirExprKind::NakedAsm(_) | HirExprKind::InlineAsm(_) => {
                return self.unsupported("assembly", e.span);
            }
            HirExprKind::Slice { .. } | HirExprKind::FormatPrint(_) | HirExprKind::AssertEq(_) => {
                return self.unsupported("this operation", e.span);
            }
        })
    }

    fn values(&mut self, args: &[HirExpr]) -> Eval<Vec<Image>> {
        args.iter().map(|a| self.expr(a)).collect()
    }

    /// The pointer to the text of a literal, with its length if the pointer is wide.
    fn text(&mut self, e: &HirExpr, bytes: &[u8]) -> Image {
        let place = Place {
            address: self.literal(e, bytes),
            meta: Some(Image::number(bytes.len() as u128, WORD)),
        };
        // An array has the bytes themselves.
        match self.sema.types.get(e.ty) {
            TypeKind::Array { .. } => Image::bytes(bytes.to_vec()),
            _ => place.pointer(self.is_wide(e.ty)),
        }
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
        let mut value = Image::zero(size);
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
        if elem.bases().is_empty() {
            return Ok(Image::bytes(elem.as_bytes().repeat(count)));
        }
        let mut value = Image::zero(size);
        for i in 0..count {
            value.put(i * elem.len(), elem);
        }
        Ok(value)
    }

    fn caller_location(&mut self, span: Span) -> Eval<Image> {
        let frame = self.frame();
        if let Some(id) = frame.id
            && self.sema.is_tracked(id)
        {
            // The last parameter.
            let last = self.sema.fn_sigs[id.0 as usize].params.len() - 1;
            let memory = self.local(LocalId(last as u32));
            return Ok(self.memory.get(memory).image.clone());
        }
        let (Some(ty), Some((source, line, column))) =
            (self.sema.location_ty(), self.sema.sources.location(span))
        else {
            return self.fail(span, "the place of the call is not known");
        };
        let types = &self.sema.types;
        let data = HirConstBytes::location(types, ty, &source.name, line, column);
        let image = self.memory.import(&data.bytes, &data.relocs);
        Ok(Image::address(self.temporary(image, ty, false)))
    }

    // Operators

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
                let place = self.place_of(operand, is_mutable)?;
                return Ok(place.pointer(self.is_wide(e.ty)));
            }
            UnaryOp::Deref => {
                let pointer = self.expr(operand)?;
                return self.load(pointer.address_at(0), size, e.span);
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
                let result = scalar::int(BinOpKind::Sub, kind, 0, n);
                let (negated, is_cut) = result.unwrap_or_default();
                if is_cut && self.is_checked() {
                    let what = literal(kind, n);
                    let message = format!("attempt to negate `{what}`, which would overflow");
                    return self.fail(e.span, message);
                }
                Image::number(negated as u128, size)
            }
            (UnaryOp::Not, Some(Scalar::Bool)) => {
                Image::number(u128::from(self.number(&value, e.span)? == 0), size)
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
        let has_address = !left.bases().is_empty() || !right.bases().is_empty();
        if has_address || left.len() > 16 {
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
        let kind = scalar.bits();
        let a = self.integer(left, kind, span)?;
        if matches!(op, BinOpKind::Shl | BinOpKind::Shr) {
            let by_kind = match Scalar::of(&self.sema.types, rhs) {
                Some(scalar) => scalar.bits(),
                None => IntKind::U32,
            };
            let by = self.integer(right, by_kind, span)?;
            let (value, is_cut) = scalar::shift(op, kind, a, by);
            if is_cut && self.is_checked() {
                let direction = match op {
                    BinOpKind::Shl => "left",
                    _ => "right",
                };
                let by = literal(by_kind, by);
                let message =
                    format!("attempt to shift {direction} by `{by}`, which would overflow");
                return self.fail(span, message);
            }
            return Ok(Image::number(value as u128, size));
        }
        let b = self.integer(right, kind, span)?;
        if let Some(b) = scalar::holds(op, Some(scalar::compare(kind, a, b))) {
            return Ok(truth(b));
        }
        let (x, y) = (literal(kind, a), literal(kind, b));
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
        match op {
            BinOpKind::Eq => return truth(left == right),
            BinOpKind::Ne => return truth(left != right),
            _ => {}
        }
        if left.len() != WORD || right.len() != WORD {
            return self.unsupported("this operator", span);
        }
        let (a, b) = (left.address_at(0), right.address_at(0));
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
                return self.fail(span, "a constant uses an address as a number");
            }
            _ => return self.fail(span, "a constant uses an address as a number"),
        };
        Ok(Image::address(moved))
    }

    fn align_of_base(&self, base: Base) -> u64 {
        let align = match base {
            Base::Memory(index) => self.memory.get(index).align,
            Base::Global(id) => {
                let ty = self.sema.globals[id.0 as usize].ty;
                self.sema.types.align_of(ty)
            }
            Base::Vtable(_) => WORD as u64,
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
            BuiltinIntOp::WrappingAdd => Some(BinOpKind::Add),
            BuiltinIntOp::WrappingSub => Some(BinOpKind::Sub),
            _ => None,
        };
        if let Some(binary) = binary
            && !(left.bases().is_empty() && right.bases().is_empty())
        {
            return self.operate_on_addresses(binary, &left, &right, size, e.span);
        }
        let kind = Scalar::of(&self.sema.types, lhs.ty).map_or(IntKind::Usize, Scalar::bits);
        let right_kind = rhs.and_then(|r| Scalar::of(&self.sema.types, r.ty));
        let right_kind = right_kind.map_or(kind, Scalar::bits);
        let a = self.integer(&left, kind, e.span)?;
        let b = self.integer(&right, right_kind, e.span)?;
        let value = scalar::builtin_int(op, kind, a, b);
        Ok(Image::number(value as u128, size))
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
        if let TypeKind::Enum(en) = types.get(from).clone() {
            let place = Place::thin(self.temporary(value, from, false));
            let variant = self.variant_at(&en, &place, span)?;
            let discriminant = en.variants[variant].discriminant;
            return Ok(Image::number(discriminant as u128, size));
        }
        let (Some(source), Some(target)) = (Scalar::of(types, from), Scalar::of(types, to)) else {
            return Ok(value.resized(size));
        };
        if !value.bases().is_empty() {
            return match size {
                WORD => Ok(value),
                _ => self.fail(span, "a constant uses an address as a number"),
            };
        }
        Ok(match (source, target) {
            (Scalar::Float(_), Scalar::Float(_)) => {
                Self::of_float(scalar::one_nan(self.float(&value, span)?), size)
            }
            (Scalar::Float(_), _) => {
                let f = self.float(&value, span)?;
                let kind = target.bits();
                let n = match kind {
                    IntKind::U128 => f as u128 as i128,
                    _ => {
                        let (min, max) = kind.limits();
                        (f as i128).clamp(min, max)
                    }
                };
                Image::number(n as u128, size)
            }
            (_, Scalar::Float(kind)) => {
                let source = source.bits();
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
                let n = self.integer(&value, source.bits(), span)?;
                Image::number(n as u128, size)
            }
        })
    }

    fn export(&mut self, value: &Image) -> Data {
        let (bytes, relocs) = self.memory.export(value, &mut HashMap::new());
        Data { bytes, relocs }
    }

    fn has(&mut self, quality: Quality, ty: TypeId, place: &Place, span: Span) -> Eval<bool> {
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
        let of_fields = |fields: &[StructFieldInfo], start: u64| -> Vec<(u64, TypeId)> {
            fields.iter().map(|f| (start + f.offset, f.ty)).collect()
        };
        let parts = match sema.types.get(ty).clone() {
            TypeKind::Struct(s) => of_fields(&s.fields, 0),
            TypeKind::Tuple(t) => {
                let offsets = t.offsets.iter().map(|&o| o as u64);
                offsets.zip(t.elems.iter().copied()).collect()
            }
            TypeKind::Array { elem, len } => {
                let size = self.size(elem) as u64;
                (0..len).map(|i| (i * size, elem)).collect()
            }
            TypeKind::Enum(en) => {
                let variant = self.variant_at(&en, place, span)?;
                of_fields(&en.variants[variant].fields, en.payload_offset)
            }
            _ => return Ok(true),
        };
        for (offset, ty) in parts {
            if self.has(quality, ty, &place.plus(offset), span)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    // Enums and patterns

    /// Where the tag of a variant is, its value, and its size, if the variant has one.
    fn tag_of(&self, en: &EnumType, variant: usize) -> Option<(usize, i128, usize)> {
        if let Some(niche) = &en.niche {
            let size = self.size(niche.niche_ty);
            let at = niche.niche_offset as usize;
            return (variant == niche.none_idx).then_some((at, niche.niche_val, size));
        }
        let size = self.size(en.tag_ty);
        let discriminant = en.variants[variant].discriminant;
        (size > 0 && !en.tagless_zst).then_some((0, discriminant, size))
    }

    fn variant_at(&mut self, en: &EnumType, place: &Place, span: Span) -> Eval<usize> {
        if let Some(niche) = &en.niche {
            let size = self.size(niche.niche_ty);
            let at = place.address.plus(niche.niche_offset.into());
            let found = self.load(at, size, span)?;
            let none = Image::number(niche.niche_val as u128, size);
            return Ok(match found == none {
                true => niche.none_idx,
                false => niche.some_idx,
            });
        }
        let size = self.size(en.tag_ty);
        if size == 0 || en.tagless_zst {
            let inhabited = |v: &EnumVariantInfo| {
                let mut fields = v.fields.iter();
                !fields.any(|f| self.sema.types.is_uninhabited(f.ty))
            };
            let index = en.variants.iter().position(inhabited);
            return Ok(index.unwrap_or(0));
        }
        let tag = self.load(place.address, size, span)?;
        let is_it = |v: &EnumVariantInfo| Image::number(v.discriminant as u128, size) == tag;
        match en.variants.iter().position(is_it) {
            Some(index) => Ok(index),
            None => self.fail(span, "a constant has an invalid value of an enum"),
        }
    }

    fn match_expr(&mut self, m: &HirMatch, span: Span) -> Eval<Image> {
        let place = self.place_of(&m.scrutinee, false)?;
        for arm in &m.arms {
            if !self.matches(&arm.pat, &place)? {
                continue;
            }
            if let Some(guard) = &arm.guard
                && !self.truth(guard)?
            {
                continue;
            }
            return self.expr(&arm.body);
        }
        self.fail(span, "a constant enters unreachable code")
    }

    /// Whether the value at `place` matches. Its parts are bound as they are found.
    fn matches(&mut self, pat: &HirPat, place: &Place) -> Eval<bool> {
        self.step(pat.span)?;
        let (size, span) = (self.size(pat.ty), pat.span);
        Ok(match &pat.kind {
            HirPatKind::Wildcard => true,
            HirPatKind::Binding {
                local,
                by_ref,
                subpat,
            } => {
                let value = if *by_ref {
                    place.pointer(place.meta.is_some())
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
                self.load(place.address, size, span)? == Image::number(*n as u128, size)
            }
            HirPatKind::BoolLit(b) => {
                self.load(place.address, size, span)? == Image::number(u128::from(*b), size)
            }
            HirPatKind::FloatLit(f) => {
                let value = self.load(place.address, size, span)?;
                self.float(&value, span)? == *f
            }
            HirPatKind::IntRange(range) => {
                let scalar = Scalar::of(&self.sema.types, pat.ty);
                let kind = scalar.map_or(IntKind::U32, Scalar::bits);
                let value = self.load(place.address, size, span)?;
                let n = self.integer(&value, kind, span)?;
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
                let offset = |i: usize| en.payload_offset + fields[i].offset;
                self.parts_match(&variant.fields, place, offset)?
            }
            HirPatKind::Struct { fields } => {
                let offsets = self.field_offsets(pat.ty);
                self.parts_match(fields, place, |i| offsets[i])?
            }
            HirPatKind::Tuple { elems } => {
                let offsets: Vec<u64> = match self.sema.types.get(pat.ty) {
                    TypeKind::Tuple(t) => t.offsets.iter().map(|&o| o as u64).collect(),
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
                self.matches(inner, &Place::behind(&pointer))?
            }
            HirPatKind::Overloaded { deref, pat } => {
                let reference = place.pointer(place.meta.is_some());
                let target = self.call(*deref, alloc::vec![reference], span)?;
                self.matches(pat, &Place::behind(&target))?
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
        place: &Place,
        offset: impl Fn(usize) -> u64,
    ) -> Eval<bool> {
        for (index, part) in parts {
            let mut at = place.plus(offset(*index));
            if !self.sema.types.is_unsized(part.ty) {
                at.meta = None;
            }
            if !self.matches(part, &at)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn slice_matches(&mut self, slice: &HirSlicePat, pat: &HirPat, place: &Place) -> Eval<bool> {
        let (place, elem) = match *self.sema.types.get(pat.ty) {
            TypeKind::Array { elem, len } => {
                let meta = Some(Image::number(len.into(), WORD));
                let address = place.address;
                (Place { address, meta }, elem)
            }
            TypeKind::Slice(elem) => (place.clone(), elem),
            // A reference to the slice.
            _ => {
                let pointer = self.load(place.address, self.size(pat.ty), pat.span)?;
                let elem = self.sema.types.fat_ptr_elem(pat.ty).unwrap_or(TY_U8);
                (Place::behind(&pointer), elem)
            }
        };
        let (len, elem) = (place.len() as usize, self.size(elem) as u64);
        let ends = slice.prefix.len() + slice.suffix.len();
        if len < ends || len > ends && !slice.has_rest {
            return Ok(false);
        }
        let at = |i: usize| Place::thin(place.address.plus(i as u64 * elem));
        for (i, part) in slice.prefix.iter().enumerate() {
            if !self.matches(part, &at(i))? {
                return Ok(false);
            }
        }
        let after = len - slice.suffix.len();
        for (i, part) in slice.suffix.iter().enumerate() {
            if !self.matches(part, &at(after + i))? {
                return Ok(false);
            }
        }
        if let Some(rest) = slice.rest_binding {
            let count = (after - slice.prefix.len()) as u128;
            let mut middle = at(slice.prefix.len());
            middle.meta = Some(Image::number(count, WORD));
            let ty = self.frame().types[rest.0 as usize];
            let value = match self.sema.types.get(ty) {
                TypeKind::Array { .. } => self.load(middle.address, self.size(ty), pat.span)?,
                _ => middle.pointer(self.is_wide(ty)),
            };
            self.set_local(rest, value);
        }
        Ok(true)
    }

    /// Whether a string, an array of bytes, or a reference to one has these bytes.
    fn has_text(&mut self, ty: TypeId, place: &Place, text: &[u8], span: Span) -> Eval<bool> {
        let place = match self.sema.types.get(ty) {
            TypeKind::Str | TypeKind::Slice(_) | TypeKind::Array { .. } => place.clone(),
            _ => {
                let pointer = self.load(place.address, self.size(ty), span)?;
                Place::behind(&pointer)
            }
        };
        if place.meta.is_some() && place.len() != text.len() as u64 {
            return Ok(false);
        }
        let found = self.load(place.address, text.len(), span)?;
        Ok(found.as_bytes() == text)
    }

    // Calls

    fn callee(&mut self, id: FnId, span: Span) -> Eval<Callee> {
        if let Some(callee) = self.callees.get(&id) {
            return Ok(callee.clone());
        }
        let callee = if self.sema.is_library_fn(id, "panicking", "panic_fmt") {
            Callee::Panic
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
            Callee::Panic => {
                let text = self.panic_text(args, span);
                return self.fail(span, format!("evaluation panicked: {text}"));
            }
        };
        let is_library = self.sema.sources.origin(body.span) == Origin::Library;
        let types = body.locals.iter().map(|l| l.ty).collect();
        self.enter(Some(id), is_library, types, span)?;
        for (&(param, _), value) in body.params.iter().zip(args) {
            self.set_local(param, value);
        }
        let result = self.block(&body.body);
        self.leave();
        match result {
            Ok(value) | Err(Stop::Return(value)) => Ok(value),
            Err(Stop::Break(..) | Stop::Continue(_)) => {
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

    /// The functions of the C library that the bundled library uses for memory.
    fn call_extern(
        &mut self,
        id: ExternFnId,
        args: &[Image],
        size: usize,
        span: Span,
    ) -> Eval<Image> {
        let name = self.sema.extern_fns[id.0 as usize].link_name.clone();
        let address = |i: usize| args[i].address_at(0);
        match (name.as_str(), args.len()) {
            ("memcmp" | "bcmp", 3) => {
                let len = self.number(&args[2], span)? as usize;
                let a = self.load(address(0), len, span)?;
                let b = self.load(address(1), len, span)?;
                let order = a.as_bytes().cmp(b.as_bytes()) as i32;
                Ok(Image::number(order as u32 as u128, size))
            }
            ("memcpy" | "memmove", 3) => {
                let len = self.number(&args[2], span)? as usize;
                let value = self.load(address(1), len, span)?;
                self.store(address(0), &value, span)?;
                Ok(args[0].clone())
            }
            ("memset", 3) => {
                let len = self.number(&args[2], span)? as usize;
                let byte = self.number(&args[1], span)? as u8;
                let value = Image::bytes(alloc::vec![byte; len.min(MAX_MEMORY)]);
                self.store(address(0), &value, span)?;
                Ok(args[0].clone())
            }
            // The text of a panic is made with a `String`.
            ("malloc", 1) => {
                let len = self.number(&args[0], span)? as usize;
                let memory = self.allocate(len, span)?;
                Ok(Image::address(memory))
            }
            ("realloc", 2) => {
                let len = self.number(&args[1], span)? as usize;
                let memory = self.allocate(len, span)?;
                let (old, _) = self.find(address(0), 0, span)?;
                let old = self.memory.get(old).image.resized(len);
                self.store(memory, &old, span)?;
                Ok(Image::address(memory))
            }
            ("free", 1) => Ok(Image::zero(size)),
            ("strlen", 1) => {
                let mut len = 0u64;
                while self.load(address(0).plus(len), 1, span)?.as_number() != Some(0) {
                    self.step(span)?;
                    len += 1;
                }
                Ok(Image::number(len.into(), size))
            }
            _ => self.fail(
                span,
                format!("a constant calls the extern function `{name}`"),
            ),
        }
    }

    /// The text of the message of a panic.
    fn panic_text(&mut self, mut args: Vec<Image>, span: Span) -> String {
        args.truncate(1);
        let text = match self.sema.library_fn("panicking", "constant_message") {
            Ok(Some(format)) => self.run(format, args, span),
            Ok(None) => self.fail(span, "the library has no formatting"),
            Err(e) => Err(e.into()),
        };
        let text = text.and_then(|text| {
            let text = Place::behind(&text);
            self.load(text.address, text.len() as usize, span)
        });
        match text {
            Ok(text) => String::from_utf8_lossy(text.as_bytes()).into_owned(),
            Err(Stop::Error(failure)) => {
                let why = failure.error.message;
                format!("with a message that cannot be shown: {why}")
            }
            Err(_) => "with a message that cannot be shown".into(),
        }
    }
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

/// A number as an expression, in the way of the messages about overflows.
fn literal(kind: IntKind, value: i128) -> String {
    let (name, max) = (kind.name(), kind.max_val_u128() as i128);
    if value == max {
        format!("{name}::MAX")
    } else if kind.signed() && value == kind.min_val() {
        format!("{name}::MIN")
    } else if kind == IntKind::U128 {
        format!("{}_{name}", value as u128)
    } else {
        format!("{value}_{name}")
    }
}
