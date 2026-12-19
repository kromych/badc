//! The functions libc/lib defines on Windows that msvcrt.dll or ucrtbase.dll
//! also exports, as read from the two machines' System32. A bundled header
//! names each of [`CRT_DEFINED`] `__c5_X` ([`crt_function`]), so its callers take
//! libc/lib's definition whatever library the line names; the source defines
//! the plain name as a weak alias of it, which answers a program that declares
//! the function itself when no library on the line exports it, and a
//! program's own definition of the function answers both names
//! ([`program_alias`]). The other three lists keep the plain name, each for
//! the reason it gives.

use alloc::string::String;

/// The other name of the table function `name` links as, `__c5_X` for `X`
/// and `X` for `__c5_X`, which a unit's external definition of it also
/// defines when the unit does not (`defines`): whether the unit includes the
/// bundled Windows header must not change who answers a call to `X`.
pub fn program_alias(name: &str, defines: impl Fn(&str) -> bool) -> Option<String> {
    let other = match crt_function(name) {
        Some(x) => String::from(x),
        None if CRT_DEFINED.binary_search(&name).is_ok() => alloc::format!("__c5_{name}"),
        None => return None,
    };
    (!defines(&other)).then_some(other)
}

/// Give each external definition of a table function in `o`, a program's
/// object in a PE link, its [`program_alias`] with the same binding.
#[cfg(feature = "linker")]
pub fn alias_program_definitions(o: &mut crate::c5::linker::NativeObject) {
    use crate::c5::linker::{NativeSymSection, NativeSymbol};
    let defined = |s: &NativeSymbol| s.binding != 0 && s.section != NativeSymSection::Undef;
    let defines = |n: &str| o.symbols.iter().any(|s| s.name == n && defined(s));
    let aliases: alloc::vec::Vec<NativeSymbol> = (o.symbols.iter())
        .filter(|s| defined(s))
        .filter_map(|s| {
            let name = program_alias(&s.name, defines)?;
            Some(NativeSymbol { name, ..s.clone() })
        })
        .collect();
    o.symbols.extend(aliases);
}

/// The names a bundled Windows header gives as `__c5_X`, sorted.
#[rustfmt::skip]
pub(crate) const CRT_DEFINED: &[&str] = &[
    "__p__mbcasemap", "__p__mbctype", "_aligned_msize", "_aligned_offset_recalloc",
    "_aligned_recalloc", "_ftelli64", "_get_timezone", "_recalloc", "_strtof_l", "_wcreate_locale",
    "_wcstof_l", "asctime", "atof", "c16rtomb", "c32rtomb", "ctime", "fprintf", "fscanf",
    "fwprintf", "fwscanf", "isblank", "iswblank", "mbrtoc16", "mbrtoc32", "printf", "quick_exit",
    "scanf", "sprintf", "sscanf", "strtod", "strtof", "strtold", "swprintf", "swscanf", "towctrans",
    "vfprintf", "vfwprintf", "vprintf", "vsnprintf", "vsprintf", "vswprintf", "vwprintf", "wcstod",
    "wcstof", "wcstok", "wcstold", "wctrans", "wctype", "wprintf", "wscanf",
];

/// Functions that act on the C runtime's own stream state yield to the runtime
/// on the line, whose streams the program then uses (`super::crt_streams`):
/// the stream accessor and stream locks, which libc/lib defines over
/// msvcrt.dll's, the UCRT's entry points for objects compiled against its
/// headers, and `_getws`, which reads `stdin` under its lock.
#[cfg(test)]
#[rustfmt::skip]
const STREAM_INTERFACE: &[&str] = &[
    "__acrt_iob_func", "__stdio_common_vfprintf", "__stdio_common_vfprintf_p",
    "__stdio_common_vfprintf_s", "__stdio_common_vfscanf", "__stdio_common_vfwprintf",
    "__stdio_common_vfwprintf_p", "__stdio_common_vfwprintf_s", "__stdio_common_vfwscanf",
    "_getws", "_lock_file", "_unlock_file",
];

/// The functions a bundled header defines `static inline` or lowers to an
/// instruction: its callers run that code, and libc/lib's definition answers
/// a reference that never saw the header. Taking the address of `fma`,
/// `fmaf` or `fabsf` references the function, which a C runtime on the line
/// then supplies; a function added here must hold no state for that to be
/// harmless.
#[cfg(test)]
#[rustfmt::skip]
const HEADER_INLINE: &[&str] = &[
    "_atoflt", "copysign", "copysignf", "copysignl", "div", "fabsf", "fdim", "fdimf", "fdiml",
    "fma", "fmaf", "fmal", "imaxabs", "imaxdiv", "labs", "ldiv", "llabs", "lldiv", "scalbln",
    "scalblnf", "scalblnl", "scalbn", "scalbnf", "scalbnl", "strtoimax", "strtoumax",
];

/// The function a bundled Windows header's `__c5_X` names.
pub(crate) fn crt_function(link: &str) -> Option<&str> {
    link.strip_prefix("__c5_")
        .filter(|x| CRT_DEFINED.binary_search(x).is_ok())
}

#[cfg(all(test, feature = "linker"))]
mod tests {
    use super::*;
    use crate::c5::Target;
    use crate::c5::compiler::{CompileOptions, Compiler};
    use alloc::collections::BTreeSet;
    use alloc::string::String;
    use alloc::vec::Vec;

    const WINDOWS: [Target; 2] = [Target::WindowsX64, Target::WindowsAarch64];

    /// Each list, then [`crate::c5::runtime::CRT_INTERPOSERS`].
    fn lists() -> [(&'static str, &'static [&'static str]); 4] {
        [
            ("CRT_DEFINED", CRT_DEFINED),
            ("STREAM_INTERFACE", STREAM_INTERFACE),
            ("HEADER_INLINE", HEADER_INLINE),
            ("CRT_INTERPOSERS", &crate::c5::runtime::CRT_INTERPOSERS),
        ]
    }

    #[test]
    fn the_lists_are_sorted_and_disjoint() {
        let mut seen = BTreeSet::new();
        for (list, names) in lists() {
            assert!(names.windows(2).all(|w| w[0] < w[1]), "{list}");
            for n in names {
                assert!(seen.insert(*n), "{list}: {n} is in another list");
            }
        }
    }

    /// The bundled Windows headers give each table name its `__c5_` name,
    /// and no other function one.
    #[test]
    fn a_bundled_windows_header_names_each_table_function_as_libc_defines_it() {
        let src = "#include <stdio.h>\n#include <stdlib.h>\n#include <wchar.h>\n\
                   #include <wctype.h>\n#include <ctype.h>\n#include <locale.h>\n\
                   #include <malloc.h>\n#include <mbctype.h>\n#include <time.h>\n\
                   #include <uchar.h>\n#include <string.h>\nint main(void) { return 0; }\n";
        for target in WINDOWS {
            let program = Compiler::with_options(src.into(), target, CompileOptions::default());
            let program = program
                .compile()
                .unwrap_or_else(|e| panic!("{target:?}: {e}"));
            let mut declared = BTreeSet::new();
            for s in &program.symbols {
                let link = s.link_name();
                let wanted = CRT_DEFINED.binary_search(&s.name.as_str()).is_ok();
                if wanted {
                    declared.insert(s.name.as_str());
                }
                let named = crt_function(link) == Some(s.name.as_str());
                let labeled = link != s.name && link.starts_with("__c5_");
                assert!(
                    wanted == named && (named || !labeled),
                    "{target:?}: `{}` is `{link}`",
                    s.name
                );
            }
            let missing: Vec<_> = (CRT_DEFINED.iter())
                .filter(|n| !declared.contains(*n))
                .collect();
            assert!(missing.is_empty(), "{target:?}: {missing:?}");
        }
    }

    /// Each name the two C runtime DLLs export that a libc/lib source defines
    /// is in one list, defined as that list says: a table name as `__c5_X`
    /// with `X` weak, any other under its own name.
    #[test]
    fn each_exported_name_libc_defines_is_in_one_list() {
        let exports: BTreeSet<&str> = (include_str!("crt_exports.txt").lines())
            .filter(|l| !l.starts_with('#'))
            .collect();
        let options = (CompileOptions::default())
            .with_no_entry_point(true)
            .with_own_source(true);
        let listed = |n: &str| lists().iter().any(|(_, names)| names.contains(&n));
        let (mut wrong, mut found) = (Vec::new(), BTreeSet::<&str>::new());
        for target in WINDOWS {
            let (mut strong, mut weak) = (BTreeSet::new(), BTreeSet::new());
            for (member, body) in crate::c5::runtime::embedded_libc() {
                let program = Compiler::with_options(body.to_string(), target, options.clone());
                let (s, w) = program.compile().expect(member).external_definitions();
                strong.extend(s);
                weak.extend(w);
            }
            // A listed name is defined so on one target at least: ucrt_stdio.c
            // defines `_getws` where msvcrt.dll does not export it.
            for (list, names) in lists() {
                found.extend(names.iter().filter(|&&n| match list {
                    "CRT_DEFINED" => {
                        strong.contains(&alloc::format!("__c5_{n}")) && weak.contains(n)
                    }
                    _ => strong.contains(n),
                }));
            }
            for n in strong.iter().chain(&weak).map(String::as_str) {
                if exports.contains(n) && !listed(n) {
                    wrong.push(alloc::format!("{target:?}: {n} is exported and in no list"));
                }
            }
        }
        for (list, names) in lists() {
            let missing = names.iter().filter(|n| !found.contains(*n));
            wrong.extend(missing.map(|n| alloc::format!("{list}: {n} is not defined so")));
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
