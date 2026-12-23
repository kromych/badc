//! Constant-expression evaluator.
//!
//! Used during declarator parsing where the value has to be known
//! before any IR-building emit: array dimensions (`int xs[N]`),
//! bitfield widths (`int x: N`), `enum E { K = N }` initializers,
//! `_Static_assert` operands, and the rvalues of static / global
//! integer initializers. Supports the C99 constant-expression
//! grammar -- literals (integer + floating), identifiers bound to
//! integer constants (enum values and `#define`d numeric macros
//! the preprocessor expanded), parenthesised sub-expressions,
//! casts, `sizeof`, and the address of a constant object designator
//! (`&((T*)0)->m`) -- with the standard operator hierarchy via
//! recursive descent.
//!
//! Internally each recursive-descent rule returns a [`ConstVal`]
//! so a floating literal can flow through the chain (e.g.
//! `int xs[(int)(1.5 * 2.0)];`). C99 6.6 strictly admits a
//! floating constant only as the *immediate* operand of a cast
//! in an integer constant expression; the wider "any arithmetic
//! constant expression" shape is accepted as an extension
//! (6.6p10). The three public entry points coerce the result
//! back to `i64` so every existing caller -- which always wants
//! an integer -- sees the same shape it did before.
//!
//! Lives next to `compiler/mod.rs` rather than inside it because
//! the constant-expression grammar is self-contained and was the
//! single biggest run of related methods in the parser. Splitting
//! it makes the parser body easier to read.

use crate::badc_codegen::diag::Code;
use alloc::format;

use super::super::token::Token;
use super::Compiler;
use super::diag::Category;
use super::enum_conversion::{common_enum, original_enum};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::softfloat::{F128, Format};
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{
    add_ptr_level, integer_promote, is_floating_scalar, is_floating_ty, is_long_double_ty,
    is_pointer_ty, is_struct_ty, is_struct_value_ty, is_unsigned_ty, is_void_ty, long_double_ty,
    narrow_const_int, pointee_ty, signed_ty, strip_unsigned, struct_id_of, struct_ptr_depth,
    unqualified_version_ty, unsigned_ty, void_ty,
};

/// Compile-time arithmetic value of a constant expression. Integer
/// literals, identifier-bound integer constants, sizeof, and a
/// constant address-of expression produce [`ConstVal::Int`]; floating literals and
/// casts to floating types produce [`ConstVal::Float`]. Mixed-type
/// arithmetic promotes to float per C99 6.3.1.8 ("usual arithmetic
/// conversions"). The integer-typed callers (array sizes, enums,
/// bitfield widths, integer global inits) truncate via
/// [`ConstVal::as_int`] at the boundary.
///
/// An integer value carries its C type tag so every operator can
/// apply the 6.3.1.8 conversions at the right width and signedness
/// (`0xFFFFFFFFFFFFFFFFULL / 3` divides unsigned; `-1 < 1u`
/// compares at `unsigned int`). Invariant: `val` holds the value
/// in `ty`'s representation -- sign-extended for a signed type,
/// zero-extended for an unsigned type narrower than 16 bytes, raw
/// bits for an unsigned 16-byte type.
#[derive(Copy, Clone, Debug)]
pub(super) enum ConstVal {
    Int {
        val: i128,
        ty: i64,
        /// An enumeration constant's enumeration, for the enum-conversion checks.
        enumeration: Option<i64>,
    },
    /// A value of `float`, `double` or `long double`, held rounded to the
    /// type's format on the target.
    Float { val: F128, ty: i64 },
    /// A symbol-relative address constant (C99 6.6p9): a function or
    /// object designator that has not been reduced to an integer. It
    /// participates in pointer equality / relational folding and in the
    /// truthiness a `?:` condition needs; a static initializer that
    /// consumes it emits the relocation `sym` names. It is not an integer
    /// constant expression, so the pure-ICE entry points reject it.
    Addr(ConstAddr),
}

/// The format a value of the floating type `ty` has, `ld` being the
/// target's `long double`.
pub(super) fn float_format(ty: i64, ld: Format) -> Format {
    if is_long_double_ty(ty) {
        ld
    } else if strip_unsigned(ty) == Ty::Float as i64 {
        Format::F32
    } else {
        Format::F64
    }
}

/// C99 6.3.1.4p1: the integer part of `v`, wrapped to 128 bits; an
/// infinity or a NaN, whose conversion is undefined, gives 0.
pub(super) fn float_to_i128(v: F128) -> i128 {
    v.to_big().map_or(0, |b| {
        let w = b.twos(2);
        (u128::from(w[1]) << 64 | u128::from(w[0])) as i128
    })
}

/// A constant object designation, produced while folding the operand of a
/// unary `&` in a constant expression. It is either an object lvalue
/// (`is_lvalue`, and `value` is the object's byte address) or a pointer
/// rvalue (`value` is the pointer's integer value). `ty` is the object
/// type or the pointer type. Designators (`->`, `.`, `[]`) fold constant
/// offsets onto `value`; parentheses recurse, so any nesting works. C99
/// 6.6p9 permits such address constants in a constant expression.
///
/// When the designation is rooted at a named object -- `&global`, `&func`,
/// or a designator chain on one -- `root` names it and `value` is the byte
/// displacement from it; the address then needs a relocation, not a plain
/// integer.
#[derive(Copy, Clone)]
struct ConstDesig {
    value: i64,
    ty: i64,
    is_lvalue: bool,
    root: ConstRoot,
    /// A function designator, or a pointer value that points to a function.
    function: bool,
}

/// What the byte displacement in [`ConstDesig`] / [`ConstAddr`] is measured
/// from, and hence which relocation a static initializer consuming the
/// address emits.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum ConstRoot {
    /// No symbol: a purely integer-foldable address (the
    /// `&((T*)0)->field` offsetof form). Needs no relocation.
    None,
    /// Data symbol index.
    Data(usize),
    /// Code symbol index: a function or libc-bound stub.
    Code(usize),
    /// A `&&label` block address (GNU C labels as values) in the function
    /// being parsed. Its code location is fixed only once block layout
    /// is final, so the initializer emits a relocation against it.
    Label(super::super::ast::LabelId),
}

/// A type name inside a constant expression: a cast's operand type or a
/// compound literal's type.
pub(super) struct ConstTypeName {
    pub ty: i64,
    /// The bounds of an array type, outermost first.
    pub dims: alloc::vec::Vec<i64>,
    /// The named object's own storage is const-qualified (C99 6.7.3): a
    /// `const` among the specifiers of a non-pointer type, or one after
    /// the outermost `*`.
    pub object_is_const: bool,
    /// The function type the named type leads to, and its depth.
    pub fn_ty: Option<(crate::badc_codegen::symbol::FnType, i64)>,
    /// The named type is a function type.
    pub is_function: bool,
}

impl ConstTypeName {
    fn points_to_function(&self) -> bool {
        self.fn_ty.as_ref().is_some_and(|&(_, depth)| depth == 1)
    }
}

impl ConstRoot {
    fn code_or_data(idx: usize, code: bool) -> Self {
        if code {
            ConstRoot::Code(idx)
        } else {
            ConstRoot::Data(idx)
        }
    }

    /// True when the address relocates against something rather than
    /// folding to a plain integer.
    pub(super) fn is_symbolic(self) -> bool {
        !matches!(self, ConstRoot::None)
    }

    fn is_label(self) -> bool {
        matches!(self, ConstRoot::Label(_))
    }

    /// The symbol index, for the roots that name one.
    pub(super) fn sym(self) -> Option<usize> {
        match self {
            ConstRoot::Data(i) | ConstRoot::Code(i) => Some(i),
            _ => None,
        }
    }
}

/// The folded value of a constant `&` operand: a byte displacement plus, when
/// the address is symbol-relative, the symbol to relocate against.
/// `elem_size` is the referenced type's size, driving C99 6.5.6 pointer
/// arithmetic (`+ n` strides by it, a same-symbol difference divides by
/// it); a cast to an integer type resets it to 1 (byte arithmetic).
#[derive(Copy, Clone, Debug)]
pub(super) struct ConstAddr {
    pub value: i64,
    pub root: ConstRoot,
    pub elem_size: i64,
    /// The type a read through the address yields, where it is known:
    /// the element type of a decayed string or array compound literal, or
    /// a pointer cast's pointee.
    pub pointee: Option<i64>,
    /// The type of the address as an expression: the pointer a designation,
    /// a decay or a label gives, or the type a cast converted it to. An
    /// initializer converts from it as if by assignment (C99 6.7.8p11).
    pub ty: i64,
    /// The address points to a function.
    pub function: bool,
}

/// Operator selector for [`Compiler::const_int_binop`], the single
/// integer fold shared by every binary operator in the
/// constant-expression grammar.
#[derive(Copy, Clone, PartialEq)]
enum ConstBinOp {
    Or,
    Xor,
    And,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Shl,
    Shr,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

impl ConstVal {
    /// The operand of a cast to `void`.
    fn is_void(&self) -> bool {
        matches!(self, ConstVal::Int { ty, .. } if is_void_ty(*ty))
    }

    /// An `int`-typed value: comparison and logical results, and
    /// the other places C99 mandates `int`.
    fn int(v: i64) -> ConstVal {
        ConstVal::Int {
            val: v as i128,
            ty: Ty::Int as i64,
            enumeration: None,
        }
    }

    /// Coerce to an `i64`. Float values truncate toward zero, matching
    /// C's "cast to integer" semantics for the destination integer
    /// constant expression.
    pub(super) fn as_int(self) -> i64 {
        self.as_i128() as i64
    }

    /// The full 128-bit value. The 16-byte integer initializer path needs
    /// both halves; every other caller truncates via [`Self::as_int`].
    pub(super) fn as_i128(self) -> i128 {
        match self {
            ConstVal::Int { val, .. } => val,
            ConstVal::Float { val, .. } => float_to_i128(val),
            ConstVal::Addr(a) => a.value as i128,
        }
    }

    /// The C type tag of an integer value (`int` for a float a
    /// caller coerces through [`Self::as_int`]).
    fn int_ty(self) -> i64 {
        match self {
            ConstVal::Int { ty, .. } => ty,
            ConstVal::Float { .. } => Ty::Int as i64,
            ConstVal::Addr(_) => add_ptr_level(Ty::Char as i64),
        }
    }

    pub(super) fn enumeration(self) -> Option<i64> {
        match self {
            ConstVal::Int { enumeration, .. } => enumeration,
            _ => None,
        }
    }

    fn with_enumeration(self, enumeration: Option<i64>) -> Self {
        match self {
            ConstVal::Int { val, ty, .. } => ConstVal::Int {
                val,
                ty,
                enumeration,
            },
            v => v,
        }
    }

    /// The type of the folded expression.
    pub(super) fn expr_ty(self) -> i64 {
        match self {
            ConstVal::Int { ty, .. } | ConstVal::Float { ty, .. } => ty,
            ConstVal::Addr(a) => a.ty,
        }
    }

    /// A value of the floating type `ty`, rounded to its format, `ld`
    /// being the target's `long double`.
    pub(super) fn float(val: F128, ty: i64, ld: Format) -> Self {
        let ty = if strip_unsigned(ty) == Ty::Float as i64 {
            Ty::Float as i64
        } else if is_long_double_ty(ty) {
            long_double_ty()
        } else {
            Ty::Double as i64
        };
        let val = val.to_format(float_format(ty, ld));
        ConstVal::Float { val, ty }
    }

    /// [`Self::float`] of a binary64 value.
    pub(super) fn from_f64(val: f64, ty: i64, ld: Format) -> Self {
        Self::float(F128::from_f64(val), ty, ld)
    }

    /// The value converted to the floating type `ty` with one rounding
    /// (C99 6.3.1.4p2, 6.3.1.5p1).
    fn to_floating(self, ty: i64, ld: Format) -> Self {
        let fmt = float_format(ty, ld);
        let val = match self {
            ConstVal::Int { val, ty: from, .. } if is_unsigned_ty(from) => F128::from_big(
                &crate::badc_codegen::bigint::BigInt::from_u128(val as u128),
                fmt,
            ),
            ConstVal::Int { val, .. } => F128::from_i128(val, fmt),
            ConstVal::Float { val, ty: from } if float_format(from, ld) != fmt => val.quieted(),
            ConstVal::Float { val, .. } => val,
            ConstVal::Addr(a) => F128::from_i128(i128::from(a.value), fmt),
        };
        ConstVal::float(val, ty, ld)
    }

    /// C99 6.3.1.8p1: the floating type two operands convert to when one
    /// is floating, the higher-ranked floating operand's.
    fn floating_common_ty(self, other: ConstVal) -> i64 {
        let rank = |v: ConstVal| match v {
            ConstVal::Float { ty, .. } if is_long_double_ty(ty) => (3, ty),
            ConstVal::Float { ty, .. } if ty == Ty::Double as i64 => (2, ty),
            ConstVal::Float { ty, .. } => (1, ty),
            _ => (0, Ty::Double as i64),
        };
        rank(self).max(rank(other)).1
    }

    /// `f` over two operands, one floating, in their common floating type,
    /// rounded once to its format.
    fn float_arith(self, r: ConstVal, ld: Format, f: impl Fn(F128, F128, Format) -> F128) -> Self {
        let ty = self.floating_common_ty(r);
        let (a, b) = (
            self.to_floating(ty, ld).as_f128(),
            r.to_floating(ty, ld).as_f128(),
        );
        ConstVal::float(f(a, b, float_format(ty, ld)), ty, ld)
    }

    /// The comparison `f` of the operands' order in their common floating
    /// type, `None` when unordered, as an `int`.
    fn float_cmp(
        self,
        r: ConstVal,
        ld: Format,
        f: impl Fn(Option<core::cmp::Ordering>) -> bool,
    ) -> Self {
        let ty = self.floating_common_ty(r);
        let (a, b) = (
            self.to_floating(ty, ld).as_f128(),
            r.to_floating(ty, ld).as_f128(),
        );
        ConstVal::int(i64::from(f(a.compare(b))))
    }

    /// Coerce to an `f64`, an integer by its type's signedness (C17
    /// 6.3.1.4p2): an unsigned 128-bit value past `i128::MAX` is held
    /// negative.
    pub(super) fn as_float(self) -> f64 {
        match self {
            ConstVal::Int { val, ty, .. } if crate::badc_codegen::types::is_unsigned_ty(ty) => {
                val as u128 as f64
            }
            ConstVal::Int { val, .. } => val as f64,
            ConstVal::Float { val, .. } => val.to_f64(),
            ConstVal::Addr(a) => a.value as f64,
        }
    }

    /// The floating value; an integer converts as [`Self::as_float`] does.
    pub(super) fn as_f128(self) -> F128 {
        match self {
            ConstVal::Float { val, .. } => val,
            v => F128::from_f64(v.as_float()),
        }
    }

    pub(super) fn is_float(self) -> bool {
        matches!(self, ConstVal::Float { .. })
    }

    /// True for a symbol-relative address constant (never null) or a
    /// non-zero sym-less address. Lets a comparison against a null
    /// pointer constant fold to a known boolean.
    pub(super) fn addr(self) -> Option<ConstAddr> {
        match self {
            ConstVal::Addr(a) => Some(a),
            _ => None,
        }
    }

    /// True for a symbol-relative address: fixed at link time, so not
    /// an integer constant expression and not a constant value.
    pub(super) fn is_symbolic_addr(self) -> bool {
        matches!(self, ConstVal::Addr(a) if a.root.is_symbolic())
    }

    /// True if the value is non-zero. Used by `&&`, `||`, `?:`, `!`.
    fn is_truthy(self) -> bool {
        match self {
            ConstVal::Int { val, .. } => val != 0,
            ConstVal::Float { val, .. } => !val.is_zero(),
            // A symbol's address is never null; a sym-less address is
            // truthy iff its byte value is non-zero.
            ConstVal::Addr(a) => a.root.is_symbolic() || a.value != 0,
        }
    }
}

impl Compiler {
    /// The target's `long double` format.
    pub(super) fn ld_format(&self) -> Format {
        self.target.long_double().format()
    }

    /// The storage image of `v` converted to the floating type `ty`.
    pub(super) fn float_image(&self, v: ConstVal, ty: i64) -> u128 {
        let ld = self.ld_format();
        match self.const_convert(v, ty) {
            ConstVal::Float { val, .. } => val.image(float_format(ty, ld)),
            other => other.as_f128().image(float_format(ty, ld)),
        }
    }

    /// Fold one integer binary operator per C99 6.3.1.8: both
    /// operands convert to their common type and the operation runs
    /// in that type's signedness, renormalized to its width. Shifts
    /// take the promoted left-operand type instead (6.5.7p3).
    /// Pointer-typed operands (string addresses, constant address-of
    /// designations) fold at full 64-bit width with no conversion. A zero divisor
    /// in an evaluated operand is a compile error (6.6p4); signed
    /// overflow wraps, matching the runtime lowering.
    fn const_int_binop(
        &mut self,
        op: ConstBinOp,
        l: ConstVal,
        r: ConstVal,
    ) -> Result<ConstVal, C5Error> {
        use ConstBinOp as B;
        // Symbol-relative address operands fold structurally: pointer
        // equality / relational (C99 6.5.9) and pointer arithmetic
        // (6.5.6). A symbol's address is never null and two designations
        // are equal only when they name the same symbol at the same offset.
        if (l.addr().is_some() || r.addr().is_some())
            && let Some(v) = self.const_addr_binop(op, l, r)
        {
            return Ok(v);
        }
        // The linker places distinct objects, so their addresses have no
        // constant difference or order (C99 6.5.6p9, 6.5.8p5); at run
        // time the expression is still evaluated.
        if l.is_symbolic_addr()
            && r.is_symbolic_addr()
            && matches!(op, B::Sub | B::Lt | B::Le | B::Gt | B::Ge)
        {
            self.pending.const_expr_nonconst = true;
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "addresses in distinct objects have no constant difference or order",
            ));
        }
        // The integer fold below reads an address operand's byte
        // displacement. That is a meaningful value for a data or function
        // symbol, whose relocation the consumer still carries, but a label
        // address has no integer value at all -- only `goto *` gives it
        // meaning (the extension defines no other use). Reject rather than
        // fold it to its displacement.
        if [l, r]
            .iter()
            .filter_map(|v| v.addr())
            .any(|a| a.root.is_label())
        {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "a label address is not an operand of a constant arithmetic expression",
            ));
        }
        let (a_ty, b_ty) = (l.int_ty(), r.int_ty());
        let ptr = is_pointer_ty(a_ty) || is_pointer_ty(b_ty);
        if matches!(op, B::Shl | B::Shr) {
            let pty = if ptr {
                Ty::LongLong as i64
            } else {
                integer_promote(a_ty)
            };
            let bytes = self.size_of_type(pty);
            let uns = is_unsigned_ty(pty);
            let lv = narrow_const_int(bytes, uns, false, l.as_i128());
            // C99 6.5.7p3 leaves an out-of-range count undefined; mask to
            // the promoted type's width, as the emitted shifts do.
            let sh = (r.as_i128() as u32) & (bytes as u32 * 8 - 1);
            let v = if op == B::Shl {
                (lv as u128).wrapping_shl(sh) as i128
            } else if uns {
                ((lv as u128) >> sh) as i128
            } else {
                lv.wrapping_shr(sh)
            };
            return Ok(ConstVal::Int {
                val: narrow_const_int(bytes, uns, false, v),
                ty: pty,
                enumeration: None,
            });
        }
        let common = if ptr {
            Ty::LongLong as i64
        } else {
            self.arith_common_ty(a_ty, b_ty)
        };
        let bytes = self.size_of_type(common);
        let uns = is_unsigned_ty(common);
        let lv = narrow_const_int(bytes, uns, false, l.as_i128());
        let rv = narrow_const_int(bytes, uns, false, r.as_i128());
        let val = match op {
            B::Or => lv | rv,
            B::Xor => lv ^ rv,
            B::And => lv & rv,
            B::Add => lv.wrapping_add(rv),
            B::Sub => lv.wrapping_sub(rv),
            B::Mul => lv.wrapping_mul(rv),
            B::Div | B::Rem => {
                if rv == 0 {
                    if self.const_unevaluated == 0 {
                        return Err(self.compile_err(
                            Code::CONSTANT_EXPRESSION,
                            "division by zero in a constant expression",
                        ));
                    }
                    0
                } else if uns {
                    let (a, b) = (lv as u128, rv as u128);
                    (if op == B::Rem { a % b } else { a / b }) as i128
                } else if op == B::Rem {
                    lv.wrapping_rem(rv)
                } else {
                    lv.wrapping_div(rv)
                }
            }
            B::Lt | B::Le | B::Gt | B::Ge | B::Eq | B::Ne => {
                // Addresses order by unsigned magnitude, as the emitted
                // relational compares do; the operands are re-narrowed
                // unsigned so the high half is not sign-extended.
                let uns = uns || ptr;
                let (lv, rv) = if ptr {
                    (
                        narrow_const_int(bytes, true, false, l.as_i128()),
                        narrow_const_int(bytes, true, false, r.as_i128()),
                    )
                } else {
                    (lv, rv)
                };
                let hold = if uns {
                    let (a, b) = (lv as u128, rv as u128);
                    match op {
                        B::Lt => a < b,
                        B::Le => a <= b,
                        B::Gt => a > b,
                        B::Ge => a >= b,
                        B::Eq => a == b,
                        _ => a != b,
                    }
                } else {
                    match op {
                        B::Lt => lv < rv,
                        B::Le => lv <= rv,
                        B::Gt => lv > rv,
                        B::Ge => lv >= rv,
                        B::Eq => lv == rv,
                        _ => lv != rv,
                    }
                };
                return Ok(ConstVal::int(hold as i64));
            }
            B::Shl | B::Shr => unreachable!(),
        };
        Ok(ConstVal::Int {
            val: narrow_const_int(bytes, uns, false, val),
            ty: common,
            enumeration: None,
        })
    }

    /// Fold a binary operator with at least one symbol-relative address
    /// operand, or return `None` when the operator does not have a
    /// constant address result (the integer path then applies). Two
    /// designations compare equal only when they name the same symbol at
    /// the same offset; a symbol's address never equals an integer,
    /// including the null pointer constant.
    fn const_addr_binop(&self, op: ConstBinOp, l: ConstVal, r: ConstVal) -> Option<ConstVal> {
        use ConstBinOp as B;
        let same_sym = |a: &ConstAddr, b: &ConstAddr| a.root == b.root;
        // A sym-less address is a plain pointer value; a symbol address is
        // never equal to a compile-time integer.
        let addr_eq_int = |a: ConstAddr, n: i128| !a.root.is_symbolic() && a.value as i128 == n;
        match op {
            B::Eq | B::Ne => {
                let eq = match (l.addr(), r.addr()) {
                    (Some(a), Some(b)) => same_sym(&a, &b) && a.value == b.value,
                    (Some(a), None) => addr_eq_int(a, r.as_i128()),
                    (None, Some(b)) => addr_eq_int(b, l.as_i128()),
                    (None, None) => return None,
                };
                Some(ConstVal::int((if op == B::Eq { eq } else { !eq }) as i64))
            }
            B::Lt | B::Le | B::Gt | B::Ge => {
                let (a, b) = (l.addr()?, r.addr()?);
                if !same_sym(&a, &b) {
                    return None;
                }
                // Addresses order by unsigned magnitude.
                let (a, b) = (a.value as u64, b.value as u64);
                let hold = match op {
                    B::Lt => a < b,
                    B::Le => a <= b,
                    B::Gt => a > b,
                    _ => a >= b,
                };
                Some(ConstVal::int(hold as i64))
            }
            // C99 6.5.6: `p +- n` strides by the referenced type's size;
            // `p - q` over one object yields the element-subscript
            // difference (byte difference / element size). A label
            // address designates no object, so there is no stride to
            // apply and `&&L +- n` stays non-constant.
            B::Add => match (l.addr(), r.addr()) {
                (Some(a), None) if !a.root.is_label() => Some(ConstVal::Addr(ConstAddr {
                    value: a
                        .value
                        .wrapping_add((r.as_i128() as i64).wrapping_mul(a.elem_size.max(1))),
                    ..a
                })),
                (None, Some(b)) if !b.root.is_label() => Some(ConstVal::Addr(ConstAddr {
                    value: b
                        .value
                        .wrapping_add((l.as_i128() as i64).wrapping_mul(b.elem_size.max(1))),
                    ..b
                })),
                _ => None,
            },
            B::Sub => match (l.addr(), r.addr()) {
                (Some(a), Some(b)) if same_sym(&a, &b) => Some(ConstVal::Int {
                    val: ((a.value - b.value) / a.elem_size.max(1)) as i128,
                    ty: Ty::LongLong as i64,
                    enumeration: None,
                }),
                // A byte pointer less one with no symbol: the difference
                // is the relocated address less that integer, so
                // `(char *)"s" - (char *)0` folds to the address.
                (Some(a), Some(b))
                    if a.root.is_symbolic()
                        && !a.root.is_label()
                        && b.root == ConstRoot::None
                        && a.elem_size == 1 =>
                {
                    Some(ConstVal::Addr(ConstAddr {
                        value: a.value.wrapping_sub(b.value),
                        pointee: None,
                        ty: Ty::LongLong as i64,
                        function: false,
                        ..a
                    }))
                }
                (Some(a), None) if !a.root.is_label() => Some(ConstVal::Addr(ConstAddr {
                    value: a
                        .value
                        .wrapping_sub((r.as_i128() as i64).wrapping_mul(a.elem_size.max(1))),
                    ..a
                })),
                _ => None,
            },
            _ => None,
        }
    }

    /// Parse an integer constant expression at parse time: an array
    /// dimension, a bit-field width, an enumerator. Floating operands fold
    /// through as existing practice has it, but the result has integer type.
    pub(super) fn parse_constant_int(&mut self) -> Result<i64, C5Error> {
        let v = self.parse_const_expr_cond_val()?;
        Ok(self.require_integer_const(v)?.as_int())
    }

    /// Whether an integer constant expression is non-zero, all 128 bits
    /// of it: a condition the parser decides.
    pub(super) fn parse_constant_truth(&mut self) -> Result<bool, C5Error> {
        let v = self.parse_const_expr_cond_val()?;
        Ok(self.require_integer_const(v)?.as_i128() != 0)
    }

    /// As [`Self::parse_constant_int`], with references to block-scope
    /// `const` scalar objects folding to their recorded initializer
    /// values. Entry point for the value contexts that fold them as an
    /// extension (6.6p10): case labels (including GNU ranges),
    /// `static_assert`, and initializer designator indices.
    pub(super) fn parse_constant_int_folding_const_objects(&mut self) -> Result<i64, C5Error> {
        Ok(self.parse_constant_folding_const_objects()?.as_int())
    }

    /// [`Self::parse_constant_int_folding_const_objects`] keeping the
    /// value's type, for a case label converted to the controlling type.
    pub(super) fn parse_constant_folding_const_objects(&mut self) -> Result<ConstVal, C5Error> {
        self.const_object_fold += 1;
        let r = self.parse_const_expr_cond_val();
        self.const_object_fold -= 1;
        self.require_integer_const(r?)
    }

    /// Run `rule` with the const-object fold masked: a type dimension
    /// (array declarator, compound-literal or type-name `[N]`) never
    /// folds a block-scope `const` object even inside a folding value
    /// context, so `int a[h]` stays variably sized.
    pub(super) fn with_const_object_fold_masked<T>(
        &mut self,
        rule: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let saved = core::mem::take(&mut self.const_object_fold);
        let r = rule(self);
        self.const_object_fold = saved;
        r
    }

    /// C99 6.6p6: an integer constant expression has integer type, so
    /// neither a floating result nor an address is one.
    pub(super) fn require_integer_const(&self, v: ConstVal) -> Result<ConstVal, C5Error> {
        if v.is_float() {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "integer constant expression has floating type",
            ));
        }
        self.reject_symbolic_addr(v)
    }

    /// Reject a symbol-relative address where an arithmetic constant is
    /// required, as in a scalar initializer (C99 6.6p7). Pointer comparisons
    /// and the offsetof form have already folded to an integer.
    pub(super) fn reject_symbolic_addr(&self, v: ConstVal) -> Result<ConstVal, C5Error> {
        if v.is_symbolic_addr() {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "address of an object or function is not an integer constant expression",
            ));
        }
        Ok(v)
    }

    /// C11 6.7.9p4: an object with static storage duration is initialized
    /// by constant expressions, and a thread-local object's address is not
    /// one -- it has no value until a thread's block is materialized, which
    /// is after image relocation. Keyed on the object whose address is
    /// taken, so a thread-local initialized with an ordinary object's
    /// address stays accepted. Nor is a dllimport object's, which its
    /// import slot holds once the loader binds it.
    pub(super) fn reject_load_time_addr_const(&self, target: usize) -> Result<(), C5Error> {
        let sym = &self.symbols[target];
        if sym.dllimport && sym.class == crate::c5::token::Token::Glo as i64 {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                alloc::format!(
                    "address of dllimport object `{}` is not a constant expression",
                    sym.name
                ),
            ));
        }
        if self.symbols[target].is_thread_local {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                alloc::format!(
                    "address of thread-local `{}` is not a constant expression",
                    self.symbols[target].name
                ),
            ));
        }
        Ok(())
    }

    /// Try to fold an array-declarator dimension to an integer
    /// constant. Returns `Some(value)` for a constant dimension, or
    /// `None` when the dimension is a non-constant expression (a C99
    /// 6.7.6.2 variable-length array) -- in which case the lexer is
    /// restored so the caller can re-parse the dimension as a runtime
    /// expression.
    pub(super) fn try_parse_constant_dim(&mut self) -> Result<Option<i64>, C5Error> {
        let snap = self.lex.snapshot();
        self.pending.const_expr_nonconst = false;
        match self.parse_const_expr_cond_val() {
            // Folded to a constant; the caller validates the trailing `]`.
            // A bare symbol address is a genuine error, not a VLA.
            Ok(v) => {
                let v = self.require_integer_const(v)?;
                self.require_integer_size(v.expr_ty())?;
                Ok(Some(v.as_int()))
            }
            // Non-constant operand -> a VLA dimension: rewind for the
            // caller's runtime-expression parse.
            Err(_) if self.pending.const_expr_nonconst => {
                self.restore_lex(snap);
                Ok(None)
            }
            // A genuine constant-expression error (division by zero, an
            // overflowing shift, ...) is diagnosed, not treated as a VLA.
            Err(e) => Err(e),
        }
    }

    /// C99 6.7.5.2p1: the size expression of an array declarator has
    /// integer type.
    pub(super) fn require_integer_size(&self, ty: i64) -> Result<(), C5Error> {
        self.require_category(
            ty,
            Category::Integer,
            Code::INVALID_DECLARATION,
            "array size",
        )
    }

    /// Consume the bound of a parameter's array declarator up to (not
    /// including) its `]`: `static` and qualifiers, then `*` or a size,
    /// which the adjustment to a pointer discards (C99 6.7.5.3p7) and
    /// which has integer type all the same.
    pub(super) fn skip_param_array_size(&mut self) -> Result<(), C5Error> {
        let size = self.parse_param_array_size()?;
        self.param_sizes.extend(size);
        Ok(())
    }

    /// [`Self::skip_param_array_size`], the size left to the caller.
    pub(super) fn parse_param_array_size(
        &mut self,
    ) -> Result<Option<super::function::ParamSize>, C5Error> {
        while self.lex.tk == Token::Static || self.lex.tk == Token::TypeQual {
            self.next()?;
        }
        let star = self.lex.tk == Token::MulOp && self.lex.peek_after_whitespace(b']');
        let mut size = None;
        if self.lex.tk != ']' && !star {
            let at = self.lex.snapshot();
            let ty = self.peek_expr_type()?;
            self.require_integer_size(ty)?;
            size = Some(super::function::ParamSize {
                at,
                outer_names: alloc::vec::Vec::new(),
                vm: None,
            });
        }
        let mut depth: i64 = 0;
        loop {
            if self.lex.tk == Token::Id
                && self.symbols[self.lex.curr_id_idx].class != Token::Loc as i64
                && let Some(size) = &mut size
            {
                size.outer_names.push(self.lex.curr_id_idx);
            }
            if self.lex.tk == Token::Brak {
                depth += 1;
            } else if self.lex.tk == ']' {
                if depth == 0 {
                    return Ok(size);
                }
                depth -= 1;
            } else if self.lex.tk == 0 {
                return Err(
                    self.compile_err(Code::SYNTAX, "close bracket expected in array declarator")
                );
            }
            self.next()?;
        }
    }

    /// Nesting change of the current token: +1 for `(`, `[`, `{`, -1 for
    /// their closers, 0 otherwise. Braces count so a comma inside a
    /// compound literal or a statement expression stays in its group.
    fn bracket_depth_delta(&self) -> i64 {
        let tk = self.lex.tk;
        if tk == '(' || tk == Token::Brak || tk == '{' {
            1
        } else if tk == ')' || tk == ']' || tk == '}' {
            -1
        } else {
            0
        }
    }

    /// Skip a balanced token run up to (not consuming) the next `,` or
    /// `)` at depth 0. The unchosen `__builtin_choose_expr` operand in a
    /// constant expression is skipped this way -- it need not itself be
    /// constant.
    pub(super) fn skip_balanced_to_comma(&mut self) -> Result<(), C5Error> {
        let mut depth: i64 = 0;
        loop {
            if (self.lex.tk == ',' || self.lex.tk == ')') && depth == 0 {
                return Ok(());
            }
            if self.lex.tk == 0 {
                return Err(
                    self.compile_err(Code::SYNTAX, "unterminated `__builtin_choose_expr` operand")
                );
            }
            depth += self.bracket_depth_delta();
            self.next()?;
        }
    }

    /// Skip a balanced token run through the closing `)` at depth 0
    /// (the `)` is consumed).
    pub(super) fn skip_balanced_to_close_paren(&mut self) -> Result<(), C5Error> {
        let mut depth: i64 = 0;
        loop {
            if self.lex.tk == ')' && depth == 0 {
                self.next()?;
                return Ok(());
            }
            if self.lex.tk == 0 {
                return Err(
                    self.compile_err(Code::SYNTAX, "unterminated `__builtin_choose_expr` operand")
                );
            }
            depth += self.bracket_depth_delta();
            self.next()?;
        }
    }

    /// Consume a non-constant primary and its postfix chain (`(...)`,
    /// `[...]`, `.id`, `->id`) without evaluating it. Used when a
    /// non-constant operand appears in a subexpression that is not
    /// evaluated -- a not-taken `?:` arm or a short-circuited `||` / `&&`
    /// operand -- where C99 6.6p3 does not require it to be a constant
    /// expression; the value is discarded by the enclosing operator.
    fn skip_unevaluated_operand(&mut self) -> Result<(), C5Error> {
        self.mark_unevaluated_use(self.lex.curr_id_idx);
        self.next()?; // the non-constant primary token
        loop {
            if self.lex.tk == '(' || self.lex.tk == Token::Brak {
                self.skip_balanced_group()?;
            } else if self.lex.tk == Token::Dot || self.lex.tk == Token::Arrow {
                self.next()?;
                if self.lex.tk == Token::Id {
                    self.next()?;
                }
            } else {
                return Ok(());
            }
        }
    }

    /// Consume one balanced `( ... )` or `[ ... ]` group; on entry the
    /// current token is the opening bracket, on return it is past the
    /// matching close.
    fn skip_balanced_group(&mut self) -> Result<(), C5Error> {
        let mut depth: i64 = 0;
        let mut member = false;
        loop {
            if self.lex.tk == 0 {
                return Err(
                    self.compile_err(Code::SYNTAX, "unterminated operand in constant expression")
                );
            }
            if self.lex.tk == Token::Id && !member && self.symbols[self.lex.curr_id_idx].class != 0
            {
                self.mark_unevaluated_use(self.lex.curr_id_idx);
            }
            member = self.lex.tk == Token::Dot || self.lex.tk == Token::Arrow;
            depth += self.bracket_depth_delta();
            self.next()?;
            if depth == 0 {
                return Ok(());
            }
        }
    }

    /// Evaluate a `__builtin_constant_p(x)` operand: 1 when `x` folds to
    /// a constant value, else 0. On entry the opening `(` is consumed and
    /// the current token is the operand's first; on return the closing
    /// `)` is consumed. The operand is unevaluated: the fold is
    /// discarded, the lexer is repositioned past the operand, and a fold
    /// error reports 0 rather than propagating.
    pub(super) fn eval_constant_p_operand(&mut self) -> Result<i64, C5Error> {
        let start = self.mark_parse();
        let is_const = self.fold_constant_p();
        // What the fold staged goes; what it reported stays, as no parse
        // reads the operand again. The skip past it stages nothing either.
        self.rewind_parse_keeping_reports(start);
        self.skip_staging_nothing(Self::skip_balanced_to_comma)?;
        if self.lex.tk != ')' {
            return Err(
                self.compile_err(Code::SYNTAX, "`)` expected to close `__builtin_constant_p`")
            );
        }
        self.next()?;
        Ok(i64::from(is_const))
    }

    /// [`Self::eval_constant_p_operand`] entered at the `(`, so that what
    /// lexing the operand's first token staged goes with the rest.
    fn eval_constant_p_parenthesized(&mut self) -> Result<i64, C5Error> {
        let start = self.mark_parse();
        self.next()?; // `(`
        let is_const = self.fold_constant_p();
        self.rewind_parse_keeping_reports(start);
        self.skip_staging_nothing(Self::skip_balanced_group)?;
        Ok(i64::from(is_const))
    }

    /// Run `skip` over tokens no parse reads and keep only where it ends.
    fn skip_staging_nothing(
        &mut self,
        skip: impl FnOnce(&mut Self) -> Result<(), C5Error>,
    ) -> Result<(), C5Error> {
        let mark = self.mark_parse();
        skip(self)?;
        let past = self.lex.snapshot();
        self.rewind_parse(mark);
        self.restore_lex(past);
        Ok(())
    }

    /// Whether the operand at the lexer folds to a constant value. A
    /// symbol-relative address is fixed only at link time and a compound
    /// literal denotes an object (C99 6.5.2.5p4), so neither is a constant
    /// value; the address of a string literal, cast or not, is, and an
    /// address inside one is not.
    fn fold_constant_p(&mut self) -> bool {
        let saved = (
            self.pending.const_expr_nonconst,
            self.pending.const_expr_compound_literal,
        );
        self.pending.const_expr_nonconst = false;
        self.pending.const_expr_compound_literal = false;
        let folded = self.parse_const_expr_cond_val();
        let literal_start = |v: &ConstVal| {
            matches!(v, ConstVal::Addr(a) if a.root.sym().is_some_and(|s|
                self.symbols[s].is_string_literal && self.symbols[s].val == a.value))
        };
        let is_const = folded.is_ok_and(|v| !v.is_symbolic_addr() || literal_start(&v))
            && !self.pending.const_expr_compound_literal;
        (
            self.pending.const_expr_nonconst,
            self.pending.const_expr_compound_literal,
        ) = saved;
        is_const
    }

    /// Fold a bit / byte builtin with a constant argument. Covers the
    /// integer bit-count family (`clz` / `ctz` / `popcount` / `clrsb` /
    /// `parity` / `ffs` and their width variants; the `l` forms alias one per
    /// the target's `long` width) and the byte-reversal `bswap16` / `bswap32`
    /// / `bswap64`. Returns `None` without consuming input for anything else;
    /// a non-constant argument propagates as a non-constant expression, so an
    /// array declarator treats the dimension as a VLA. The result matches the
    /// walker's runtime lowering: the argument is truncated to the
    /// operand width, `clz` / `ctz` at zero yield the bit width, `ffs(0)` is
    /// 0, and `bswap` reverses the bytes and carries the fixed-width unsigned
    /// result type (`uint16_t` / `uint32_t` / `uint64_t`).
    fn try_fold_bit_builtin(&mut self) -> Result<Option<ConstVal>, C5Error> {
        use crate::badc_codegen::op::Intrinsic;
        if self.lex.tk != Token::Id {
            return Ok(None);
        }
        let idx = self.lex.curr_id_idx;
        let not_real_fn = self.symbols[idx].class != Token::Fun as i64
            && self.symbols[idx].class != Token::Sys as i64;
        let kind = match self.pp_intrinsics.get(&self.symbols[idx].name).copied() {
            Some(intr) if not_real_fn => match Intrinsic::from_i64(intr) {
                Some(k) if k.is_int_bit_unary() || k.is_bswap() => k,
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        self.next()?; // builtin name
        if self.lex.tk != '(' {
            return Err(self.compile_err(Code::SYNTAX, "`(` expected after bit builtin"));
        }
        self.next()?;
        let arg = self.parse_const_expr_cond_val()?.as_i128();
        if self.lex.tk != ')' {
            return Err(self.compile_err(Code::SYNTAX, "`)` expected to close bit builtin"));
        }
        self.next()?;
        let out = match kind {
            Intrinsic::Clz => ConstVal::int((arg as u32).leading_zeros() as i64),
            Intrinsic::Clzll => ConstVal::int((arg as u64).leading_zeros() as i64),
            Intrinsic::Ctz => ConstVal::int((arg as u32).trailing_zeros() as i64),
            Intrinsic::Ctzll => ConstVal::int((arg as u64).trailing_zeros() as i64),
            Intrinsic::Popcount => ConstVal::int((arg as u32).count_ones() as i64),
            Intrinsic::Popcountll => ConstVal::int((arg as u64).count_ones() as i64),
            Intrinsic::Parity => ConstVal::int(((arg as u32).count_ones() & 1) as i64),
            Intrinsic::Parityll => ConstVal::int(((arg as u64).count_ones() & 1) as i64),
            // clrsb counts the bits below the sign bit that repeat it:
            // `clz(x ^ (x >>s w-1)) - 1`.
            Intrinsic::Clrsb => {
                let x = arg as i32;
                ConstVal::int(((x ^ (x >> 31)) as u32).leading_zeros() as i64 - 1)
            }
            Intrinsic::Clrsbll => {
                let x = arg as i64;
                ConstVal::int(((x ^ (x >> 63)) as u64).leading_zeros() as i64 - 1)
            }
            Intrinsic::Ffs => {
                let a = arg as u32;
                ConstVal::int(if a == 0 {
                    0
                } else {
                    a.trailing_zeros() as i64 + 1
                })
            }
            Intrinsic::Ffsll => {
                let a = arg as u64;
                ConstVal::int(if a == 0 {
                    0
                } else {
                    a.trailing_zeros() as i64 + 1
                })
            }
            Intrinsic::Bswap16 => ConstVal::Int {
                val: (arg as u16).swap_bytes() as i128,
                ty: unsigned_ty(Ty::Short as i64),
                enumeration: None,
            },
            Intrinsic::Bswap32 => ConstVal::Int {
                val: (arg as u32).swap_bytes() as i128,
                ty: unsigned_ty(Ty::Int as i64),
                enumeration: None,
            },
            Intrinsic::Bswap64 => ConstVal::Int {
                val: (arg as u64).swap_bytes() as i128,
                ty: unsigned_ty(Ty::LongLong as i64),
                enumeration: None,
            },
            _ => unreachable!("filtered to is_int_bit_unary / is_bswap above"),
        };
        Ok(Some(out))
    }

    /// Parse a C11 6.7.10 `_Static_assert(<const-int-expr>,
    /// "<string-literal>");` (or its C23 `static_assert` alias).
    /// On entry the current token is `Token::StaticAssert`. The
    /// constant expression must fold to non-zero; if it folds
    /// to zero, the string-literal message is surfaced through
    /// the standard compile-error path. The construct itself
    /// emits no code -- the assertion is fully parse-time.
    pub(super) fn parse_static_assert(&mut self) -> Result<(), C5Error> {
        let line = self.lex.line;
        self.next()?; // consume `static_assert` / `_Static_assert`
        if self.lex.tk != '(' {
            return Err(self.compile_err_at(
                Code::SYNTAX,
                line,
                "`static_assert` requires `(<const-expr>, \"<message>\")`",
            ));
        }
        self.next()?;
        // As an extension (6.6p10), block-scope `const` scalar objects
        // fold in the controlling expression.
        self.const_object_fold += 1;
        let value = self.parse_const_expr_cond_val();
        self.const_object_fold -= 1;
        let value = self.require_integer_const(value?)?.as_i128();
        // The message argument is optional in C23 but required in
        // C11. Accept both shapes: a trailing `, "msg"` is the
        // canonical form; a bare `(expr)` falls back to a generic
        // message constructed from the source token.
        let mut message: alloc::string::String = alloc::string::String::new();
        if self.lex.tk == ',' {
            self.next()?;
            if self.lex.tk != '"' {
                return Err(self.compile_err_at(
                    Code::SYNTAX,
                    line,
                    "string-literal message expected in `static_assert`",
                ));
            }
            // The lexer stores the staged string's data-segment
            // offset in `lex.ival`. Read the bytes back so we can
            // surface the message inline; adjacent literals are
            // already glued by the lexer's `"a" "b"` rule.
            let addr = self.take_concat_string_literal()?;
            // Walk the staged bytes up to the first NUL.
            let mut p = addr;
            while p < self.data.len() && self.data[p] != 0 {
                message.push(self.data[p] as char);
                p += 1;
            }
        }
        if self.lex.tk != ')' {
            return Err(self.compile_err_at(
                Code::SYNTAX,
                line,
                "`)` expected after `static_assert(...)`",
            ));
        }
        self.next()?;
        // The trailing `;` is mandatory at file / block scope in
        // C11; we accept it and step past.
        self.accept(';')?;
        if value == 0 {
            let body = if message.is_empty() {
                "static_assert failed".into()
            } else {
                format!("static_assert: {message}")
            };
            return Err(self.compile_err_at(Code::STATIC_ASSERT, line, &body));
        }
        Ok(())
    }

    /// Public entry point at the logical-OR level. Used by
    /// `parse_global_initializer` for the rvalue of a scalar global
    /// integer init. The float path lives in `initializer.rs`
    /// (`parse_const_float_expr`) and is selected upstream; this
    /// helper truncates any float that sneaks through (e.g.
    /// `int g = (int)1.5;`) per the same widened-then-narrowed rule
    /// `parse_constant_int` uses.
    pub(super) fn parse_const_expr_or(&mut self) -> Result<i64, C5Error> {
        Ok(self.parse_const_expr_or_val()?.as_int())
    }

    /// C99 6.5.15 conditional operator at the top of the constant-
    /// expression chain. Both arms are parsed (their tokens must be
    /// consumed) but only the selected one is evaluated, so a non-constant
    /// operand or a zero divisor in the not-taken arm does not diagnose
    /// (C99 6.6p3). The middle operand is a full
    /// expression and the `:` arm a conditional-expression, so nested
    /// `?:` (`a ? b ? c : d : e`, `a ? b : c ? d : e`) parses correctly.
    pub(super) fn parse_const_expr_cond_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_cond_from(seed)
    }

    /// Continue the whole constant-expression operator chain from an
    /// already parsed unary-level operand. Each level's `_from` variant
    /// first lets the tighter levels absorb the seed, so a caller that
    /// consumed a primary itself (the static-initializer folder after a
    /// parenthesized conditional) can absorb any trailing operators.
    pub(super) fn parse_const_expr_cond_from(
        &mut self,
        seed: ConstVal,
    ) -> Result<ConstVal, C5Error> {
        let v = self.parse_const_expr_chain_from(seed)?;
        if v.is_void() {
            self.reject_void_value(void_ty())?;
        }
        Ok(v)
    }

    /// A constant comma operand whose value is discarded.
    pub(super) fn parse_const_expr_discarded(&mut self) -> Result<(), C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_chain_from(seed).map(drop)
    }

    /// [`Self::parse_const_expr_cond_from`] that passes a `(void)` operand
    /// through, for the comma operator to discard.
    fn parse_const_expr_chain_from(&mut self, seed: ConstVal) -> Result<ConstVal, C5Error> {
        let cond = self.parse_const_expr_or_from(seed)?;
        if self.lex.tk == Token::Cond {
            self.next()?;
            let taken = cond.is_truthy();
            // GNU `a ?: b`: the middle operand may be omitted, and the
            // condition's own value, promoted, is the result when truthy.
            let then_val = if self.lex.tk == ':' {
                cond.with_enumeration(None)
            } else {
                self.parse_const_unevaluated(!taken, Self::parse_const_expr_cond_val)?
            };
            if self.lex.tk != ':' {
                return Err(self.compile_err(
                    Code::SYNTAX,
                    "`:` expected in conditional constant expression",
                ));
            }
            self.next()?;
            let else_val = self.parse_const_unevaluated(taken, Self::parse_const_expr_cond_val)?;
            Ok(self.const_cond_result(taken, then_val, else_val))
        } else {
            Ok(cond)
        }
    }

    /// The value of `?:` with `taken` selecting between its arms, in the
    /// arms' common arithmetic type (C99 6.5.15p5).
    pub(super) fn const_cond_result(
        &self,
        taken: bool,
        then: ConstVal,
        other: ConstVal,
    ) -> ConstVal {
        let selected = if taken { then } else { other };
        let result = match self.arith_result_ty(then, other) {
            Some(ty) => self.const_convert(selected, ty),
            None => selected,
        };
        let arm = |v: ConstVal| original_enum(v.enumeration(), v.expr_ty());
        result.with_enumeration(common_enum(arm(then), arm(other)))
    }

    /// C99 6.3.1.8: the type the usual arithmetic conversions give two
    /// arithmetic operands; `None` when either is an address or a pointer.
    fn arith_result_ty(&self, a: ConstVal, b: ConstVal) -> Option<i64> {
        match (a, b) {
            (ConstVal::Addr(_), _) | (_, ConstVal::Addr(_)) => None,
            (ConstVal::Int { ty: x, .. }, ConstVal::Int { ty: y, .. }) => {
                (!is_pointer_ty(x) && !is_pointer_ty(y)).then(|| self.arith_common_ty(x, y))
            }
            (x, y) => (!is_pointer_ty(x.expr_ty()) && !is_pointer_ty(y.expr_ty()))
                .then(|| x.floating_common_ty(y)),
        }
    }

    /// `v` converted to the arithmetic type `ty` (C99 6.3.1.2-6.3.1.5); a
    /// symbol's address stays as it is.
    pub(super) fn const_convert(&self, v: ConstVal, ty: i64) -> ConstVal {
        if v.is_symbolic_addr() {
            return v;
        }
        if is_floating_scalar(ty) {
            return v.to_floating(ty, self.ld_format());
        }
        let is_bool = strip_unsigned(ty) == Ty::Bool as i64;
        let val = match v {
            ConstVal::Float { val, .. } if is_bool => i128::from(!val.is_zero()),
            v => v.as_i128(),
        };
        let unsigned = is_unsigned_ty(ty)
            || (is_pointer_ty(ty) && !crate::badc_codegen::types::is_ptr32_ty(ty));
        let val = narrow_const_int(self.size_of_type(ty), unsigned, is_bool, val);
        ConstVal::Int {
            val,
            ty,
            enumeration: None,
        }
    }

    /// A parenthesized constant expression; its value is the right
    /// operand's. C99 6.6p3 keeps an evaluated comma out of a constant
    /// expression; under 6.6p10, one whose operands are constant folds,
    /// and its discarded operands may be cast to `void`.
    fn parse_const_expr_comma_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        let mut v = self.parse_const_expr_chain_from(seed)?;
        while self.lex.tk == ',' {
            self.next()?;
            let seed = self.parse_const_expr_unary_val()?;
            v = self.parse_const_expr_chain_from(seed)?;
        }
        if v.is_void() {
            self.reject_void_value(void_ty())?;
        }
        Ok(v)
    }

    /// Run `rule` with the unevaluated-operand depth raised when
    /// `unevaluated` holds, so C99 6.6p4 zero-divisor diagnostics
    /// stay scoped to evaluated operands.
    fn parse_const_unevaluated(
        &mut self,
        unevaluated: bool,
        rule: fn(&mut Self) -> Result<ConstVal, C5Error>,
    ) -> Result<ConstVal, C5Error> {
        if unevaluated {
            self.const_unevaluated += 1;
        }
        let r = rule(self);
        if unevaluated {
            self.const_unevaluated -= 1;
        }
        r
    }

    pub(super) fn parse_const_expr_or_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_or_from(seed)
    }

    fn parse_const_expr_or_from(&mut self, seed: ConstVal) -> Result<ConstVal, C5Error> {
        let mut left = self.parse_const_expr_and_from(seed)?;
        while self.lex.tk == Token::Lor {
            self.next()?;
            // The right operand's tokens are always consumed, but a
            // short-circuited operand is unevaluated (C99 6.5.14).
            let right =
                self.parse_const_unevaluated(left.is_truthy(), Self::parse_const_expr_and_val)?;
            let r = if left.is_truthy() || right.is_truthy() {
                1
            } else {
                0
            };
            left = ConstVal::int(r);
        }
        Ok(left)
    }

    fn parse_const_expr_and_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_and_from(seed)
    }

    fn parse_const_expr_and_from(&mut self, seed: ConstVal) -> Result<ConstVal, C5Error> {
        let mut left = self.parse_const_expr_bitor_from(seed)?;
        while self.lex.tk == Token::Lan {
            self.next()?;
            let right =
                self.parse_const_unevaluated(!left.is_truthy(), Self::parse_const_expr_bitor_val)?;
            let r = if left.is_truthy() && right.is_truthy() {
                1
            } else {
                0
            };
            left = ConstVal::int(r);
        }
        Ok(left)
    }

    fn parse_const_expr_bitor_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_bitor_from(seed)
    }

    fn parse_const_expr_bitor_from(&mut self, seed: ConstVal) -> Result<ConstVal, C5Error> {
        let mut left = self.parse_const_expr_xor_from(seed)?;
        while self.lex.tk == Token::OrOp {
            self.next()?;
            let right = self.parse_const_expr_xor_val()?;
            left = self.const_int_binop(ConstBinOp::Or, left, right)?;
        }
        Ok(left)
    }

    fn parse_const_expr_xor_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_xor_from(seed)
    }

    fn parse_const_expr_xor_from(&mut self, seed: ConstVal) -> Result<ConstVal, C5Error> {
        let mut left = self.parse_const_expr_bitand_from(seed)?;
        while self.lex.tk == Token::XorOp {
            self.next()?;
            let right = self.parse_const_expr_bitand_val()?;
            left = self.const_int_binop(ConstBinOp::Xor, left, right)?;
        }
        Ok(left)
    }

    fn parse_const_expr_bitand_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_bitand_from(seed)
    }

    fn parse_const_expr_bitand_from(&mut self, seed: ConstVal) -> Result<ConstVal, C5Error> {
        let mut left = self.parse_const_expr_eq_from(seed)?;
        while self.lex.tk == Token::AndOp {
            self.next()?;
            let right = self.parse_const_expr_eq_val()?;
            left = self.const_int_binop(ConstBinOp::And, left, right)?;
        }
        Ok(left)
    }

    fn parse_const_expr_eq_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_eq_from(seed)
    }

    fn parse_const_expr_eq_from(&mut self, seed: ConstVal) -> Result<ConstVal, C5Error> {
        let mut left = self.parse_const_expr_rel_from(seed)?;
        loop {
            let op = if self.lex.tk == Token::EqOp {
                ConstBinOp::Eq
            } else if self.lex.tk == Token::NeOp {
                ConstBinOp::Ne
            } else {
                break;
            };
            self.next()?;
            let r = self.parse_const_expr_rel_val()?;
            left = if left.is_float() || r.is_float() {
                let eq = op == ConstBinOp::Eq;
                left.float_cmp(r, self.ld_format(), |o| {
                    (o == Some(core::cmp::Ordering::Equal)) == eq
                })
            } else {
                self.const_int_binop(op, left, r)?
            };
        }
        Ok(left)
    }

    fn parse_const_expr_rel_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_rel_from(seed)
    }

    fn parse_const_expr_rel_from(&mut self, seed: ConstVal) -> Result<ConstVal, C5Error> {
        let mut left = self.parse_const_expr_shift_from(seed)?;
        loop {
            let op = if self.lex.tk == Token::LtOp {
                ConstBinOp::Lt
            } else if self.lex.tk == Token::LeOp {
                ConstBinOp::Le
            } else if self.lex.tk == Token::GtOp {
                ConstBinOp::Gt
            } else if self.lex.tk == Token::GeOp {
                ConstBinOp::Ge
            } else {
                break;
            };
            self.next()?;
            let r = self.parse_const_expr_shift_val()?;
            left = if left.is_float() || r.is_float() {
                left.float_cmp(r, self.ld_format(), |o| {
                    use core::cmp::Ordering::{Equal, Greater, Less};
                    match op {
                        ConstBinOp::Lt => o == Some(Less),
                        ConstBinOp::Le => matches!(o, Some(Less | Equal)),
                        ConstBinOp::Gt => o == Some(Greater),
                        _ => matches!(o, Some(Greater | Equal)),
                    }
                })
            } else {
                self.const_int_binop(op, left, r)?
            };
        }
        Ok(left)
    }

    fn parse_const_expr_shift_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_shift_from(seed)
    }

    fn parse_const_expr_shift_from(&mut self, seed: ConstVal) -> Result<ConstVal, C5Error> {
        let mut left = self.parse_const_expr_add_from(seed)?;
        loop {
            let op = if self.lex.tk == Token::ShlOp {
                ConstBinOp::Shl
            } else if self.lex.tk == Token::ShrOp {
                ConstBinOp::Shr
            } else {
                break;
            };
            self.next()?;
            let r = self.parse_const_expr_add_val()?;
            left = self.const_int_binop(op, left, r)?;
        }
        Ok(left)
    }

    pub(super) fn parse_const_expr_add_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_add_from(seed)
    }

    /// Continue an additive constant-expression chain from an already
    /// parsed left operand. Shared by `parse_const_expr_add_val` and the
    /// static-initializer constant folder, which consumes the leading
    /// literal before it can tell the expression is floating.
    pub(super) fn parse_const_expr_add_from(
        &mut self,
        seed: ConstVal,
    ) -> Result<ConstVal, C5Error> {
        let mut left = self.parse_const_expr_mul_from(seed)?;
        loop {
            if self.lex.tk == Token::AddOp {
                self.next()?;
                let r = self.parse_const_expr_mul_val()?;
                left = if left.is_float() || r.is_float() {
                    left.float_arith(r, self.ld_format(), |a, b, f| a.add(b, f))
                } else {
                    self.const_int_binop(ConstBinOp::Add, left, r)?
                };
            } else if self.lex.tk == Token::SubOp {
                self.next()?;
                let r = self.parse_const_expr_mul_val()?;
                left = if left.is_float() || r.is_float() {
                    left.float_arith(r, self.ld_format(), |a, b, f| a.sub(b, f))
                } else {
                    self.const_int_binop(ConstBinOp::Sub, left, r)?
                };
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn parse_const_expr_mul_val(&mut self) -> Result<ConstVal, C5Error> {
        let seed = self.parse_const_expr_unary_val()?;
        self.parse_const_expr_mul_from(seed)
    }

    fn parse_const_expr_mul_from(&mut self, mut left: ConstVal) -> Result<ConstVal, C5Error> {
        loop {
            if self.lex.tk == Token::MulOp {
                self.next()?;
                let r = self.parse_const_expr_unary_val()?;
                left = if left.is_float() || r.is_float() {
                    left.float_arith(r, self.ld_format(), |a, b, f| a.mul(b, f))
                } else {
                    self.const_int_binop(ConstBinOp::Mul, left, r)?
                };
            } else if self.lex.tk == Token::DivOp {
                self.next()?;
                let r = self.parse_const_expr_unary_val()?;
                left = if left.is_float() || r.is_float() {
                    // C99 Annex F / IEEE 754: floating division by zero
                    // yields +/-infinity for a non-zero numerator and NaN
                    // for 0.0/0.0, not a fold to zero.
                    left.float_arith(r, self.ld_format(), |a, b, f| a.div(b, f))
                } else {
                    self.const_int_binop(ConstBinOp::Div, left, r)?
                };
            } else if self.lex.tk == Token::ModOp {
                // C99 6.5.5: `%` requires integer operands. Coerce
                // both sides through `as_int` and fold as integers.
                self.next()?;
                let r = self.parse_const_expr_unary_val()?;
                left = self.const_int_binop(ConstBinOp::Rem, left, r)?;
            } else {
                break;
            }
        }
        Ok(left)
    }

    /// Renormalize a unary integer result to the operand's promoted
    /// type (C99 6.5.3.3: `-` and `~` apply the integer promotions
    /// and yield the promoted type). Pointer-typed operands keep
    /// their full-width value.
    fn const_unary_promoted(&self, v: i128, operand_ty: i64) -> ConstVal {
        if is_pointer_ty(operand_ty) {
            return ConstVal::Int {
                val: v,
                ty: operand_ty,
                enumeration: None,
            };
        }
        let pty = integer_promote(operand_ty);
        ConstVal::Int {
            val: narrow_const_int(self.size_of_type(pty), is_unsigned_ty(pty), false, v),
            ty: pty,
            enumeration: None,
        }
    }

    /// The floating constant at the cursor, of the type its suffix names
    /// (C99 6.4.4.2p4).
    pub(super) fn const_float_literal(&mut self) -> Result<ConstVal, C5Error> {
        let ty = if self.lex.float_suffix_f32 {
            Ty::Float as i64
        } else if self.lex.float_suffix_long {
            long_double_ty()
        } else {
            Ty::Double as i64
        };
        let ld = self.ld_format();
        let val = if self.lex.float_suffix_long {
            F128::from_image(self.lex.ld_image, ld)
        } else {
            F128::from_f64(f64::from_bits(self.lex.ival as u64))
        };
        let v = ConstVal::float(val, ty, ld);
        self.next()?;
        Ok(v)
    }

    pub(super) fn parse_const_expr_unary_val(&mut self) -> Result<ConstVal, C5Error> {
        // Every recursive cycle in the constant-expression grammar
        // (parentheses, ternary arms, unary chains) passes through
        // here, so this one guard bounds the whole cascade.
        self.with_nesting("expression", |c| c.parse_const_expr_unary_val_inner())
    }

    fn parse_const_expr_unary_val_inner(&mut self) -> Result<ConstVal, C5Error> {
        if self.lex.tk == Token::SubOp {
            self.next()?;
            return Ok(match self.parse_const_expr_unary_val()? {
                ConstVal::Float { val, ty } => ConstVal::Float { val: -val, ty },
                v => self.const_unary_promoted(v.as_i128().wrapping_neg(), v.int_ty()),
            });
        }
        if self.lex.tk == Token::AddOp {
            self.next()?;
            // C99 6.5.3.3p2: the promoted operand.
            return Ok(match self.parse_const_expr_unary_val()? {
                v @ ConstVal::Int { .. } => self.const_unary_promoted(v.as_i128(), v.int_ty()),
                v => v,
            });
        }
        if self.lex.tk == '!' {
            self.next()?;
            let v = self.parse_const_expr_unary_val()?;
            return Ok(ConstVal::int(if v.is_truthy() { 0 } else { 1 }));
        }
        if self.lex.tk == '~' {
            self.next()?;
            let v = self.parse_const_expr_unary_val()?;
            return Ok(self.const_unary_promoted(!v.as_i128(), v.int_ty()));
        }
        if self.lex.tk == Token::Lan && self.in_function_body() {
            // Labels as values: `&&label` is the address of a code
            // location in the function being parsed -- a link-time
            // constant, the same shape as `&func`, so a static
            // initializer consuming it emits a relocation rather than
            // stores. Outside a function body there is no label scope,
            // so the token stays the logical-AND operator.
            let label = self.parse_label_addr_operand()?;
            return Ok(ConstVal::Addr(ConstAddr {
                value: 0,
                root: ConstRoot::Label(label),
                elem_size: 1,
                pointee: None,
                ty: self.ptr_level(crate::badc_codegen::types::void_ty()),
                function: false,
            }));
        }
        if self.lex.tk == Token::AndOp {
            // Address constant: full-width, no arithmetic conversion. A
            // symbol-relative address (`&global` / `&func`) folds in pointer
            // comparisons and, in a static initializer, is a relocation; the
            // pure-ICE entry points reject it. The `&((T *)0)->field`
            // offsetof form has no symbol: an integer once cast, which keeps
            // its stride until then (`&((T *)0)->arr + 1`).
            return Ok(ConstVal::Addr(self.parse_const_address_of()?));
        }
        if self.lex.tk == Token::MulOp {
            self.next()?;
            let v = self.parse_const_expr_unary_val()?;
            // A function designator converts back to its address (C99 6.5.3.2p4).
            if v.addr().is_some_and(|a| a.function) {
                return Ok(v);
            }
            return self.read_const_pointee(v, ConstVal::int(0));
        }
        if self.lex.tk == Token::Sizeof {
            // Shared sizeof operand parser handles all three
            // shapes (type-name, bare identifier, general
            // expression). Constant-expression context just
            // returns the byte count, typed `size_t` (C99 6.5.3.4p4).
            self.next()?;
            let v = self.sizeof_operand_bytes()?;
            // The size of a variable-length array is taken at run time.
            if self.pending.sizeof_vla_size_slot.is_some() {
                self.pending.const_expr_nonconst = true;
                return Err(self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    "`sizeof` of a variable-length array is not a constant expression",
                ));
            }
            return Ok(ConstVal::Int {
                val: v as i128,
                ty: self.size_t_ty(),
                enumeration: None,
            });
        }
        if self.lex.tk == Token::Alignof {
            // C11 6.5.3.4: `_Alignof ( type-name )` is a constant
            // expression; the result is `size_t`.
            self.next()?;
            let v = self.alignof_operand_bytes()?;
            return Ok(ConstVal::Int {
                val: v as i128,
                ty: self.size_t_ty(),
                enumeration: None,
            });
        }
        if self.lex.tk == Token::Generic {
            // C11 6.5.1.1: a generic selection is a constant expression
            // when its selected association is one. Select, then fold the
            // winning expression as a constant.
            let after = self.generic_select_to_winner()?;
            let v = self.parse_const_expr_cond_val()?;
            self.resume_after_generic(after)?;
            return Ok(v);
        }
        if self.lex.tk == Token::BuiltinTypesCompatible {
            // `__builtin_types_compatible_p(T1, T2)` is an integer
            // constant expression (0 or 1).
            self.next()?;
            let v = self.parse_types_compatible_p()?;
            return Ok(ConstVal::int(v));
        }
        if self.lex.tk == Token::Id
            && self.symbols[self.lex.curr_id_idx].name == "__builtin_choose_expr"
        {
            // `__builtin_choose_expr(const, e1, e2)`: a constant
            // expression when the chosen operand is one; the unchosen
            // operand is skipped and need not be constant.
            self.next()?;
            if self.lex.tk != '(' {
                return Err(
                    self.compile_err(Code::SYNTAX, "`(` expected after `__builtin_choose_expr`")
                );
            }
            self.next()?;
            let c = self.parse_const_expr_cond_val()?.as_i128();
            if self.lex.tk != ',' {
                return Err(
                    self.compile_err(Code::SYNTAX, "`,` expected in `__builtin_choose_expr`")
                );
            }
            self.next()?;
            let v;
            if c != 0 {
                v = self.parse_const_expr_cond_val()?;
                if self.lex.tk != ',' {
                    return Err(
                        self.compile_err(Code::SYNTAX, "`,` expected in `__builtin_choose_expr`")
                    );
                }
                self.next()?;
                self.skip_balanced_to_close_paren()?;
            } else {
                self.skip_balanced_to_comma()?;
                self.next()?; // `,`
                v = self.parse_const_expr_cond_val()?;
                if self.lex.tk != ')' {
                    return Err(self.compile_err(
                        Code::SYNTAX,
                        "`)` expected to close `__builtin_choose_expr`",
                    ));
                }
                self.next()?;
            }
            return Ok(v);
        }
        if self.lex.tk == Token::Id
            && self.symbols[self.lex.curr_id_idx].name == "__builtin_constant_p"
        {
            // `__builtin_constant_p(x)` is an integer constant
            // expression (0 or 1): 1 when the unevaluated operand folds
            // to a constant. Usable here so a compile-time min/max idiom
            // -- `__builtin_choose_expr(__builtin_constant_p(a) &&
            // __builtin_constant_p(b), ...)` -- selects its constant arm.
            self.next()?;
            if self.lex.tk != '(' {
                return Err(
                    self.compile_err(Code::SYNTAX, "`(` expected after `__builtin_constant_p`")
                );
            }
            let v = self.eval_constant_p_parenthesized()?;
            return Ok(ConstVal::int(v));
        }
        if self.lex.tk == Token::Id
            && self.symbols[self.lex.curr_id_idx].name == "__builtin_has_attribute"
        {
            // `__builtin_has_attribute(operand, attribute)` is an
            // integer constant expression. badc does not model the queried
            // attributes on objects or types, so under its own semantics no
            // operand carries one -- the answer is 0. Both operands are
            // consumed unevaluated.
            self.next()?;
            if self.lex.tk != '(' {
                return Err(
                    self.compile_err(Code::SYNTAX, "`(` expected after `__builtin_has_attribute`")
                );
            }
            self.next()?;
            self.skip_balanced_to_comma()?;
            if self.lex.tk != ',' {
                return Err(
                    self.compile_err(Code::SYNTAX, "`,` expected in `__builtin_has_attribute`")
                );
            }
            self.next()?;
            self.skip_balanced_to_close_paren()?;
            return Ok(ConstVal::int(0));
        }
        if self.lex.tk == Token::Id
            && self.symbols[self.lex.curr_id_idx].name == "__builtin_os_log_format_buffer_size"
        {
            self.next()?;
            self.consume(
                b'(',
                "`(` expected after `__builtin_os_log_format_buffer_size`",
            )?;
            let size = self.os_log_buffer_size("__builtin_os_log_format_buffer_size")?;
            return Ok(ConstVal::Int {
                val: i128::from(size),
                ty: self.size_t_ty(),
                enumeration: None,
            });
        }
        if let Some(v) = self.try_fold_value_builtin()? {
            return Ok(v);
        }
        // The bit / byte builtins (`__builtin_clz` / `ctz` / `popcount` /
        // `clrsb` / `parity` / `ffs` and their `l` / `ll` forms, plus
        // `bswap16` / `bswap32` / `bswap64`) fold when the argument is a
        // constant expression, so an `ilog2`-style array bound, a
        // `_Static_assert`, or a `case htons(...)` label resolves at parse
        // time instead of being taken for a VLA or rejected.
        if let Some(v) = self.try_fold_bit_builtin()? {
            return Ok(v);
        }
        if let Some(v) = self.try_fold_strlen_builtin()? {
            return Ok(v);
        }
        if let Some(v) = self.try_fold_string_compare_builtin()? {
            return Ok(ConstVal::Int {
                val: v as i128,
                ty: Ty::Int as i64,
                enumeration: None,
            });
        }
        if self.lex.tk == Token::BuiltinOffsetof {
            // `__builtin_offsetof(T, member)` is an integer constant
            // expression (the member's byte offset).
            self.next()?;
            // A constant context: a runtime array subscript is rejected
            // (allow_runtime = false), so the result is always `Some`.
            let v = self
                .parse_builtin_offsetof(false)?
                .expect("offsetof without a runtime subscript folds to a constant");
            return Ok(ConstVal::Int {
                val: v as i128,
                ty: self.size_t_ty(),
                enumeration: None,
            });
        }
        let mut v = self.parse_const_expr_primary_val()?;
        while self.lex.tk == Token::Brak {
            if v.addr().is_some() {
                v = self.parse_const_subscript(v)?;
                continue;
            }
            // An integer base is `n[p]` only where the read through `p`
            // folds; otherwise the `[` is left to the enclosing grammar, as
            // in the designation `&0[m]`.
            let (cp, nonconst) = (self.mark_parse(), self.pending.const_expr_nonconst);
            match self.parse_const_subscript(v) {
                Ok(r) => v = r,
                Err(_) => {
                    self.rewind_parse(cp);
                    self.pending.const_expr_nonconst = nonconst;
                    break;
                }
            }
        }
        // A member reached through an address, `(&s)->m`, is read from
        // storage. After any other value the token is the caller's.
        if v.addr().is_some() && (self.lex.tk == Token::Arrow || self.lex.tk == Token::Dot) {
            self.pending.const_expr_nonconst = true;
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "a member read through an address is not a constant expression",
            ));
        }
        Ok(v)
    }

    /// Parse `[n]` after `base` and fold the element read.
    fn parse_const_subscript(&mut self, base: ConstVal) -> Result<ConstVal, C5Error> {
        self.next()?;
        let n = self.parse_const_expr_cond_val()?;
        if self.lex.tk != ']' {
            return Err(
                self.compile_err(Code::SYNTAX, "close bracket expected in constant subscript")
            );
        }
        self.next()?;
        self.read_const_pointee(base, n)
    }

    /// Fold `*(p + n)`, the value of `p[n]` or `n[p]` (C99 6.5.2.1p2): a
    /// constant where `p` points into a string literal or into an array
    /// compound literal, and the read has the literal's element type. Any
    /// other read is not a constant.
    fn read_const_pointee(&mut self, p: ConstVal, n: ConstVal) -> Result<ConstVal, C5Error> {
        let (a, n) = match (p, n) {
            (ConstVal::Addr(a), n) | (n, ConstVal::Addr(a)) if n.addr().is_none() => {
                (a, n.as_int())
            }
            _ => return Err(self.nonconst_read()),
        };
        let lit = a
            .root
            .sym()
            .filter(|&s| self.symbols[s].is_compound_literal);
        let (Some(sym), Some(ty)) = (lit, a.pointee) else {
            return Err(self.nonconst_read());
        };
        let ty = unqualified_version_ty(ty);
        let size = (self.size_of_type(ty) as i64).max(1);
        let at = a.value.wrapping_add(n.wrapping_mul(size));
        let s = &self.symbols[sym];
        if ty != unqualified_version_ty(s.type_)
            || at < s.val
            || at + size > s.val + s.data_byte_size
        {
            return Err(self.nonconst_read());
        }
        self.read_staged_const_element(ty, at, 0)
    }

    fn nonconst_read(&mut self) -> C5Error {
        self.pending.const_expr_nonconst = true;
        self.compile_err(
            Code::CONSTANT_EXPRESSION,
            "a read through this pointer is not a constant expression",
        )
    }

    /// Whether `-fno-builtin` / `-ffreestanding` / `-fno-builtin-<name>`
    /// bars this spelling from folding. The flags apply to the library
    /// name only; the `__builtin_` prefixed form keeps folding under
    /// them.
    pub(super) fn library_name_is_opaque(&self, name: &str) -> bool {
        !name.starts_with("__builtin_")
            && (self.no_builtin || self.no_builtin_fns.iter().any(|n| n == name))
    }

    /// Fold `strlen` / `__builtin_strlen` of a string literal, admitted
    /// in an integer constant expression (6.6p10). The count stops
    /// at the first NUL, as the library function does, so a literal with an
    /// embedded NUL is distinguishable from `sizeof` minus one -- which is
    /// what the construct is normally used to assert.
    ///
    /// Only that exact shape folds. Any other argument leaves the token
    /// stream untouched and declines, so a call on a runtime string stays
    /// whatever it already was in this context -- a VLA bound, or the
    /// error the context raises for a non-constant operand.
    pub(super) fn try_fold_strlen_builtin(&mut self) -> Result<Option<ConstVal>, C5Error> {
        if self.lex.tk != Token::Id {
            return Ok(None);
        }
        let name = self.symbols[self.lex.curr_id_idx].name.as_str();
        if !matches!(name, "strlen" | "__builtin_strlen") || self.library_name_is_opaque(name) {
            return Ok(None);
        }
        // A local, a global object, or an enum constant of this name is
        // not the library function.
        let class = self.symbols[self.lex.curr_id_idx].class;
        if class != 0 && class != Token::Fun as i64 && class != Token::Sys as i64 {
            return Ok(None);
        }
        let snap = self.mark_parse();
        self.next()?;
        if self.lex.tk != '(' {
            self.rewind_parse(snap.clone());
            return Ok(None);
        }
        self.next()?;
        if self.lex.tk != '"' {
            self.rewind_parse(snap.clone());
            return Ok(None);
        }
        // The lexer stages the literal (adjacent ones already glued) into
        // the data segment and leaves its offset in `lex.ival`. It was
        // staged only to be counted here, so the storage is reclaimed.
        let addr = self.take_concat_string_literal()?;
        if self.lex.tk != ')' {
            self.rewind_parse(snap.clone());
            return Ok(None);
        }
        self.next()?;
        let mut n = 0i128;
        let mut p = addr;
        while p < self.data.len() && self.data[p] != 0 {
            n += 1;
            p += 1;
        }
        self.truncate_data(snap.data);
        Ok(Some(ConstVal::Int {
            val: n,
            ty: self.size_t_ty(),
            enumeration: None,
        }))
    }

    /// Fold `strcmp` / `strncmp` / `memcmp` of two string literals, at
    /// every optimization level and in an integer constant expression
    /// (6.6p10). Any other argument shape, a wide literal, or a
    /// name bound to something other than a function declines with the
    /// token stream untouched.
    pub(super) fn try_fold_string_compare_builtin(&mut self) -> Result<Option<i64>, C5Error> {
        if self.lex.tk != Token::Id {
            return Ok(None);
        }
        let name = self.symbols[self.lex.curr_id_idx].name.as_str();
        let counted = match name {
            "strcmp" | "__builtin_strcmp" => false,
            "strncmp" | "memcmp" | "__builtin_strncmp" | "__builtin_memcmp" => true,
            _ => return Ok(None),
        };
        if self.library_name_is_opaque(name) {
            return Ok(None);
        }
        let stop_at_nul = !name.ends_with("memcmp");
        // A local, a global object, or an enum constant of this name is
        // not the library function.
        let class = self.symbols[self.lex.curr_id_idx].class;
        if class != 0 && class != Token::Fun as i64 && class != Token::Sys as i64 {
            return Ok(None);
        }
        let snap = self.mark_parse();
        let nonconst = self.pending.const_expr_nonconst;
        match self.try_take_string_compare_args(counted)? {
            Some((a, alen, b, blen, n)) => {
                let r = compare_literal_bytes(&self.data, (a, alen), (b, blen), n, stop_at_nul);
                // The literals were staged only to be read here.
                self.truncate_data(snap.data);
                if r.is_none() {
                    self.pending.const_expr_nonconst = nonconst;
                    self.rewind_parse(snap.clone());
                }
                Ok(r)
            }
            None => {
                self.pending.const_expr_nonconst = nonconst;
                self.rewind_parse(snap.clone());
                Ok(None)
            }
        }
    }

    /// Consume `("literal", "literal"[, count])`, returning each literal's
    /// data offset and byte length (the trailing NUL is not staged) plus
    /// the count. `None` leaves the lexer at the mismatch for the caller
    /// to restore.
    #[allow(clippy::type_complexity)]
    fn try_take_string_compare_args(
        &mut self,
        counted: bool,
    ) -> Result<Option<(usize, usize, usize, usize, Option<usize>)>, C5Error> {
        self.next()?;
        if self.lex.tk != '(' {
            return Ok(None);
        }
        self.next()?;
        let Some((a, alen)) = self.try_take_narrow_string_literal()? else {
            return Ok(None);
        };
        if self.lex.tk != ',' {
            return Ok(None);
        }
        self.next()?;
        let Some((b, blen)) = self.try_take_narrow_string_literal()? else {
            return Ok(None);
        };
        let mut n = None;
        if counted {
            if self.lex.tk != ',' {
                return Ok(None);
            }
            self.next()?;
            // A non-constant count is not an error here, just a call
            // that does not fold; the caller re-parses it as one.
            let count = match self.parse_const_expr_cond_val() {
                Ok(ConstVal::Int { val, .. }) if val >= 0 => val as usize,
                _ => return Ok(None),
            };
            n = Some(count);
        }
        if self.lex.tk != ')' {
            return Ok(None);
        }
        self.next()?;
        Ok(Some((a, alen, b, blen, n)))
    }

    /// Stage a narrow string literal (adjacent parts already glued) and
    /// return its data offset and byte length. A wide literal declines:
    /// its elements are not bytes.
    pub(super) fn try_take_narrow_string_literal(
        &mut self,
    ) -> Result<Option<(usize, usize)>, C5Error> {
        if self.lex.tk != '"' || self.lex.str_is_wide {
            return Ok(None);
        }
        let start = self.take_concat_string_literal()?;
        Ok(Some((start, self.data.len() - start)))
    }

    /// The `size_t` type tag of the target.
    pub(super) fn size_t_ty(&self) -> i64 {
        crate::badc_codegen::types::size_t_ty(self.target)
    }

    /// The `ptrdiff_t` type tag: the signed type of `size_t`'s width.
    pub(super) fn ptrdiff_t_ty(&self) -> i64 {
        signed_ty(self.size_t_ty())
    }

    /// Evaluate the operand of a unary `&` in a constant expression to the
    /// byte address of the designated object (C99 6.6p9). The operand is a
    /// constant lvalue: a pointer value such as `(T*)0` dereferenced by a
    /// chain of `->`/`.`/`[]` designators, at any level of parenthesization.
    /// No expression shape is special-cased -- `((T*)0)->m`, `(((T*)0)->m)`,
    /// nested `.field` chains, and `((char*)0)[N]` all fold through the same
    /// recursive designation grammar.
    /// Fold the operand of a leading `&` (current token) to a constant
    /// address. The result carries the symbol to relocate against, if the
    /// designation is rooted at a named object; `sym == None` is the pure
    /// integer offsetof form. Parentheses and casts around the operand are
    /// transparent because the designation grammar recurses through them, so
    /// `&foo`, `&(foo)`, and `&((T*)0)->m` all fold here.
    pub(super) fn parse_const_address_of(&mut self) -> Result<ConstAddr, C5Error> {
        let line = self.lex.line;
        self.next()?; // consume `&`
        let d = self.parse_const_designation()?;
        if !d.is_lvalue {
            return Err(self.compile_err_at(
                Code::CONSTANT_EXPRESSION,
                line,
                "`&` in a constant expression requires an object designator \
                 such as `((T*)0)->field`",
            ));
        }
        self.reject_automatic_compound_literal_root(d.root)?;
        // GNU C: arithmetic on a pointer to a function counts bytes.
        let elem_size = if d.function {
            1
        } else {
            (self.size_of_type(d.ty) as i64).max(1)
        };
        Ok(ConstAddr {
            value: d.value,
            root: d.root,
            elem_size,
            pointee: (!d.function).then_some(d.ty),
            ty: self.ptr_level(d.ty),
            function: d.function,
        })
    }

    /// Parse and fold a constant designation (see [`ConstDesig`]). Every
    /// parenthesis and designator recursion passes through here, so this
    /// bounds the cascade the way the value grammar is bounded.
    fn parse_const_designation(&mut self) -> Result<ConstDesig, C5Error> {
        self.with_nesting("expression", |c| c.parse_const_designation_inner())
    }

    fn parse_const_designation_inner(&mut self) -> Result<ConstDesig, C5Error> {
        let line = self.lex.line;
        let mut d = self.parse_const_designation_primary()?;
        // Postfix designator chain. Each folds a constant offset onto the
        // running address: `->` dereferences a pointer, `.` selects a
        // sub-member, `[]` indexes a pointer or array element.
        loop {
            if self.lex.tk == Token::Arrow {
                self.next()?;
                if d.is_lvalue {
                    return Err(self.compile_err_at(
                        Code::CONSTANT_EXPRESSION,
                        line,
                        "`->` in a constant expression requires a pointer value",
                    ));
                }
                let struct_ty = pointee_ty(d.ty);
                let (off, fty) = self.const_struct_field(struct_ty, line)?;
                d = ConstDesig {
                    value: d.value + off,
                    ty: fty,
                    is_lvalue: true,
                    root: d.root,
                    function: false,
                };
            } else if self.lex.tk == Token::Dot {
                self.next()?;
                if !d.is_lvalue {
                    return Err(self.compile_err_at(
                        Code::CONSTANT_EXPRESSION,
                        line,
                        "`.` in a constant expression requires an object of struct type",
                    ));
                }
                let (off, fty) = self.const_struct_field(d.ty, line)?;
                d = ConstDesig {
                    value: d.value + off,
                    ty: fty,
                    is_lvalue: true,
                    root: d.root,
                    function: false,
                };
            } else if self.lex.tk == Token::Brak {
                self.next()?;
                // C99 6.5.2.1p1: an integer first operand indexes the
                // designation in the brackets, as in `&0[arr]`.
                let n = if !d.is_lvalue && d.root == ConstRoot::None && !is_pointer_ty(d.ty) {
                    let at = "array subscript";
                    self.require_category(d.ty, Category::Integer, Code::INVALID_OPERANDS, at)?;
                    let n = d.value;
                    d = self.parse_const_designation()?;
                    n
                } else {
                    self.parse_const_expr_cond_val()?.as_int()
                };
                if self.lex.tk != ']' {
                    return Err(self.compile_err_at(
                        Code::SYNTAX,
                        line,
                        "close bracket expected in constant subscript",
                    ));
                }
                self.next()?;
                if d.is_lvalue {
                    // Array element `a[N]` at `&a + N*sizeof(elem)`. A field's
                    // `ty` is its element type, so scale by that; an
                    // array-aggregate tag peels one dimension per subscript.
                    let (next_ty, stride) = self.const_subscript_step(d.ty);
                    d = ConstDesig {
                        value: d.value + n * stride,
                        ty: next_ty,
                        is_lvalue: true,
                        root: d.root,
                        function: false,
                    };
                } else {
                    // Pointer index `p[N]` == `*(p+N)`: an lvalue at
                    // `p + N*sizeof(pointee)`.
                    let pointee = pointee_ty(d.ty);
                    d = ConstDesig {
                        value: d.value + n * self.size_of_type(pointee) as i64,
                        ty: pointee,
                        is_lvalue: true,
                        root: d.root,
                        function: false,
                    };
                }
            } else {
                break;
            }
        }
        Ok(d)
    }

    /// C99 6.5.2.5p5: a compound literal written inside a function body has
    /// automatic storage duration, so its address is not an address constant
    /// (6.6p9) and cannot initialize an object of static storage duration
    /// (6.7.8p4). One at file scope has static storage duration and stands,
    /// as does one initializing an automatic object, whose initializer need
    /// not be constant. Reading a staged element back is a value, not an
    /// address, and does not reach here.
    pub(super) fn reject_automatic_compound_literal(&self, sym: usize) -> Result<(), C5Error> {
        if self.static_duration_init > 0
            && self.in_function_body()
            && self.symbols[sym].is_compound_literal
            && !self.symbols[sym].is_string_literal
        {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "address of a compound literal with automatic storage duration \
                 is not a constant expression",
            ));
        }
        Ok(())
    }

    /// The designation type of an object of element type `elem`: the
    /// array-aggregate tag of its dimensions (`dims` for more than one,
    /// else `count` elements) when it is an array, so `&` of it spans the
    /// whole array and a subscript peels a dimension; `elem` otherwise.
    fn array_desig_ty(&mut self, elem: i64, dims: &[i64], count: i64) -> i64 {
        if dims.len() >= 2 {
            self.array_agg_type(elem, dims)
        } else if count > 0 {
            self.array_agg_type(elem, &[count])
        } else {
            elem
        }
    }

    /// Whether a designation type is an array-aggregate tag.
    fn is_array_desig(&self, ty: i64) -> bool {
        is_struct_ty(ty) && struct_ptr_depth(ty) == 0 && {
            let id = struct_id_of(ty);
            id < self.structs.len() && self.structs[id].is_array
        }
    }

    /// One subscript applied to a designated object: an array-aggregate
    /// tag peels a dimension -- the designated object becomes the row of
    /// the remaining ones (or the element) and the stride is its size.
    /// Any other type designates by element convention and strides by
    /// itself.
    fn const_subscript_step(&mut self, ty: i64) -> (i64, i64) {
        if is_struct_ty(ty) && struct_ptr_depth(ty) == 0 {
            let id = struct_id_of(ty);
            if id < self.structs.len() && self.structs[id].is_array {
                let f = &self.structs[id].fields[0];
                let (elem, fdims) = (f.ty, f.array_dims.clone());
                let next = if fdims.len() >= 2 {
                    self.array_agg_type(elem, &fdims[1..])
                } else {
                    elem
                };
                return (next, (self.size_of_type(next) as i64).max(1));
            }
        }
        (ty, (self.size_of_type(ty) as i64).max(1))
    }

    /// The address of the row at `level` of array literal `sym` at `base`.
    pub(super) fn literal_row_addr(
        &mut self,
        sym: usize,
        base: i64,
        elem_ty: i64,
        dims: &[i64],
        level: usize,
    ) -> ConstVal {
        let elem_size = (self.size_of_type(elem_ty) as i64).max(1);
        let span: i64 = dims[level + 1..].iter().product::<i64>().max(1);
        let innermost = level + 1 == dims.len();
        let row = if innermost {
            elem_ty
        } else {
            self.array_agg_type(elem_ty, &dims[level + 1..])
        };
        ConstVal::Addr(ConstAddr {
            value: base,
            root: ConstRoot::Data(sym),
            elem_size: span * elem_size,
            pointee: innermost.then_some(elem_ty),
            ty: self.ptr_level(row),
            function: false,
        })
    }

    fn reject_automatic_compound_literal_root(&self, root: ConstRoot) -> Result<(), C5Error> {
        match root {
            ConstRoot::Data(sym) => self.reject_automatic_compound_literal(sym),
            _ => Ok(()),
        }
    }

    /// Parse the type name of a cast or compound literal, entered on its
    /// first token. The enclosing declaration's type carriers are
    /// detached for the duration: the name's qualifiers and typedef
    /// dimensions describe it alone, not the declarator being
    /// initialized.
    pub(super) fn parse_const_type_name(&mut self) -> Result<ConstTypeName, C5Error> {
        let outer = self.pending.take_decl_type_carriers();
        let outer_conv = core::mem::take(&mut self.pending.attrs.call_conv);
        let mut r = self.parse_const_type_name_inner();
        let conv = core::mem::replace(&mut self.pending.attrs.call_conv, outer_conv);
        self.pending.restore_decl_type_carriers(outer);
        if let Ok(ConstTypeName {
            fn_ty: Some((f, _)),
            ..
        }) = &mut r
            && let Some(conv) = self.add_conv(f.named_conv(), conv)?
        {
            (f.conv, f.conv_named) = (conv, true);
        }
        r
    }

    fn parse_const_type_name_inner(&mut self) -> Result<ConstTypeName, C5Error> {
        let ty = self.parse_type_name_base()?;
        let base_fn = self.carriers_fn_type();
        self.note_cast_type_name(ty);
        // Consumed as a type name, not bound through a declarator.
        self.pending.bare_function_type_declarator = false;
        let base_is_const = self.pending.base_is_const;
        // C99 6.7.7p3: a pointer to an array typedef points to the array.
        let (ty, folded) = if self.lex.tk == Token::MulOp {
            let dims = self.take_typedef_literal_dims(0);
            let folded = dims.len() as i64;
            let ty = if dims.is_empty() {
                ty
            } else {
                self.array_agg_type(ty, &dims)
            };
            (ty, folded)
        } else {
            (ty, 0)
        };
        let ptr = self.consume_abstract_pointer(ty)?;
        let ptr_levels = ptr.levels;
        // The first `*` on a function-type typedef forms the pointer to the
        // function, as in a declarator.
        let base_is_fn = core::mem::take(&mut self.pending.base_is_function_type);
        let absorbed = base_is_fn && ptr_levels > 0;
        let ty = if absorbed {
            crate::badc_codegen::types::absorb_function_level(
                ptr.ty,
                crate::badc_codegen::types::ptr_depth_of(ty),
            )
        } else {
            ptr.ty
        };
        let fn_ty = base_fn.map(|(f, d)| (f, d + folded + ptr_levels - i64::from(absorbed)));
        // A `const` after the outermost `*` qualifies the object itself.
        let outer_const = ptr.outer_const;
        while self.lex.tk == Token::TypeQual {
            self.next()?;
        }
        let dims = self.take_typedef_literal_dims(ptr_levels);
        let is_function = base_is_fn && !absorbed;
        if self.lex.tk == '(' {
            return self.derive_const_declarator(ty, dims, (fn_ty, is_function));
        }
        Ok(ConstTypeName {
            ty,
            dims,
            object_is_const: outer_const
                || (base_is_const && ptr_levels == 0)
                || crate::badc_codegen::types::is_const_object_ty(ty),
            fn_ty,
            is_function,
        })
    }

    /// On the `)` closing an array type name: whether a `{` follows (a
    /// compound literal, not a cast); the lexer does not move.
    pub(super) fn at_array_type_literal(&mut self, name: &ConstTypeName) -> Result<bool, C5Error> {
        if name.dims.is_empty() || self.lex.tk != ')' {
            return Ok(false);
        }
        let snap = self.mark_parse();
        self.next()?;
        let hit = self.lex.tk == '{';
        self.rewind_parse(snap.clone());
        Ok(hit)
    }

    fn parse_const_designation_primary(&mut self) -> Result<ConstDesig, C5Error> {
        let line = self.lex.line;
        if self.lex.tk == Token::AndOp {
            // `&lvalue` -- a pointer rvalue whose value is the lvalue address.
            self.next()?;
            let inner = self.parse_const_designation()?;
            if !inner.is_lvalue {
                return Err(self.compile_err_at(
                    Code::CONSTANT_EXPRESSION,
                    line,
                    "`&` requires an lvalue in a constant expression",
                ));
            }
            self.reject_automatic_compound_literal_root(inner.root)?;
            return Ok(ConstDesig {
                value: inner.value,
                ty: self.ptr_level(inner.ty),
                is_lvalue: false,
                root: inner.root,
                function: inner.function,
            });
        }
        if self.lex.tk == Token::MulOp {
            // `*p` -- dereference a constant pointer value to the lvalue at
            // the pointer's address, so `&*p` folds back to `p`
            // (C99 6.5.3.2p3). The operand is a pointer value, matching the
            // `->` requirement below.
            self.next()?;
            let inner = self.parse_const_designation()?;
            // `*` on a function designator designates it again (6.3.2.1p4).
            if inner.is_lvalue && inner.function {
                return Ok(inner);
            }
            // An array operand decays to its first element (6.3.2.1p3).
            if inner.is_lvalue && self.is_array_desig(inner.ty) {
                let (ty, _) = self.const_subscript_step(inner.ty);
                return Ok(ConstDesig { ty, ..inner });
            }
            if inner.is_lvalue {
                return Err(self.compile_err_at(
                    Code::CONSTANT_EXPRESSION,
                    line,
                    "`*` in a constant expression requires a pointer value",
                ));
            }
            return Ok(ConstDesig {
                value: inner.value,
                ty: pointee_ty(inner.ty),
                is_lvalue: true,
                root: inner.root,
                function: inner.function,
            });
        }
        if self.lex.tk == '(' {
            self.next()?;
            if self.lex_is_type_start() {
                // Cast `(T ...*) operand` -- a (usually pointer) rvalue.
                let name = self.parse_const_type_name()?;
                let ty = name.ty;
                // C99 6.5.2.5 array-typed compound literal `(T[]){ ... }`: an
                // anonymous static array. Its name decays to the address of
                // the first element, so the object is an lvalue that a
                // following `[i].member` chain designates -- typed by the
                // element for one dimension, by the array-aggregate tag for
                // more so each subscript strides by its row.
                if self.lex.tk == Token::Brak || self.at_array_type_literal(&name)? {
                    let elem = (ty, name.fn_ty.clone());
                    let (off, sym, dims) =
                        self.emit_array_compound_literal_body(elem, &name.dims)?;
                    self.symbols[sym].storage_is_const = name.object_is_const;
                    let count = dims.first().copied().unwrap_or(0);
                    let desig_ty = self.array_desig_ty(ty, &dims, count);
                    return Ok(ConstDesig {
                        value: off,
                        ty: desig_ty,
                        is_lvalue: true,
                        root: ConstRoot::Data(sym),
                        function: false,
                    });
                }
                if self.lex.tk != ')' {
                    return Err(self.compile_err_at(
                        Code::SYNTAX,
                        line,
                        "close paren expected after cast type in constant expression",
                    ));
                }
                self.reject_cast_type(!name.dims.is_empty(), name.is_function)?;
                self.next()?;
                // C99 6.5.2.5 compound literal `(T){ ... }`: an anonymous
                // static object, an lvalue whose address is the constant. A
                // struct fills through the aggregate collector, a scalar
                // through the static-initializer path. A non-brace operand
                // is an ordinary cast.
                if self.lex.tk == '{' {
                    let (off, sym) = if is_struct_value_ty(ty) {
                        self.emit_compound_literal_body(ty)?
                    } else {
                        self.emit_scalar_compound_literal_body(ty)?
                    };
                    self.symbols[sym].storage_is_const = name.object_is_const;
                    return Ok(ConstDesig {
                        value: off,
                        ty,
                        is_lvalue: true,
                        root: ConstRoot::Data(sym),
                        function: false,
                    });
                }
                // The cast retypes the operand; an address keeps its
                // relocation.
                let operand = self.parse_const_expr_unary_val()?;
                return Ok(ConstDesig {
                    value: operand.as_int(),
                    ty,
                    is_lvalue: false,
                    root: operand.addr().map_or(ConstRoot::None, |a| a.root),
                    function: name.points_to_function(),
                });
            }
            // Parenthesized designation: parentheses are transparent. An
            // operand that is no designation, such as pointer arithmetic,
            // folds as a value: the pointer it yields designates.
            let cp = self.mark_parse();
            if let Ok(inner) = self.parse_const_designation()
                && self.lex.tk == ')'
            {
                self.next()?;
                return Ok(inner);
            }
            self.rewind_parse(cp);
            let v = self.parse_const_expr_comma_val()?;
            if self.lex.tk != ')' {
                return Err(self.compile_err_at(
                    Code::SYNTAX,
                    line,
                    "close paren expected in constant expression",
                ));
            }
            self.next()?;
            return match v {
                ConstVal::Addr(a) => match a.pointee {
                    Some(p) => Ok(ConstDesig {
                        value: a.value,
                        ty: self.ptr_level(p),
                        is_lvalue: false,
                        root: a.root,
                        function: false,
                    }),
                    None if a.function => Ok(ConstDesig {
                        value: a.value,
                        ty: a.ty,
                        is_lvalue: false,
                        root: a.root,
                        function: true,
                    }),
                    None => Err(self.compile_err_at(
                        Code::CONSTANT_EXPRESSION,
                        line,
                        "the parenthesized address has no pointed-to type to designate",
                    )),
                },
                v => Ok(ConstDesig {
                    value: v.as_int(),
                    ty: v.int_ty(),
                    is_lvalue: false,
                    root: ConstRoot::None,
                    function: false,
                }),
            };
        }
        // `__func__` is an array lvalue of static storage duration too.
        if self.is_func_name_ident() {
            let (off, sym, bytes) = self.intern_func_name_object();
            self.next()?;
            let elem_ty = crate::badc_codegen::types::pointee_ty(self.func_name_ptr_ty());
            return Ok(ConstDesig {
                value: off,
                ty: self.array_desig_ty(elem_ty, &[], bytes),
                is_lvalue: true,
                root: ConstRoot::Data(sym),
                function: false,
            });
        }
        // A string literal is an unnamed array lvalue of static storage
        // duration, so `&"..."` and `"..."[i]` are address constants.
        if self.lex.tk == '"' {
            let (off, elem_ty, bytes) = self.stage_const_string()?;
            let a = self.const_string_addr(off, elem_ty, bytes);
            let count = bytes / a.elem_size;
            return Ok(ConstDesig {
                value: off,
                ty: self.array_desig_ty(elem_ty, &[], count),
                is_lvalue: true,
                root: a.root,
                function: false,
            });
        }
        // A named object -- a global, a function, or a libc-bound stub -- is an
        // lvalue whose address is a relocation against that symbol, not an
        // integer (C99 6.3.2.1p4: a function designator decays to its address).
        // Record the symbol; `value` seeds the displacement and any following
        // `.field`/`[N]` designators fold onto it.
        if self.lex.tk == Token::Id {
            let mut idx = self.lex.curr_id_idx;
            let class = self.symbols[idx].class;
            if class == Token::Glo as i64
                || class == Token::Fun as i64
                || class == Token::Sys as i64
            {
                let is_code = class != Token::Glo as i64;
                let s = &self.symbols[idx];
                let (elem, dims, count) = (s.type_, s.array_dims.clone(), s.array_size);
                let ty = if is_code {
                    elem
                } else {
                    self.array_desig_ty(elem, &dims, count)
                };
                // A libc-bound name has no code address of its own; its
                // relocation target is the synthesized trampoline.
                if class == Token::Sys as i64 {
                    idx = self.ensure_sys_trampoline_sym(idx);
                }
                let value = self.symbols[idx].val;
                self.symbols[idx].binding.was_referenced = true;
                self.next()?;
                return Ok(ConstDesig {
                    value,
                    ty,
                    is_lvalue: true,
                    root: ConstRoot::code_or_data(idx, is_code),
                    function: is_code,
                });
            }
        }
        // Any other primary is a plain constant value -- the integer such as
        // the `0` in `(T*)0` -- an rvalue that is neither pointer nor lvalue.
        // A literal is taken alone, so the chain above takes a following
        // subscript as the `n[a]` designation.
        let v = if self.lex.tk == Token::Num {
            let (v, ty) = (self.lex.ival, self.num_token_type(self.lex.ival));
            self.next()?;
            self.const_int_of(v as i128, ty)
        } else {
            self.parse_const_expr_unary_val()?
        };
        Ok(ConstDesig {
            value: v.as_int(),
            ty: v.int_ty(),
            is_lvalue: false,
            root: ConstRoot::None,
            function: false,
        })
    }

    /// Read one staged element of an array compound literal back as a
    /// constant. Rejects an element whose bytes carry a relocation (its
    /// value is an address known only at link time).
    fn read_staged_const_element(
        &mut self,
        elem_ty: i64,
        off: i64,
        index: i64,
    ) -> Result<ConstVal, C5Error> {
        let size = self.size_of_type(elem_ty);
        let at = off + index * size as i64;
        if at < 0 || at as usize + size > self.data.len() {
            return Err(self.compile_err(
                Code::INVALID_INITIALIZER,
                "compound-literal subscript out of range",
            ));
        }
        if self.data_range_relocated(at as usize, size) {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                "relocated compound-literal element is not an integer constant expression",
            ));
        }
        Ok(self.const_int_of(self.read_data_int(at as usize, size, elem_ty), elem_ty))
    }

    /// Whether a relocation patches any byte of `data[at..at + size]`: its
    /// value is then an address known only at link time.
    fn data_range_relocated(&self, at: usize, size: usize) -> bool {
        let pw = self.target.ptr_width_bytes() as u64;
        let hit = |o: u64| o < (at + size) as u64 && o + pw > at as u64;
        self.data_relocs.iter().any(|r| hit(r.data_offset))
            || self.code_relocs.iter().any(|r| hit(r.data_offset))
            || self.extern_data_relocs.iter().any(|r| hit(r.data_offset))
            || self.pending_label_relocs.iter().any(|r| hit(r.data_offset))
    }

    /// Stage the string literal at the cursor as the unnamed static array it
    /// designates (C99 6.4.5p5), its parts joined (6.4.5p4) and terminated,
    /// and return its data offset, element type and size in bytes. The
    /// element type follows the encoding prefix, plain `char` without one.
    pub(super) fn stage_const_string(&mut self) -> Result<(i64, i64, i64), C5Error> {
        let off = self.lex.ival;
        let wide = self.lex.str_is_wide;
        let elem_ty = self.string_literal_elem_ty();
        self.next()?;
        while self.lex.tk == '"' {
            self.next()?;
        }
        // The lexer terminates a wide literal and leaves a narrow one open.
        if !wide {
            self.push_literal_nul();
        }
        Ok((off, elem_ty, self.data.len() as i64 - off))
    }

    /// The address of a staged string literal: a relocation against a
    /// synthetic symbol over its bytes, striding by one element.
    fn const_string_addr(&mut self, off: i64, elem_ty: i64, bytes: i64) -> ConstAddr {
        let sym = self.intern_compound_literal_symbol(off, elem_ty, bytes);
        self.symbols[sym].is_string_literal = true;
        ConstAddr {
            value: off,
            root: ConstRoot::Data(sym),
            elem_size: (self.size_of_type(elem_ty) as i64).max(1),
            pointee: Some(elem_ty),
            ty: self.ptr_level(elem_ty),
            function: false,
        }
    }

    /// The little-endian integer of type `ty` stored at `data[at..at + size]`:
    /// sign-extended from `size` bytes when `ty` is signed, zero-extended
    /// when it is unsigned.
    fn read_data_int(&self, at: usize, size: usize, ty: i64) -> i128 {
        read_image_int(&self.data, at, size, ty)
    }

    /// The static-storage image an object's offset indexes: the thread-local
    /// template for a `_Thread_local` object, `.data` otherwise.
    fn object_image(&self, thread_local: bool) -> &[u8] {
        if thread_local {
            &self.tls_data
        } else {
            &self.data
        }
    }

    /// Whether a relocation patches any byte of the thread-local template's
    /// `tls_data[at..at + size]`.
    fn tls_range_relocated(&self, at: usize, size: usize) -> bool {
        let pw = self.target.ptr_width_bytes() as u64;
        let hit = |o: u64| o < (at + size) as u64 && o + pw > at as u64;
        self.tls_data_relocs.iter().any(|r| hit(r.data_offset))
            || self.tls_code_relocs.iter().any(|r| hit(r.data_offset))
            || self
                .tls_extern_data_relocs
                .iter()
                .any(|r| hit(r.data_offset))
    }

    /// C99 6.6p9: an integer constant converted to pointer type `ty` is an
    /// address constant with no symbol, whose arithmetic strides by the
    /// pointee (6.5.6p8), or by bytes for a `function` pointer (GNU C).
    pub(super) fn const_pointer_of(&self, v: i128, ty: i64, function: bool) -> ConstVal {
        let pointee = (!function).then(|| pointee_ty(ty));
        let value =
            if self.target.ptr_width_bytes() == 4 && !crate::badc_codegen::types::is_ptr32_ty(ty) {
                u64::from(v as u32) as i64
            } else {
                v as i64
            };
        ConstVal::Addr(ConstAddr {
            value,
            root: ConstRoot::None,
            elem_size: pointee.map_or(1, |p| (self.size_of_type(p) as i64).max(1)),
            pointee,
            ty,
            function,
        })
    }

    /// An integer constant of type `ty`: the low bits of `v` at its width,
    /// zero-extended for an unsigned type.
    pub(super) fn const_int_of(&self, v: i128, ty: i64) -> ConstVal {
        let bytes = self.size_of_type(ty);
        let is_bool = strip_unsigned(ty) == Ty::Bool as i64;
        ConstVal::Int {
            val: narrow_const_int(bytes, is_unsigned_ty(ty), is_bool, v),
            ty,
            enumeration: None,
        }
    }

    /// Fold a read of a scalar sub-object of a `const` object with static
    /// storage duration, reached by a `[i]` / `.field` chain from its name
    /// (`tab[i].addr` over `static const struct { ... } tab[]`), or of a
    /// `const` pointer object, under C99 6.6p10: the
    /// initializer has already written the value into the object's `.data`
    /// bytes. The cursor is on the name. `None`, with the cursor restored,
    /// for any other shape: no chain to a non-pointer, a chain ending at an
    /// array, aggregate or `long double`, an index outside the object, or
    /// bytes a relocation patches other than a whole address.
    /// Walk a `[i]` / `.field` member chain rooted at `(off, ty, dims)` in
    /// `self.object_image(tls)` and read the resulting scalar value. Returns
    /// `Ok(None)` when the chain fails to resolve to a foldable scalar.
    fn walk_const_member_chain(
        &mut self,
        mut off: i64,
        mut ty: i64,
        mut dims: alloc::vec::Vec<i64>,
        mut function: bool,
        tls: bool,
        require_step_for_non_ptr: bool,
    ) -> Result<Option<ConstVal>, C5Error> {
        let dims_of = |dims: &[i64], size: i64| match (dims.is_empty(), size) {
            (false, _) => dims.to_vec(),
            (true, 0) => alloc::vec::Vec::new(),
            (true, n) => alloc::vec![n],
        };
        let mut steps = 0usize;
        let mut bits: Option<(u32, u32, usize)> = None;
        loop {
            if self.lex.tk == Token::Brak && !dims.is_empty() {
                self.next()?;
                let n = self.parse_const_expr_cond_val()?.as_int();
                if self.lex.tk != ']' || n < 0 || n >= dims[0] {
                    return Ok(None);
                }
                self.next()?;
                let row: i64 = dims[1..].iter().product();
                off += n * row * self.size_of_type(ty) as i64;
                dims.remove(0);
            } else if self.lex.tk == Token::Dot && dims.is_empty() && is_struct_value_ty(ty) {
                self.next()?;
                let field = if self.lex.tk == Token::Id {
                    let name = &self.symbols[self.lex.curr_id_idx].name;
                    self.structs[struct_id_of(ty)]
                        .fields
                        .iter()
                        .find(|f| &f.name == name)
                } else {
                    None
                };
                let Some((f_off, f_ty, f_dims, f_bits, f_fn)) = field.map(|f| {
                    let b = (f.bit_width > 0).then_some((
                        f.bit_offset,
                        f.bit_width,
                        f.bit_unit_size as usize,
                    ));
                    (
                        f.offset as i64,
                        f.ty,
                        dims_of(&f.array_dims, f.array_size),
                        b,
                        f.fn_ptr_indirection == 1,
                    )
                }) else {
                    return Ok(None);
                };
                (off, ty, dims, bits, function) = (off + f_off, f_ty, f_dims, f_bits, f_fn);
                self.next()?;
            } else {
                break;
            }
            steps += 1;
        }
        let size = self.size_of_type(ty);
        let scalar = is_pointer_ty(ty) || (!is_struct_ty(ty) && !is_long_double_ty(ty));
        let read = if (require_step_for_non_ptr && steps == 0 && !is_pointer_ty(ty))
            || !dims.is_empty()
            || !scalar
            || !(1..=8).contains(&size)
            || off < 0
            || off as usize + size > self.object_image(tls).len()
        {
            None
        } else if let Some((bit, width, unit)) = bits {
            self.read_const_bits(tls, off as usize, unit, bit, width, ty)
        } else {
            self.read_const_slot(tls, off as usize, size, (ty, function))
        };
        Ok(read)
    }

    /// Fold a `.field` / `[i]` member chain starting from a staged constant
    /// struct in `self.data` (e.g. a struct-returning `constexpr` call).
    fn fold_staged_struct_member(&mut self, off: i64, ty: i64) -> Result<ConstVal, C5Error> {
        self.walk_const_member_chain(off, ty, alloc::vec::Vec::new(), false, false, false)?
            .ok_or_else(|| {
                self.compile_err(
                    Code::CONSTANT_EXPRESSION,
                    "struct member cannot be folded as a constant scalar",
                )
            })
    }

    fn try_fold_const_object_read(&mut self) -> Result<Option<ConstVal>, C5Error> {
        let idx = self.lex.curr_id_idx;
        let s = &self.symbols[idx];
        let (off, ty, tls) = if s.class == Token::Loc as i64
            && s.is_constexpr
            && let Some(img_off) = s.constexpr_image_offset
        {
            (img_off as i64, s.type_, false)
        } else {
            let initialized = s.has_initializer || s.entity_record.is_some();
            if s.class != Token::Glo as i64
                || !s.storage_is_const
                || !initialized
                || s.runtime_initialized
                || s.is_extern_decl
            {
                return Ok(None);
            }
            (s.val, s.type_, s.is_thread_local)
        };
        let function = s.fn_ptr_indirection == 1;
        let dims = match (s.array_dims.is_empty(), s.array_size) {
            (false, _) => s.array_dims.clone(),
            (true, 0) => alloc::vec::Vec::new(),
            (true, n) => alloc::vec![n],
        };
        let cp = self.mark_parse();
        self.next()?;
        let Some(v) = self.walk_const_member_chain(off, ty, dims, function, tls, true)? else {
            self.rewind_parse(cp);
            return Ok(None);
        };
        self.symbols[idx].binding.was_referenced = true;
        Ok(Some(v))
    }

    /// The value in the `const` object slot `[at..at + size]` of type `ty`,
    /// a pointer to a function when `function`, in the thread-local
    /// template when `tls`, else in `.data`. A `.data`
    /// slot a relocation patches holds the address the relocation resolves
    /// to, which only a pointer-wide read of the whole slot yields; `None`
    /// for any other read of patched bytes.
    fn read_const_slot(
        &self,
        tls: bool,
        at: usize,
        size: usize,
        (ty, function): (i64, bool),
    ) -> Option<ConstVal> {
        if tls && self.tls_range_relocated(at, size) {
            return None;
        }
        if !tls && self.data_range_relocated(at, size) {
            let mut a = self.relocated_address_at(at, size, ty)?;
            if is_pointer_ty(ty) && !function {
                let p = pointee_ty(ty);
                a.elem_size = (self.size_of_type(p) as i64).max(1);
                a.pointee = Some(p);
            }
            a.function = function;
            return Some(ConstVal::Addr(a));
        }
        let image = self.object_image(tls);
        let bits = read_image_int(image, at, size, ty);
        let ld = self.ld_format();
        Some(match is_floating_scalar(ty) {
            true => {
                let raw =
                    (0..size.min(16)).fold(0u128, |v, k| v | u128::from(image[at + k]) << (8 * k));
                ConstVal::float(F128::from_image(raw, float_format(ty, ld)), ty, ld)
            }
            _ if is_pointer_ty(ty) => self.const_pointer_of(bits, ty, function),
            false => self.const_int_of(bits, ty),
        })
    }

    /// The bit-field of `width` bits at bit `bit` of the `const` storage
    /// unit `[at..at + size]`, in the image [`Self::read_const_slot`] reads,
    /// converted to its type `ty` (C99 6.7.2.1p10): sign-extended for a
    /// signed type, 0 or 1 for `_Bool`.
    fn read_const_bits(
        &self,
        tls: bool,
        at: usize,
        size: usize,
        bit: u32,
        width: u32,
        ty: i64,
    ) -> Option<ConstVal> {
        let image = self.object_image(tls);
        if width > 64
            || at + size > image.len()
            || bit + width > (size * 8) as u32
            || (tls && self.tls_range_relocated(at, size))
            || (!tls && self.data_range_relocated(at, size))
        {
            return None;
        }
        // The at most 9 bytes the field's bits reach; a packed unit may be
        // wider than 8 bytes.
        let first = at + bit as usize / 8;
        let span = (bit as usize % 8 + width as usize).div_ceil(8);
        let bytes = (0..span).fold(0u128, |v, k| v | u128::from(image[first + k]) << (8 * k));
        let field = (bytes >> (bit % 8)) as u64 & (u64::MAX >> (64 - width));
        let v = if is_unsigned_ty(ty) || strip_unsigned(ty) == Ty::Bool as i64 {
            field as i128
        } else {
            ((field << (64 - width)) as i64 >> (64 - width)) as i128
        };
        Some(self.const_int_of(v, ty))
    }

    /// The address a relocation starting at `data[at]` over a whole
    /// pointer-wide slot of `size` bytes of type `ty` stores: a data
    /// object's or a function's, relative to the symbol it was taken from.
    fn relocated_address_at(&self, at: usize, size: usize, ty: i64) -> Option<ConstAddr> {
        if size != self.size_of_type(add_ptr_level(Ty::Char as i64)) {
            return None;
        }
        let at = at as u64;
        if let Some(r) = self.data_relocs.iter().find(|r| r.data_offset == at) {
            return Some(ConstAddr {
                value: r.target_offset as i64,
                root: ConstRoot::Data(r.target_sym? as usize),
                elem_size: 1,
                pointee: None,
                ty,
                function: false,
            });
        }
        let i = self.code_relocs.iter().position(|r| r.data_offset == at)?;
        let sym = *self.code_reloc_sym_idx.get(i)?;
        // `code_reloc_at` measured the addend from the symbol's pc.
        Some(ConstAddr {
            value: self
                .symbols
                .get(sym)?
                .val
                .wrapping_add(self.code_relocs[i].addend),
            root: ConstRoot::Code(sym),
            elem_size: 1,
            pointee: None,
            ty,
            function: false,
        })
    }

    /// Resolve the current identifier as a field of `struct_ty` and return
    /// `(byte offset, designation type)`, advancing past the field name.
    /// A member array's designation type is its array (see
    /// [`Self::array_desig_ty`]).
    fn const_struct_field(&mut self, struct_ty: i64, line: usize) -> Result<(i64, i64), C5Error> {
        if !is_struct_ty(struct_ty) || struct_ptr_depth(struct_ty) != 0 {
            return Err(self.compile_err_at(
                Code::CONSTANT_EXPRESSION,
                line,
                "member access in a constant expression requires a struct value",
            ));
        }
        if self.lex.tk != Token::Id {
            return Err(self.compile_err_at(
                Code::SYNTAX,
                line,
                "field name expected in constant member access",
            ));
        }
        let sid = struct_id_of(struct_ty);
        let name = self.symbols[self.lex.curr_id_idx].name.clone();
        let pos = self.structs[sid]
            .fields
            .iter()
            .position(|f| f.name == name)
            .ok_or_else(|| {
                self.compile_err_at(
                    Code::UNDECLARED_IDENTIFIER,
                    line,
                    format!("struct {} has no field {}", self.structs[sid].name, name),
                )
            })?;
        self.warn_deprecated_member(sid, &name, self.site());
        let f = &self.structs[sid].fields[pos];
        let (off, elem, dims, count) = (f.offset as i64, f.ty, f.array_dims.clone(), f.array_size);
        let fty = self.array_desig_ty(elem, &dims, count);
        self.next()?;
        Ok((off, fty))
    }

    fn parse_const_expr_primary_val(&mut self) -> Result<ConstVal, C5Error> {
        if self.lex.tk == Token::Id {
            self.warn_deprecated_use(self.lex.curr_id_idx);
        }
        if self.lex.tk == '(' {
            self.next()?;
            // C-style cast in a constant expression -- `(size_t)expr`,
            // `(char*)0`, `(int)1.5`, `(double)42`. The target type
            // determines the coercion applied to the recursive
            // operand:
            //   * integer / pointer family -> coerce to ConstVal::Int
            //     (floats truncate via `as_int`)
            //   * float / double           -> coerce to ConstVal::Float
            //     (integers widen via `as_float`)
            // This is the hook that lets `(int)(1.5 * 2.0)` evaluate
            // to `3` at parse time -- the inner `*` produces a float,
            // the cast clamps it back to integer per C99 6.3.1.4.
            if self.lex_is_type_start() {
                let name = self.parse_const_type_name()?;
                let target_ty = name.ty;
                // C99 6.5.2.5 array-typed compound literal `(T[]){...}` in a
                // value context: the literal decays to the address of its
                // anonymous static object. A subscript chain selects a row
                // per leading index; the final index reads the staged
                // element back as the constant value.
                if self.lex.tk == Token::Brak || self.at_array_type_literal(&name)? {
                    let elem = (target_ty, name.fn_ty.clone());
                    let (off, sym, dims) =
                        self.emit_array_compound_literal_body(elem, &name.dims)?;
                    self.pending.const_expr_compound_literal = true;
                    self.symbols[sym].storage_is_const = name.object_is_const;
                    let elem_size = (self.size_of_type(target_ty) as i64).max(1);
                    let mut base = off;
                    let mut level = 0usize;
                    while self.lex.tk == Token::Brak && level < dims.len() {
                        self.next()?;
                        let n = self.parse_const_expr_cond_val()?.as_int();
                        if self.lex.tk != ']' {
                            return Err(self.compile_err(
                                Code::SYNTAX,
                                "close bracket expected in constant subscript",
                            ));
                        }
                        self.next()?;
                        level += 1;
                        if level == dims.len() {
                            return self.read_staged_const_element(target_ty, base, n);
                        }
                        let span: i64 = dims[level..].iter().product::<i64>().max(1);
                        base += n * span * elem_size;
                    }
                    // Fewer subscripts than dimensions: the address of a
                    // row, whose pointer strides by the remaining span.
                    self.reject_automatic_compound_literal(sym)?;
                    return Ok(self.literal_row_addr(sym, base, target_ty, &dims, level));
                }
                if self.lex.tk != ')' {
                    return Err(self.compile_err(Code::SYNTAX, "close paren expected after cast"));
                }
                self.reject_cast_type(!name.dims.is_empty(), name.is_function)?;
                self.next()?;
                // A `void` operand has a value only to discard, as a comma
                // operand (C99 6.5.17p2).
                if is_void_ty(target_ty) {
                    self.parse_const_expr_unary_val()?;
                    if self.lex.tk != ',' {
                        self.reject_void_value(target_ty)?;
                    }
                    return Ok(ConstVal::Int {
                        val: 0,
                        ty: target_ty,
                        enumeration: None,
                    });
                }
                // C99 6.5.2.5 scalar-typed compound literal `(T){ v }`: the
                // brace holds a single value; the result is that value
                // converted to `T` through the cast fold below.
                let braced_scalar = self.lex.tk == '{' && !is_struct_value_ty(target_ty);
                if braced_scalar {
                    self.pending.const_expr_compound_literal = true;
                    self.next()?;
                }
                let v = if braced_scalar {
                    let at = self.site();
                    let inner = self.parse_const_expr_cond_val()?;
                    // The value initializes the literal (C99 6.5.2.5p6).
                    if let ConstVal::Int { val, ty, .. } = inner {
                        self.check_constant_conversion(val, ty, target_ty, 0, at);
                    }
                    self.accept(',')?;
                    if self.lex.tk != '}' {
                        return Err(self.compile_err(
                            Code::INVALID_INITIALIZER,
                            "scalar compound literal holds a single value",
                        ));
                    }
                    self.next()?;
                    inner
                } else {
                    self.parse_const_expr_unary_val()?
                };
                // A cast of a symbol-relative address to an integer or
                // pointer type keeps the relocation (common practice:
                // `(unsigned long)&sym` is a link-time constant); only the
                // type changes, so the folded value stays a `ConstVal::Addr`.
                // The cast retypes the address's arithmetic: a pointer
                // target strides by its pointee, an integer target by bytes.
                if let ConstVal::Addr(a) = v
                    && a.root.is_symbolic()
                {
                    // An address is never null, so it converts to `_Bool`
                    // as 1 (C99 6.3.1.2); it has no floating value (6.5.4p4
                    // for a pointer, and no constant one as an integer).
                    if strip_unsigned(target_ty) == Ty::Bool as i64 && !is_pointer_ty(target_ty) {
                        return Ok(ConstVal::Int {
                            val: 1,
                            ty: target_ty,
                            enumeration: None,
                        });
                    }
                    if is_floating_ty(target_ty) {
                        return Err(self.compile_err(
                            Code::CONSTANT_EXPRESSION,
                            "an address has no constant floating value",
                        ));
                    }
                }
                if let ConstVal::Addr(mut a) = v
                    && a.root.is_symbolic()
                    && !is_floating_ty(target_ty)
                {
                    let ptr_target = is_pointer_ty(target_ty)
                        || (is_struct_ty(target_ty) && struct_ptr_depth(target_ty) > 0);
                    a.ty = target_ty;
                    a.function = name.points_to_function();
                    a.pointee = (ptr_target && !a.function).then(|| pointee_ty(target_ty));
                    a.elem_size = a
                        .pointee
                        .map_or(1, |p| (self.size_of_type(p) as i64).max(1));
                    return Ok(ConstVal::Addr(a));
                }
                if !v.is_float() {
                    let ptr_target = is_pointer_ty(target_ty)
                        || (is_struct_ty(target_ty) && struct_ptr_depth(target_ty) > 0);
                    if ptr_target {
                        let function = name.points_to_function();
                        return Ok(self.const_pointer_of(v.as_i128(), target_ty, function));
                    }
                }
                return Ok(self.const_convert(v, target_ty));
            }
            let v = self.parse_const_expr_comma_val()?;
            if self.lex.tk != ')' {
                return Err(
                    self.compile_err(Code::SYNTAX, "close paren expected in constant expression")
                );
            }
            self.next()?;
            return Ok(v);
        }
        if self.lex.tk == Token::Num {
            // Type the literal before `next()` resets the lexer's
            // suffix and character-constant fields.
            let v = self.lex.ival;
            let ty = self.num_token_type(v);
            self.next()?;
            return Ok(self.const_int_of(v as i128, ty));
        }
        if self.lex.tk == '"' {
            // The array decays to the address of its first element
            // (6.3.2.1p3), an address constant (6.6p9). The bytes stay
            // staged: an enclosing checkpoint may span them.
            let (off, elem_ty, bytes) = self.stage_const_string()?;
            return Ok(ConstVal::Addr(self.const_string_addr(off, elem_ty, bytes)));
        }
        // C99 6.4.2.2: `__func__` names a `static const char` array, which
        // decays the same way.
        if self.is_func_name_ident() {
            let (off, sym, _) = self.intern_func_name_object();
            self.next()?;
            let ty = self.func_name_ptr_ty();
            return Ok(ConstVal::Addr(ConstAddr {
                value: off,
                root: ConstRoot::Data(sym),
                elem_size: 1,
                pointee: Some(crate::badc_codegen::types::pointee_ty(ty)),
                ty,
                function: false,
            }));
        }
        if self.lex.tk == Token::FloatNum {
            // Floating literal -- the lexer staged the f64 bit
            // pattern in `ival`. C99 6.6 lets a floating constant
            // appear as the immediate operand of a cast in an
            // integer constant expression; under 6.6p10 a float is
            // accepted anywhere in a constant arithmetic expression
            // and truncated at the integer boundary: surface the f64
            // and let the chain decide whether it survives.
            return self.const_float_literal();
        }
        if self.lex.tk == Token::Id && self.symbols[self.lex.curr_id_idx].class == Token::Num as i64
        {
            // Enumeration constants carry the type stamped at their
            // registration: `int` (C99 6.7.2.2p3) normally, the enumerated
            // type of an enumeration with a value past `int`'s range (C23
            // 6.7.2.2). The type drives the fold's signedness, e.g. shifts
            // and divides.
            let idx = self.lex.curr_id_idx;
            let (v, ty) = (self.symbols[idx].val, self.symbols[idx].type_);
            self.next()?;
            let enumeration = self.enumeration_of_constant(idx);
            return Ok(self
                .const_int_of(v as i128, ty)
                .with_enumeration(enumeration));
        }
        // A block-scope `constexpr` scalar folds unconditionally in every
        // constant-expression context (C23 6.6p8); a plain `const` scalar
        // arithmetic local folds only in the folding contexts (`const_object_fold`).
        if self.lex.tk == Token::Id {
            let idx = self.lex.curr_id_idx;
            let sym = &self.symbols[idx];
            if sym.class == Token::Loc as i64
                && (sym.is_constexpr || self.const_object_fold > 0)
                && let Some(v) = sym.const_object_value
            {
                let ty = sym.type_;
                let function = sym.fn_ptr_indirection == 1;
                // A folded reference reads the object's value: keep the
                // unused-binding report quiet even though no load emits.
                self.symbols[idx].binding.was_referenced = true;
                self.symbols[idx].binding.was_read = true;
                self.next()?;
                return Ok(match v {
                    crate::badc_codegen::symbol::ConstObjectValue::Int(i) if is_pointer_ty(ty) => {
                        self.const_pointer_of(i as i128, ty, function)
                    }
                    crate::badc_codegen::symbol::ConstObjectValue::Int(i) => {
                        self.const_int_of(i as i128, ty)
                    }
                    crate::badc_codegen::symbol::ConstObjectValue::FloatBits(b) => {
                        let ld = self.ld_format();
                        ConstVal::float(F128::from_image(b, float_format(ty, ld)), ty, ld)
                    }
                });
            }
        }
        // C99 6.6p10 leaves it implementation-defined; existing practice
        // folds a `const`-qualified integer object with static
        // storage: its initializer has already written the value into the
        // object's `.data` slot, so read it back and treat it as a
        // constant (`static const int N = 8; char buf[N * 2 + 1];`).
        if self.lex.tk == Token::Id {
            let idx = self.lex.curr_id_idx;
            let sym = &self.symbols[idx];
            if sym.is_const_qualified && sym.class == Token::Glo as i64 && !sym.is_extern_decl {
                let (ty, tls) = (sym.type_, sym.is_thread_local);
                let off = sym.val as usize;
                let size = self.size_of_type(ty);
                if (1..=8).contains(&size) && off + size <= self.object_image(tls).len() {
                    let function = sym.fn_ptr_indirection == 1;
                    let v = self.read_const_slot(tls, off, size, (ty, function));
                    if let Some(v) = v {
                        self.symbols[idx].binding.was_referenced = true;
                        self.next()?;
                        return Ok(v);
                    }
                }
            }
        }
        // The same holds for a scalar a `[i]` / `.field` chain reaches in a
        // `const` array or aggregate (`tab[i].addr`).
        if self.lex.tk == Token::Id
            && let Some(v) = self.try_fold_const_object_read()?
        {
            return Ok(v);
        }
        // CTFE: a call to a `constexpr` function in a constant expression.
        if self.lex.tk == Token::Id && self.const_unevaluated == 0 {
            let idx = self.lex.curr_id_idx;
            if self.symbols[idx].class == Token::Fun as i64 && self.symbols[idx].is_constexpr {
                let snap = self.lex.snapshot();
                self.next()?;
                if self.lex.tk == '(' {
                    self.next()?;
                    let mut args = alloc::vec::Vec::new();
                    if self.lex.tk != ')' {
                        loop {
                            args.push(self.parse_const_expr_cond_val()?);
                            if self.lex.tk == ',' {
                                self.next()?;
                            } else {
                                break;
                            }
                        }
                    }
                    if self.lex.tk != ')' {
                        return Err(self.compile_err(
                            Code::SYNTAX,
                            "close parenthesis expected in `constexpr` call",
                        ));
                    }
                    self.next()?;
                    let mut res = self.eval_ctfe_call(idx, &args)?;
                    // Support `.field` / `[i]` chains on a struct-returning
                    // `constexpr` call (`make_point(3, 4).x`).
                    if let ConstVal::Addr(a) = res
                        && is_struct_value_ty(a.ty)
                        && self.lex.tk == Token::Dot
                    {
                        res = self.fold_staged_struct_member(a.value, a.ty)?;
                    }
                    return Ok(res);
                }
                self.restore_lex(snap);
            }
        }
        // A function designator or an array object decays to its address
        // (C99 6.3.2.1p3/p4): a non-null symbol-relative address constant.
        // A bare scalar global is a load, not a constant, so it falls
        // through. The address folds in a pointer comparison and, in a
        // static initializer, a relocation; the pure-ICE entry points
        // reject it. Only in an evaluated context (a not-taken `?:` arm may
        // hold a non-constant call the skip below consumes) and only for a
        // bare name: a trailing postfix (`(`/`[`/`.`/`->`) is a call or an
        // element access, which the enclosing grammar handles.
        if self.lex.tk == Token::Id && self.const_unevaluated == 0 {
            let idx = self.lex.curr_id_idx;
            let class = self.symbols[idx].class;
            let is_fn = class == Token::Fun as i64 || class == Token::Sys as i64;
            let is_array = class == Token::Glo as i64 && self.symbols[idx].array_size != 0;
            if is_fn || is_array {
                let snap = self.lex.snapshot();
                self.next()?;
                let postfix = self.lex.tk == '('
                    || self.lex.tk == Token::Brak
                    || self.lex.tk == Token::Dot
                    || self.lex.tk == Token::Arrow;
                if postfix {
                    self.restore_lex(snap);
                } else {
                    // A libc-bound name has no code address of its own; its
                    // relocation target is the synthesized trampoline.
                    let idx = if class == Token::Sys as i64 {
                        self.ensure_sys_trampoline_sym(idx)
                    } else {
                        idx
                    };
                    self.symbols[idx].binding.was_referenced = true;
                    let pointee = (!is_fn).then(|| {
                        let s = &self.symbols[idx];
                        let (elem, dims) = (s.type_, s.array_dims.clone());
                        if dims.len() >= 2 {
                            self.array_agg_type(elem, &dims[1..])
                        } else {
                            elem
                        }
                    });
                    let elem_size = pointee.map_or(1, |p| (self.size_of_type(p) as i64).max(1));
                    // A function designator's flat tag is its return type.
                    let ty = self.ptr_level(pointee.unwrap_or(self.symbols[idx].type_));
                    return Ok(ConstVal::Addr(ConstAddr {
                        value: self.symbols[idx].val,
                        root: ConstRoot::code_or_data(idx, is_fn),
                        elem_size,
                        pointee,
                        ty,
                        function: is_fn,
                    }));
                }
            }
        }
        // A non-constant operand. In a not-evaluated subexpression (C99
        // 6.6p3) -- a not-taken `?:` arm or a short-circuited `||` / `&&`
        // operand -- it need not be a constant expression, so consume it and
        // yield a placeholder the enclosing operator discards; name lookup
        // still applies (6.5.1), so require a declared identifier. Otherwise
        // it makes the expression non-constant, which an array declarator
        // reads through `const_expr_nonconst` to tell a C99 6.7.6.2 VLA
        // dimension from a constant-expression error.
        if self.const_unevaluated > 0
            && self.lex.tk == Token::Id
            && self.symbols[self.lex.curr_id_idx].class != 0
        {
            self.skip_unevaluated_operand()?;
            return Ok(ConstVal::int(0));
        }
        self.pending.const_expr_nonconst = true;
        if self.lex.tk != Token::Id {
            return Err(self.compile_err(
                Code::CONSTANT_EXPRESSION,
                format!(
                    "constant integer expected (got {})",
                    super::super::token::describe(self.lex.tk),
                ),
            ));
        }
        // C99 6.5.1: a name with no declaration is an error of its own. A
        // `__builtin_` spelling is declared by the implementation and only
        // failed to fold; `__func__` is predefined in a function body.
        let idx = self.lex.curr_id_idx;
        let name = self.symbols[idx].name.clone();
        if self.symbols[idx].class == 0
            && !name.starts_with("__builtin_")
            && !self.is_func_name_ident()
        {
            let hint = self.include_hint(&name);
            return Err(self.compile_err(
                Code::UNDECLARED_IDENTIFIER,
                format!("use of undeclared identifier `{name}`{hint}"),
            ));
        }
        Err(self.compile_err(
            Code::CONSTANT_EXPRESSION,
            format!("constant integer expected (got identifier `{name}`)"),
        ))
    }
}

/// Compare two staged literals, each `(offset, length)` into `data` with
/// an unstaged NUL at `offset + length`. `n` bounds the comparison (`None`
/// for `strcmp`) and `stop_at_nul` ends it at a shared NUL, which `memcmp`
/// does not do. The result is the sign of the first differing byte pair
/// compared as `unsigned char`; C99 7.21.4 fixes only the sign, which
/// the fold normalizes to -1 / 0 / 1. `None` declines a count that reads
/// past either literal's object.
fn compare_literal_bytes(
    data: &[u8],
    a: (usize, usize),
    b: (usize, usize),
    n: Option<usize>,
    stop_at_nul: bool,
) -> Option<i64> {
    let byte = |(off, len): (usize, usize), i: usize| -> Option<u8> {
        match i.cmp(&len) {
            core::cmp::Ordering::Less => Some(data[off + i]),
            core::cmp::Ordering::Equal => Some(0),
            core::cmp::Ordering::Greater => None,
        }
    };
    let limit = n.unwrap_or(usize::MAX);
    for i in 0..limit {
        let (ca, cb) = (byte(a, i)?, byte(b, i)?);
        if ca != cb {
            return Some(if ca < cb { -1 } else { 1 });
        }
        if stop_at_nul && ca == 0 {
            break;
        }
    }
    Some(0)
}

/// The integer of type `ty` in the `size` little-endian bytes of `image` at
/// `at`, eight at most.
fn read_image_int(image: &[u8], at: usize, size: usize, ty: i64) -> i128 {
    let size = size.min(8);
    let mut v: u64 = 0;
    for k in 0..size {
        v |= (image[at + k] as u64) << (k * 8);
    }
    let unsigned =
        is_unsigned_ty(ty) || (is_pointer_ty(ty) && !crate::badc_codegen::types::is_ptr32_ty(ty));
    narrow_const_int(size, unsigned, false, v as i128)
}
