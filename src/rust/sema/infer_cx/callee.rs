//! The function that inference selects for a call, and the steps from the receiver to `self`.

use super::super::builtin_methods::BuiltinClass;
use super::super::generics::GenericFnId;
use super::super::{ExternFnId, FnId, TraitId};

/// Where the function that a path or a method call names is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FnSource {
    /// A function whose signature has no type parameters.
    Fn(FnId),
    Extern(ExternFnId),
    /// A free function. A method of `str`, slices, and arrays is one of their `core` module.
    Free(GenericFnId),
    /// A function of the inherent impl with this index.
    Inherent(usize),
    /// A function of a trait. The impl follows from the solved `Self`.
    Trait(TraitId),
    /// A method of a primitive type that the compiler implements.
    Builtin(BuiltinClass),
}

/// The steps from a receiver to the `self` argument, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Adjust {
    pub derefs: usize,
    /// The mutability of the reference taken to the result.
    pub autoref: Option<bool>,
    /// The reference to an array becomes one to a slice.
    pub unsize: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SolvedCallee {
    pub source: FnSource,
    /// `None` for a path.
    pub adjust: Option<Adjust>,
}
