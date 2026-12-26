//! Type checking of function bodies. A body is checked once, with the type parameters of the
//! function abstract, and lowered for each instance with the types found here.

pub(crate) mod body;
// TODO: the check of bodies for borrows is not connected yet, and it uses the rest of the
// lifetimes in declarations.
#[allow(dead_code)]
mod borrows;
pub(crate) mod capture;
mod coerce;
mod coherence;
#[allow(dead_code)]
mod declared;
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
#[allow(dead_code)]
mod lifetimes;
pub(crate) mod lower;
mod method;
mod moves;
pub(crate) mod op;
mod opaque;
pub(crate) mod owner;
mod pat;
mod path;
#[allow(dead_code)]
mod positions;
mod recursion;
pub(crate) mod select;
pub(crate) mod ty;
mod well_formed;
