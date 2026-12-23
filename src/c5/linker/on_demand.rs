//! The member interface and archive rescans shared by in-process and Wasm links.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use super::TargetCLibrary;
use crate::c5::{C5Error, Program, Target};

pub(crate) use crate::c5::program::Member;

pub(crate) trait RuntimeMembers {
    fn len(&self) -> usize;
    fn member(&self, i: usize, wanted: &BTreeSet<String>) -> Result<Option<&Member>, C5Error>;
}

pub(crate) trait RuntimeSources {
    fn ahead(&self) -> usize;
    fn joined_units(&self, program: &Program) -> Result<Option<Vec<Program>>, C5Error>;
    fn required(&self) -> &[String];
    fn members(&self) -> Result<&dyn RuntimeMembers, C5Error>;
    fn interp_members(&self) -> Result<&dyn RuntimeMembers, C5Error>;
    fn library(&self, target: Target) -> TargetCLibrary;
}

/// `f` over `items` on the calling thread and the threads the budget lends;
/// the results come back in the order of `items`.
pub fn map_concurrently<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let lent = crate::c5::threads::LentThreads::take(items.len().saturating_sub(1));
    crate::c5::threads::run_on(items.iter().collect(), &lent, f)
}

/// Pull, as a link rescans an archive, each member defining a name in
/// `undefined`, globally or weakly (gABI, Symbol Table), until a pass pulls
/// none; `pull` joins a member and returns the strong references it leaves
/// undefined.
pub(crate) fn select(
    pool: &dyn RuntimeMembers,
    defined: &mut BTreeSet<String>,
    undefined: &mut BTreeSet<String>,
    mut pull: impl FnMut(&Member) -> Result<Vec<String>, C5Error>,
) -> Result<(), C5Error> {
    let count = pool.len();
    let mut pulled = alloc::vec![false; count];
    let pull_wanted = |pulled: &mut Vec<bool>, i: usize| {
        if pulled[i] {
            return Ok(false);
        }
        let Some(m) = pool.member(i, undefined)? else {
            return Ok(false);
        };
        let names = || m.strong.iter().chain(&m.weak);
        if !names().any(|n| undefined.contains(n)) {
            return Ok(false);
        }
        pulled[i] = true;
        for n in names() {
            undefined.remove(n);
            defined.insert(n.clone());
        }
        for n in pull(m)? {
            if !defined.contains(&n) {
                undefined.insert(n);
            }
        }
        Ok(true)
    };
    super::rescan_members(count, &mut pulled, pull_wanted, |_| false)
}
