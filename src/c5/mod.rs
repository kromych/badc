//! C frontend. Parsing and semantic analysis produce the same program
//! representation that the other frontends pass to code generation.

mod ast;
mod attr;
pub(crate) mod compiler;
mod depfile;
pub(crate) mod headers;
mod ident;
pub(crate) mod irgen;
mod lexer;
mod ms_intrinsic;
pub(crate) mod preprocessor;
mod segment_pragma;
#[cfg(test)]
pub(crate) mod tests;
pub(crate) mod token;

pub use crate::depth::fit_expr_depth_to_stack;
pub use compiler::{
    AUTO_VAR_INIT_PATTERN_BYTE, AutoVarInit, CStd, CompileOptions, Compiler, FpContract,
    InlineStringOps, LaxVectors, Preprocessed,
    sanitize::{Check as SanitizerCheck, Sanitize},
};
pub use depfile::{escape as dep_escape, prerequisites as dep_prerequisites, render as dep_render};
pub use headers::{TargetSet, embedded_headers};
pub use lexer::{PredefinedKind, PredefinedSymbol, predefined_symbols};
#[cfg(feature = "zig")]
pub use preprocessor::aro;
pub use preprocessor::{IncludeOrigin, IncludeRecord, IncludeStatus, source_text};

// Compatibility for library users who imported the shared APIs through c5.
pub use crate::badc_backend::*;
#[cfg(feature = "std")]
pub use crate::badc_codegen::use_jobserver;
pub use crate::badc_codegen::{
    Aarch64ExtError, Aarch64Features, AllocationStats, AutoInclude, BinaryFormat, BuildId, C5Error,
    CExport, CodeModel, DEFAULT_SSP_BUFFER_SIZE, ElfClass, ElfImageOptions, ExecForm, FixedReg,
    FixedRegs, GuardSeg, GuardSymbol, Hardening, IndirectBranch, LentThreads, MachOImageOptions,
    NativeOptions, OutputKind, PatchableEntry, PeImageOptions, Profiling, Program,
    SYSV_TLS_GUARD_OFFSET, StackGuard, StackProtect, StackProtector, StructDef, StructField,
    SymVisibility, Target, VariableInfo, X86ExtOption, X86Features, allocation_stats, bigint, diag,
    fixed_register, mach_o_symbol_name, set_backend_threads, set_thread_budget, set_worker_stack,
    softfloat, stack_guard_sysreg,
};
#[cfg(feature = "linker")]
pub use crate::badc_codegen::{Binding, DylibSpec, Linkage, Subsystem};
#[cfg(feature = "native-emit")]
pub use crate::emit::{
    emit_native, emit_native_reporting, emit_native_with_options, emit_native_with_options_owned,
};
pub use crate::execute::{jit_load, jit_run, jit_run_with_options};
#[cfg(feature = "linker")]
pub use crate::execute::{jit_load_process, jit_run_with_sources};
#[cfg(feature = "linker")]
pub use crate::runtime::*;
