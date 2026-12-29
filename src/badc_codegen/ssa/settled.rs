//! The body states at which a pass found nothing to change, so a run of
//! the pass on such a state again returns without walking the body.

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::fmt;

use crate::badc_codegen::ir::{BodyKey, FunctionSsa};
use crate::badc_codegen::passes::value_range::Range;

/// A pass that a state of the body can settle.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Step<'a> {
    MergeBlocks,
    Constfold,
    FoldSelects,
    FoldAddrCompares,
    FoldLoads,
    FoldTemplateLoads,
    FoldDataQueries,
    FoldConstLoads,
    ConstfoldBranch,
    FoldConvergingArms,
    ThreadAndPrune,
    /// With the ranges of the parameters, which this one reads as well.
    ValueRange(&'a [Range]),
}

impl Step<'_> {
    fn bit(self) -> u16 {
        1 << match self {
            Step::MergeBlocks => 0,
            Step::Constfold => 1,
            Step::FoldSelects => 2,
            Step::FoldAddrCompares => 3,
            Step::FoldLoads => 4,
            Step::FoldTemplateLoads => 5,
            Step::FoldDataQueries => 6,
            Step::FoldConstLoads => 7,
            Step::ConstfoldBranch => 8,
            Step::FoldConvergingArms => 9,
            Step::ThreadAndPrune => 10,
            Step::ValueRange(_) => 11,
        }
    }
}

/// The passes that changed nothing at one state of the body.
#[derive(Clone)]
struct State {
    key: BodyKey,
    /// [`Step::bit`] of each.
    steps: u16,
    /// Those of [`Step::ValueRange`].
    params: Vec<Range>,
}

/// The last state of the body at which a pass changed nothing. A write to the
/// body ends it: no two states have the same key.
#[derive(Clone, Default)]
pub struct Settled(Option<Box<State>>);

impl Settled {
    #[cfg(feature = "codegen_test")]
    pub(crate) fn bytes(&self) -> usize {
        self.0.as_ref().map_or(0, |s| {
            core::mem::size_of::<State>() + s.params.capacity() * core::mem::size_of::<Range>()
        })
    }

    pub(crate) fn holds(&self, step: Step<'_>, key: BodyKey) -> bool {
        let Some(state) = &self.0 else {
            return false;
        };
        let reads_same = match step {
            Step::ValueRange(params) => state.params == params,
            _ => true,
        };
        state.key == key && state.steps & step.bit() != 0 && reads_same
    }

    fn note(&mut self, step: Step<'_>, key: BodyKey) {
        let state = self.0.get_or_insert_with(|| {
            Box::new(State {
                key,
                steps: 0,
                params: Vec::new(),
            })
        });
        if state.key != key {
            (state.key, state.steps) = (key, 0);
        }
        state.steps |= step.bit();
        if let Step::ValueRange(params) = step {
            state.params = params.to_vec();
        }
    }
}

impl fmt::Debug for Settled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Settled")
    }
}

/// Run `pass`, which reads only the body, its marks, and what `step` holds,
/// unless it already left this state unchanged; a skipped run returns the
/// default result, which the pass returns for a run that changes nothing.
/// A run that writes no array of the body and returns the default is
/// what records the state, so a pass needs no change flag of its own.
/// Debug builds run a skipped pass on a copy and fail if it changes it.
pub(crate) fn unless_settled<R: Default + PartialEq + fmt::Debug>(
    func: &mut FunctionSsa,
    step: Step<'_>,
    pass: impl Fn(&mut FunctionSsa) -> R,
) -> R {
    let key = func.body_key();
    if func.settled.holds(step, key) {
        if cfg!(debug_assertions) {
            let mut copy = func.clone();
            let r = pass(&mut copy);
            assert!(
                r == R::default() && copy.body_key() == key,
                "{step:?} settled on a body it changes"
            );
        }
        return R::default();
    }
    let r = pass(func);
    if r == R::default() && func.body_key() == key {
        func.settled.note(step, key);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::{Step, unless_settled};
    use crate::badc_codegen::ir::{Block, FunctionSsa, Inst, Terminator};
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
        unless_settled(&mut f, Step::MergeBlocks, idle);
        unless_settled(&mut f, Step::MergeBlocks, idle);
        assert_eq!(runs.get(), 1 + usize::from(cfg!(debug_assertions)));
        let reporting = |_: &mut FunctionSsa| true;
        assert!(unless_settled(&mut f, Step::Constfold, reporting));
        assert!(unless_settled(&mut f, Step::Constfold, reporting));
        let writing = |f: &mut FunctionSsa| {
            if let Some(Inst::Imm(k)) = f.insts.get_mut(0) {
                *k = 1;
            }
        };
        assert!(f.settled.holds(Step::MergeBlocks, f.body_key()));
        unless_settled(&mut f, Step::FoldSelects, writing);
        assert!(!f.settled.holds(Step::FoldSelects, f.body_key()));
        assert!(!f.settled.holds(Step::MergeBlocks, f.body_key()));
        unless_settled(&mut f, Step::Constfold, |_| ());
        assert!(!f.settled.holds(Step::MergeBlocks, f.body_key()));
    }
}
