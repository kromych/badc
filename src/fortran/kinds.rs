//! Kind type parameters (F2018 7.4): the kinds each intrinsic type supports and the
//! default kinds `-fdefault-integer-8` and `-fdefault-real-8` select.

use core::fmt;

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
