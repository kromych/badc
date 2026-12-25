//! Type checking of function bodies. A body is checked once, with the type parameters of the
//! function abstract, and lowered for each instance with the types found here.

pub(crate) mod body;
pub(crate) mod capture;
mod coerce;
mod coherence;
pub(crate) mod defs;
mod dyn_traits;
mod exhaustive;
pub(crate) mod expr;
pub(crate) mod extend;
mod fields;
mod flow;
mod impl_items;
pub(crate) mod infer;
pub(crate) mod instance;
pub(crate) mod lower;
mod method;
mod moves;
pub(crate) mod op;
mod opaque;
pub(crate) mod owner;
mod pat;
mod path;
mod recursion;
pub(crate) mod select;
pub(crate) mod ty;
mod well_formed;
