//! Type checking of function bodies. A body is checked once, with the type parameters of the
//! function abstract, and lowered for each instance with the types found here.

pub(crate) mod defs;
pub(crate) mod infer;
pub(crate) mod lower;
pub(crate) mod select;
pub(crate) mod ty;
