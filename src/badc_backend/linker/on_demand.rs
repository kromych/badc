//! The member interface and archive rescans shared by in-process and Wasm links.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use super::TargetCLibrary;
use crate::badc_codegen::{C5Error, Program, Target};

pub(crate) use crate::badc_codegen::program::Member;

/// An ordered archive whose index can answer a request without
/// constructing a program when no definition is wanted.
pub trait RuntimeMembers {
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn member(&self, i: usize, wanted: &BTreeSet<String>) -> Result<Option<&Member>, C5Error>;
}

/// Inputs supplied by the caller of an in-process run. The interpreter
/// and the JIT may need different implementations of a runtime function.
pub trait RuntimeSources {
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
    let lent = crate::badc_codegen::threads::LentThreads::take(items.len().saturating_sub(1));
    crate::badc_codegen::threads::run_on(items.iter().collect(), &lent, f)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_backend::object::test_support::empty_program;

    struct Archive(Vec<Member>);

    impl RuntimeMembers for Archive {
        fn len(&self) -> usize {
            self.0.len()
        }

        fn member(&self, i: usize, wanted: &BTreeSet<String>) -> Result<Option<&Member>, C5Error> {
            let member = &self.0[i];
            Ok(
                (!member.strong.is_disjoint(wanted) || !member.weak.is_disjoint(wanted))
                    .then_some(member),
            )
        }
    }

    #[test]
    fn a_prebuilt_runtime_rescans_for_an_earlier_weak_definition() {
        let member = |strong: &str, weak: &str| Member {
            program: empty_program(),
            strong: BTreeSet::from([String::from(strong)]),
            weak: BTreeSet::from([String::from(weak)]),
        };
        let pool = Archive(vec![
            member("helper", "alias"),
            member("entry", "alt"),
            member("unused", "alt"),
        ]);
        let mut defined = BTreeSet::new();
        let mut undefined = BTreeSet::from([String::from("entry")]);
        let mut order = Vec::new();
        select(&pool, &mut defined, &mut undefined, |m| {
            order.push(m.strong.first().unwrap().clone());
            Ok(if m.strong.contains("entry") {
                vec![String::from("alias")]
            } else {
                Vec::new()
            })
        })
        .unwrap();
        assert_eq!(order, ["entry", "helper"]);
        assert!(undefined.is_empty());
        assert_eq!(
            defined,
            ["alias", "alt", "entry", "helper"].map(String::from).into()
        );
    }
}
