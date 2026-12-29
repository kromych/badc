//! Type checking of function bodies. A body is checked once, with the type parameters of the
//! function abstract, and lowered for each instance with the types found here.

mod assembly;
pub(crate) mod body;
mod borrows;
pub(crate) mod capture;
mod coerce;
mod coherence;
mod conversions;
mod declared;
pub(crate) mod defs;
mod destructors;
mod dropped;
mod dyn_traits;
mod exhaustive;
pub(crate) mod expr;
pub(crate) mod extend;
mod fields;
mod flow;
mod forms;
mod impl_items;
mod implied;
pub(crate) mod infer;
pub(crate) mod instance;
mod known;
mod lifetimes;
mod lints;
pub(crate) mod lower;
mod method;
mod moves;
pub(crate) mod op;
mod opaque;
pub(crate) mod owner;
mod pat;
mod path;
mod positions;
mod privacy;
mod promote;
mod recursion;
pub(crate) mod repr;
pub(crate) mod select;
mod special;
#[cfg(feature = "codegen_test")]
mod survey;
pub(crate) mod ty;
mod well_formed;
