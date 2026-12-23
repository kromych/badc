//! The functions libc/lib defines on Windows that msvcrt.dll or ucrtbase.dll
//! also exports, as read from the two machines' System32. A bundled header
//! names each of [`CRT_DEFINED`] `__c5_X` ([`crt_function`]), so its callers take
//! libc/lib's definition whatever library the line names; the source defines
//! the plain name as a weak alias of it, which answers a program that declares
//! the function itself when no library on the line exports it, and a
//! program's own definition of the function answers both names
//! ([`program_alias`]).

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

/// The function a bundled Windows header's `__c5_X` names.
pub(crate) fn crt_function(link: &str) -> Option<&str> {
    link.strip_prefix("__c5_")
        .filter(|x| CRT_DEFINED.binary_search(x).is_ok())
}
