//! The scopes of a function body, and the run-time control flow around them.

use super::super::comptime_val::{ComptimeHeap, FlowCause, RunTimeFlow};
use super::{FnAnalyzer, Scope};
use crate::zig::span::Span;
use alloc::vec;
use alloc::vec::Vec;
use core::ops::{Deref, DerefMut};

/// The scopes around the code being analyzed, the innermost last. The heap has
/// the control flow of that one.
pub(super) struct Scopes(Vec<Scope>);

impl Deref for Scopes {
    type Target = [Scope];

    fn deref(&self) -> &[Scope] {
        &self.0
    }
}

impl DerefMut for Scopes {
    fn deref_mut(&mut self) -> &mut [Scope] {
        &mut self.0
    }
}

impl Scopes {
    /// The scopes of a body whose outermost one, `root`, is under `flow`.
    pub(super) fn of_body(root: Scope, flow: Option<RunTimeFlow>) -> Self {
        Self(vec![Scope { flow, ..root }])
    }

    pub(super) fn flow(&self) -> Option<RunTimeFlow> {
        self.0.last().and_then(|s| s.flow)
    }

    fn push(&mut self, scope: Scope, flow: Option<RunTimeFlow>, heap: &mut ComptimeHeap) {
        self.0.push(Scope { flow, ..scope });
        heap.flow = flow;
    }

    fn pop(&mut self, heap: &mut ComptimeHeap) -> Scope {
        let scope = self.0.pop().expect("a scope to leave");
        heap.flow = self.flow();
        scope
    }

    pub(super) fn into_root(mut self) -> Scope {
        self.0.swap_remove(0)
    }
}

impl<'a> FnAnalyzer<'a> {
    /// Enters `scope`, which runs whenever the code around it does.
    pub(super) fn enter(&mut self, scope: Scope) {
        let flow = self.scopes.flow();
        self.scopes.push(scope, flow, &mut self.sema.heap);
    }

    /// Enters `scope`, which runs as `cause`, if any, decides at run time.
    pub(super) fn enter_under(&mut self, cause: Option<FlowCause>, scope: Scope) {
        let Some(cause) = cause else {
            return self.enter(scope);
        };
        let flow = RunTimeFlow {
            cause,
            depth: self.flow_depth() + 1,
            first_slot: self.sema.heap.next_slot(),
        };
        self.scopes.push(scope, Some(flow), &mut self.sema.heap);
    }

    pub(super) fn leave(&mut self) -> Scope {
        self.scopes.pop(&mut self.sema.heap)
    }

    /// Analyzes code that runs as `cause`, if any, decides at run time.
    pub(super) fn under<T>(
        &mut self,
        cause: Option<FlowCause>,
        analyze: impl FnOnce(&mut Self) -> T,
    ) -> T {
        self.enter_under(cause, Scope::new());
        let result = analyze(self);
        self.leave();
        result
    }

    pub(super) fn condition(&self, at: Span) -> Option<FlowCause> {
        Some(FlowCause::Condition(self.file, at))
    }

    /// The number of run-time conditions and loops around the code.
    pub(super) fn flow_depth(&self) -> u32 {
        self.scopes.flow().map_or(0, |f| f.depth)
    }

    /// Whether a `continue` of the `inline` loop `target` is under no more
    /// control flow of the run time than the loop is. Reported if not.
    pub(super) fn check_inline_continue(&mut self, target: usize, span: Span) -> bool {
        let depth = self.scopes[target].flow.map_or(0, |f| f.depth);
        let Some(here) = self.scopes.flow().filter(|f| f.depth > depth) else {
            return true;
        };
        let (FlowCause::Condition(file, at) | FlowCause::Loop(file, at)) = here.cause;
        let msg = "comptime control flow inside runtime block";
        let note = (at, "runtime control flow here");
        (self.sema).err_with_note_in(self.file, span, msg, file, note);
        false
    }

    /// What follows in the labeled block `target` depends on whether a
    /// `break` out of it was reached, as Zig's `zirBreak` records.
    pub(super) fn note_break(&mut self, target: usize) {
        let (Some(here), first_slot) = (self.scopes.flow(), self.sema.heap.next_slot()) else {
            return;
        };
        let (FlowCause::Condition(file, at) | FlowCause::Loop(file, at)) = here.cause;
        let flow = &mut self.scopes[target].flow;
        *flow = Some(RunTimeFlow {
            cause: flow.map_or(FlowCause::Condition(file, at), |f| f.cause),
            depth: flow.map_or(0, |f| f.depth) + 1,
            first_slot,
        });
    }
}
