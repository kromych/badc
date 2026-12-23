//! Kind type parameters (F2018 7.4): the kinds each intrinsic type supports, the
//! default kinds `-fdefault-integer-8` and `-fdefault-real-8` select, and ISO_C_BINDING's.

use alloc::vec::Vec;
use core::fmt;

use crate::badc_codegen::softfloat::Format;
use crate::badc_codegen::target::{CInt, Target};

/// An intrinsic type, the domain of a kind type parameter value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeCategory {
    Integer,
    Real,
    Complex,
    Logical,
    Character,
}

impl TypeCategory {
    pub const fn name(self) -> &'static str {
        match self {
            TypeCategory::Integer => "INTEGER",
            TypeCategory::Real => "REAL",
            TypeCategory::Complex => "COMPLEX",
            TypeCategory::Logical => "LOGICAL",
            TypeCategory::Character => "CHARACTER",
        }
    }

    /// The supported kind values, ascending.
    pub const fn supported(self) -> &'static [u8] {
        match self {
            TypeCategory::Integer | TypeCategory::Logical => &[1, 2, 4, 8],
            TypeCategory::Real | TypeCategory::Complex => &[4, 8],
            TypeCategory::Character => &[1],
        }
    }
}

/// A kind type parameter value that names no representation method the processor provides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnsupportedKind {
    pub category: TypeCategory,
    pub value: i64,
}

impl fmt::Display for UnsupportedKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unsupported {} kind ({})",
            self.category.name(),
            self.value
        )
    }
}

/// The default INTEGER and REAL kinds; default LOGICAL takes the INTEGER kind and default
/// COMPLEX the REAL kind, as under gfortran's options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kinds {
    pub int: u8,
    pub real: u8,
}

impl Default for Kinds {
    fn default() -> Self {
        Self { int: 4, real: 4 }
    }
}

impl Kinds {
    /// The kind of DOUBLE PRECISION, which `-fdefault-real-8` leaves at 8.
    pub const DOUBLE: u8 = 8;

    pub const fn logical(self) -> u8 {
        self.int
    }

    pub const fn complex(self) -> u8 {
        self.real
    }

    pub const fn default_of(self, category: TypeCategory) -> u8 {
        match category {
            TypeCategory::Integer | TypeCategory::Logical => self.int,
            TypeCategory::Real | TypeCategory::Complex => self.real,
            TypeCategory::Character => 1,
        }
    }

    /// The kind `value` names for `category`.
    pub fn resolve(category: TypeCategory, value: i64) -> Result<u8, UnsupportedKind> {
        u8::try_from(value)
            .ok()
            .filter(|k| category.supported().contains(k))
            .ok_or(UnsupportedKind { category, value })
    }
}

/// The binary format of REAL kind `kind`.
pub const fn real_format(kind: u8) -> Option<Format> {
    match kind {
        4 => Some(Format::F32),
        8 => Some(Format::F64),
        _ => None,
    }
}

/// PRECISION and RANGE (F2018 16.9.157, 16.9.165) of the model of binary `format`.
pub fn decimal_model(format: Format) -> (i64, i64) {
    // floor(n * log10(2)), exact for n below 2^20.
    let digits = |n: i64| n * 301_029_995_664 / 1_000_000_000_000;
    let p = i64::from(format.precision()) - 1;
    (digits(p), digits(i64::from(format.max_exponent()) - 1))
}

/// The ISO_C_BINDING kind of a C floating type of binary `format` (F2018 18.2.2): the REAL
/// kind of its precision and range; else -1 if no REAL kind has its precision, -2 if none
/// has its range, -3 if neither, -4 if two kinds have one each.
pub fn c_real_kind(format: Format) -> i64 {
    let (p, r) = decimal_model(format);
    let models = || {
        TypeCategory::Real.supported().iter().filter_map(|&k| {
            let m = decimal_model(real_format(k)?);
            Some((k, m))
        })
    };
    if let Some((k, _)) = models().find(|&(_, m)| m == (p, r)) {
        return i64::from(k);
    }
    let has_p = models().any(|(_, m)| m.0 == p);
    let has_r = models().any(|(_, m)| m.1 == r);
    match (has_p, has_r) {
        (false, false) => -3,
        (false, true) => -1,
        (true, false) => -2,
        (true, true) => -4,
    }
}

/// The kind constants of ISO_C_BINDING (F2018 18.2.2) on `target`, from the C data model
/// the C frontend predefines.
pub fn c_binding(target: Target) -> Vec<(&'static str, i64)> {
    let m = target.stdint_model(false);
    let int = |ty: CInt| target.c_int_bytes(ty, false) as i64;
    let (float, double) = (c_real_kind(Format::F32), c_real_kind(Format::F64));
    let long_double = c_real_kind(target.long_double().format());
    alloc::vec![
        ("c_signed_char", int(CInt::SignedChar)),
        ("c_short", int(CInt::Short)),
        ("c_int", int(CInt::Int)),
        ("c_long", int(CInt::Long)),
        ("c_long_long", int(CInt::LongLong)),
        ("c_size_t", int(m.intptr)),
        ("c_int8_t", int(CInt::SignedChar)),
        ("c_int16_t", int(CInt::Short)),
        ("c_int32_t", int(CInt::Int)),
        ("c_int64_t", int(m.int64)),
        ("c_int_least8_t", int(CInt::SignedChar)),
        ("c_int_least16_t", int(CInt::Short)),
        ("c_int_least32_t", int(CInt::Int)),
        ("c_int_least64_t", int(m.int64)),
        ("c_int_fast8_t", int(CInt::SignedChar)),
        ("c_int_fast16_t", int(m.fast16)),
        ("c_int_fast32_t", int(m.fast32)),
        ("c_int_fast64_t", int(m.int64)),
        ("c_intmax_t", int(m.intmax)),
        ("c_intptr_t", int(m.intptr)),
        ("c_ptrdiff_t", int(m.intptr)),
        ("c_float", float),
        ("c_double", double),
        ("c_long_double", long_double),
        ("c_float_complex", float),
        ("c_double_complex", double),
        ("c_long_double_complex", long_double),
        ("c_bool", 1),
        ("c_char", 1),
    ]
}
