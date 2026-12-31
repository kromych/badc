//! What the passes read from the thread running them: the settings a test
//! makes for its thread and, in unit tests, the work counted there, which
//! a thread running passes for another takes from it and hands back.

#[cfg(any(feature = "std", test))]
use core::cell::Cell;

// What a lowering hands to another thread, and what threads share.
const _: () = {
    const fn send<T: Send>() {}
    const fn sync<T: Sync>() {}
    send::<crate::badc_codegen::ir::FunctionSsa>();
    send::<super::reg_alloc::Allocation>();
    sync::<crate::badc_codegen::ir::FunctionSsa>();
};

/// The settings a test makes for the passes on its thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Settings {
    /// Phi promotion forced on or off; unset, it is on.
    pub phi_promote: Option<bool>,
    /// The integer and floating-point register caps.
    pub register_caps: Option<(usize, usize)>,
    /// The allocator's crowd bounds.
    pub crowd_bounds: Option<(usize, usize)>,
    /// Every function's scalar slots colored by spans.
    pub spans: bool,
    /// Every allocation checked, as under `BADC_VERIFY_ALLOC`.
    pub check_allocations: bool,
    /// The threads the pool's calls take, lent or not.
    pub threads: Option<usize>,
    /// No more functions than necessary are allocated at a time.
    pub short_runs: bool,
    /// Each function is emitted apart from all others.
    pub single_parts: bool,
    /// Running a chunk of a pool call: a nested call stays on the thread.
    pub in_pool: bool,
}

impl Settings {
    pub(crate) const NONE: Self = Self {
        phi_promote: None,
        register_caps: None,
        crowd_bounds: None,
        spans: false,
        check_allocations: false,
        threads: None,
        short_runs: false,
        single_parts: false,
        in_pool: false,
    };
}

#[cfg(any(feature = "std", test))]
std::thread_local! {
    static SETTINGS: Cell<Settings> = const { Cell::new(Settings::NONE) };
}

pub(crate) fn settings() -> Settings {
    #[cfg(any(feature = "std", test))]
    return SETTINGS.with(Cell::get);
    #[cfg(not(any(feature = "std", test)))]
    Settings::NONE
}

/// Run `f` with this thread's settings changed by `change`, restoring them
/// on return or unwind.
#[cfg(any(feature = "std", test))]
pub(crate) fn with_settings<R>(change: impl FnOnce(&mut Settings), f: impl FnOnce() -> R) -> R {
    struct Restore(Settings);
    impl Drop for Restore {
        fn drop(&mut self) {
            SETTINGS.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(settings());
    let mut next = settings();
    change(&mut next);
    SETTINGS.with(|c| c.set(next));
    f()
}

/// The work the passes on a thread did, counted rather than timed.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Work {
    pub split_phi_entries: u64,
    pub thread_phi_reach_visits: u64,
    pub thread_phi_runs: u64,
    pub sroa_unread_scan: u64,
    pub alloc_analyses: u64,
    pub alloc_colorings: u64,
    /// The use-weight and density costs of the last density trial.
    pub alloc_density_trial: Option<(u64, u64)>,
    pub alloc_phis_crowded: u64,
    pub licm_between_visits: u64,
    pub interference_pairs: u64,
    pub ssa_builds: u64,
    pub loop_saves_preds_asked: u64,
    pub mem2reg_incoming_searches: u64,
    pub edge_list_reads: u64,
    pub coalesce_swept: u64,
    pub coalesce_spanned: u64,
    pub store_forward_state_copies: u64,
    pub build_call_cache_visits: u64,
    pub inline_candidate_entries: u64,
    /// Bytes the asm-name search read, and what re-scanning every template
    /// for every name would have read.
    pub asm_name_search: (u64, u64),
}

#[cfg(test)]
impl Work {
    /// Add the work done after `self`; the later density trial stands.
    pub(crate) fn add(&mut self, later: &Work) {
        let Work {
            split_phi_entries,
            thread_phi_reach_visits,
            thread_phi_runs,
            sroa_unread_scan,
            alloc_analyses,
            alloc_colorings,
            alloc_density_trial,
            alloc_phis_crowded,
            licm_between_visits,
            interference_pairs,
            ssa_builds,
            loop_saves_preds_asked,
            mem2reg_incoming_searches,
            edge_list_reads,
            coalesce_swept,
            coalesce_spanned,
            store_forward_state_copies,
            build_call_cache_visits,
            inline_candidate_entries,
            asm_name_search,
        } = *later;
        self.split_phi_entries += split_phi_entries;
        self.thread_phi_reach_visits += thread_phi_reach_visits;
        self.thread_phi_runs += thread_phi_runs;
        self.sroa_unread_scan += sroa_unread_scan;
        self.alloc_analyses += alloc_analyses;
        self.alloc_colorings += alloc_colorings;
        if alloc_density_trial.is_some() {
            self.alloc_density_trial = alloc_density_trial;
        }
        self.alloc_phis_crowded += alloc_phis_crowded;
        self.licm_between_visits += licm_between_visits;
        self.interference_pairs += interference_pairs;
        self.ssa_builds += ssa_builds;
        self.loop_saves_preds_asked += loop_saves_preds_asked;
        self.mem2reg_incoming_searches += mem2reg_incoming_searches;
        self.edge_list_reads += edge_list_reads;
        self.coalesce_swept += coalesce_swept;
        self.coalesce_spanned += coalesce_spanned;
        self.store_forward_state_copies += store_forward_state_copies;
        self.build_call_cache_visits += build_call_cache_visits;
        self.inline_candidate_entries += inline_candidate_entries;
        self.asm_name_search.0 += asm_name_search.0;
        self.asm_name_search.1 += asm_name_search.1;
    }
}

#[cfg(test)]
std::thread_local! {
    static WORK: Cell<Work> = Cell::new(Work::default());
}

#[cfg(test)]
pub(crate) fn work() -> Work {
    WORK.with(Cell::get)
}

#[cfg(test)]
pub(crate) fn count(f: impl FnOnce(&mut Work)) {
    WORK.with(|c| {
        let mut w = c.get();
        f(&mut w);
        c.set(w);
    });
}

/// The work counted on this thread, which starts counting from zero.
#[cfg(test)]
pub(crate) fn take_work() -> Work {
    WORK.with(Cell::take)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_adds_in_order_and_the_last_density_trial_stands() {
        count(|w| {
            w.alloc_colorings = 2;
            w.alloc_density_trial = Some((1, 2));
        });
        let mut first = take_work();
        assert_eq!(work(), Work::default());
        let later = Work {
            alloc_colorings: 3,
            asm_name_search: (4, 5),
            ..Work::default()
        };
        first.add(&later);
        assert_eq!(first.alloc_colorings, 5);
        assert_eq!(first.alloc_density_trial, Some((1, 2)));
        first.add(&Work {
            alloc_density_trial: Some((3, 4)),
            ..Work::default()
        });
        assert_eq!(first.alloc_density_trial, Some((3, 4)));
        assert_eq!(first.asm_name_search, (4, 5));
    }

    #[test]
    fn settings_are_restored_after_the_run() {
        let inner = with_settings(|s| s.spans = true, settings);
        assert!(inner.spans);
        assert_eq!(settings(), Settings::NONE);
    }
}
