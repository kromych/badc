//! The unstable parts of the language. A crate turns each on by `#![feature(name)]`.

use alloc::format;
use alloc::string::String;

/// An unstable part of the language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unstable {
    AssocTypeDefault,
    AssocTypeOpaque,
    AutoTrait,
    ConstTrait,
    DeclMacro,
    DefaultFieldValue,
    DocCfg,
    DocForLibrary,
    DocMasked,
    DocNotableTrait,
    ExternType,
    FinalFn,
    GenBlock,
    ImplRestriction,
    LinkCfg,
    LlvmIntrinsic,
    MacroAttr,
    MacroDerive,
    MetaVarConcat,
    NakedRustAbi,
    MetaVarExpr,
    NegativeImpl,
    ReprSimd,
    Specialization,
    SuperLet,
    TraitAlias,
    TransparentUnion,
    Try,
    TryBikeshed,
    UsedWithArg,
    Yeet,
    /// `extern "name"`
    Abi(&'static str),
    /// A macro of the library.
    Macro(&'static str),
    /// `cfg(name)`
    Cfg(&'static str),
}

use Unstable::*;

impl Unstable {
    /// The features that turn it on, and what messages say of it.
    fn describe(self) -> (&'static [&'static str], &'static str) {
        match self {
            AssocTypeDefault => (
                &["associated_type_defaults"],
                "associated type defaults are unstable",
            ),
            AssocTypeOpaque => (
                &["impl_trait_in_assoc_type"],
                "`impl Trait` in associated types is unstable",
            ),
            AutoTrait => (
                &["auto_traits"],
                "auto traits are experimental and possibly buggy",
            ),
            ConstTrait => (&["const_trait_impl"], "const trait impls are experimental"),
            DeclMacro => (&["decl_macro", "rustc_attrs"], "`macro` is experimental"),
            DefaultFieldValue => (
                &["default_field_values"],
                "default values on fields are experimental",
            ),
            DocCfg => (
                &["doc_cfg"],
                "the `doc(cfg)` and `doc(auto_cfg)` attributes are experimental",
            ),
            DocForLibrary => (
                &["rustdoc_internals"],
                "this subset of the `doc` attribute is meant for internal use only",
            ),
            DocMasked => (
                &["doc_masked"],
                "the `doc(masked)` attribute is experimental",
            ),
            DocNotableTrait => (
                &["doc_notable_trait"],
                "the `doc(notable_trait)` attribute is experimental",
            ),
            ExternType => (&["extern_types"], "extern types are experimental"),
            GenBlock => (&["gen_blocks"], "gen blocks are experimental"),
            FinalFn => (
                &["final_associated_functions"],
                "`final` on trait functions is experimental",
            ),
            ImplRestriction => (
                &["impl_restriction"],
                "`impl` restrictions are experimental",
            ),
            LinkCfg => (&["link_cfg"], "link cfg is unstable"),
            LlvmIntrinsic => (
                &["link_llvm_intrinsics"],
                "linking to LLVM intrinsics is experimental",
            ),
            MacroAttr => (&["macro_attr"], "`macro_rules!` attributes are unstable"),
            MacroDerive => (&["macro_derive"], "`macro_rules!` derives are unstable"),
            NakedRustAbi => (
                &["naked_functions_rustic_abi"],
                "`#[naked]` is currently unstable on `extern \"Rust\"` functions",
            ),
            MetaVarConcat => (
                &["macro_metavar_expr_concat"],
                "the `concat` meta-variable expression is unstable",
            ),
            MetaVarExpr => (
                &["macro_metavar_expr"],
                "meta-variable expressions are unstable",
            ),
            NegativeImpl => (&["negative_impls"], "negative impls are experimental"),
            ReprSimd => (
                &["repr_simd"],
                "SIMD types are experimental and possibly buggy",
            ),
            Specialization => (
                &["specialization", "min_specialization"],
                "specialization is experimental",
            ),
            SuperLet => (&["super_let"], "`super let` is experimental"),
            TraitAlias => (&["trait_alias"], "trait aliases are experimental"),
            TransparentUnion => (&["transparent_unions"], "transparent unions are unstable"),
            Try => (&["try_blocks"], "`try` expression is experimental"),
            TryBikeshed => (
                &["try_blocks_heterogeneous"],
                "`try bikeshed` expression is experimental",
            ),
            UsedWithArg => (
                &["used_with_arg"],
                "`#[used(linker)]` is currently unstable",
            ),
            Yeet => (&["yeet_expr"], "`do yeet` expression is experimental"),
            Abi(name) => (feature_in(ABIS, name), ""),
            Macro(name) => (feature_in(MACROS, name), ""),
            Cfg(name) => (feature_in(CFGS, name), ""),
        }
    }

    /// Whether a crate can use it, for which `has` tells the features that are on.
    pub fn is_on(self, has: impl Fn(&str) -> bool) -> bool {
        self.describe().0.iter().any(|feature| has(feature))
    }

    /// What the error for its use says.
    pub fn message(self) -> String {
        match self {
            Abi(name) => {
                format!("the extern \"{name}\" ABI is experimental and subject to change")
            }
            Cfg(name) => format!("`cfg({name})` is experimental and subject to change"),
            Macro(name) => use_of(feature_in(MACROS, name).first().unwrap_or(&name)),
            part => part.describe().1.into(),
        }
    }

    /// The calling convention `name`, if it is unstable.
    pub fn abi(name: &str) -> Option<Self> {
        find(ABIS, name).map(|known| Abi(known.0))
    }

    /// Whether code that `cfg` removes cannot have the part either.
    pub fn is_never_syntax(self) -> bool {
        matches!(
            self,
            ConstTrait
                | DefaultFieldValue
                | FinalFn
                | GenBlock
                | ImplRestriction
                | SuperLet
                | TryBikeshed
                | Yeet
        )
    }

    /// The macro `name` of the library, if it is unstable.
    pub fn library_macro(name: &str) -> Option<Self> {
        find(MACROS, name).map(|known| Macro(known.0))
    }

    /// The option `name` in a predicate, if it is unstable.
    pub fn cfg(name: &str) -> Option<Self> {
        find(CFGS, name).map(|known| Cfg(known.0))
    }
}

/// What the error for the use of a part of the library that needs `feature` says.
pub fn use_of(feature: &str) -> String {
    format!("use of unstable library feature `{feature}`")
}

/// Names with their features.
type Named = (&'static str, &'static [&'static str]);

fn find(names: &'static [Named], name: &str) -> Option<&'static Named> {
    names.iter().find(|known| known.0 == name)
}

fn feature_in(names: &'static [Named], name: &str) -> &'static [&'static str] {
    find(names, name).map_or(&[], |known| known.1)
}

const ABIS: &[Named] = &[
    ("avr-interrupt", &["abi_avr_interrupt"]),
    ("avr-non-blocking-interrupt", &["abi_avr_interrupt"]),
    ("cmse-nonsecure-call", &["abi_cmse_nonsecure_call"]),
    ("cmse-nonsecure-entry", &["cmse_nonsecure_entry"]),
    ("custom", &["abi_custom"]),
    ("gpu-kernel", &["abi_gpu_kernel"]),
    ("msp430-interrupt", &["abi_msp430_interrupt"]),
    ("ptx-kernel", &["abi_ptx"]),
    ("riscv-interrupt-m", &["abi_riscv_interrupt"]),
    ("riscv-interrupt-s", &["abi_riscv_interrupt"]),
    ("rust-call", &["unboxed_closures"]),
    ("rust-cold", &["rust_cold_cc"]),
    ("rust-preserve-none", &["rust_preserve_none_cc"]),
    ("unadjusted", &["abi_unadjusted"]),
    ("vectorcall", &["abi_vectorcall"]),
    ("vectorcall-unwind", &["abi_vectorcall"]),
    ("x86-interrupt", &["abi_x86_interrupt"]),
];

const CFGS: &[Named] = &[
    ("contract_checks", &["cfg_contract_checks"]),
    ("fmt_debug", &["fmt_debug"]),
    ("overflow_checks", &["cfg_overflow_checks"]),
    ("relocation_model", &["cfg_relocation_model"]),
    ("sanitize", &["cfg_sanitize"]),
    ("sanitizer_cfi_generalize_pointers", &["cfg_sanitizer_cfi"]),
    ("sanitizer_cfi_normalize_integers", &["cfg_sanitizer_cfi"]),
    ("target_has_atomic_load_store", &["cfg_target_has_atomic"]),
    (
        "target_has_reliable_f128",
        &["cfg_target_has_reliable_f16_f128"],
    ),
    (
        "target_has_reliable_f128_math",
        &["cfg_target_has_reliable_f16_f128"],
    ),
    (
        "target_has_reliable_f16",
        &["cfg_target_has_reliable_f16_f128"],
    ),
    (
        "target_has_reliable_f16_math",
        &["cfg_target_has_reliable_f16_f128"],
    ),
    ("target_has_threads", &["cfg_target_has_threads"]),
    ("target_object_format", &["cfg_target_object_format"]),
    ("target_thread_local", &["cfg_target_thread_local"]),
    ("ub_checks", &["cfg_ub_checks"]),
    ("version", &["cfg_version"]),
];

const MACROS: &[Named] = &[
    ("alloc_error_handler", &["alloc_error_handler"]),
    ("bench", &["test"]),
    ("cfg_accessible", &["cfg_accessible"]),
    ("cfg_eval", &["cfg_eval"]),
    ("concat_bytes", &["concat_bytes"]),
    ("const_format_args", &["const_format_args"]),
    ("define_opaque", &["type_alias_impl_trait"]),
    ("derive_const", &["derive_const"]),
    ("format_args_nl", &["format_args_nl"]),
    ("pattern_type", &["pattern_type_macro"]),
    ("test_case", &["custom_test_frameworks"]),
];
