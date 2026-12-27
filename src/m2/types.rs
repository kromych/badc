use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use super::span::Span;
use super::token::Dialect;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct M2TypeId(pub u32);

impl M2TypeId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntWidth {
    I8,
    I16,
    I32,
    I64,
}

impl IntWidth {
    pub const fn bytes(self) -> u64 {
        match self {
            IntWidth::I8 => 1,
            IntWidth::I16 => 2,
            IntWidth::I32 => 4,
            IntWidth::I64 => 8,
        }
    }

    pub const fn bits(self) -> u32 {
        (self.bytes() * 8) as u32
    }

    pub const fn from_size(bytes: u64) -> Option<Self> {
        match bytes {
            1 => Some(IntWidth::I8),
            2 => Some(IntWidth::I16),
            4 => Some(IntWidth::I32),
            8 => Some(IntWidth::I64),
            _ => None,
        }
    }
}

/// How an assignment takes a value of another type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    /// The representation is kept: the types are identical, a subrange and
    /// its host, NIL, ADDRESS and a pointer, or a constant of a literal type.
    AsIs,
    /// The value is converted: whole or real numbers of different types,
    /// or a CHAR into a character array.
    Converted,
    /// The bits are transferred: a SYSTEM storage type and a type of its size.
    Transferred,
}

/// Where a value is taken for another type: an assignment or comparison, or a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relating {
    Assignment,
    Parameter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealWidth {
    F32,
    F64,
    F80,
    F128,
}

impl RealWidth {
    pub(crate) fn wide(self) -> bool {
        matches!(self, Self::F80 | Self::F128)
    }

    pub(crate) fn format(self) -> crate::badc_codegen::softfloat::Format {
        use crate::badc_codegen::softfloat::Format;
        match self {
            Self::F32 => Format::F32,
            Self::F64 => Format::F64,
            Self::F80 => Format::F80,
            Self::F128 => Format::F128,
        }
    }

    /// The greatest positive finite value in this format.
    pub(crate) fn max(self) -> crate::badc_codegen::softfloat::F128 {
        use crate::badc_codegen::softfloat::F128;
        let f = self.format();
        let exp = if self == Self::F80 {
            0x7fffu128 << 64
        } else {
            F128::INFINITY.image(f)
        };
        F128::from_image(exp - 1, f)
    }

    pub(crate) fn complex_bytes(
        self,
        re: crate::badc_codegen::softfloat::F128,
        im: crate::badc_codegen::softfloat::F128,
    ) -> Vec<u8> {
        let n = self.bytes() as usize;
        [
            &re.image(self.format()).to_le_bytes()[..n],
            &im.image(self.format()).to_le_bytes()[..n],
        ]
        .concat()
    }

    pub const fn bytes(self) -> u64 {
        match self {
            RealWidth::F32 => 4,
            RealWidth::F64 => 8,
            RealWidth::F80 | RealWidth::F128 => 16,
        }
    }
}

/// A record's variant part: its arms overlap from `offset`, in `size`
/// bytes aligned to `align`.
#[derive(Debug, Clone)]
pub struct VariantPart {
    pub offset: u64,
    pub size: u64,
    pub align: u64,
    pub arms: Vec<VariantArm>,
}

/// An arm of a variant part: its fields, as indices into the record's,
/// with those of its own variant parts.
#[derive(Debug, Clone)]
pub struct VariantArm {
    pub fields: Vec<usize>,
    pub parts: Vec<VariantPart>,
    pub size: u64,
    pub align: u64,
}

impl VariantPart {
    /// The fields of every arm.
    pub fn fields(&self) -> impl Iterator<Item = usize> + '_ {
        self.arms.iter().flat_map(|a| a.fields.iter().copied())
    }

    /// Move the part `offset` bytes on, its fields `index` places on.
    pub fn shift(&mut self, index: usize, offset: u64) {
        self.offset = self.offset.saturating_add(offset);
        for arm in &mut self.arms {
            arm.fields.iter_mut().for_each(|i| *i += index);
            arm.parts.iter_mut().for_each(|p| p.shift(index, offset));
        }
    }
}

/// An ordinal field starting at bit `lsb` of its first byte.
#[derive(Debug, Clone, Copy)]
pub struct PackedField {
    pub lsb: u8,
    pub width: u8,
    pub signed: bool,
}

impl PackedField {
    pub fn bytes(self) -> u8 {
        (self.lsb + self.width).div_ceil(8)
    }

    /// Split at byte boundaries so even the last field of a record can
    /// be accessed without reading beyond the end of the object.
    pub(crate) fn chunks(self) -> impl Iterator<Item = (u8, u8, u8, u8)> {
        (0..self.bytes()).map(move |byte| {
            let shift = self.lsb.saturating_sub(8 * byte);
            let value_shift = (8 * byte).saturating_sub(self.lsb);
            let width = (8 - shift).min(self.width - value_shift);
            let mask = u8::MAX >> (8 - width);
            (byte, shift, value_shift, mask)
        })
    }
}

#[derive(Debug, Clone)]
pub struct RecordField {
    pub name: String,
    pub ty: M2TypeId,
    pub offset: u64,
    pub packed: Option<PackedField>,
    pub unused: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamSig {
    pub is_var: bool,
    pub allow_nil: bool,
    pub ty: M2TypeId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcSig {
    pub params: Vec<ParamSig>,
    pub return_type: Option<M2TypeId>,
    /// The result may be discarded by calling the procedure as a statement
    /// (GNU Modula-2's `: [T]`); it does not enter type compatibility.
    pub optional_result: bool,
}

#[derive(Debug, Clone)]
pub enum M2TypeKind {
    Error,
    Void,
    Nil,
    IntLit,
    RealLit,
    ComplexLit,
    StringLit {
        len: u64,
    },
    Boolean,
    Char,
    Int {
        width: IntWidth,
        signed: bool,
    },
    Real(RealWidth),
    Complex(RealWidth),
    Address,
    Word,
    Byte,
    Enum {
        variants: Vec<String>,
        width: IntWidth,
    },
    Subrange {
        base: M2TypeId,
        low: i128,
        high: i128,
        packed: bool,
    },
    Array {
        index: M2TypeId,
        low: i128,
        len: u64,
        elem: M2TypeId,
        elem_stride: u64,
    },
    OpenArray {
        dims: u32,
        elem: M2TypeId,
    },
    Record {
        fields: Vec<RecordField>,
        variants: Vec<VariantPart>,
    },
    Set {
        base: M2TypeId,
        low: i128,
        high: i128,
        packed: bool,
        width: IntWidth,
        words: u32,
    },
    Pointer {
        target: M2TypeId,
    },
    Procedure(ProcSig),
    Opaque {
        module: String,
        name: String,
        concrete: Option<M2TypeId>,
    },
    Alias(M2TypeId),
    ForwardPlaceholder,
}

#[derive(Debug, Clone)]
pub struct M2Type {
    pub kind: M2TypeKind,
    pub size: u64,
    pub align: u64,
}

#[derive(Debug, Clone)]
pub struct TypeTable {
    types: Vec<M2Type>,
    /// The identifier a `TYPE` declaration gave each type it defines.
    names: BTreeMap<M2TypeId, String>,
    pub ty_error: M2TypeId,
    pub ty_void: M2TypeId,
    pub ty_nil: M2TypeId,
    pub ty_int_lit: M2TypeId,
    pub ty_real_lit: M2TypeId,
    pub ty_complex_lit: M2TypeId,
    pub ty_boolean: M2TypeId,
    pub ty_bool16: M2TypeId,
    pub ty_bool32: M2TypeId,
    pub ty_char: M2TypeId,
    pub ty_shortint: M2TypeId,
    pub ty_int16: M2TypeId,
    pub ty_integer: M2TypeId,
    pub ty_longint: M2TypeId,
    pub ty_shortcard: M2TypeId,
    pub ty_card16: M2TypeId,
    pub ty_cardinal: M2TypeId,
    pub ty_longcard: M2TypeId,
    pub ty_csize: M2TypeId,
    pub ty_cssize: M2TypeId,
    pub ty_shortreal: M2TypeId,
    pub ty_real: M2TypeId,
    pub ty_longreal: M2TypeId,
    pub ty_shortcomplex: M2TypeId,
    pub ty_complex: M2TypeId,
    pub ty_longcomplex: M2TypeId,
    pub ty_real32: M2TypeId,
    pub ty_real64: M2TypeId,
    pub ty_complex32: M2TypeId,
    pub ty_complex64: M2TypeId,
    pub ty_bitset: M2TypeId,
    pub ty_proc: M2TypeId,
    pub ptr_width: u64,
    pub ty_address: M2TypeId,
    pub ty_word: M2TypeId,
    pub ty_word16: M2TypeId,
    pub ty_word32: M2TypeId,
    pub ty_word64: M2TypeId,
    pub ty_byte: M2TypeId,
    /// Whether `TypeTable::gm2_reference` applies.
    pub gm2_references: bool,
    /// GNU compatibility of fixed arrays declared separately.
    gm2_arrays: bool,
    /// The PIM compatibility of ADDRESS and CARDINAL.
    pim_addresses: bool,
    /// WebAssembly indirect calls require an exact match of scalar widths.
    typed_calls: bool,
    /// The module whose opaque types resolve to their implementation; all do when `None`.
    pub opaque_view: Option<String>,
    /// Use the implementation's type in importing modules too.
    pub(crate) extended_opaque: bool,
    /// The alignment gm2's `<* bytealignment (n) *>` asks of each alias it made.
    align_requests: BTreeMap<M2TypeId, u64>,
}

impl Default for TypeTable {
    fn default() -> Self {
        Self::new()
    }
}

impl TypeTable {
    pub fn new() -> Self {
        Self::with_layout(8, RealWidth::F64)
    }

    pub fn for_target(target: crate::Target) -> Self {
        Self::for_dialect(target, Dialect::Iso)
    }

    pub(crate) fn for_dialect(target: crate::Target, dialect: Dialect) -> Self {
        use crate::badc_codegen::target::LongDoubleKind;
        let long = match (dialect.gm2(), target.long_double()) {
            (true, LongDoubleKind::X87) => RealWidth::F80,
            (true, LongDoubleKind::Binary128) => RealWidth::F128,
            _ => RealWidth::F64,
        };
        let mut table = Self::with_layout(target.ptr_width_bytes() as u64, long);
        // GNU Modula-2 defines SYSTEM.WORD as WORD32 in both dialects,
        // even with 64-bit addresses. LOCSPERWORD still counts the
        // locations in a machine word.
        if dialect.gm2() {
            table.ty_word = table.ty_word32;
        }
        table.gm2_references = dialect.gm2();
        table.gm2_arrays = dialect.gm2();
        table.pim_addresses = dialect.pim();
        table.typed_calls = target.is_wasm();
        table
    }

    pub fn ptr_int_width(&self) -> IntWidth {
        if self.ptr_width == 4 {
            IntWidth::I32
        } else {
            IntWidth::I64
        }
    }

    fn with_layout(ptr_width: u64, long: RealWidth) -> Self {
        let size = long.bytes();
        let mut types = Vec::new();
        let mut push = |kind: M2TypeKind, size: u64, align: u64| -> M2TypeId {
            let id = M2TypeId(types.len() as u32);
            types.push(M2Type { kind, size, align });
            id
        };
        let ty_error = push(M2TypeKind::Error, 0, 1);
        let ty_void = push(M2TypeKind::Void, 0, 1);
        let ty_nil = push(M2TypeKind::Nil, ptr_width, ptr_width);
        let ty_int_lit = push(M2TypeKind::IntLit, 8, 8);
        let ty_real_lit = push(M2TypeKind::RealLit, size, size);
        let ty_boolean = push(M2TypeKind::Boolean, 1, 1);
        let ty_bool16 = push(M2TypeKind::Boolean, 2, 2);
        let ty_bool32 = push(M2TypeKind::Boolean, 4, 4);
        let ty_char = push(M2TypeKind::Char, 1, 1);
        let ty_shortint = push(
            M2TypeKind::Int {
                width: IntWidth::I8,
                signed: true,
            },
            1,
            1,
        );
        let ty_int16 = push(
            M2TypeKind::Int {
                width: IntWidth::I16,
                signed: true,
            },
            2,
            2,
        );
        let ty_integer = push(
            M2TypeKind::Int {
                width: IntWidth::I32,
                signed: true,
            },
            4,
            4,
        );
        let ty_longint = push(
            M2TypeKind::Int {
                width: IntWidth::I64,
                signed: true,
            },
            8,
            8,
        );
        let ty_shortcard = push(
            M2TypeKind::Int {
                width: IntWidth::I8,
                signed: false,
            },
            1,
            1,
        );
        let ty_card16 = push(
            M2TypeKind::Int {
                width: IntWidth::I16,
                signed: false,
            },
            2,
            2,
        );
        let ty_cardinal = push(
            M2TypeKind::Int {
                width: IntWidth::I32,
                signed: false,
            },
            4,
            4,
        );
        let ty_longcard = push(
            M2TypeKind::Int {
                width: IntWidth::I64,
                signed: false,
            },
            8,
            8,
        );
        let size_width = IntWidth::from_size(ptr_width).unwrap_or(IntWidth::I64);
        let ty_csize = push(
            M2TypeKind::Int {
                width: size_width,
                signed: false,
            },
            ptr_width,
            ptr_width,
        );
        let ty_cssize = push(
            M2TypeKind::Int {
                width: size_width,
                signed: true,
            },
            ptr_width,
            ptr_width,
        );
        let ty_shortreal = push(M2TypeKind::Real(RealWidth::F32), 4, 4);
        let ty_real = push(M2TypeKind::Real(RealWidth::F64), 8, 8);
        let ty_longreal = push(M2TypeKind::Real(long), size, size);
        let ty_shortcomplex = push(M2TypeKind::Complex(RealWidth::F32), 8, 4);
        let ty_complex = push(M2TypeKind::Complex(RealWidth::F64), 16, 8);
        let ty_longcomplex = push(M2TypeKind::Complex(long), 2 * size, size);
        // SYSTEM's fixed-width types have their own identities even when a
        // pervasive type has the same representation on this target.
        let ty_real32 = push(M2TypeKind::Real(RealWidth::F32), 4, 4);
        let ty_real64 = push(M2TypeKind::Real(RealWidth::F64), 8, 8);
        let ty_complex32 = push(M2TypeKind::Complex(RealWidth::F32), 8, 4);
        let ty_complex64 = push(M2TypeKind::Complex(RealWidth::F64), 16, 8);
        let ty_complex_lit = push(M2TypeKind::ComplexLit, 2 * size, size);
        let bitset_range = push(
            M2TypeKind::Subrange {
                packed: false,
                base: ty_cardinal,
                low: 0,
                high: 63,
            },
            4,
            4,
        );
        let ty_bitset = push(
            M2TypeKind::Set {
                base: bitset_range,
                low: 0,
                high: 63,
                packed: false,
                width: IntWidth::I64,
                words: 1,
            },
            8,
            8,
        );
        let ty_proc = push(
            M2TypeKind::Procedure(ProcSig {
                params: Vec::new(),
                return_type: None,
                optional_result: false,
            }),
            ptr_width,
            ptr_width,
        );
        let ty_address = push(M2TypeKind::Address, ptr_width, ptr_width);
        let ty_word = push(M2TypeKind::Word, ptr_width, ptr_width);
        let ty_word16 = push(M2TypeKind::Word, 2, 2);
        let ty_word32 = push(M2TypeKind::Word, 4, 4);
        let ty_word64 = if ptr_width == 8 {
            ty_word
        } else {
            push(M2TypeKind::Word, 8, 8)
        };
        let ty_byte = push(M2TypeKind::Byte, 1, 1);

        Self {
            ptr_width,
            types,
            names: BTreeMap::from([
                (ty_csize, String::from("CSIZE_T")),
                (ty_cssize, String::from("CSSIZE_T")),
            ]),
            ty_error,
            ty_void,
            ty_nil,
            ty_int_lit,
            ty_real_lit,
            ty_complex_lit,
            ty_boolean,
            ty_bool16,
            ty_bool32,
            ty_char,
            ty_shortint,
            ty_int16,
            ty_integer,
            ty_longint,
            ty_shortcard,
            ty_card16,
            ty_cardinal,
            ty_longcard,
            ty_csize,
            ty_cssize,
            ty_shortreal,
            ty_real,
            ty_longreal,
            ty_shortcomplex,
            ty_complex,
            ty_longcomplex,
            ty_real32,
            ty_real64,
            ty_complex32,
            ty_complex64,
            ty_bitset,
            ty_proc,
            ty_address,
            ty_word,
            ty_word16,
            ty_word32,
            ty_word64,
            ty_byte,
            gm2_references: false,
            gm2_arrays: false,
            pim_addresses: false,
            typed_calls: false,
            opaque_view: None,
            extended_opaque: false,
            align_requests: BTreeMap::new(),
        }
    }

    /// The id of every type in the table.
    pub fn ids(&self) -> impl Iterator<Item = M2TypeId> {
        (0..self.types.len() as u32).map(M2TypeId)
    }

    /// Record that a `TYPE` declaration named `id` `name`.
    pub fn set_name(&mut self, id: M2TypeId, name: String) {
        self.names.entry(id).or_insert(name);
    }

    /// The identifier the declaration of type `id` gave it.
    pub fn name_of(&self, id: M2TypeId) -> Option<&str> {
        self.names.get(&id).map(String::as_str)
    }

    pub fn add(&mut self, kind: M2TypeKind, size: u64, align: u64) -> M2TypeId {
        let id = M2TypeId(self.types.len() as u32);
        self.types.push(M2Type { kind, size, align });
        id
    }

    pub fn get(&self, id: M2TypeId) -> &M2Type {
        &self.types[id.index()]
    }

    pub fn get_mut(&mut self, id: M2TypeId) -> &mut M2Type {
        &mut self.types[id.index()]
    }

    pub fn add_string_lit(&mut self, len: u64) -> M2TypeId {
        self.add(M2TypeKind::StringLit { len }, len, 1)
    }

    /// An alias of `base`, identical to it, whose alignment is at least `align`.
    pub fn add_aligned(&mut self, base: M2TypeId, align: u64) -> M2TypeId {
        let t = self.get(base);
        let (size, natural) = (t.size, t.align);
        let id = self.add(M2TypeKind::Alias(base), size, natural.max(align));
        self.align_requests.insert(id, align);
        id
    }

    /// Give `to`, a copy of `from`, the alignment request `from` carries.
    pub fn copy_align_request(&mut self, from: M2TypeId, to: M2TypeId) {
        if let Some(&a) = self.align_requests.get(&from) {
            self.align_requests.insert(to, a);
        }
    }

    /// The largest alignment requested on the way from `id` to the type it
    /// resolves to; 1 when none is.
    pub fn requested_align(&self, id: M2TypeId) -> u64 {
        let mut cur = id;
        let mut req = 1;
        for _ in 0..self.types.len() {
            req = req.max(self.align_requests.get(&cur).copied().unwrap_or(1));
            let next = self.resolve_opaque_step(cur);
            if next == cur {
                break;
            }
            cur = next;
        }
        req
    }

    /// The alignment of an object of type `id`: its type's, raised by the
    /// alignment requested on the way to it.
    pub fn align_of(&self, id: M2TypeId) -> u64 {
        let natural = self.get(self.resolve_opaque(id)).align.max(1);
        natural.max(self.requested_align(id))
    }

    fn resolve_opaque_step(&self, id: M2TypeId) -> M2TypeId {
        match &self.get(id).kind {
            M2TypeKind::Opaque {
                concrete: Some(inner),
                module,
                ..
            } if self.extended_opaque || self.opaque_view.as_ref().is_none_or(|m| m == module) => {
                *inner
            }
            M2TypeKind::Alias(inner) => *inner,
            _ => id,
        }
    }

    pub fn resolve_opaque(&self, id: M2TypeId) -> M2TypeId {
        let mut cur = id;
        for _ in 0..self.types.len() {
            let next = self.resolve_opaque_step(cur);
            if next == cur {
                break;
            }
            cur = next;
        }
        cur
    }

    /// Whether `id` is gm2's CSIZE_T or CSSIZE_T, whole-number types of C's
    /// size_t and ssize_t that are compatible with every whole-number type.
    pub fn is_c_size(&self, id: M2TypeId) -> bool {
        let b = self.base_type(self.resolve_opaque(id));
        b == self.ty_csize || b == self.ty_cssize
    }

    pub fn base_type(&self, id: M2TypeId) -> M2TypeId {
        let mut cur = self.resolve_opaque(id);
        for _ in 0..self.types.len() {
            if let M2TypeKind::Subrange { base, .. } = self.get(cur).kind {
                cur = self.resolve_opaque(base);
            } else {
                break;
            }
        }
        cur
    }

    pub fn is_integer(&self, id: M2TypeId) -> bool {
        let base = self.base_type(id);
        matches!(
            self.get(base).kind,
            M2TypeKind::Int { .. } | M2TypeKind::IntLit
        )
    }

    pub fn is_signed_int(&self, id: M2TypeId) -> bool {
        let base = self.base_type(id);
        matches!(
            self.get(base).kind,
            M2TypeKind::Int { signed: true, .. } | M2TypeKind::IntLit
        )
    }

    pub fn is_real(&self, id: M2TypeId) -> bool {
        matches!(
            self.get(self.resolve_opaque(id)).kind,
            M2TypeKind::Real(_) | M2TypeKind::RealLit
        )
    }

    pub fn is_boolean(&self, id: M2TypeId) -> bool {
        matches!(self.get(self.base_type(id)).kind, M2TypeKind::Boolean)
    }

    pub fn is_ordinal(&self, id: M2TypeId) -> bool {
        let base = self.base_type(id);
        matches!(
            self.get(base).kind,
            M2TypeKind::Boolean
                | M2TypeKind::Char
                | M2TypeKind::Int { .. }
                | M2TypeKind::IntLit
                | M2TypeKind::Enum { .. }
        )
    }

    pub fn is_set(&self, id: M2TypeId) -> bool {
        matches!(
            self.get(self.resolve_opaque(id)).kind,
            M2TypeKind::Set { .. }
        )
    }

    pub fn is_pointer(&self, id: M2TypeId) -> bool {
        matches!(
            self.get(self.resolve_opaque(id)).kind,
            M2TypeKind::Pointer { .. }
                | M2TypeKind::Address
                | M2TypeKind::Nil
                | M2TypeKind::Opaque { .. }
        )
    }

    pub fn is_complex(&self, id: M2TypeId) -> bool {
        matches!(
            self.get(self.resolve_opaque(id)).kind,
            M2TypeKind::Complex(_) | M2TypeKind::ComplexLit
        )
    }

    /// The rank of a pervasive real type, lowest for the least precise.
    pub fn real_rank(&self, id: M2TypeId) -> Option<usize> {
        let t = self.base_type(id);
        [self.ty_shortreal, self.ty_real, self.ty_longreal]
            .iter()
            .position(|&r| r == t)
    }

    /// Each complex type and its component type.
    fn complex_pairs(&self) -> [(M2TypeId, M2TypeId); 6] {
        [
            (self.ty_shortcomplex, self.ty_shortreal),
            (self.ty_complex, self.ty_real),
            (self.ty_longcomplex, self.ty_longreal),
            (self.ty_complex32, self.ty_real32),
            (self.ty_complex64, self.ty_real64),
            (self.ty_complex_lit, self.ty_longreal),
        ]
    }

    /// The component type of complex type `id`, which RE and IM yield.
    pub fn complex_component(&self, id: M2TypeId) -> Option<M2TypeId> {
        let t = self.resolve_opaque(id);
        self.complex_pairs()
            .into_iter()
            .find(|&(c, _)| c == t)
            .map(|(_, r)| r)
    }

    /// The complex type whose components are of real type `id`.
    pub fn complex_of(&self, id: M2TypeId) -> Option<M2TypeId> {
        let t = self.base_type(id);
        self.complex_pairs()
            .into_iter()
            .find(|&(c, r)| r == t && c != self.ty_complex_lit)
            .map(|(c, _)| c)
    }

    /// The name of a pervasive or SYSTEM real or complex type.
    pub fn real_type_name(&self, id: M2TypeId) -> Option<&'static str> {
        [
            (self.ty_shortreal, "SHORTREAL"),
            (self.ty_real, "REAL"),
            (self.ty_longreal, "LONGREAL"),
            (self.ty_shortcomplex, "SHORTCOMPLEX"),
            (self.ty_complex, "COMPLEX"),
            (self.ty_longcomplex, "LONGCOMPLEX"),
            (self.ty_real32, "REAL32"),
            (self.ty_real64, "REAL64"),
            (self.ty_complex32, "COMPLEX32"),
            (self.ty_complex64, "COMPLEX64"),
        ]
        .into_iter()
        .find(|&(t, _)| t == id)
        .map(|(_, n)| n)
    }

    pub fn complex_width(&self, id: M2TypeId) -> Option<RealWidth> {
        match self.get(self.resolve_opaque(id)).kind {
            M2TypeKind::Complex(w) => Some(w),
            M2TypeKind::ComplexLit => self.complex_width(self.ty_longcomplex),
            _ => None,
        }
    }

    pub fn set_info(&self, id: M2TypeId) -> Option<(i128, i128, u32)> {
        match self.get(self.resolve_opaque(id)).kind {
            M2TypeKind::Set {
                low, high, words, ..
            } => Some((low, high, words)),
            _ => None,
        }
    }

    pub fn is_wide_set(&self, id: M2TypeId) -> bool {
        matches!(
            self.get(self.resolve_opaque(id)).kind,
            M2TypeKind::Set { words, .. } if words > 1
        )
    }

    pub fn is_string_lit(&self, id: M2TypeId) -> bool {
        matches!(
            self.get(self.resolve_opaque(id)).kind,
            M2TypeKind::StringLit { .. }
        )
    }

    pub fn is_structured(&self, id: M2TypeId) -> bool {
        matches!(
            self.get(self.resolve_opaque(id)).kind,
            M2TypeKind::Array { .. } | M2TypeKind::Record { .. }
        )
    }

    pub(crate) fn wide_real(&self, id: M2TypeId) -> bool {
        self.real_width(id).is_some_and(RealWidth::wide)
    }

    /// Values lowered as an address, including 16-byte reals.
    pub fn is_aggregate(&self, id: M2TypeId) -> bool {
        self.wide_real(id)
            || matches!(
                self.get(self.resolve_opaque(id)).kind,
                M2TypeKind::Array { .. }
                    | M2TypeKind::Record { .. }
                    | M2TypeKind::Complex(_)
                    | M2TypeKind::ComplexLit
                    | M2TypeKind::Set { words: 2.., .. }
            )
    }

    pub fn ordinal_bounds(&self, id: M2TypeId) -> Option<(i128, i128)> {
        match &self.get(self.resolve_opaque(id)).kind {
            M2TypeKind::Boolean => Some((0, 1)),
            M2TypeKind::Char => Some((0, 255)),
            M2TypeKind::Int { width, signed } => Some(match (width, signed) {
                (IntWidth::I8, true) => (i8::MIN as i128, i8::MAX as i128),
                (IntWidth::I8, false) => (0, u8::MAX as i128),
                (IntWidth::I16, true) => (i16::MIN as i128, i16::MAX as i128),
                (IntWidth::I16, false) => (0, u16::MAX as i128),
                (IntWidth::I32, true) => (i32::MIN as i128, i32::MAX as i128),
                (IntWidth::I32, false) => (0, u32::MAX as i128),
                (IntWidth::I64, true) => (i64::MIN as i128, i64::MAX as i128),
                (IntWidth::I64, false) => (0, u64::MAX as i128),
            }),
            M2TypeKind::Enum { variants, .. } => {
                if variants.is_empty() {
                    None
                } else {
                    Some((0, (variants.len() - 1) as i128))
                }
            }
            M2TypeKind::Subrange { low, high, .. } => Some((*low, *high)),
            _ => None,
        }
    }

    pub fn same_type(&self, a: M2TypeId, b: M2TypeId) -> bool {
        let mut seen = alloc::collections::BTreeSet::new();
        self.same_type_rec(a, b, &mut seen)
    }

    fn same_type_rec(
        &self,
        a: M2TypeId,
        b: M2TypeId,
        seen: &mut alloc::collections::BTreeSet<(M2TypeId, M2TypeId)>,
    ) -> bool {
        let a = self.resolve_opaque(a);
        let b = self.resolve_opaque(b);
        if a == b {
            return true;
        }
        if !seen.insert((a, b)) {
            return true;
        }
        match (&self.get(a).kind, &self.get(b).kind) {
            (M2TypeKind::Procedure(pa), M2TypeKind::Procedure(pb)) => {
                pa.params.len() == pb.params.len()
                    && pa.params.iter().zip(&pb.params).all(|(x, y)| {
                        x.is_var == y.is_var && self.same_formal_type_rec(x.ty, y.ty, seen)
                    })
                    && match (pa.return_type, pb.return_type) {
                        (Some(ra), Some(rb)) => self.same_type_rec(ra, rb, seen),
                        (None, None) => true,
                        _ => false,
                    }
            }
            _ => false,
        }
    }

    pub fn same_formal_type(&self, a: M2TypeId, b: M2TypeId) -> bool {
        let mut seen = alloc::collections::BTreeSet::new();
        self.same_formal_type_rec(a, b, &mut seen)
    }

    fn same_formal_type_rec(
        &self,
        a: M2TypeId,
        b: M2TypeId,
        seen: &mut alloc::collections::BTreeSet<(M2TypeId, M2TypeId)>,
    ) -> bool {
        match (&self.get(a).kind, &self.get(b).kind) {
            (
                M2TypeKind::OpenArray { dims: da, elem: ea },
                M2TypeKind::OpenArray { dims: db, elem: eb },
            ) => da == db && self.same_type_rec(*ea, *eb, seen),
            _ => self.same_type_rec(a, b, seen),
        }
    }

    pub fn is_assignable(&self, dst: M2TypeId, src: M2TypeId) -> bool {
        self.assignment(dst, src).is_some()
    }

    /// How a value of type `src` is stored in a variable of type `dst`, or
    /// `None` when the types are not assignment compatible (PIM4 9.1 and
    /// 12; ISO 10514-1, assignment compatibility). Types are equal by name
    /// except procedure types, which are equal by their parameter lists.
    pub fn assignment(&self, dst: M2TypeId, src: M2TypeId) -> Option<Taken> {
        self.compatibility(dst, src, Relating::Assignment)
    }

    /// [`Self::assignment`], or for a value parameter `dst` at `Relating::Parameter`.
    pub fn compatibility(&self, dst: M2TypeId, src: M2TypeId, at: Relating) -> Option<Taken> {
        use M2TypeKind as K;
        let dst = self.resolve_opaque(dst);
        let src = self.resolve_opaque(src);
        let (db, sb) = (self.base_type(dst), self.base_type(src));
        if dst == self.ty_error || src == self.ty_error || self.same_type(db, sb) {
            return Some(Taken::AsIs);
        }
        let chars = |elem: M2TypeId| self.base_type(elem) == self.ty_char;
        let (dsz, ssz) = (self.get(dst).size, self.get(src).size);
        Some(match (&self.get(db).kind, &self.get(sb).kind) {
            (K::Boolean, K::Boolean)
            | (K::Int { .. }, K::IntLit)
            | (K::Real(_), K::RealLit)
            | (K::Complex(_), K::ComplexLit)
            | (K::Char, K::StringLit { len: 0 | 1 })
            | (K::Pointer { .. } | K::Procedure(_) | K::Address | K::Opaque { .. }, K::Nil)
            | (K::Address, K::Pointer { .. })
            | (K::Pointer { .. }, K::Address) => Taken::AsIs,
            (K::Pointer { target }, K::StringLit { .. }) if chars(*target) => Taken::AsIs,
            (K::Array { len, elem, .. }, K::StringLit { len: slen })
                if chars(*elem) && slen <= len =>
            {
                Taken::AsIs
            }
            (K::Int { .. }, K::Int { .. }) | (K::Real(_), K::Real(_)) => Taken::Converted,
            _ if self.pim_address_cardinal(db, sb) => Taken::Converted,
            (K::Array { len, elem, .. }, K::Char) if chars(*elem) && *len >= 1 => Taken::Converted,
            (K::Word | K::Byte, K::StringLit { .. }) | (K::StringLit { .. }, K::Word | K::Byte) => {
                return None;
            }
            (K::Word | K::Byte, K::IntLit) => Taken::Transferred,
            (K::Word | K::Byte, _) | (_, K::Word | K::Byte) if dsz == ssz && dsz > 0 => {
                Taken::Transferred
            }
            (K::Procedure(pd), K::Procedure(ps)) if self.compatible_procedures(pd, ps) => {
                Taken::AsIs
            }
            _ if self.gm2_fixed_array(db, sb) => Taken::AsIs,
            _ if self.gm2_reference(db, sb, at) => Taken::AsIs,
            _ => return None,
        })
    }

    /// GNU Modula-2 permits a direct copy or VAR alias of distinct fixed
    /// array types with matching indices and the same element type. Keep
    /// type identity and procedure signature matching nominal.
    fn gm2_fixed_array(&self, a: M2TypeId, b: M2TypeId) -> bool {
        if !self.gm2_arrays {
            return false;
        }
        let shape = |id| {
            let t = self.get(id);
            let M2TypeKind::Array {
                index,
                low,
                len,
                elem,
                elem_stride,
            } = t.kind
            else {
                return None;
            };
            Some((
                self.base_type(index),
                low,
                len,
                elem,
                elem_stride,
                t.size,
                t.align,
            ))
        };
        shape(a).is_some_and(|left| shape(b) == Some(left))
    }

    /// gm2: ADDRESS with a pointer or opaque type, a pointer with an opaque type by assignment.
    fn gm2_reference(&self, a: M2TypeId, b: M2TypeId, at: Relating) -> bool {
        use M2TypeKind as K;
        let (a, b) = (self.resolve_opaque(a), self.resolve_opaque(b));
        self.gm2_references
            && match (&self.get(a).kind, &self.get(b).kind) {
                (K::Address, K::Pointer { .. } | K::Opaque { .. })
                | (K::Pointer { .. } | K::Opaque { .. }, K::Address) => true,
                (K::Pointer { .. }, K::Opaque { .. }) | (K::Opaque { .. }, K::Pointer { .. }) => {
                    at == Relating::Assignment
                }
                _ => false,
            }
    }

    /// PIM permits a value transfer in either direction. This is separate
    /// from reference compatibility, which also admits comparisons.
    pub(crate) fn pim_address_cardinal(&self, a: M2TypeId, b: M2TypeId) -> bool {
        self.pim_addresses
            && ((a == self.ty_address && b == self.ty_cardinal)
                || (b == self.ty_address && a == self.ty_cardinal))
    }

    /// This call needs a direct procedure specialized to the storage
    /// of the actual argument. It cannot use the ordinary VAR ABI.
    pub(crate) fn narrow_address_var(&self, formal: M2TypeId, actual: M2TypeId) -> bool {
        self.pim_addresses
            && formal == self.ty_address
            && actual == self.ty_cardinal
            && self.get(formal).size > self.get(actual).size
    }

    /// A native PIM procedure value may designate a procedure expecting an
    /// ADDRESS where its declared signature says CARDINAL. The caller must
    /// supply a zero-extended pointer-sized value even for that signature.
    pub(crate) fn widen_indirect_cardinal(&self, ty: M2TypeId) -> bool {
        self.pim_addresses && !self.typed_calls && ty == self.ty_cardinal
    }

    fn compatible_procedures(&self, dst: &ProcSig, src: &ProcSig) -> bool {
        let formal = |a: M2TypeId, b: M2TypeId| {
            self.same_formal_type(a, b) || self.gm2_reference(a, b, Relating::Parameter)
        };
        (self.gm2_references || self.pim_addresses)
            && dst.params.len() == src.params.len()
            && dst.params.iter().zip(&src.params).all(|(x, y)| {
                x.is_var == y.is_var
                    && (formal(x.ty, y.ty)
                        || self.pim_address_cardinal(x.ty, y.ty)
                            && ((!x.is_var && !self.typed_calls)
                                || self.get(x.ty).size == self.get(y.ty).size))
            })
            && match (dst.return_type, src.return_type) {
                (Some(a), Some(b)) => formal(a, b),
                (None, None) => true,
                _ => false,
            }
    }

    /// Whether a variable of type `actual` is passed for a VAR formal of
    /// type `formal`: the types are identical (PIM4 10.1), or one is a
    /// SYSTEM storage type and the other of its size, or one is CSIZE_T or
    /// CSSIZE_T and the other a whole-number type of its size, or ADDRESS
    /// and a pointer type (PIM4 12).
    pub fn var_parameter(&self, formal: M2TypeId, actual: M2TypeId) -> bool {
        let formal = self.resolve_opaque(formal);
        let actual = self.resolve_opaque(actual);
        let storage = |t: M2TypeId| matches!(self.get(t).kind, M2TypeKind::Word | M2TypeKind::Byte);
        let pointer = |t: M2TypeId| matches!(self.get(t).kind, M2TypeKind::Pointer { .. });
        formal == self.ty_error
            || actual == self.ty_error
            || self.same_type(formal, actual)
            || self.gm2_fixed_array(formal, actual)
            || (storage(formal) || storage(actual))
                && self.get(formal).size == self.get(actual).size
            || (self.is_c_size(formal) || self.is_c_size(actual))
                && self.is_integer(formal)
                && self.is_integer(actual)
                && self.get(formal).size == self.get(actual).size
            // A VAR formal aliases its argument. On a 64-bit target, a
            // write through VAR ADDRESS would overrun a 4-byte CARDINAL.
            || self.pim_address_cardinal(formal, actual)
                && self.get(formal).size <= self.get(actual).size
            || formal == self.ty_address && pointer(actual)
            || actual == self.ty_address && pointer(formal)
            || self.gm2_reference(formal, actual, Relating::Parameter)
    }

    /// Whether `=` and `#` compare values of types `a` and `b` that are
    /// pointers, procedures or SYSTEM storage types: the types are
    /// identical, or one is NIL, or ADDRESS and the other a pointer.
    pub fn comparable(&self, a: M2TypeId, b: M2TypeId) -> bool {
        let a = self.resolve_opaque(a);
        let b = self.resolve_opaque(b);
        let reference = |t: M2TypeId| {
            self.is_pointer(t) || matches!(self.get(t).kind, M2TypeKind::Procedure(_))
        };
        let storage = |t: M2TypeId| matches!(self.get(t).kind, M2TypeKind::Word | M2TypeKind::Byte);
        (reference(a) || storage(a)) && self.same_type(a, b)
            || reference(a) && b == self.ty_nil
            || reference(b) && a == self.ty_nil
            || a == self.ty_address && self.is_pointer(b)
            || b == self.ty_address && self.is_pointer(a)
            || self.gm2_reference(a, b, Relating::Assignment)
    }

    pub fn common_numeric(&self, a: M2TypeId, b: M2TypeId) -> Option<M2TypeId> {
        let a = self.base_type(a);
        let b = self.base_type(b);
        if a == self.ty_error || b == self.ty_error {
            return Some(self.ty_error);
        }
        if a == b && (self.is_integer(a) || self.is_real(a)) {
            return Some(a);
        }
        // An operation with CSIZE_T or CSSIZE_T takes the other operand's type.
        let whole = |t: M2TypeId| matches!(self.get(t).kind, M2TypeKind::Int { .. });
        if self.is_c_size(a) && whole(b) {
            return Some(b);
        }
        if self.is_c_size(b) && whole(a) {
            return Some(a);
        }
        match (&self.get(a).kind, &self.get(b).kind) {
            (M2TypeKind::IntLit, M2TypeKind::Int { .. }) => Some(b),
            (M2TypeKind::Int { .. }, M2TypeKind::IntLit) => Some(a),
            (M2TypeKind::RealLit, M2TypeKind::Real(_)) => Some(b),
            (M2TypeKind::Real(_), M2TypeKind::RealLit) => Some(a),
            (M2TypeKind::Address, M2TypeKind::Int { .. } | M2TypeKind::IntLit) => Some(a),
            (M2TypeKind::Int { .. } | M2TypeKind::IntLit, M2TypeKind::Address) => Some(b),
            (M2TypeKind::Address, M2TypeKind::Address) => Some(a),
            _ => None,
        }
    }

    pub fn materialize_lit(&self, id: M2TypeId) -> M2TypeId {
        match self.get(id).kind {
            M2TypeKind::IntLit => self.ty_integer,
            M2TypeKind::RealLit => self.ty_longreal,
            M2TypeKind::ComplexLit => self.ty_longcomplex,
            _ => id,
        }
    }

    /// The whole numbers a SYSTEM storage type holds: those whose two's
    /// complement or unsigned representation fits in its size.
    pub fn storage_bounds(&self, id: M2TypeId) -> Option<(i128, i128)> {
        let t = self.get(self.resolve_opaque(id));
        let bits = match t.kind {
            M2TypeKind::Word | M2TypeKind::Byte => (t.size * 8) as u32,
            _ => return None,
        };
        Some((-(1i128 << (bits - 1)), (1i128 << bits) - 1))
    }

    pub fn load_width(&self, id: M2TypeId) -> Option<(IntWidth, bool)> {
        let ty = self.get(self.resolve_opaque(id));
        if let M2TypeKind::Subrange {
            packed: true, low, ..
        } = ty.kind
        {
            return Some((IntWidth::from_size(ty.size)?, low < 0));
        }
        let base = self.base_type(id);
        match self.get(base).kind {
            M2TypeKind::Boolean => Some((
                IntWidth::from_size(self.get(base).size).unwrap_or(IntWidth::I8),
                false,
            )),
            M2TypeKind::Char | M2TypeKind::Byte => Some((IntWidth::I8, false)),
            M2TypeKind::Word => Some((IntWidth::from_size(self.get(base).size)?, false)),
            M2TypeKind::Int { width, signed } => Some((width, signed)),
            M2TypeKind::Enum { width, .. } => Some((width, false)),
            M2TypeKind::Set {
                width, words: 1, ..
            } => Some((width, false)),
            M2TypeKind::Pointer { .. }
            | M2TypeKind::Procedure(_)
            | M2TypeKind::Address
            | M2TypeKind::Nil
            | M2TypeKind::Opaque { .. } => Some((self.ptr_int_width(), false)),
            M2TypeKind::IntLit => Some((IntWidth::I64, true)),
            _ => None,
        }
    }

    pub fn real_width(&self, id: M2TypeId) -> Option<RealWidth> {
        match self.get(self.resolve_opaque(id)).kind {
            M2TypeKind::Real(w) => Some(w),
            M2TypeKind::RealLit => self.real_width(self.ty_longreal),
            _ => None,
        }
    }
}
