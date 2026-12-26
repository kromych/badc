//! What closures demand of lifetimes. The body of a closure is checked for all lifetimes in its
//! signature. What it demands of them holds for each call.

use alloc::rc::Rc;
use alloc::vec::Vec;

use super::super::ty::Ty;
use super::Borrows;
use super::bounds::Signature;
use super::lives::{Life, Live};
use crate::rust::ast::Family;

/// A lifetime in the type of a closure or a coroutine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Slot {
    /// The position with this number in the types of the parameters and of the result.
    Signature(u32),
    /// The position with this number in the types of the captures.
    Capture(u32),
    /// One of the function around it.
    Outer(Life),
}

/// The signature of a closure or a coroutine, and what its body demands.
#[derive(Debug, Default)]
pub(super) struct Scheme {
    pub params: Vec<Ty>,
    /// The result, or the output of the future.
    pub ret: Option<Ty>,
    /// The first of each pair has to outlive the second one.
    pub demands: Vec<(Slot, Slot)>,
}

impl Borrows<'_, '_> {
    /// The signature of the closure or coroutine `id` with the captures of `value`, for
    /// lifetimes that the check finds.
    pub(super) fn closure_signature(
        &mut self,
        id: u32,
        value: &Live,
        _family: Family,
    ) -> Option<Signature> {
        let scheme = Rc::clone(self.schemes.get(&id)?);
        let mut own = Vec::new();
        let mut open = |s: &mut Self, ty: Ty| {
            let count = s.count(ty);
            let lives = s.lives.open_list(count);
            own.extend_from_slice(&lives);
            Live { ty, lives }
        };
        let params = scheme.params.iter().map(|&t| open(self, t)).collect();
        let ret = open(self, scheme.ret?);
        let of = |slot: &Slot| match slot {
            Slot::Signature(i) => own[*i as usize],
            Slot::Capture(i) => value.lives[*i as usize],
            Slot::Outer(life) => *life,
        };
        for (longer, shorter) in &scheme.demands {
            self.lives.outlives(of(longer), of(shorter));
        }
        Some(Signature { params, ret })
    }

    /// The output of the coroutine `id`.
    pub(super) fn output_of(&mut self, id: u32, value: &Live) -> Option<Live> {
        let signature = self.closure_signature(id, value, Family::Plain);
        signature.map(|s| s.ret)
    }
}
