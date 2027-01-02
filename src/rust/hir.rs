//! Concrete, fully-typed High-Level IR produced by semantic analysis and
//! consumed by SSA lowering (`irgen`).

use alloc::borrow::Cow;
use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;
use core::hash::{Hash, Hasher};

use super::ast::{BinOpKind, UnaryOp};
use super::links::{Import, NativeLink};
use super::names;
use super::span::{Span, Texts};
use super::types::{Places, TY_UNIT, TypeId, TypeKind, TypeTable};
use crate::badc_codegen::ir::{AtomicRmwOp, MemOrder};
use crate::badc_codegen::simd;
use crate::hash::HashMap;
use crate::rust::call_kind::{Abi, CallKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FnId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExternFnId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GlobalId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VtableId(pub u32);

#[derive(Debug, Clone)]
pub struct HirVtable {
    pub id: VtableId,
    /// The type of the object's data.
    pub ty: TypeId,
    pub drop_fn: Option<FnId>,
    pub methods: Vec<Option<FnId>>,
    pub super_vtables: Vec<Option<VtableId>>,
}

/// The functions of the library that find the frames of the program.
#[derive(Debug, Clone)]
pub struct HirFrames {
    /// Returns the table of the frames with a number. The compiler writes its body.
    pub table: FnId,
    /// Stores the registers that its caller finds unchanged, for a backtrace.
    pub save: FnId,
    /// The names of functions in a backtrace. There are none in a program that shows none.
    pub names: BTreeMap<FnId, String>,
}

/// The functions of the library that take a panic from one frame to the next.
#[derive(Debug, Clone, Copy)]
pub struct HirUnwind {
    /// Leaves the frame of its caller, a function without a frame of its own.
    pub enter: FnId,
    /// Goes on with the panic after a cleanup.
    pub resume: FnId,
    /// Ends the program, for a panic that leaves a function whose ABI does not allow that.
    pub cannot_unwind: FnId,
}

#[derive(Debug, Clone)]
pub struct HirProgram {
    pub types: TypeTable,
    pub fns: Vec<HirFn>,
    pub extern_fns: Vec<HirExternFn>,
    pub globals: Vec<HirGlobal>,
    pub vtables: Vec<HirVtable>,
    pub entry_fn: Option<FnId>,
    /// The name of the crate if it has no function `main`, and no attribute `no_main`.
    pub lacks_main: Option<String>,
    pub panic_handler: Option<FnId>,
    pub file_asm: Vec<HirNakedAsm>,
    pub sources: Texts,
    /// Functions whose integer arithmetic panics on overflow.
    pub overflow_checked: BTreeSet<FnId>,
    /// The functions that report the failures that the program tests for.
    pub checks: BTreeMap<Check, FnId>,
    /// The statics for the parameters of `main`, their number and their address.
    pub args: Option<[GlobalId; 2]>,
    /// Without it a panic ends the program.
    pub unwind: Option<HirUnwind>,
    pub frames: Option<HirFrames>,
    /// Where the method's name is in calls that begin with something else, by their places.
    pub method_places: HashMap<Span, Span>,
    /// `core::panic::Location`
    pub location_ty: Option<TypeId>,
    /// The functions whose last parameter is the `Location` of their caller.
    pub tracked: BTreeSet<FnId>,
    pub native_links: Vec<Arc<NativeLink>>,
}

/// A failure of an operator for which the program tests at run time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Check {
    AddOverflow,
    SubOverflow,
    MulOverflow,
    DivOverflow,
    RemOverflow,
    NegOverflow,
    ShlOverflow,
    ShrOverflow,
    DivByZero,
    RemByZero,
    Bounds,
    AsyncResumed,
    AsyncPanicked,
    /// A pointer that is used is not aligned.
    Misaligned,
    /// A null pointer is used for an access.
    NullAccess,
    /// A null pointer becomes a reference.
    NullReference,
    /// `transmute` gives an enum that has no such value.
    InvalidEnum,
}

impl Check {
    pub const ALL: [Self; 17] = [
        Self::AddOverflow,
        Self::SubOverflow,
        Self::MulOverflow,
        Self::DivOverflow,
        Self::RemOverflow,
        Self::NegOverflow,
        Self::ShlOverflow,
        Self::ShrOverflow,
        Self::DivByZero,
        Self::RemByZero,
        Self::Bounds,
        Self::AsyncResumed,
        Self::AsyncPanicked,
        Self::Misaligned,
        Self::NullAccess,
        Self::NullReference,
        Self::InvalidEnum,
    ];

    pub fn overflow(op: BinOpKind) -> Self {
        match op {
            BinOpKind::Add => Self::AddOverflow,
            BinOpKind::Sub => Self::SubOverflow,
            BinOpKind::Mul => Self::MulOverflow,
            BinOpKind::Div => Self::DivOverflow,
            BinOpKind::Rem => Self::RemOverflow,
            BinOpKind::Shl => Self::ShlOverflow,
            BinOpKind::Shr => Self::ShrOverflow,
            _ => unreachable!("not a checked operator"),
        }
    }

    pub fn zero_divisor(op: BinOpKind) -> Self {
        match op {
            BinOpKind::Div => Self::DivByZero,
            _ => Self::RemByZero,
        }
    }

    /// Whether the failure is a panic, which can be caught. The others end the process.
    pub fn is_panic(self) -> bool {
        use Check as C;
        !matches!(
            self,
            C::Misaligned | C::NullAccess | C::NullReference | C::InvalidEnum
        )
    }

    /// The function in `core::panicking` for the failure, and the text it prints.
    pub fn function(self) -> (&'static str, &'static str) {
        match self {
            Self::AddOverflow => ("panic_const_add_overflow", "attempt to add with overflow"),
            Self::SubOverflow => (
                "panic_const_sub_overflow",
                "attempt to subtract with overflow",
            ),
            Self::MulOverflow => (
                "panic_const_mul_overflow",
                "attempt to multiply with overflow",
            ),
            Self::DivOverflow => (
                "panic_const_div_overflow",
                "attempt to divide with overflow",
            ),
            Self::RemOverflow => (
                "panic_const_rem_overflow",
                "attempt to calculate the remainder with overflow",
            ),
            Self::NegOverflow => (
                "panic_const_neg_overflow",
                "attempt to negate with overflow",
            ),
            Self::ShlOverflow => (
                "panic_const_shl_overflow",
                "attempt to shift left with overflow",
            ),
            Self::ShrOverflow => (
                "panic_const_shr_overflow",
                "attempt to shift right with overflow",
            ),
            Self::DivByZero => ("panic_const_div_by_zero", "attempt to divide by zero"),
            Self::RemByZero => (
                "panic_const_rem_by_zero",
                "attempt to calculate the remainder with a divisor of zero",
            ),
            Self::Bounds => ("panic_bounds_check", "index out of bounds"),
            Self::AsyncPanicked => (
                "panic_const_async_fn_resumed_panic",
                "`async fn` resumed after panicking",
            ),
            Self::AsyncResumed => (
                "panic_const_async_fn_resumed",
                "`async fn` resumed after completion",
            ),
            Self::Misaligned => (
                "panic_misaligned_pointer_dereference",
                "misaligned pointer dereference",
            ),
            Self::NullAccess => (
                "panic_null_pointer_dereference",
                "null pointer dereference occurred",
            ),
            Self::NullReference => (
                "panic_null_reference_constructed",
                "null reference produced",
            ),
            Self::InvalidEnum => (
                "panic_invalid_enum_construction",
                "trying to construct an enum from an invalid value",
            ),
        }
    }
}

/// How a value is written through a pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteBy {
    /// After it is complete, to a place with the alignment of its type.
    Copy,
    /// The same, to any address.
    Unaligned,
    /// Part by part: nothing else has access to the place.
    Parts,
    /// After it is complete, by accesses that all happen as written.
    Volatile,
}

/// How a value is read through a pointer, where `*pointer` would not do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadBy {
    /// From any address.
    Unaligned,
    /// By accesses that all happen as written.
    Volatile,
}

/// The name of a local, for debug information and messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalName {
    /// Of a variable of the program; see [`names::written`].
    Source(String),
    /// Of a temporary that the compiler adds.
    Temp(Cow<'static, str>),
}

impl LocalName {
    pub const fn temp(name: &'static str) -> Self {
        Self::Temp(Cow::Borrowed(name))
    }

    /// The name of a local of the syntax tree.
    pub fn of(name: &str) -> Self {
        if names::is_made(name) {
            Self::Temp(Cow::Owned(name.into()))
        } else {
            Self::Source(name.into())
        }
    }

    pub fn is_temp(&self, names: &[&str]) -> bool {
        matches!(self, Self::Temp(name) if names.contains(&&**name))
    }

    /// The name in the syntax tree.
    pub fn syntax(&self) -> &str {
        match self {
            Self::Source(name) => name,
            Self::Temp(name) => name,
        }
    }
}

impl fmt::Display for LocalName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Source(name) => f.write_str(names::written(name)),
            Self::Temp(name) => write!(f, "<{name}>"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct HirLocal {
    pub id: LocalId,
    pub name: LocalName,
    pub ty: TypeId,
    pub is_mut: bool,
    pub is_param: bool,
    pub lives: Lives,
    pub span: Span,
}

impl HirLocal {
    /// A parameter that the compiler adds.
    pub fn param(id: LocalId, name: &'static str, ty: TypeId) -> Self {
        Self {
            id,
            name: LocalName::temp(name),
            ty,
            is_mut: false,
            is_param: true,
            lives: Lives::Block,
            span: Span::DUMMY,
        }
    }
}

/// How long a variable lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lives {
    /// To the end of the block that declares it.
    #[default]
    Block,
    /// Like the temporaries of the statement around the block.
    Statement,
    /// Like the variables of the `let` around the block, which extends temporaries.
    Extended,
}

#[derive(Debug, Clone)]
pub struct HirAwaitPoint {
    pub fut_ty: TypeId,
    /// The parts of the body that need the place of the future.
    pub needed: Places,
    /// Drops the future, if that does something.
    pub drop_fn: Option<FnId>,
}

#[derive(Debug, Clone)]
pub struct HirAsyncMeta {
    pub state_ty: TypeId,
    pub self_local: LocalId,
    pub cx_local: LocalId,
    pub drop_fn: FnId,
    pub capture_locals: Vec<(LocalId, TypeId)>,
    /// The variables that it needs again after waiting, and the parts of the body that need
    /// their places.
    pub kept: Vec<(LocalId, Places)>,
    /// The parts of the body that need the captures.
    pub captured: Vec<Places>,
    /// The flags that are true while a variable has its value, each with that variable.
    pub guards: Vec<(LocalId, LocalId)>,
    pub await_points: Vec<HirAwaitPoint>,
    pub poll_enum_ty: TypeId,
    pub ready_variant_idx: u32,
    pub pending_variant_idx: u32,
    pub output_ty: TypeId,
    /// What drops the captures of a coroutine that was never resumed. It and the `cancel` blocks
    /// run when the coroutine is resumed without a context, which its destructor does.
    pub unresumed: HirBlock,
}

/// The states of a coroutine. It starts with 0, and waits at the place `i` in the state `i + 1`.
impl HirAsyncMeta {
    /// The state while it runs, which stays if a panic leaves it.
    pub fn running(&self) -> i64 {
        self.await_points.len() as i64 + 1
    }

    /// The state after its end.
    pub fn done(&self) -> i64 {
        self.running() + 1
    }
}

/// The name of a function or a static in the object file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkName {
    /// The name that the program gives, for other objects.
    Exported(String),
    /// The mangled path of an item of a library that other crates can use.
    Public(String),
    /// The path of the item. Other objects do not see the symbol.
    Internal(String),
}

impl LinkName {
    pub fn is_exported(&self) -> bool {
        matches!(self, Self::Exported(_))
    }

    /// Whether other objects see the symbol. Then the object has the item, used or not.
    pub fn is_external(&self) -> bool {
        !matches!(self, Self::Internal(_))
    }

    /// The symbol of an internal item has a number after a dot, so it differs from all others and
    /// from every identifier.
    fn symbol(&self, number: fmt::Arguments<'_>) -> String {
        match self {
            Self::Exported(name) | Self::Public(name) => name.clone(),
            Self::Internal(path) => format!("{path}.{number}"),
        }
    }
}

/// When the code generator puts a function into its callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Inline {
    #[default]
    Auto,
    Hint,
    Always,
    Never,
}

/// What a function is for its callers and for the code generator, apart from its types.
#[derive(Debug, Clone)]
pub struct FnHead {
    pub name: String,
    pub link_name: LinkName,
    /// The section of `#[link_section]`.
    pub link_section: Option<String>,
    pub call: CallKind,
    pub inline: Inline,
    pub is_cold: bool,
    /// A call with constant arguments is a constant, also outside of constants.
    pub is_promotable: bool,
}

impl FnHead {
    /// A function that only this program calls.
    pub fn internal(name: &str) -> Self {
        Self {
            name: name.into(),
            link_name: LinkName::Internal(name.into()),
            link_section: None,
            call: CallKind::default(),
            inline: Inline::Auto,
            is_cold: false,
            is_promotable: false,
        }
    }

    pub fn symbol(&self, id: FnId) -> String {
        self.link_name.symbol(format_args!("{}", id.0))
    }
}

#[derive(Debug, Clone)]
pub struct HirFn {
    pub id: FnId,
    /// Shared with the signature of the function.
    pub head: Arc<FnHead>,
    pub params: Vec<(LocalId, TypeId)>,
    pub ret: TypeId,
    pub locals: Vec<HirLocal>,
    pub body: HirBlock,
    pub cleanups: Vec<HirCleanup>,
    /// The ways out by `return`.
    pub returns: HirExits,
    pub async_meta: Option<HirAsyncMeta>,
    pub span: Span,
}

/// The ways out of a function, a block, or the turn of a loop on which values are dropped. Each
/// drops the values that are there, the last one first, and all that have the same ones left to
/// drop go on together.
#[derive(Debug, Clone, Default)]
pub struct HirExits {
    /// One that another one goes on with was made before it.
    pub list: Vec<HirExit>,
}

/// The index of a part of the ways out, which begins with the drop of one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExitId(pub u32);

#[derive(Debug, Clone)]
pub struct HirExit {
    /// Drops the value.
    pub block: HirBlock,
    /// How a panic in it drops the value that leaves.
    pub held: Option<HirHeld>,
    /// Goes on with that, or leaves.
    pub next: Option<ExitId>,
}

/// The index of one of the cleanups of a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CleanupId(pub u32);

/// What runs when a panic leaves the code in which this is in force.
#[derive(Debug, Clone)]
pub struct HirCleanup {
    pub block: HirBlock,
    /// What runs after that.
    pub outer: Option<CleanupId>,
    /// Whether a panic can leave code where it is in force.
    pub is_used: bool,
}

impl HirFn {
    pub fn symbol(&self) -> String {
        self.head.symbol(self.id)
    }

    pub fn without_body(id: FnId, head: Arc<FnHead>, ret: TypeId, span: Span) -> Self {
        Self {
            id,
            head,
            params: Vec::new(),
            ret,
            locals: Vec::new(),
            body: HirBlock {
                stmts: Vec::new(),
                tail: None,
                ty: ret,
                span,
            },
            cleanups: Vec::new(),
            returns: HirExits::default(),
            async_meta: None,
            span,
        }
    }

    pub fn has_body(&self) -> bool {
        !self.locals.is_empty() || !self.body.stmts.is_empty() || self.body.tail.is_some()
    }

    /// Moves the function out and leaves it without a body.
    pub fn take(&mut self) -> Self {
        let left = Self::without_body(self.id, Arc::clone(&self.head), self.ret, self.span);
        core::mem::replace(self, left)
    }

    /// The same, but leaves what its callers need.
    pub fn take_code(&mut self) -> Self {
        let params = self.params.clone();
        let f = self.take();
        self.params = params;
        f
    }
}

#[derive(Debug, Clone)]
pub struct HirExternFn {
    pub id: ExternFnId,
    pub name: String,
    pub import: Import,
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub call: CallKind,
    /// Whether it has the location of its caller as an additional last parameter.
    pub is_tracked: bool,
    /// Declared by the bundled library, whose functions the system provides.
    pub is_system: bool,
}

/// The bytes of a value, and which of them are more than numbers.
#[derive(Debug, Clone, Default)]
pub struct HirData {
    /// 0 where there is no value or an address.
    pub bytes: Vec<u8>,
    /// The addresses, in the order of their places.
    pub addresses: Vec<(usize, HirAddress)>,
    /// The bytes that have no value, as ranges in increasing order.
    pub unset: Vec<(usize, usize)>,
}

impl HirData {
    pub fn zero(len: usize) -> Self {
        Self {
            bytes: vec![0; len],
            ..Self::default()
        }
    }

    /// Whether all bytes have the value 0.
    pub fn is_zero(&self) -> bool {
        let is_plain = self.addresses.is_empty() && self.unset.is_empty();
        is_plain && self.bytes.iter().all(|&b| b == 0)
    }

    /// Calls `f` for each address in the value and in the objects that it refers to.
    pub fn each_address(&self, f: &mut dyn FnMut(&HirAddress)) {
        for (_, address) in &self.addresses {
            f(address);
            if let HirAddress::Object { object, .. } = address {
                object.data.each_address(f);
            }
        }
    }
}

impl HirData {
    /// Whether the same bytes have no value, also in the objects that equal data refers to.
    fn has_gaps_of(&self, other: &Self) -> bool {
        let mut addresses = self.addresses.iter().zip(&other.addresses);
        self.unset == other.unset
            && addresses.all(|((_, a), (_, b))| match (a, b) {
                (HirAddress::Object { object: a, .. }, HirAddress::Object { object: b, .. }) => {
                    Arc::ptr_eq(a, b) || a.data.has_gaps_of(&b.data)
                }
                _ => true,
            })
    }
}

/// Data is equal if it is so in the program, which has zeros where there is no value. A constant
/// that reads it tells the two apart.
impl PartialEq for HirData {
    fn eq(&self, other: &Self) -> bool {
        (&self.bytes, &self.addresses) == (&other.bytes, &other.addresses)
    }
}
impl Eq for HirData {}
impl Hash for HirData {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (&self.bytes, &self.addresses).hash(state);
    }
}

/// An address in data.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HirAddress {
    Global {
        id: GlobalId,
        addend: i64,
    },
    /// In a value without a name.
    Object {
        object: Arc<HirObject>,
        addend: i64,
    },
    Fn(FnId),
    ExternFn(ExternFnId),
    Vtable(VtableId),
}

/// A value in the data of the program.
#[derive(Debug, Clone)]
pub struct HirObject {
    pub data: HirData,
    pub align: usize,
    /// The program can change it, so that it is equal to no other one.
    pub is_mutable: bool,
}

impl PartialEq for HirObject {
    fn eq(&self, other: &Self) -> bool {
        let is_fixed = !self.is_mutable && !other.is_mutable;
        let is_equal = || (self.align, &self.data) == (other.align, &other.data);
        core::ptr::eq(self, other) || is_fixed && is_equal()
    }
}
impl Eq for HirObject {}
impl Hash for HirObject {
    /// Takes a part of the contents, so that the time does not grow with them.
    fn hash<H: Hasher>(&self, state: &mut H) {
        let addresses = &self.data.addresses;
        (self.sample(), addresses.len()).hash(state);
        for (at, address) in addresses.iter().take(8) {
            at.hash(state);
            match address {
                HirAddress::Object { object, addend } => (object.sample(), addend).hash(state),
                other => other.hash(state),
            }
        }
    }
}

impl HirObject {
    /// The alignment, the size, and the first and the last bytes.
    fn sample(&self) -> impl Hash {
        const PART: usize = 64;
        let bytes = &self.data.bytes[..];
        let last = &bytes[bytes.len().saturating_sub(PART)..];
        let first = &bytes[..bytes.len().min(PART)];
        (self.align, bytes.len(), first, last)
    }

    /// Whether it can have the place of a string literal.
    pub fn is_literal(&self) -> bool {
        let HirData {
            bytes, addresses, ..
        } = &self.data;
        !self.is_mutable && self.align == 1 && addresses.is_empty() && !bytes.is_empty()
    }

    /// A value of the type `ty` that nothing changes.
    pub fn fixed(types: &TypeTable, ty: TypeId, data: HirData) -> Arc<Self> {
        Arc::new(Self {
            data,
            align: types.align_of(ty).max(1) as usize,
            is_mutable: false,
        })
    }

    /// The value of `core::panic::Location`, which is the type `ty`, for a place in a file.
    pub fn location(
        types: &TypeTable,
        ty: TypeId,
        file: &str,
        line: u32,
        column: u32,
    ) -> Arc<Self> {
        let mut data = HirData::zero(types.size_of(ty) as usize);
        let word = types.word().size();
        if let TypeKind::Struct(s) = types.get(ty) {
            for f in &s.fields {
                let at = f.offset as usize;
                let mut put = |at: usize, value: &[u8]| {
                    data.bytes[at..at + value.len()].copy_from_slice(value);
                };
                match f.name.as_str() {
                    "file_" => {
                        put(at + word, &(file.len() as u64).to_le_bytes()[..word]);
                        data.addresses.push((at, HirAddress::c_text(file)));
                    }
                    "line_" => put(at, &line.to_le_bytes()),
                    "col_" => put(at, &column.to_le_bytes()),
                    _ => {}
                }
            }
        }
        Self::fixed(types, ty, data)
    }
}

impl HirAddress {
    /// The address of bytes that nothing changes.
    pub fn bytes(bytes: Vec<u8>) -> Self {
        let data = HirData {
            bytes,
            ..HirData::default()
        };
        let object = HirObject {
            data,
            align: 1,
            is_mutable: false,
        };
        Self::Object {
            object: Arc::new(object),
            addend: 0,
        }
    }

    /// The address of a text with a zero at its end.
    fn c_text(text: &str) -> Self {
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(0);
        Self::bytes(bytes)
    }
}

/// The first value of a static.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HirGlobalInit {
    /// Not evaluated yet, or dropped because nothing refers to the static.
    Missing,
    Zero,
    Value(Arc<HirObject>),
}

impl HirGlobalInit {
    pub fn of(object: Arc<HirObject>) -> Self {
        match object.data.is_zero() {
            true => Self::Zero,
            false => Self::Value(object),
        }
    }
}

/// A first value that is equal only to those with values in the same bytes: a constant can read
/// it.
#[derive(Debug, Clone)]
pub struct ExactInit(pub HirGlobalInit);

impl PartialEq for ExactInit {
    fn eq(&self, other: &Self) -> bool {
        let has_same_gaps = match (&self.0, &other.0) {
            (HirGlobalInit::Value(a), HirGlobalInit::Value(b)) => a.data.has_gaps_of(&b.data),
            _ => true,
        };
        has_same_gaps && self.0 == other.0
    }
}
impl Eq for ExactInit {}

/// Values that differ only in what has no value have the same hash.
impl core::hash::Hash for ExactInit {
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

/// What `#[link_section]` says about a static.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placement {
    /// With the other data.
    Data,
    Section(String),
}

/// Where the memory of a static is.
#[derive(Debug, Clone)]
pub enum HirGlobalDef {
    /// In another object.
    Extern(Import),
    Here {
        link_name: LinkName,
        /// Kept although nothing refers to it.
        is_used: bool,
        placement: Placement,
        init: HirGlobalInit,
    },
}

#[derive(Debug, Clone)]
pub struct HirGlobal {
    pub id: GlobalId,
    pub name: String,
    pub ty: TypeId,
    pub is_mut: bool,
    pub is_thread_local: bool,
    /// The compiler made it, and nothing tells it from another one with the same value.
    pub is_made: bool,
    pub def: HirGlobalDef,
    pub span: Span,
}

impl HirGlobal {
    /// Constant data that the compiler makes.
    pub fn constant(id: GlobalId, what: &str, ty: TypeId, init: HirGlobalInit, span: Span) -> Self {
        Self {
            id,
            name: what.into(),
            ty,
            is_mut: false,
            is_thread_local: false,
            is_made: true,
            def: HirGlobalDef::Here {
                link_name: LinkName::Internal(what.into()),
                is_used: false,
                placement: Placement::Data,
                init,
            },
            span,
        }
    }

    pub fn symbol(&self) -> String {
        match &self.def {
            HirGlobalDef::Extern(import) => import.symbol.clone(),
            HirGlobalDef::Here { link_name, .. } => {
                link_name.symbol(format_args!("s{}", self.id.0))
            }
        }
    }

    pub fn is_extern(&self) -> bool {
        matches!(self.def, HirGlobalDef::Extern(_))
    }

    pub fn init(&self) -> Option<&HirGlobalInit> {
        match &self.def {
            HirGlobalDef::Extern(_) => None,
            HirGlobalDef::Here { init, .. } => Some(init),
        }
    }

    pub fn init_mut(&mut self) -> Option<&mut HirGlobalInit> {
        match &mut self.def {
            HirGlobalDef::Extern(_) => None,
            HirGlobalDef::Here { init, .. } => Some(init),
        }
    }

    /// Whether the static is a part of the program, which gives it its value.
    pub fn has_value(&self) -> bool {
        !matches!(self.init(), None | Some(HirGlobalInit::Missing))
    }

    /// Whether the object has the static although no function of the program refers to it.
    pub fn is_root(&self) -> bool {
        match &self.def {
            HirGlobalDef::Extern(_) => false,
            HirGlobalDef::Here {
                link_name, is_used, ..
            } => link_name.is_external() || *is_used,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HirBlock {
    pub stmts: Vec<HirStmt>,
    pub tail: Option<Box<HirExpr>>,
    pub ty: TypeId,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum HirStmt {
    Let {
        pat: Box<HirPat>,
        init: Option<Box<HirExpr>>,
        span: Span,
    },
    Expr {
        expr: HirExpr,
        span: Span,
    },
    LetElse(Box<HirLetElse>),
    /// From here on, in the order of evaluation, a panic runs this.
    Cleanup(Option<CleanupId>),
}

/// `let pat = init else { otherwise };`.
#[derive(Debug, Clone)]
pub struct HirLetElse {
    pub pat: HirPat,
    pub init: HirExpr,
    pub otherwise: HirBlock,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct HirMatchArm {
    pub pat: HirPat,
    pub guard: Option<HirExpr>,
    pub body: HirExpr,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct HirPat {
    pub kind: HirPatKind,
    pub ty: TypeId,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct HirIntRangePat {
    pub lo: i128,
    pub hi: i128,
    pub inclusive: bool,
}

#[derive(Debug, Clone)]
pub struct HirEnumVariantPat {
    pub variant_idx: usize,
    pub fields: Vec<(usize, HirPat)>,
}

#[derive(Debug, Clone)]
pub struct HirSlicePat {
    pub prefix: Vec<HirPat>,
    pub rest: HirRest,
    pub suffix: Vec<HirPat>,
}

/// What a slice pattern has between its first and its last elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirRest {
    /// Nothing: it matches one length only.
    Absent,
    /// `..`
    Unnamed,
    /// `name @ ..`
    Named { local: LocalId, by: BindBy },
}

/// The number of a block or a loop that `break` or `continue` names. No other one of the program
/// has the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LabelId(pub u32);

/// What a name in a pattern gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindBy {
    /// The part that it matches.
    Value,
    /// A reference to the part.
    Ref,
    /// A reference that the arm only uses to drop the part.
    Dropped,
    /// A reference for the guard of the arm. Once that holds, the part moves into the variable with
    /// this number (Reference, `expr.match.guard.value`).
    Guarded(LocalId),
}

impl BindBy {
    pub fn is_ref(self) -> bool {
        self != BindBy::Value
    }
}

#[derive(Debug, Clone)]
pub enum HirPatKind {
    Wildcard,
    Binding {
        local: LocalId,
        by: BindBy,
        subpat: Option<Box<HirPat>>,
    },
    IntLit(i128),
    FloatLit(f64),
    BoolLit(bool),
    StrLit(String),
    ByteStrLit(Vec<u8>),
    IntRange(Box<HirIntRangePat>),
    FloatRange {
        lo: f64,
        hi: f64,
        inclusive: bool,
    },
    EnumVariant(Box<HirEnumVariantPat>),
    Struct {
        fields: Vec<(usize, HirPat)>,
    },
    Tuple {
        elems: Vec<(usize, HirPat)>,
    },
    Array {
        elems: Vec<(usize, HirPat)>,
    },
    Slice(Box<HirSlicePat>),
    Deref(Box<HirPat>),
    /// Matches what `deref` returns for a reference to the place.
    Overloaded {
        deref: FnId,
        pat: Box<HirPat>,
    },
    Or(Vec<HirPat>),
}

impl HirPat {
    /// Calls `f` for the patterns that this one consists of.
    pub fn each_part<'a>(&'a self, f: &mut dyn FnMut(&'a HirPat)) {
        match &self.kind {
            HirPatKind::Binding { subpat, .. } => subpat.iter().for_each(|p| f(p)),
            HirPatKind::EnumVariant(v) => v.fields.iter().for_each(|(_, p)| f(p)),
            HirPatKind::Struct { fields: ps }
            | HirPatKind::Tuple { elems: ps }
            | HirPatKind::Array { elems: ps } => ps.iter().for_each(|(_, p)| f(p)),
            HirPatKind::Slice(s) => s.prefix.iter().chain(&s.suffix).for_each(f),
            HirPatKind::Deref(p) | HirPatKind::Overloaded { pat: p, .. } => f(p),
            HirPatKind::Or(ps) => ps.iter().for_each(f),
            HirPatKind::Wildcard
            | HirPatKind::IntLit(_)
            | HirPatKind::FloatLit(_)
            | HirPatKind::BoolLit(_)
            | HirPatKind::StrLit(_)
            | HirPatKind::ByteStrLit(_)
            | HirPatKind::IntRange(_)
            | HirPatKind::FloatRange { .. } => {}
        }
    }

    pub fn each_part_mut(&mut self, f: &mut dyn FnMut(&mut HirPat)) {
        match &mut self.kind {
            HirPatKind::Binding { subpat, .. } => subpat.iter_mut().for_each(|p| f(p)),
            HirPatKind::EnumVariant(v) => v.fields.iter_mut().for_each(|(_, p)| f(p)),
            HirPatKind::Struct { fields: ps }
            | HirPatKind::Tuple { elems: ps }
            | HirPatKind::Array { elems: ps } => ps.iter_mut().for_each(|(_, p)| f(p)),
            HirPatKind::Slice(s) => s.prefix.iter_mut().chain(&mut s.suffix).for_each(f),
            HirPatKind::Deref(p) | HirPatKind::Overloaded { pat: p, .. } => f(p),
            HirPatKind::Or(ps) => ps.iter_mut().for_each(f),
            HirPatKind::Wildcard
            | HirPatKind::IntLit(_)
            | HirPatKind::FloatLit(_)
            | HirPatKind::BoolLit(_)
            | HirPatKind::StrLit(_)
            | HirPatKind::ByteStrLit(_)
            | HirPatKind::IntRange(_)
            | HirPatKind::FloatRange { .. } => {}
        }
    }

    /// Calls `f` for the pattern and all patterns inside it.
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a HirPat)) {
        f(self);
        self.each_part(&mut |p| p.walk(f));
    }

    pub fn walk_mut(&mut self, f: &mut dyn FnMut(&mut HirPat)) {
        f(self);
        self.each_part_mut(&mut |p| p.walk_mut(f));
    }

    /// The patterns without alternatives that this one stands for, in their order.
    pub fn alternatives(&self) -> Vec<HirPat> {
        let mut count = 0;
        self.walk(&mut |p| {
            if let HirPatKind::Or(ps) = &p.kind
                && count == 0
            {
                count = ps.len();
            }
        });
        if count == 0 {
            return vec![self.clone()];
        }
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let (mut own, mut is_chosen) = (self.clone(), false);
            own.walk_mut(&mut |p| {
                if let HirPatKind::Or(ps) = &mut p.kind
                    && !is_chosen
                {
                    is_chosen = true;
                    *p = ps.swap_remove(i);
                }
            });
            out.append(&mut own.alternatives());
        }
        out
    }

    /// The variables that the pattern declares, in the order of the source. Its alternatives
    /// declare the same ones.
    pub fn variables(&self) -> Vec<LocalId> {
        fn add(local: LocalId, by: BindBy, found: &mut Vec<LocalId>) {
            let after = match by {
                BindBy::Guarded(value) => Some(value),
                BindBy::Value | BindBy::Ref | BindBy::Dropped => None,
            };
            for local in [Some(local), after].into_iter().flatten() {
                if !found.contains(&local) {
                    found.push(local);
                }
            }
        }
        fn collect(p: &HirPat, found: &mut Vec<LocalId>) {
            match &p.kind {
                HirPatKind::Binding { local, by, .. } => add(*local, *by, found),
                HirPatKind::Slice(s) => {
                    s.prefix.iter().for_each(|p| collect(p, found));
                    if let HirRest::Named { local, by } = s.rest {
                        add(local, by, found);
                    }
                    return s.suffix.iter().for_each(|p| collect(p, found));
                }
                _ => {}
            }
            p.each_part(&mut |p| collect(p, found));
        }
        let mut found = Vec::new();
        collect(self, &mut found);
        found
    }

    /// Replaces what the names that get a value after a guard are bound to before it by plain
    /// references. The result are these variables, each with that for the value.
    pub fn take_guarded(&mut self) -> Vec<(LocalId, LocalId)> {
        let mut found = Vec::new();
        let mut take = |local: LocalId, by: &mut BindBy| {
            if let BindBy::Guarded(value) = *by {
                *by = BindBy::Ref;
                if !found.contains(&(local, value)) {
                    found.push((local, value));
                }
            }
        };
        self.walk_mut(&mut |p| match &mut p.kind {
            HirPatKind::Binding { local, by, .. } => take(*local, by),
            HirPatKind::Slice(s) => {
                if let HirRest::Named { local, by } = &mut s.rest {
                    take(*local, by);
                }
            }
            _ => {}
        });
        found
    }

    /// The pattern that matches the same values and declares nothing.
    pub fn without_names(&self) -> HirPat {
        let mut p = self.clone();
        p.walk_mut(&mut |p| {
            while let HirPatKind::Binding { subpat, .. } = &mut p.kind {
                match subpat.take() {
                    Some(s) => *p = *s,
                    None => p.kind = HirPatKind::Wildcard,
                }
            }
            if let HirPatKind::Slice(s) = &mut p.kind
                && let HirRest::Named { .. } = s.rest
            {
                s.rest = HirRest::Unnamed;
            }
        });
        p
    }

    /// Whether the form of the pattern tells that it matches all values.
    pub fn always_matches(&self) -> bool {
        match &self.kind {
            HirPatKind::Wildcard => true,
            HirPatKind::Binding { subpat, .. } => subpat.iter().all(|p| p.always_matches()),
            HirPatKind::Struct { fields: ps } | HirPatKind::Tuple { elems: ps } => {
                ps.iter().all(|(_, p)| p.always_matches())
            }
            HirPatKind::Deref(p) => p.always_matches(),
            _ => false,
        }
    }

    /// Whether names of the pattern refer to the value itself or to a part of it, so that something
    /// can keep the address.
    pub fn borrows(&self) -> bool {
        let mut found = match &self.kind {
            HirPatKind::Binding { by, .. } => by.is_ref() && *by != BindBy::Dropped,
            HirPatKind::Slice(s) => matches!(s.rest, HirRest::Named { by, .. } if by.is_ref()),
            HirPatKind::Overloaded { .. } => true,
            // The target is a value of its own.
            HirPatKind::Deref(_) => return false,
            _ => false,
        };
        self.each_part(&mut |p| found = found || p.borrows());
        found
    }

    /// Whether `f` holds for the pattern or for one inside it.
    pub fn any(&self, f: &mut dyn FnMut(&HirPat) -> bool) -> bool {
        let mut found = false;
        self.walk(&mut |p| found = found || f(p));
        found
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinIntOp {
    WrappingAdd,
    WrappingSub,
    WrappingMul,
    /// These two move an address inside of what it belongs to, or to the end of that.
    OffsetAdd,
    OffsetSub,
    /// The distance, which the type can hold.
    OffsetMul,
    SaturatingAdd,
    SaturatingSub,
    Min,
    Max,
    CountOnes,
    LeadingZeros,
    TrailingZeros,
    SwapBytes,
    RotateLeft,
    RotateRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinFloatOp {
    Abs,
    Sqrt,
    Floor,
    Ceil,
    Trunc,
    ToBits,
    FromBits,
}

/// An access to memory that other threads can access at the same time, or a limit for the order
/// of accesses.
#[derive(Debug, Clone)]
pub enum HirAtomic {
    Load {
        ptr: Box<HirExpr>,
    },
    Store {
        ptr: Box<HirExpr>,
        value: Box<HirExpr>,
    },
    /// Replaces the value in memory; the result is that value.
    Update {
        op: AtomicRmwOp,
        ptr: Box<HirExpr>,
        value: Box<HirExpr>,
    },
    /// Stores `new` if the value in memory, which is the result, is `old`.
    CompareExchange {
        ptr: Box<HirExpr>,
        old: Box<HirExpr>,
        new: Box<HirExpr>,
    },
    Fence,
}

#[derive(Debug, Clone)]
pub struct HirExpr {
    pub kind: HirExprKind,
    pub ty: TypeId,
    pub span: Span,
}

impl HirExpr {
    pub fn is_call(&self) -> bool {
        use HirExprKind::*;
        matches!(
            self.kind,
            CallDirect { .. } | CallExtern { .. } | CallIndirect(_) | Catch(_)
        )
    }

    pub fn int(value: i128, ty: TypeId, span: Span) -> HirExpr {
        HirExpr {
            kind: HirExprKind::IntLit(value),
            ty,
            span,
        }
    }

    /// Address and size arithmetic: `lhs op rhs` with a wrapping `op`.
    pub fn wrapping(op: BuiltinIntOp, lhs: HirExpr, rhs: HirExpr) -> HirExpr {
        let (ty, span) = (lhs.ty, lhs.span);
        HirExpr {
            kind: HirExprKind::BuiltinInt {
                op,
                lhs: Box::new(lhs),
                rhs: Some(Box::new(rhs)),
            },
            ty,
            span,
        }
    }

    /// Whether `f` holds for the expression or for one inside it.
    pub fn any(&self, f: &mut dyn FnMut(&HirExpr) -> bool) -> bool {
        if f(self) {
            return true;
        }
        let mut found = false;
        self.each_part(&mut |part| {
            found = found
                || match part {
                    HirPart::Expr(e) => e.any(f),
                    HirPart::Block(b) => b.any(f),
                    HirPart::Pat(_) | HirPart::Held(_) => false,
                };
        });
        found
    }

    /// Whether the evaluation may write to memory that existed before it.
    pub fn may_write(&self) -> bool {
        use HirExprKind as K;
        match &self.kind {
            K::Unit
            | K::IntLit(_)
            | K::FloatLit(_)
            | K::BoolLit(_)
            | K::CharLit(_)
            | K::SizeOf(_)
            | K::AlignOf(_)
            | K::StrLit(_)
            | K::ByteStrLit(_)
            | K::Local(_)
            | K::Global(_)
            | K::FnRef(_)
            | K::ExternFnRef(_)
            | K::Value(_)
            | K::VaStart
            | K::CompilerFence
            | K::SpinLoop
            | K::MemoryPages(None)
            | K::CallerLocation => false,
            K::Unary { expr, .. }
            | K::Cast { expr }
            | K::Transmute(expr)
            | K::UnsizeToDyn { expr, .. }
            | K::DynUpcast { expr, .. }
            | K::Field { base: expr, .. }
            | K::UnionField { base: expr, .. }
            | K::UnionInit(expr)
            | K::ArrayRepeat { value: expr, .. }
            | K::ArrayToSlice {
                array_ptr: expr, ..
            }
            | K::SliceLen(expr)
            | K::SlicePtr(expr)
            | K::Discriminant(expr)
            | K::Scope(expr)
            | K::Extended(expr)
            | K::Move(expr) => expr.may_write(),
            K::Binary { lhs, rhs, .. }
            | K::Index {
                base: lhs,
                index: rhs,
            }
            | K::MakeSlice { ptr: lhs, len: rhs } => lhs.may_write() || rhs.may_write(),
            K::BuiltinInt { lhs, rhs, .. } => {
                lhs.may_write() || rhs.as_ref().is_some_and(|e| e.may_write())
            }
            K::BuiltinFloat { value, .. } => value.may_write(),
            K::Simd(s) => simd::get(s.op).writes_memory() || s.args.iter().any(HirExpr::may_write),
            K::CompareBytes(args) => args.iter().any(HirExpr::may_write),
            K::TupleInit(elems) | K::ArrayInit(elems) => elems.iter().any(HirExpr::may_write),
            K::StructInit { fields } => fields.iter().any(|(_, e)| e.may_write()),
            K::EnumInit(init) => init.fields.iter().any(|(_, e)| e.may_write()),
            _ => true,
        }
    }

    /// Whether the expression denotes a place.
    pub fn is_place(&self) -> bool {
        matches!(
            self.kind,
            HirExprKind::Local(_)
                | HirExprKind::Global(_)
                | HirExprKind::Field { .. }
                | HirExprKind::UnionField { .. }
                | HirExprKind::Index { .. }
                | HirExprKind::Unary {
                    op: UnaryOp::Deref,
                    ..
                }
        )
    }

    /// Where the value of the expression is after its evaluation.
    pub fn source(&self, types: &TypeTable) -> Source {
        match &self.kind {
            HirExprKind::Local(_)
            | HirExprKind::Global(_)
            | HirExprKind::Unary {
                op: UnaryOp::Deref, ..
            }
            | HirExprKind::PtrRead {
                how: ReadBy::Unaligned,
                ..
            } => Source::Place,
            HirExprKind::Move(_) => Source::Moved,
            HirExprKind::Value(_) => Source::Constant,
            HirExprKind::Field { base: expr, .. }
            | HirExprKind::UnionField { base: expr, .. }
            | HirExprKind::Index { base: expr, .. }
            | HirExprKind::Cast { expr }
            | HirExprKind::Transmute(expr)
            | HirExprKind::Scope(expr)
            | HirExprKind::Extended(expr) => expr.source(types),
            HirExprKind::Block(block) => block.source(types),
            _ => Source::Own,
        }
    }

    /// Whether the place can have less alignment than its type needs, as a part of a packed
    /// struct or union.
    pub fn is_packed(&self, types: &TypeTable) -> bool {
        match &self.kind {
            HirExprKind::Field { base, .. } | HirExprKind::UnionField { base, .. } => {
                types.packed_align(base.ty).is_some() || base.is_packed(types)
            }
            HirExprKind::Index { base, .. } => base.is_packed(types),
            _ => false,
        }
    }

    /// What the memory of the value is a part of.
    pub fn extent(&self, types: &TypeTable) -> Extent {
        if matches!(self.source(types), Source::Own | Source::Constant) {
            return Extent::Whole;
        }
        match &self.kind {
            HirExprKind::Unary {
                op: UnaryOp::Deref,
                expr,
            } => {
                let is_raw = |e: &HirExpr| matches!(types.get(e.ty), TypeKind::Ptr { .. });
                // `ptr::read` makes a reference of its pointer.
                let is_cast = matches!(&expr.kind, HirExprKind::Cast { expr } if is_raw(expr));
                match is_cast || is_raw(expr) {
                    true => Extent::Unknown,
                    false => Extent::Reference,
                }
            }
            HirExprKind::Field { base, .. } | HirExprKind::Index { base, .. } => {
                let is_part = types.size_of(base.ty) != types.size_of(self.ty);
                match base.extent(types) {
                    Extent::Whole if is_part => Extent::Part,
                    extent => extent,
                }
            }
            HirExprKind::Move(expr)
            | HirExprKind::Cast { expr }
            | HirExprKind::Transmute(expr)
            | HirExprKind::Scope(expr)
            | HirExprKind::Extended(expr) => expr.extent(types),
            HirExprKind::Block(block) => match &block.tail {
                Some(tail) => tail.extent(types),
                None => Extent::Whole,
            },
            HirExprKind::PtrRead { .. } | HirExprKind::UnionField { .. } => Extent::Unknown,
            _ => Extent::Whole,
        }
    }
}

impl HirBlock {
    /// Where the value of the block is. Its own variables end with it.
    pub fn source(&self, types: &TypeTable) -> Source {
        let declares = |s: &HirStmt| !matches!(s, HirStmt::Expr { .. } | HirStmt::Cleanup(_));
        match &self.tail {
            Some(e) if !self.stmts.iter().any(declares) => e.source(types),
            _ => Source::Own,
        }
    }
}

/// The memory with the value of an evaluated expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Memory for this value alone.
    Own,
    /// A place that nothing reads before it is assigned again.
    Moved,
    /// A place that keeps its value.
    Place,
    /// Data that nobody may write.
    Constant,
}

/// What the memory of a value is a part of, as far as it can overlap that of another value with
/// the same type in part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extent {
    /// Of nothing: it is a variable, a temporary value, or a constant.
    Whole,
    /// Of a variable.
    Part,
    /// Of something behind a reference or in a box.
    Reference,
    /// Of anything: it is behind a raw pointer, or in a field of a union, which others overlap.
    Unknown,
}

impl Extent {
    /// Whether two values with the same type are in the same place or do not overlap.
    pub fn is_apart_from(self, other: Self) -> bool {
        match (self, other) {
            (Self::Whole, _) | (_, Self::Whole) => true,
            (Self::Unknown, _) => false,
            _ => self == other,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HirMatch {
    pub scrutinee: Box<HirExpr>,
    pub arms: Vec<HirMatchArm>,
    pub drop_before_else: bool,
}

#[derive(Debug, Clone)]
pub struct HirCallIndirect {
    pub callee: Box<HirExpr>,
    pub args: Vec<HirExpr>,
}

#[derive(Debug, Clone)]
pub struct HirDynMethodCall {
    pub abi: Abi,
    /// The pointer to the object, or before the drops stage the object, if the call takes it.
    pub receiver: Box<HirExpr>,
    pub slot: usize,
    pub args: Vec<HirExpr>,
    pub self_param_ty: TypeId,
    pub param_tys: Vec<TypeId>,
    pub ret_ty: TypeId,
}

#[derive(Debug, Clone)]
pub struct HirEnumInit {
    pub variant_idx: usize,
    pub fields: Vec<(usize, HirExpr)>,
}

#[derive(Debug, Clone)]
pub struct HirAwait {
    pub into_fut: Box<HirExpr>,
    /// What drops the values in scope when the coroutine is dropped while it waits here.
    pub cancel: HirBlock,
    pub fut_ty: TypeId,
    pub poll_fn: FnId,
    pub poll_ret_ty: TypeId,
    pub await_idx: u32,
}

/// A block that `break` can leave.
#[derive(Debug, Clone)]
pub struct HirLabeled {
    pub label: LabelId,
    pub block: HirBlock,
    pub breaks: HirExits,
}

#[derive(Debug, Clone)]
pub struct HirLoop {
    pub label: LabelId,
    pub body: HirBlock,
    pub breaks: HirExits,
    pub continues: HirExits,
}

/// A value that is kept while the block `last` runs.
#[derive(Debug, Clone)]
pub struct HirThen {
    pub value: HirExpr,
    pub last: HirBlock,
    pub held: Option<HirHeld>,
}

/// How a panic drops the value that is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HirHeld {
    pub drop_fn: FnId,
    /// What is in force after the block. A panic in it runs the cleanups up to this one, then
    /// drops the value, and goes on with this one.
    pub until: Option<CleanupId>,
}

#[derive(Debug, Clone)]
pub struct HirLet {
    pub pat: HirPat,
    pub scrutinee: HirExpr,
    /// What runs after a match, in the scope of the names.
    pub then: HirBlock,
}

/// The code of a naked function or of the file.
#[derive(Debug, Clone)]
pub struct HirNakedAsm {
    pub template: String,
    pub sym_fns: Vec<FnId>,
    pub sym_globals: Vec<GlobalId>,
}

/// An instruction on vectors.
#[derive(Debug, Clone)]
pub struct HirSimd {
    /// The row of the tables in `badc_codegen::simd`.
    pub op: u32,
    pub imm: Option<u8>,
    /// Evaluated in this order.
    pub args: Vec<HirExpr>,
    /// The operands of the instruction, by their positions in `args`.
    pub order: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct HirInlineAsm {
    pub template: String,
    pub operands: Vec<HirAsmOperand>,
    pub labels: Vec<HirBlock>,
    pub sym_fns: Vec<FnId>,
    pub sym_globals: Vec<GlobalId>,
    pub clobber_regs: u32,
    pub clobber_fp_regs: u32,
    pub clobber_memory: bool,
    pub volatile: bool,
    pub noreturn: bool,
}

#[derive(Debug, Clone)]
pub enum HirExprKind {
    Unit,
    IntLit(i128),
    FloatLit(f64),
    BoolLit(bool),
    CharLit(u32),
    SizeOf(TypeId),
    AlignOf(TypeId),
    StrLit(String),
    ByteStrLit(Vec<u8>),
    Local(LocalId),
    Global(GlobalId),
    /// The value of a place that nothing reads before it is assigned again, which the
    /// elaboration of drops finds.
    Move(Box<HirExpr>),
    FnRef(FnId),
    ExternFnRef(ExternFnId),
    /// A value that is known. Its bytes are as many as the type has.
    Value(Arc<HirObject>),
    /// The `Location` of the caller in a function that is `tracked`, else of the expression.
    CallerLocation,
    /// The variable arguments of a C-variadic function, as a `VaList`.
    VaStart,
    /// Takes the next one from the `VaList` that the reference points to.
    VaArg(Box<HirExpr>),
    Block(Box<HirBlock>),
    Labeled(Box<HirLabeled>),
    If {
        cond: Box<HirExpr>,
        then_blk: Box<HirBlock>,
        else_expr: Option<Box<HirExpr>>,
    },
    Match(Box<HirMatch>),
    Loop(Box<HirLoop>),
    /// The jumps run the part of the ways out `exit` first, which is one of what they leave.
    Break {
        label: LabelId,
        value: Option<Box<HirExpr>>,
        exit: Option<ExitId>,
    },
    Continue {
        label: LabelId,
        exit: Option<ExitId>,
    },
    Return {
        value: Option<Box<HirExpr>>,
        exit: Option<ExitId>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<HirExpr>,
    },
    Binary {
        op: BinOpKind,
        lhs: Box<HirExpr>,
        rhs: Box<HirExpr>,
    },
    Assign {
        lhs: Box<HirExpr>,
        rhs: Box<HirExpr>,
    },
    CompoundAssign {
        op: BinOpKind,
        lhs: Box<HirExpr>,
        rhs: Box<HirExpr>,
    },
    Cast {
        expr: Box<HirExpr>,
    },
    CallDirect {
        callee: FnId,
        args: Vec<HirExpr>,
    },
    CallExtern {
        callee: ExternFnId,
        args: Vec<HirExpr>,
    },
    CallIndirect(Box<HirCallIndirect>),
    UnsizeToDyn {
        expr: Box<HirExpr>,
        vtable: VtableId,
    },
    DynUpcast {
        expr: Box<HirExpr>,
        vtable_slot: usize,
    },
    Transmute(Box<HirExpr>),
    DynMethodCall(Box<HirDynMethodCall>),
    StructInit {
        fields: Vec<(usize, HirExpr)>,
    },
    /// A union with the value of one of its fields.
    UnionInit(Box<HirExpr>),
    EnumInit(Box<HirEnumInit>),
    TupleInit(Vec<HirExpr>),
    ArrayInit(Vec<HirExpr>),
    ArrayRepeat {
        value: Box<HirExpr>,
        len: u64,
    },
    /// The field of a struct, a tuple, or an enum with one variant.
    Field {
        base: Box<HirExpr>,
        field_idx: usize,
    },
    UnionField {
        base: Box<HirExpr>,
        field_idx: usize,
    },
    /// An element of an array or a slice.
    Index {
        base: Box<HirExpr>,
        index: Box<HirExpr>,
    },
    /// Convert `&[T; N]` / `&mut [T; N]` into fat slice `&[T]` / `&mut [T]`.
    ArrayToSlice {
        array_ptr: Box<HirExpr>,
        len: u64,
    },
    /// Construct a fat slice `&[T]` / `&mut [T]` / `&str` from raw `(ptr, len)`.
    MakeSlice {
        ptr: Box<HirExpr>,
        len: Box<HirExpr>,
    },
    /// Unchecked raw pointer write without dropping `*dst` (`core::ptr::write`).
    PtrWrite {
        dst: Box<HirExpr>,
        val: Box<HirExpr>,
        how: WriteBy,
    },
    /// The value that the pointer `src` points to.
    PtrRead {
        src: Box<HirExpr>,
        how: ReadBy,
    },
    /// Hardware atomic access, RMW, CAS, fence, or spin-loop hint.
    Atomic {
        kind: Box<HirAtomic>,
        order: MemOrder,
    },
    /// A fence for the compiler only.
    CompilerFence,
    /// Code that the compiler does not know may read and write the object at the pointer here, and
    /// all that its pointers lead to.
    Observe(Box<HirExpr>),
    /// The order of the bytes at two pointers, of which there are as many as the last one says:
    /// less than, equal to, or greater than zero.
    CompareBytes(Box<[HirExpr; 3]>),
    SpinLoop,
    /// The pages of the memory of a WebAssembly module, which then grows by so many. All bits
    /// are set if it cannot.
    MemoryPages(Option<Box<HirExpr>>),
    /// Suspend-capable `.await` inside a lowered async coroutine state machine.
    Await(Box<HirAwait>),
    /// Whether the value matches the pattern, whose names are variables from there on. It is a
    /// condition of an `if` or of a guard, or one of several that `&&` joins.
    Let(Box<HirLet>),
    Then(Box<HirThen>),
    /// Calls a function pointer. The value is whether a panic left the call.
    Catch(Box<HirCallIndirect>),
    /// The temporaries of the expression end with it.
    Scope(Box<HirExpr>),
    /// A value whose place is a temporary that lives like the variables of the `let` around it.
    Extended(Box<HirExpr>),
    /// Drops the value of the trait object that the pointer points to.
    DropDyn(Box<HirExpr>),
    SliceLen(Box<HirExpr>),
    SlicePtr(Box<HirExpr>),
    /// The discriminant of the enum that the pointer points to.
    Discriminant(Box<HirExpr>),
    BuiltinInt {
        op: BuiltinIntOp,
        lhs: Box<HirExpr>,
        rhs: Option<Box<HirExpr>>,
    },
    BuiltinFloat {
        op: BuiltinFloatOp,
        value: Box<HirExpr>,
    },
    Simd(Box<HirSimd>),
    /// Ends with a message.
    Panic(String),
    NakedAsm(Box<HirNakedAsm>),
    InlineAsm(Box<HirInlineAsm>),
}

/// What an expression or a block consists of.
pub enum HirPart<'a> {
    Expr(&'a HirExpr),
    Block(&'a HirBlock),
    Pat(&'a HirPat),
    /// What a panic in the block before it drops.
    Held(&'a Option<HirHeld>),
}

pub enum HirPartMut<'a> {
    Expr(&'a mut HirExpr),
    Block(&'a mut HirBlock),
    Pat(&'a mut HirPat),
    Held(&'a mut Option<HirHeld>),
}

impl HirExprKind {
    /// A block that `break` can leave.
    pub fn labeled(label: LabelId, block: HirBlock) -> Self {
        let breaks = HirExits::default();
        Self::Labeled(Box::new(HirLabeled {
            label,
            block,
            breaks,
        }))
    }

    /// `loop { .. }`
    pub fn endless(label: LabelId, body: HirBlock) -> Self {
        Self::Loop(Box::new(HirLoop {
            label,
            body,
            breaks: HirExits::default(),
            continues: HirExits::default(),
        }))
    }
}

macro_rules! each_part {
    ($each:ident $Part:ident $($mutable:tt)?) => {
        impl HirFn {
            /// Calls `f` for the body, for what `return` and a panic run, and for what drops a
            /// coroutine that has not started.
            pub fn $each<'a>(&'a $($mutable)? self, f: &mut dyn FnMut($Part<'a>)) {
                f($Part::Block(& $($mutable)? self.body));
                self.returns.$each(f);
                for cleanup in & $($mutable)? self.cleanups {
                    f($Part::Block(& $($mutable)? cleanup.block));
                }
                if let Some(meta) = & $($mutable)? self.async_meta {
                    f($Part::Block(& $($mutable)? meta.unresumed));
                }
            }
        }

        impl HirExits {
            fn $each<'a>(&'a $($mutable)? self, f: &mut dyn FnMut($Part<'a>)) {
                for exit in & $($mutable)? self.list {
                    f($Part::Block(& $($mutable)? exit.block));
                    f($Part::Held(& $($mutable)? exit.held));
                }
            }
        }

        impl HirStmt {
            /// Calls `f` for the parts of the statement in the order of their evaluation.
            pub fn $each<'a>(&'a $($mutable)? self, f: &mut dyn FnMut($Part<'a>)) {
                match self {
                    HirStmt::Let { pat, init, .. } => {
                        if let Some(e) = init {
                            f($Part::Expr(e));
                        }
                        f($Part::Pat(pat));
                    }
                    HirStmt::Expr { expr, .. } => f($Part::Expr(expr)),
                    HirStmt::Cleanup(_) => {}
                    HirStmt::LetElse(l) => {
                        let HirLetElse { pat, init, otherwise, .. } = & $($mutable)? **l;
                        f($Part::Expr(init));
                        f($Part::Pat(pat));
                        f($Part::Block(otherwise));
                    }
                }
            }
        }

        impl HirBlock {
            /// Calls `f` for the parts of the statements and for the tail.
            pub fn $each<'a>(&'a $($mutable)? self, f: &mut dyn FnMut($Part<'a>)) {
                for s in & $($mutable)? self.stmts {
                    s.$each(f);
                }
                if let Some(e) = & $($mutable)? self.tail {
                    f($Part::Expr(e));
                }
            }
        }

        impl HirExpr {
            /// Calls `f` for the parts of the expression in the order of their evaluation.
            pub fn $each<'a>(&'a $($mutable)? self, f: &mut dyn FnMut($Part<'a>)) {
                use HirExprKind as K;
                match & $($mutable)? self.kind {
                    K::Unit
                    | K::IntLit(_)
                    | K::FloatLit(_)
                    | K::BoolLit(_)
                    | K::CharLit(_)
                    | K::SizeOf(_)
                    | K::AlignOf(_)
                    | K::StrLit(_)
                    | K::ByteStrLit(_)
                    | K::Local(_)
                    | K::Global(_)
                    | K::FnRef(_)
                    | K::ExternFnRef(_)
                    | K::Value(_)
                    | K::Panic(_)
                    | K::CompilerFence
                    | K::SpinLoop
                    | K::MemoryPages(None)
                    | K::CallerLocation
                    | K::VaStart
                    | K::Continue { .. }
                    | K::NakedAsm(_) => {}
                    K::Block(block) => f($Part::Block(block)),
                    K::Labeled(l) => {
                        let HirLabeled { block, breaks, .. } = & $($mutable)? **l;
                        f($Part::Block(block));
                        breaks.$each(f);
                    }
                    K::Loop(l) => {
                        let HirLoop { body, breaks, continues, .. } = & $($mutable)? **l;
                        f($Part::Block(body));
                        continues.$each(f);
                        breaks.$each(f);
                    }
                    K::If {
                        cond,
                        then_blk,
                        else_expr,
                    } => {
                        f($Part::Expr(cond));
                        f($Part::Block(then_blk));
                        if let Some(e) = else_expr {
                            f($Part::Expr(e));
                        }
                    }
                    K::Match(m) => {
                        f($Part::Expr(& $($mutable)? m.scrutinee));
                        for arm in & $($mutable)? m.arms {
                            f($Part::Pat(& $($mutable)? arm.pat));
                            if let Some(e) = & $($mutable)? arm.guard {
                                f($Part::Expr(e));
                            }
                            f($Part::Expr(& $($mutable)? arm.body));
                        }
                    }
                    K::Break { value, .. } | K::Return { value, .. } => {
                        if let Some(e) = value {
                            f($Part::Expr(e));
                        }
                    }
                    K::Unary { expr: e, .. }
                    | K::Cast { expr: e }
                    | K::Transmute(e)
                    | K::MemoryPages(Some(e))
                    | K::Observe(e)
                    | K::VaArg(e)
                    | K::UnsizeToDyn { expr: e, .. }
                    | K::DynUpcast { expr: e, .. }
                    | K::UnionInit(e)
                    | K::ArrayRepeat { value: e, .. }
                    | K::Field { base: e, .. }
                    | K::UnionField { base: e, .. }
                    | K::ArrayToSlice { array_ptr: e, .. }
                    | K::DropDyn(e)
                    | K::PtrRead { src: e, .. }
                    | K::SliceLen(e)
                    | K::SlicePtr(e)
                    | K::Discriminant(e)
                    | K::Scope(e)
                    | K::Extended(e)
                    | K::Move(e) => f($Part::Expr(e)),
                    K::Let(l) => {
                        let HirLet { pat, scrutinee, then } = & $($mutable)? **l;
                        f($Part::Expr(scrutinee));
                        f($Part::Pat(pat));
                        f($Part::Block(then));
                    }
                    K::Binary { lhs: a, rhs: b, .. }
                    // The right side of an assignment comes first.
                    | K::Assign { rhs: a, lhs: b }
                    | K::CompoundAssign { rhs: a, lhs: b, .. }
                    | K::Index { base: a, index: b }
                    | K::MakeSlice { ptr: a, len: b }
                    | K::PtrWrite { dst: a, val: b, .. } => {
                        f($Part::Expr(a));
                        f($Part::Expr(b));
                    }
                    K::CallDirect { args: es, .. }
                    | K::CallExtern { args: es, .. }
                    | K::TupleInit(es)
                    | K::ArrayInit(es) => {
                        for e in es {
                            f($Part::Expr(e));
                        }
                    }
                    K::CallIndirect(c) | K::Catch(c) => {
                        f($Part::Expr(& $($mutable)? c.callee));
                        for e in & $($mutable)? c.args {
                            f($Part::Expr(e));
                        }
                    }
                    K::DynMethodCall(c) => {
                        f($Part::Expr(& $($mutable)? c.receiver));
                        for e in & $($mutable)? c.args {
                            f($Part::Expr(e));
                        }
                    }
                    K::StructInit { fields } => {
                        for (_, e) in fields {
                            f($Part::Expr(e));
                        }
                    }
                    K::EnumInit(i) => {
                        for (_, e) in & $($mutable)? i.fields {
                            f($Part::Expr(e));
                        }
                    }
                    K::BuiltinFloat { value, .. } => f($Part::Expr(value)),
                    K::CompareBytes(args) => {
                        for e in & $($mutable)? **args {
                            f($Part::Expr(e));
                        }
                    }
                    K::Simd(s) => {
                        for e in & $($mutable)? s.args {
                            f($Part::Expr(e));
                        }
                    }
                    K::BuiltinInt { lhs, rhs, .. } => {
                        f($Part::Expr(lhs));
                        if let Some(e) = rhs {
                            f($Part::Expr(e));
                        }
                    }
                    K::Atomic { kind, .. } => match & $($mutable)? **kind {
                        HirAtomic::Load { ptr } => f($Part::Expr(ptr)),
                        HirAtomic::Store { ptr, value }
                        | HirAtomic::Update { ptr, value, .. } => {
                            f($Part::Expr(ptr));
                            f($Part::Expr(value));
                        }
                        HirAtomic::CompareExchange { ptr, old, new } => {
                            f($Part::Expr(ptr));
                            f($Part::Expr(old));
                            f($Part::Expr(new));
                        }
                        HirAtomic::Fence => {}
                    },
                    K::Then(t) => {
                        let HirThen { value, last, held } = & $($mutable)? **t;
                        f($Part::Expr(value));
                        f($Part::Block(last));
                        f($Part::Held(held));
                    }
                    K::Await(a) => {
                        f($Part::Expr(& $($mutable)? a.into_fut));
                        f($Part::Block(& $($mutable)? a.cancel));
                    }
                    K::InlineAsm(a) => {
                        for operand in & $($mutable)? a.operands {
                            match operand {
                                HirAsmOperand::In { expr, .. } => f($Part::Expr(expr)),
                                HirAsmOperand::Out { place, .. } => {
                                    if let Some(e) = place {
                                        f($Part::Expr(e));
                                    }
                                }
                                HirAsmOperand::InOut {
                                    in_expr, out_place, ..
                                } => {
                                    f($Part::Expr(in_expr));
                                    if let Some(e) = out_place {
                                        f($Part::Expr(e));
                                    }
                                }
                            }
                        }
                        for b in & $($mutable)? a.labels {
                            f($Part::Block(b));
                        }
                    }
                }
            }
        }
    };
}
each_part!(each_part HirPart);
each_part!(each_part_mut HirPartMut mut);

impl HirBlock {
    pub fn empty(span: Span) -> Self {
        Self {
            stmts: Vec::new(),
            tail: None,
            ty: TY_UNIT,
            span,
        }
    }

    /// Whether `f` holds for an expression of the block or for one inside it.
    pub fn any(&self, f: &mut dyn FnMut(&HirExpr) -> bool) -> bool {
        let mut found = false;
        self.each_part(&mut |part| {
            if let HirPart::Expr(e) = part {
                found = found || e.any(f);
            }
        });
        found
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HirAsmReg {
    Reg,
    /// One of the registers of x86-64 whose second byte has a name.
    Abcd,
    Fp,
    FpLimit(u8),
    FixedGp(u8),
    FixedFp(u8),
}

#[derive(Debug, Clone)]
pub enum HirAsmOperand {
    In {
        reg: HirAsmReg,
        expr: HirExpr,
    },
    Out {
        reg: HirAsmReg,
        late: bool,
        place: Option<HirExpr>,
        ty: TypeId,
    },
    InOut {
        reg: HirAsmReg,
        late: bool,
        in_expr: HirExpr,
        out_place: Option<HirExpr>,
        ty: TypeId,
    },
}

#[cfg(test)]
mod size_tests {
    use super::{HirExpr, HirPat, HirStmt};

    #[test]
    fn hir_node_sizes_are_compact() {
        #[cfg(target_pointer_width = "64")]
        {
            assert!(
                core::mem::size_of::<HirExpr>() <= 56,
                "HirExpr grew to {} bytes",
                core::mem::size_of::<HirExpr>()
            );
            assert!(
                core::mem::size_of::<HirPat>() <= 48,
                "HirPat grew to {} bytes",
                core::mem::size_of::<HirPat>()
            );
            assert!(
                core::mem::size_of::<HirStmt>() <= 64,
                "HirStmt grew to {} bytes",
                core::mem::size_of::<HirStmt>()
            );
        }
    }
}
