//! Fortran 77/90 intrinsic function and subroutine catalog and signature tables.

use crate::fortran::hir::{IntrinsicFnKind, IntrinsicSubKind};
use crate::fortran::kinds::{Kinds, TypeCategory};
use crate::fortran::types::BaseType;

/// A type F2018 16.8 and 16.9 name for a specific name or a result: a default kind, which
/// the options select, or DOUBLE PRECISION.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpecificType {
    DefaultInteger,
    DefaultReal,
    DoublePrecision,
    DefaultComplex,
    DoubleComplex,
    DefaultLogical,
    CPtr,
}

impl SpecificType {
    pub fn resolve(self, kinds: Kinds) -> BaseType {
        match self {
            SpecificType::DefaultInteger => BaseType::Integer(kinds.int),
            SpecificType::DefaultReal => BaseType::Real(kinds.real),
            SpecificType::DoublePrecision => BaseType::Real(Kinds::DOUBLE),
            SpecificType::DefaultComplex => BaseType::Complex(kinds.complex()),
            SpecificType::DoubleComplex => BaseType::Complex(Kinds::DOUBLE),
            SpecificType::DefaultLogical => BaseType::Logical(kinds.logical()),
            SpecificType::CPtr => BaseType::CPtr,
        }
    }
}

/// The type whose kind the KIND argument of an intrinsic function selects.
pub(crate) fn kind_arg_category(kind: IntrinsicFnKind) -> TypeCategory {
    match kind {
        IntrinsicFnKind::Real | IntrinsicFnKind::Aint | IntrinsicFnKind::Anint => {
            TypeCategory::Real
        }
        IntrinsicFnKind::Cmplx => TypeCategory::Complex,
        IntrinsicFnKind::Logical => TypeCategory::Logical,
        IntrinsicFnKind::Char => TypeCategory::Character,
        _ => TypeCategory::Integer,
    }
}

/// How many leading arguments of intrinsic function `name` may be BOZ literal constants
/// (F2018 16.9): INT, REAL, DBLE, and CMPLX convert one by its bits, IAND, IOR, and IEOR take
/// it at the other argument's kind, and gfortran's DCMPLX follows CMPLX.
pub(crate) fn boz_arg_slots(name: &str) -> usize {
    match name {
        "int" | "real" | "dble" => 1,
        "cmplx" | "dcmplx" | "iand" | "ior" | "ieor" => 2,
        _ => 0,
    }
}

/// Descriptor for a resolved intrinsic function name (generic or specific).
#[derive(Debug, Clone, Copy)]
pub(crate) struct IntrinsicFnSpec {
    pub kind: IntrinsicFnKind,
    /// The result type of a specific name (`DSIN -> REAL(8)`) or of a generic whose result
    /// does not follow its arguments (`LEN -> default INTEGER`).
    pub specific_ret: Option<BaseType>,
    /// Positional keyword names accepted by this intrinsic.
    pub keywords: &'static [&'static str],
    /// Whether this intrinsic applies element-wise over array arguments.
    pub elemental: bool,
}

/// Look up an intrinsic subroutine by lowercase name.
pub(crate) fn lookup_intrinsic_sub(
    name: &str,
) -> Option<(IntrinsicSubKind, &'static [&'static str])> {
    let entry = match name {
        "cpu_time" => (IntrinsicSubKind::CpuTime, &["time"][..]),
        "system_clock" => (
            IntrinsicSubKind::SystemClock,
            &["count", "count_rate", "count_max"][..],
        ),
        "date_and_time" => (
            IntrinsicSubKind::DateAndTime,
            &["date", "time", "zone", "values"][..],
        ),
        "random_number" => (IntrinsicSubKind::RandomNumber, &["harvest"][..]),
        "random_seed" => (IntrinsicSubKind::RandomSeed, &["size", "put", "get"][..]),
        "get_command_argument" | "getarg" => (
            IntrinsicSubKind::GetCommandArgument,
            &["number", "value", "length", "status"][..],
        ),
        "get_environment_variable" | "getenv" => (
            IntrinsicSubKind::GetEnvironmentVariable,
            &["name", "value", "length", "status", "trim_name"][..],
        ),
        "move_alloc" => (IntrinsicSubKind::MoveAlloc, &["from", "to"][..]),
        "mvbits" => (
            IntrinsicSubKind::Mvbits,
            &["from", "frompos", "len", "to", "topos"][..],
        ),
        "c_f_pointer" => (IntrinsicSubKind::CFPointer, &["cptr", "fptr", "shape"][..]),
        "exit" => (IntrinsicSubKind::Exit, &["status"][..]),
        "execute_command_line" => (
            IntrinsicSubKind::ExecuteCommandLine,
            &["command", "wait", "exitstat", "cmdstat", "cmdmsg"][..],
        ),
        _ => return None,
    };
    Some(entry)
}

/// Look up an intrinsic function by lowercase name (generic or F77 specific).
pub(crate) fn lookup_intrinsic_fn(name: &str, kinds: Kinds) -> Option<IntrinsicFnSpec> {
    use IntrinsicFnKind::*;
    const DEF_INT: SpecificType = SpecificType::DefaultInteger;
    const DEF_REAL: SpecificType = SpecificType::DefaultReal;
    const DOUBLE: SpecificType = SpecificType::DoublePrecision;
    const DEF_CMPLX: SpecificType = SpecificType::DefaultComplex;
    const DBL_CMPLX: SpecificType = SpecificType::DoubleComplex;
    const DEF_LOGICAL: SpecificType = SpecificType::DefaultLogical;

    let spec = |kind, specific_ret: Option<SpecificType>, keywords, elemental| {
        Some(IntrinsicFnSpec {
            kind,
            specific_ret: specific_ret.map(|t| t.resolve(kinds)),
            keywords,
            elemental,
        })
    };

    match name {
        // Conversions
        "int" => spec(Int, None, &["a", "kind"], true),
        "ifix" | "idint" => spec(Int, Some(DEF_INT), &["a"], true),
        "nint" => spec(Nint, None, &["a", "kind"], true),
        "idnint" => spec(Nint, Some(DEF_INT), &["a"], true),
        "floor" => spec(Floor, None, &["a", "kind"], true),
        "ceiling" => spec(Ceiling, None, &["a", "kind"], true),
        "real" => spec(Real, None, &["a", "kind"], true),
        "float" | "sngl" => spec(Real, Some(DEF_REAL), &["a"], true),
        "dble" | "dfloat" | "dreal" => spec(Dble, Some(DOUBLE), &["a"], true),
        "cmplx" => spec(Cmplx, None, &["x", "y", "kind"], true),
        "dcmplx" => spec(Cmplx, Some(DBL_CMPLX), &["x", "y"], true),
        "aimag" => spec(Aimag, None, &["z"], true),
        "dimag" => spec(Aimag, Some(DOUBLE), &["z"], true),
        "conjg" => spec(Conjg, None, &["z"], true),
        "dconjg" => spec(Conjg, Some(DBL_CMPLX), &["z"], true),
        "ichar" | "iachar" => spec(Ichar, Some(DEF_INT), &["c", "kind"], true),
        "char" | "achar" => spec(Char, None, &["i", "kind"], true),
        "logical" => spec(Logical, None, &["l", "kind"], true),
        "transfer" => spec(Transfer, None, &["source", "mold", "size"], false),

        // Math (generic & F77 specific)
        "abs" => spec(Abs, None, &["a"], true),
        "iabs" => spec(Abs, Some(DEF_INT), &["a"], true),
        "dabs" => spec(Abs, Some(DOUBLE), &["a"], true),
        "cabs" => spec(Abs, Some(DEF_REAL), &["a"], true),
        "zabs" | "cdabs" => spec(Abs, Some(DOUBLE), &["a"], true),
        "mod" => spec(Mod, None, &["a", "p"], true),
        "amod" => spec(Mod, Some(DEF_REAL), &["a", "p"], true),
        "dmod" => spec(Mod, Some(DOUBLE), &["a", "p"], true),
        "modulo" => spec(Modulo, None, &["a", "p"], true),
        "sign" => spec(Sign, None, &["a", "b"], true),
        "isign" => spec(Sign, Some(DEF_INT), &["a", "b"], true),
        "dsign" => spec(Sign, Some(DOUBLE), &["a", "b"], true),
        "dim" => spec(Dim, None, &["x", "y"], true),
        "idim" => spec(Dim, Some(DEF_INT), &["x", "y"], true),
        "ddim" => spec(Dim, Some(DOUBLE), &["x", "y"], true),
        "dprod" => spec(Dprod, Some(DOUBLE), &["x", "y"], true),
        "max" => spec(Max, None, &[], true),
        "max0" | "max1" => spec(Max, Some(DEF_INT), &[], true),
        "amax0" | "amax1" => spec(Max, Some(DEF_REAL), &[], true),
        "dmax1" => spec(Max, Some(DOUBLE), &[], true),
        "min" => spec(Min, None, &[], true),
        "min0" | "min1" => spec(Min, Some(DEF_INT), &[], true),
        "amin0" | "amin1" => spec(Min, Some(DEF_REAL), &[], true),
        "dmin1" => spec(Min, Some(DOUBLE), &[], true),
        "sqrt" => spec(Sqrt, None, &["x"], true),
        "dsqrt" => spec(Sqrt, Some(DOUBLE), &["x"], true),
        "csqrt" => spec(Sqrt, Some(DEF_CMPLX), &["x"], true),
        "zsqrt" | "cdsqrt" => spec(Sqrt, Some(DBL_CMPLX), &["x"], true),
        "exp" => spec(Exp, None, &["x"], true),
        "dexp" => spec(Exp, Some(DOUBLE), &["x"], true),
        "cexp" => spec(Exp, Some(DEF_CMPLX), &["x"], true),
        "zexp" | "cdexp" => spec(Exp, Some(DBL_CMPLX), &["x"], true),
        "log" => spec(Log, None, &["x"], true),
        "alog" => spec(Log, Some(DEF_REAL), &["x"], true),
        "dlog" => spec(Log, Some(DOUBLE), &["x"], true),
        "clog" => spec(Log, Some(DEF_CMPLX), &["x"], true),
        "zlog" | "cdlog" => spec(Log, Some(DBL_CMPLX), &["x"], true),
        "log10" => spec(Log10, None, &["x"], true),
        "alog10" => spec(Log10, Some(DEF_REAL), &["x"], true),
        "dlog10" => spec(Log10, Some(DOUBLE), &["x"], true),
        "sin" => spec(Sin, None, &["x"], true),
        "dsin" => spec(Sin, Some(DOUBLE), &["x"], true),
        "csin" => spec(Sin, Some(DEF_CMPLX), &["x"], true),
        "zsin" | "cdsin" => spec(Sin, Some(DBL_CMPLX), &["x"], true),
        "cos" => spec(Cos, None, &["x"], true),
        "dcos" => spec(Cos, Some(DOUBLE), &["x"], true),
        "ccos" => spec(Cos, Some(DEF_CMPLX), &["x"], true),
        "zcos" | "cdcos" => spec(Cos, Some(DBL_CMPLX), &["x"], true),
        "tan" => spec(Tan, None, &["x"], true),
        "dtan" => spec(Tan, Some(DOUBLE), &["x"], true),
        "asin" => spec(Asin, None, &["x"], true),
        "dasin" => spec(Asin, Some(DOUBLE), &["x"], true),
        "acos" => spec(Acos, None, &["x"], true),
        "dacos" => spec(Acos, Some(DOUBLE), &["x"], true),
        "atan" => spec(Atan, None, &["x"], true),
        "datan" => spec(Atan, Some(DOUBLE), &["x"], true),
        "atan2" => spec(Atan2, None, &["y", "x"], true),
        "datan2" => spec(Atan2, Some(DOUBLE), &["y", "x"], true),
        "sinh" => spec(Sinh, None, &["x"], true),
        "dsinh" => spec(Sinh, Some(DOUBLE), &["x"], true),
        "cosh" => spec(Cosh, None, &["x"], true),
        "dcosh" => spec(Cosh, Some(DOUBLE), &["x"], true),
        "tanh" => spec(Tanh, None, &["x"], true),
        "dtanh" => spec(Tanh, Some(DOUBLE), &["x"], true),
        "aint" => spec(Aint, None, &["a", "kind"], true),
        "dint" => spec(Aint, Some(DOUBLE), &["a"], true),
        "anint" => spec(Anint, None, &["a", "kind"], true),
        "dnint" => spec(Anint, Some(DOUBLE), &["a"], true),
        "hypot" => spec(Hypot, None, &["x", "y"], true),
        "erf" => spec(Erf, None, &["x"], true),
        "erfc" => spec(Erfc, None, &["x"], true),
        "gamma" => spec(Gamma, None, &["x"], true),
        "log_gamma" => spec(LogGamma, None, &["x"], true),

        // Bit manipulation
        "iand" => spec(Iand, None, &["i", "j"], true),
        "ior" => spec(Ior, None, &["i", "j"], true),
        "ieor" => spec(Ieor, None, &["i", "j"], true),
        "not" => spec(Not, None, &["i"], true),
        "ishft" => spec(Ishft, None, &["i", "shift"], true),
        "ishftc" => spec(Ishftc, None, &["i", "shift", "size"], true),
        "ibits" => spec(Ibits, None, &["i", "pos", "len"], true),
        "btest" => spec(Btest, Some(DEF_LOGICAL), &["i", "pos"], true),
        "ibset" => spec(Ibset, None, &["i", "pos"], true),
        "ibclr" => spec(Ibclr, None, &["i", "pos"], true),
        "leadz" => spec(Leadz, Some(DEF_INT), &["i"], true),
        "trailz" => spec(Trailz, Some(DEF_INT), &["i"], true),
        "popcnt" => spec(Popcnt, Some(DEF_INT), &["i"], true),
        "shiftl" => spec(Shiftl, None, &["i", "shift"], true),
        "shiftr" => spec(Shiftr, None, &["i", "shift"], true),
        "shifta" => spec(Shifta, None, &["i", "shift"], true),

        // Character
        "len" => spec(Len, Some(DEF_INT), &["string", "kind"], false),
        "len_trim" => spec(LenTrim, Some(DEF_INT), &["string", "kind"], true),
        "trim" => spec(Trim, None, &["string"], false),
        "adjustl" => spec(Adjustl, None, &["string"], true),
        "adjustr" => spec(Adjustr, None, &["string"], true),
        "index" => spec(
            Index,
            Some(DEF_INT),
            &["string", "substring", "back", "kind"],
            true,
        ),
        "scan" => spec(
            Scan,
            Some(DEF_INT),
            &["string", "set", "back", "kind"],
            true,
        ),
        "verify" => spec(
            Verify,
            Some(DEF_INT),
            &["string", "set", "back", "kind"],
            true,
        ),
        "repeat" => spec(Repeat, None, &["string", "ncopies"], false),
        "lge" => spec(Lge, Some(DEF_LOGICAL), &["string_a", "string_b"], true),
        "lgt" => spec(Lgt, Some(DEF_LOGICAL), &["string_a", "string_b"], true),
        "lle" => spec(Lle, Some(DEF_LOGICAL), &["string_a", "string_b"], true),
        "llt" => spec(Llt, Some(DEF_LOGICAL), &["string_a", "string_b"], true),

        // Array inquiry & transformational
        "size" => spec(Size, Some(DEF_INT), &["array", "dim", "kind"], false),
        "shape" => spec(Shape, Some(DEF_INT), &["source", "kind"], false),
        "lbound" => spec(Lbound, Some(DEF_INT), &["array", "dim", "kind"], false),
        "ubound" => spec(Ubound, Some(DEF_INT), &["array", "dim", "kind"], false),
        "rank" => spec(Rank, Some(DEF_INT), &["a"], false),
        "storage_size" => spec(StorageSize, Some(DEF_INT), &["a", "kind"], false),
        "sum" => spec(Sum, None, &["array", "dim", "mask"], false),
        "product" => spec(Product, None, &["array", "dim", "mask"], false),
        "maxval" => spec(Maxval, None, &["array", "dim", "mask"], false),
        "minval" => spec(Minval, None, &["array", "dim", "mask"], false),
        "maxloc" => spec(
            Maxloc,
            Some(DEF_INT),
            &["array", "dim", "mask", "kind", "back"],
            false,
        ),
        "minloc" => spec(
            Minloc,
            Some(DEF_INT),
            &["array", "dim", "mask", "kind", "back"],
            false,
        ),
        "dot_product" => spec(DotProduct, None, &["vector_a", "vector_b"], false),
        "matmul" => spec(Matmul, None, &["matrix_a", "matrix_b"], false),
        "transpose" => spec(Transpose, None, &["matrix"], false),
        "all" => spec(All, Some(DEF_LOGICAL), &["mask", "dim"], false),
        "any" => spec(Any, Some(DEF_LOGICAL), &["mask", "dim"], false),
        "count" => spec(Count, Some(DEF_INT), &["mask", "dim", "kind"], false),
        "pack" => spec(Pack, None, &["array", "mask", "vector"], false),
        "unpack" => spec(Unpack, None, &["vector", "mask", "field"], false),
        "merge" => spec(Merge, None, &["tsource", "fsource", "mask"], true),
        "spread" => spec(Spread, None, &["source", "dim", "ncopies"], false),
        "reshape" => spec(Reshape, None, &["source", "shape", "pad", "order"], false),
        "cshift" => spec(Cshift, None, &["array", "shift", "dim"], false),
        "eoshift" => spec(Eoshift, None, &["array", "shift", "boundary", "dim"], false),
        "allocated" => spec(Allocated, Some(DEF_LOGICAL), &["array"], false),
        "associated" => spec(Associated, Some(DEF_LOGICAL), &["pointer", "target"], false),
        "present" => spec(Present, Some(DEF_LOGICAL), &["a"], false),

        // Numeric manipulation & IEEE 754 classification
        "exponent" => spec(Exponent, Some(DEF_INT), &["x"], true),
        "fraction" => spec(Fraction, None, &["x"], true),
        "nearest" => spec(Nearest, None, &["x", "s"], true),
        "rrspacing" => spec(Rrspacing, None, &["x"], true),
        "scale" => spec(Scale, None, &["x", "i"], true),
        "set_exponent" => spec(SetExponent, None, &["x", "i"], true),
        "spacing" => spec(Spacing, None, &["x"], true),
        "ieee_is_nan" | "isnan" => spec(IeeeIsNan, Some(DEF_LOGICAL), &["x"], true),
        "ieee_is_finite" => spec(IeeeIsFinite, Some(DEF_LOGICAL), &["x"], true),
        "ieee_value" => spec(IeeeValue, None, &["x", "class"], true),
        "ieee_copy_sign" => spec(Sign, None, &["x", "y"], true),
        "is_iostat_end" => spec(IsIostatEnd, Some(DEF_LOGICAL), &["i"], true),
        "is_iostat_eor" => spec(IsIostatEor, Some(DEF_LOGICAL), &["i"], true),

        // System / C interop
        "command_argument_count" | "iargc" => spec(CommandArgumentCount, Some(DEF_INT), &[], false),
        "etime" => spec(Etime, Some(DEF_REAL), &["tarray"], false),
        "c_loc" => spec(CLoc, Some(SpecificType::CPtr), &["x"], false),
        "c_associated" => spec(
            CAssociated,
            Some(DEF_LOGICAL),
            &["c_ptr_1", "c_ptr_2"],
            false,
        ),
        "null" => spec(Null, None, &["mold"], false),
        _ => None,
    }
}

/// Whether `name` is an inquiry intrinsic whose value depends only on compile-time type
/// properties (handled directly via constant evaluation in sema).
pub(crate) fn is_compile_time_inquiry(name: &str) -> bool {
    matches!(
        name,
        "kind"
            | "selected_int_kind"
            | "selected_real_kind"
            | "bit_size"
            | "huge"
            | "tiny"
            | "epsilon"
            | "radix"
            | "digits"
            | "minexponent"
            | "maxexponent"
            | "precision"
            | "range"
            | "new_line"
            | "compiler_version"
            | "compiler_options"
            | "ieee_support_datatype"
            | "ieee_support_denormal"
            | "ieee_support_divide"
            | "ieee_support_inf"
            | "ieee_support_io"
            | "ieee_support_nan"
            | "ieee_support_sqrt"
            | "ieee_support_standard"
            | "ieee_support_underflow_control"
    )
}
