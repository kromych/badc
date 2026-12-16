//! The body states at which a pass found nothing to change, so a run of
//! the pass on such a state again returns without walking the body.

use alloc::vec::Vec;
#[cfg(not(feature = "std"))]
use core::cell::RefCell;
use core::fmt;

use crate::c5::codegen::passes::value_range::Range;
use crate::c5::ir::{BodyKey, FunctionSsa};

/// Per pass, the body state and the parameter ranges at which it last
/// changed nothing.
#[cfg(feature = "std")]
#[derive(Default)]
pub(crate) struct Settled(std::sync::Mutex<Vec<(&'static str, BodyKey, Vec<Range>)>>);

#[cfg(not(feature = "std"))]
#[derive(Clone, Default)]
pub(crate) struct Settled(RefCell<Vec<(&'static str, BodyKey, Vec<Range>)>>);

#[cfg(feature = "std")]
impl Clone for Settled {
    fn clone(&self) -> Self {
        let inner = self.0.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Self(std::sync::Mutex::new(inner))
    }
}

impl Settled {
    pub(crate) fn holds(&self, pass: &'static str, key: BodyKey, params: &[Range]) -> bool {
        #[cfg(feature = "std")]
        let guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(not(feature = "std"))]
        let guard = self.0.borrow();
        (guard.iter()).any(|(p, k, r)| *p == pass && *k == key && r == params)
    }

    pub(crate) fn note(&self, pass: &'static str, key: BodyKey, params: &[Range]) {
        #[cfg(feature = "std")]
        let mut held = self.0.lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(not(feature = "std"))]
        let mut held = self.0.borrow_mut();
        held.retain(|(p, ..)| *p != pass);
        held.push((pass, key, params.to_vec()));
    }
}

impl fmt::Debug for Settled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Settled")
    }
}

/// Run `pass`, which reads only the body, its marks and `params`, unless
/// it already left this state unchanged; a skipped run returns the
/// default result, which the pass returns for a run that changes nothing.
/// A run that writes no array of the body and returns the default is
/// what records the state, so a pass needs no change flag of its own.
/// Debug builds run a skipped pass on a copy and fail if it changes it.
pub(crate) fn unless_settled<R: Default + PartialEq + fmt::Debug>(
    func: &mut FunctionSsa,
    pass_name: &'static str,
    params: &[Range],
    pass: impl Fn(&mut FunctionSsa) -> R,
) -> R {
    let key = func.body_key();
    if func.settled.holds(pass_name, key, params) {
        if cfg!(debug_assertions) {
            let mut copy = func.clone();
            let r = pass(&mut copy);
            assert!(
                r == R::default() && copy.body_key() == key,
                "`{pass_name}` settled on a body it changes"
            );
        }
        return R::default();
    }
    let r = pass(func);
    if r == R::default() && func.body_key() == key {
        func.settled.note(pass_name, key, params);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::unless_settled;
    use crate::c5::ir::{Block, FunctionSsa, Inst, Terminator};
    use alloc::vec;
    use core::cell::Cell;

    fn body() -> FunctionSsa {
        FunctionSsa {
            insts: vec![Inst::Imm(1)].into(),
            blocks: vec![Block {
                start_pc: 0,
                term_src: Default::default(),
                inst_range: 0..1,
                terminator: Terminator::Return(Some(0)),
            }]
            .into(),
            ..Default::default()
        }
    }

    /// A run that writes nothing and reports no change records the state;
    /// a run that reports a change or writes the body does not, and a
    /// write ends the record.
    #[test]
    fn only_a_run_that_changes_nothing_is_recorded() {
        let mut f = body();
        let runs = Cell::new(0);
        let idle = |_: &mut FunctionSsa| runs.set(runs.get() + 1);
        unless_settled(&mut f, "idle", &[], idle);
        unless_settled(&mut f, "idle", &[], idle);
        assert_eq!(runs.get(), 1 + usize::from(cfg!(debug_assertions)));
        let reporting = |_: &mut FunctionSsa| true;
        assert!(unless_settled(&mut f, "reporting", &[], reporting));
        assert!(unless_settled(&mut f, "reporting", &[], reporting));
        let writing = |f: &mut FunctionSsa| {
            if let Some(Inst::Imm(k)) = f.insts.get_mut(0) {
                *k = 1;
            }
        };
        unless_settled(&mut f, "writing", &[], writing);
        assert!(!f.settled.holds("writing", f.body_key(), &[]));
        f.insts[0] = Inst::Imm(2);
        assert!(!f.settled.holds("idle", f.body_key(), &[]));
    }
}
