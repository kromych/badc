//! Whether a body keeps the rules for references: none is used after what it points to is gone,
//! and nothing changes behind a shared one or is used next to a mutable one.

mod bounds;
mod closures;
mod lives;
mod normal;

use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::hash::HashMap;

use super::defs::Res;
use super::select::Cx;
use crate::rust::diag::RustError;

use bounds::Known;
use closures::Scheme;
use lives::{Life, Lives};

/// The check of one body.
pub(super) struct Borrows<'u, 'a> {
    cx: &'u mut Cx<'a>,
    lives: Lives,
    /// The bounds in scope with those of their supertraits.
    env: Rc<[Known]>,
    /// For each type parameter the lifetime that all in it outlive.
    types: Vec<Life>,
    /// The goals that are being proven, the outermost first.
    open_goals: Vec<Known>,
    schemes: HashMap<u32, Rc<Scheme>>,
    errors: Vec<RustError>,
}

impl Borrows<'_, '_> {
    /// Notes an error in a declaration, which the check of that reports as well.
    fn failed(&mut self, e: RustError) {
        self.errors.push(e);
    }

    fn ok<T>(&mut self, result: Res<T>) -> Option<T> {
        result.map_err(|e| self.failed(e)).ok()
    }

    /// The lifetime that all lifetimes in the type parameter with this index outlive.
    fn of_type(&self, param: u32) -> Life {
        self.types[param as usize]
    }
}
