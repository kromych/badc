//! The builtins whose value the call forms from its operands, with
//! gcc's signatures. A call lowers to the conversions and operators
//! computing the value, and folds in a constant expression.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::super::ast::{Expr, ExprId, UnOp};
use super::super::token::Token;
use super::Compiler;
use super::const_expr::{ConstVal, float_format};
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::BinOp;
use crate::badc_codegen::softfloat::{F128, Format};
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{
    add_ptr_level, is_floating_scalar, is_long_double_ty, is_pointer_ty, is_struct_ty,
    long_double_ty, plain_char_ty, pointer_to_const, strip_unsigned, unsigned_ty, void_ptr_ty,
    void_ty,
};

#[derive(Clone, Copy)]
pub(super) enum ValueBuiltin {
    /// `long (long exp, long c)`: `exp`.
    Expect,
    /// `void (const void *, ...)`: the access kind (0 to 2) and locality
    /// (0 to 3) are integer constants.
    Prefetch,
    /// `void *(const void *exp, size_t align, ...)`: `exp`.
    AssumeAligned,
    Inf(i64),
    /// A literal payload's NaN, `true` signaling; other operands call the library.
    Nan(i64, bool),
    /// C99 7.12.3's classification of a real floating operand in its own
    /// format, read from its encoding, which raises no exception (IEC 60559
    /// 5.7.2); `Some(ty)` converts the operand, as `signbitf` and `signbitl` do.
    Classify(FpTest, Option<i64>),
    /// `int (int, int, int, int, int, real-floating)`: of the five integer
    /// constants, the one naming the operand's class in [`FpClass`] order.
    FpClassify,
    /// GCC's `typeclass.h` class of a type name or an unevaluated expression.
    ClassifyType,
    /// `void (scalar)`: the operand, which is not evaluated, holds.
    Assume,
    /// `int (void)`: `FLT_ROUNDS` (C99 5.2.4.2.2p8) of what `fegetround` reads.
    FltRounds,
    /// `int (int)`; C99 5.2.1p3 makes the decimal digits contiguous.
    IsDigit,
    IsAscii,
    ToAscii,
    /// The identity: `__builtin_return_address` already strips the aarch64
    /// authentication code.
    ReturnAddr,
    /// C99 7.12.14's comparisons, `int (real-floating, real-floating)`, as
    /// the FP comparison they lower to. Every FP comparison badc emits is
    /// quiet (`ucomis*`, `fcmp`): a quiet NaN raises no invalid exception.
    Compare(BinOp),
    /// `T (T)` over `int`, `long`, `long long` and, for `None`, `intmax_t`:
    /// the magnitude, the most negative value wrapping.
    Abs(Option<Ty>),
    /// `T (T)` over a real floating type: the operand with its sign clear.
    FAbs(i64),
    /// `T (T)` over a real floating type: 10 raised to the operand, the
    /// GNU `exp10` family, computed by `pow`, `powf` or `powl`, which every
    /// target's C library has.
    Exp10(i64),
}

impl ValueBuiltin {
    pub(super) fn of(name: &str) -> Option<Self> {
        let double = Ty::Double as i64;
        let float = Ty::Float as i64;
        Some(match name {
            "__builtin_expect" => Self::Expect,
            "__builtin_prefetch" => Self::Prefetch,
            "__builtin_assume_aligned" => Self::AssumeAligned,
            "__builtin_inf" | "__builtin_huge_val" => Self::Inf(double),
            "__builtin_inff" | "__builtin_huge_valf" => Self::Inf(float),
            "__builtin_infl" | "__builtin_huge_vall" => Self::Inf(long_double_ty()),
            "__builtin_nan" => Self::Nan(double, false),
            "__builtin_nanf" => Self::Nan(float, false),
            "__builtin_nanl" => Self::Nan(long_double_ty(), false),
            "__builtin_nans" => Self::Nan(double, true),
            "__builtin_nansf" => Self::Nan(float, true),
            "__builtin_nansl" => Self::Nan(long_double_ty(), true),
            "__builtin_isnan" => Self::Classify(FpTest::Nan, None),
            "__builtin_isinf" => Self::Classify(FpTest::Inf, None),
            "__builtin_isinf_sign" => Self::Classify(FpTest::InfSign, None),
            "__builtin_isfinite" => Self::Classify(FpTest::Finite, None),
            "__builtin_isnormal" => Self::Classify(FpTest::Normal, None),
            "__builtin_signbit" => Self::Classify(FpTest::SignBit, None),
            "__builtin_signbitf" => Self::Classify(FpTest::SignBit, Some(float)),
            "__builtin_signbitl" => Self::Classify(FpTest::SignBit, Some(long_double_ty())),
            "__builtin_fpclassify" => Self::FpClassify,
            "__builtin_classify_type" => Self::ClassifyType,
            "__builtin_assume" => Self::Assume,
            "__builtin_flt_rounds" => Self::FltRounds,
            "__builtin_isdigit" => Self::IsDigit,
            "__builtin_isascii" => Self::IsAscii,
            "__builtin_toascii" => Self::ToAscii,
            "__builtin_extract_return_addr" | "__builtin_frob_return_addr" => Self::ReturnAddr,
            "__builtin_isgreater" => Self::Compare(BinOp::FgtQuiet),
            "__builtin_isgreaterequal" => Self::Compare(BinOp::FgeQuiet),
            "__builtin_isless" => Self::Compare(BinOp::FltQuiet),
            "__builtin_islessequal" => Self::Compare(BinOp::FleQuiet),
            "__builtin_islessgreater" => Self::Compare(BinOp::Fone),
            "__builtin_isunordered" => Self::Compare(BinOp::Funo),
            "__builtin_abs" => Self::Abs(Some(Ty::Int)),
            "__builtin_labs" => Self::Abs(Some(Ty::Long)),
            "__builtin_llabs" => Self::Abs(Some(Ty::LongLong)),
            "__builtin_imaxabs" => Self::Abs(None),
            "__builtin_fabs" => Self::FAbs(double),
            "__builtin_fabsf" => Self::FAbs(float),
            "__builtin_fabsl" => Self::FAbs(long_double_ty()),
            "__builtin_exp10" => Self::Exp10(double),
            "__builtin_exp10f" => Self::Exp10(float),
            "__builtin_exp10l" => Self::Exp10(long_double_ty()),
            _ => return None,
        })
    }
}

/// A classification C99 7.12.3 names; `InfSign` is GCC's `isinf_sign`,
/// -1 for negative infinity, 1 for positive, and 0 otherwise.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum FpTest {
    Nan,
    Inf,
    InfSign,
    Finite,
    Normal,
    SignBit,
}

/// The classes in the order `fpclassify` names them.
#[derive(Clone, Copy, PartialEq)]
enum FpClass {
    Nan,
    Infinite,
    Normal,
    Subnormal,
    Zero,
}

/// The class of `v`, a value of format `fmt`.
fn fp_class(v: F128, fmt: Format) -> FpClass {
    if v.is_nan() {
        FpClass::Nan
    } else if v.is_infinite() {
        FpClass::Infinite
    } else if v.is_zero() {
        FpClass::Zero
    } else if v.is_subnormal_in(fmt) {
        FpClass::Subnormal
    } else {
        FpClass::Normal
    }
}

fn fp_test(test: FpTest, v: F128, fmt: Format) -> i32 {
    let class = fp_class(v, fmt);
    let neg = v.is_sign_negative();
    match test {
        FpTest::Nan => i32::from(class == FpClass::Nan),
        FpTest::Inf => i32::from(class == FpClass::Infinite),
        FpTest::InfSign if class == FpClass::Infinite => 1 - 2 * i32::from(neg),
        FpTest::InfSign => 0,
        FpTest::Finite => i32::from(!matches!(class, FpClass::Nan | FpClass::Infinite)),
        FpTest::Normal => i32::from(class == FpClass::Normal),
        FpTest::SignBit => i32::from(neg),
    }
}

/// GCC's type classes, as `typeclass.h` numbers them.
#[derive(Clone, Copy)]
enum TypeClass {
    Void = 0,
    Integer = 1,
    Enumeral = 3,
    Boolean = 4,
    Pointer = 5,
    Real = 8,
    Function = 10,
    Record = 12,
    Union = 13,
    Array = 14,
    Vector = 19,
}

/// How a real floating type is encoded: binary32, binary64, binary128, or
/// the x87 format with its explicit integer bit, in the low 10 bytes.
#[derive(Clone, Copy)]
enum FpLayout {
    Single,
    Double,
    Binary128,
    X87,
}

/// An operand: a value converted as an argument is (C99 6.5.2.2p7), an
/// integer constant up to `max` or of any `int` value, the string spelling
/// a NaN payload, a real floating value, converted to the type given, a type
/// class operand, or an unevaluated scalar.
#[derive(Clone, Copy)]
enum Param {
    Value(i64),
    Constant(i64),
    Int,
    Payload(i64, bool),
    Floating(Option<i64>),
    TypeClass,
    Unevaluated,
}

#[derive(Clone, Copy)]
enum Arg {
    Value(ExprId),
    Constant,
    Int(i64),
    /// A real floating value and its type.
    Floating(ExprId, i64),
}

/// The NaN of format `fmt`, quiet or `signaling`, with the payload read
/// from `spelling`: past white space and a sign, a decimal, octal or hex
/// number in the bits below the quiet bit, a signaling NaN's 0 setting the
/// bit below it, as gcc's does. `None` for a spelling left to the library.
fn nan_value(spelling: &[u8], fmt: Format, signaling: bool) -> Option<F128> {
    let text = spelling.trim_ascii_start();
    let text = text
        .strip_prefix(b"-")
        .or(text.strip_prefix(b"+"))
        .unwrap_or(text);
    let (radix, digits) = match text {
        [b'0', b'x' | b'X', rest @ ..] => (16, rest),
        [b'0', rest @ ..] => (8, rest),
        _ => (10, text),
    };
    let payload = digits.iter().try_fold(0u64, |acc, &d| {
        let v = (d as char).to_digit(radix)?;
        Some(
            acc.wrapping_mul(u64::from(radix))
                .wrapping_add(u64::from(v)),
        )
    })?;
    let width = fmt.precision() - 1;
    let quiet = 1u128 << (width - 1);
    let frac = match u128::from(payload) & (quiet - 1) {
        0 if signaling => quiet >> 1,
        p if signaling => p,
        p => p | quiet,
    };
    Some(F128::from_bits(
        F128::INFINITY.to_bits() | frac << (112 - width),
    ))
}

fn arity(required: usize, max: usize) -> String {
    if required == max {
        required.to_string()
    } else {
        format!("{required} to {max}")
    }
}

impl Compiler {
    /// The parameters of `kind` and how many are required.
    fn value_builtin_params(&self, kind: ValueBuiltin) -> (Vec<Param>, usize) {
        use Param::*;
        let int = Ty::Int as i64;
        let address = pointer_to_const(void_ty());
        let size = self.size_t_ty();
        match kind {
            ValueBuiltin::Expect => (alloc::vec![Value(Ty::Long as i64); 2], 2),
            ValueBuiltin::Prefetch => (alloc::vec![Value(address), Constant(2), Constant(3)], 1),
            ValueBuiltin::AssumeAligned => {
                (alloc::vec![Value(address), Value(size), Value(size)], 2)
            }
            ValueBuiltin::Inf(_) => (Vec::new(), 0),
            ValueBuiltin::Nan(ty, signaling) => (alloc::vec![Payload(ty, signaling)], 1),
            ValueBuiltin::Classify(_, ty) => (alloc::vec![Floating(ty)], 1),
            ValueBuiltin::FpClassify => {
                let mut params = alloc::vec![Int; 5];
                params.push(Floating(None));
                (params, 6)
            }
            ValueBuiltin::ClassifyType => (alloc::vec![TypeClass], 1),
            ValueBuiltin::Assume => (alloc::vec![Unevaluated], 1),
            ValueBuiltin::FltRounds => (Vec::new(), 0),
            ValueBuiltin::IsDigit | ValueBuiltin::IsAscii | ValueBuiltin::ToAscii => {
                (alloc::vec![Value(int)], 1)
            }
            ValueBuiltin::ReturnAddr => (alloc::vec![Value(void_ptr_ty())], 1),
            // Each operand keeps its type until the pair's common type is known.
            ValueBuiltin::Compare(_) => (alloc::vec![Value(Ty::Double as i64); 2], 2),
            ValueBuiltin::Abs(ty) => (alloc::vec![Value(self.abs_operand_ty(ty))], 1),
            ValueBuiltin::FAbs(ty) | ValueBuiltin::Exp10(ty) => (alloc::vec![Value(ty)], 1),
        }
    }

    /// The type an integer absolute value takes and yields.
    fn abs_operand_ty(&self, ty: Option<Ty>) -> i64 {
        ty.map_or_else(|| self.intmax_t_ty(), |t| t as i64)
    }

    /// The operands of `name`, the `(` consumed, through the `)`.
    fn builtin_operands<T>(
        &mut self,
        name: &str,
        (params, required): (&[Param], usize),
        mut operand: impl FnMut(&mut Self, usize, Param) -> Result<T, C5Error>,
    ) -> Result<Vec<T>, C5Error> {
        let mut args = Vec::new();
        if self.lex.tk != ')' {
            loop {
                let Some(&param) = params.get(args.len()) else {
                    return Err(self.compile_err(
                        Code::INVALID_ARGUMENTS,
                        format!(
                            "too many arguments to `{name}` (expected {})",
                            arity(required, params.len())
                        ),
                    ));
                };
                args.push(operand(self, args.len(), param)?);
                if !self.list_separator(')', "argument")? {
                    break;
                }
            }
        }
        if args.len() < required {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!(
                    "too few arguments to `{name}` (expected {}, got {})",
                    arity(required, params.len()),
                    args.len()
                ),
            ));
        }
        self.next()?;
        Ok(args)
    }

    fn builtin_int_constant(&mut self, name: &str, pos: usize) -> Result<i64, C5Error> {
        let at = self.site();
        self.parse_constant_int().map_err(|_| {
            let text = format!(
                "argument {} of `{name}` is not an integer constant expression",
                pos + 1
            );
            self.compile_err_at(Code::INVALID_ARGUMENTS, at.line, text)
        })
    }

    /// An integer constant operand; outside `0..=max` it warns and is 0.
    fn builtin_constant(&mut self, name: &str, pos: usize, max: i64) -> Result<i64, C5Error> {
        let at = self.site();
        let v = self.builtin_int_constant(name, pos)?;
        if !(0..=max).contains(&v) {
            let text = format!(
                "argument {} of `{name}` is {v}, not 0 to {max}; using 0",
                pos + 1
            );
            self.warn_at(Code::BUILTIN_ARGUMENT_RANGE, at, text);
            return Ok(0);
        }
        Ok(v)
    }

    /// The NaN a narrow literal payload `s` spells, reclaiming the literal's
    /// storage when it was staged last.
    fn literal_nan(&mut self, s: ExprId, ty: i64, signaling: bool) -> Option<F128> {
        let mut e = s;
        while let Expr::Cast { child, .. } = *self.ast.expr(e) {
            e = child;
        }
        let Expr::StrLit {
            data_off,
            ty: str_ty,
        } = *self.ast.expr(e)
        else {
            return None;
        };
        let start = data_off as usize;
        if self.size_of_type(crate::badc_codegen::types::pointee_ty(str_ty)) != 1 {
            return None;
        }
        let len = self.data[start..].iter().position(|&b| b == 0)?;
        let fmt = float_format(ty, self.ld_format());
        let value = nan_value(&self.data[start..start + len], fmt, signaling)?;
        if start + len + 1 == self.data.len() {
            self.truncate_data(start);
        }
        Some(value)
    }

    /// The literal of real floating type `ty` holding `v`, a value of its format.
    fn ast_float_literal(&mut self, v: F128, ty: i64) -> ExprId {
        let bits = v.to_f64().to_bits();
        let id = self.ast_node(Expr::FloatLit { bits, ty });
        if is_long_double_ty(ty) && self.target.long_double().computes_wide() {
            self.ast.long_double_lits.insert(id, v.to_bits());
        }
        id
    }

    /// A call to `kind`, spelled `name`, the `(` consumed.
    pub(super) fn parse_value_builtin(
        &mut self,
        kind: ValueBuiltin,
        name: &str,
    ) -> Result<(), C5Error> {
        let (params, required) = self.value_builtin_params(kind);
        if let ValueBuiltin::Compare(op) = kind {
            return self.parse_relation_builtin(op, name, (&params, required));
        }
        let args = self.builtin_operands(name, (&params, required), |c, pos, param| {
            c.parse_builtin_operand(name, pos, param)
        })?;
        self.mark_emit_other();
        let int = Ty::Int as i64;
        let (value, ty) = match (kind, args.as_slice()) {
            (ValueBuiltin::Expect, &[Arg::Value(exp), Arg::Value(c)]) => {
                // C99 6.5.2.2p10 leaves the order of the arguments unspecified.
                let long = Ty::Long as i64;
                let node = self.ast_after(c, exp, long);
                if let Some(k) = self.expr_const_int(c) {
                    self.ast.expected.insert(node, k != 0);
                }
                (node, long)
            }
            (ValueBuiltin::Prefetch, &[Arg::Value(addr), ..]) => {
                let void = void_ty();
                (
                    self.ast_node(Expr::Cast {
                        child: addr,
                        to_ty: void,
                    }),
                    void,
                )
            }
            (ValueBuiltin::AssumeAligned, &[Arg::Value(exp), Arg::Value(align), ..]) => {
                // The alignment and the offset are evaluated as arguments are.
                let ty = void_ptr_ty();
                let mut value = self.ast_node(Expr::Cast {
                    child: exp,
                    to_ty: ty,
                });
                value = self.ast_after(align, value, ty);
                if let Some(&Arg::Value(off)) = args.get(2) {
                    value = self.ast_after(off, value, ty);
                }
                (value, ty)
            }
            (ValueBuiltin::Inf(ty), []) => {
                let bits = f64::INFINITY.to_bits();
                (self.ast_node(Expr::FloatLit { bits, ty }), ty)
            }
            (ValueBuiltin::Nan(ty, signaling), &[Arg::Value(s)]) => {
                match self.literal_nan(s, ty, signaling) {
                    Some(v) => (self.ast_float_literal(v, ty), ty),
                    None => {
                        let library = name.strip_prefix("__builtin_").unwrap_or(name);
                        return self.emit_builtin_libcall(library, &[s], ty);
                    }
                }
            }
            (ValueBuiltin::Classify(test, _), &[Arg::Floating(x, ty)]) => {
                (self.ast_fp_test(test, x, ty), int)
            }
            (ValueBuiltin::FpClassify, &[.., Arg::Floating(x, ty)]) => {
                let class = |a: &Arg| match *a {
                    Arg::Int(v) => v,
                    _ => unreachable!("the classes are integer constants"),
                };
                let classes = core::array::from_fn(|i| class(&args[i]));
                (self.ast_fp_classify(classes, x, ty), int)
            }
            (ValueBuiltin::ClassifyType, &[Arg::Int(class)]) => (
                self.ast_node(Expr::IntLit {
                    val: class,
                    ty: int,
                }),
                int,
            ),
            (ValueBuiltin::Assume, [_]) => {
                let zero = self.ast_node(Expr::IntLit { val: 0, ty: int });
                let void = void_ty();
                (self.ast_cast(zero, void), void)
            }
            (ValueBuiltin::FltRounds, []) => {
                self.emit_builtin_libcall("fegetround", &[], int)?;
                let mode = self.ast_acc.take().expect("a call has a node");
                (self.ast_flt_rounds(mode), int)
            }
            (ValueBuiltin::IsDigit, &[Arg::Value(c)]) => {
                // In a 64-bit unsigned type no wrap reaches the range.
                let u64 = unsigned_ty(Ty::LongLong as i64);
                let c = self.ast_node(Expr::Cast {
                    child: c,
                    to_ty: u64,
                });
                let zero = self.ast_node(Expr::IntLit {
                    val: i64::from(b'0'),
                    ty: u64,
                });
                let rel = self.ast_binary(BinOp::Sub, c, zero, u64);
                let ten = self.ast_node(Expr::IntLit { val: 10, ty: u64 });
                (self.ast_binary(BinOp::Ult, rel, ten, int), int)
            }
            (ValueBuiltin::IsAscii, &[Arg::Value(c)]) => {
                let mask = self.ast_node(Expr::IntLit {
                    val: !0x7f,
                    ty: int,
                });
                let high = self.ast_binary(BinOp::And, c, mask, int);
                let zero = self.ast_node(Expr::IntLit { val: 0, ty: int });
                (self.ast_binary(BinOp::Eq, high, zero, int), int)
            }
            (ValueBuiltin::ToAscii, &[Arg::Value(c)]) => {
                let mask = self.ast_node(Expr::IntLit { val: 0x7f, ty: int });
                (self.ast_binary(BinOp::And, c, mask, int), int)
            }
            (ValueBuiltin::ReturnAddr, &[Arg::Value(addr)]) => (addr, void_ptr_ty()),
            (ValueBuiltin::Abs(t), &[Arg::Value(x)]) => {
                let ty = self.abs_operand_ty(t);
                (self.ast_int_abs(x, ty), ty)
            }
            (ValueBuiltin::FAbs(ty), &[Arg::Value(x)]) => (self.ast_fp_abs(x, ty), ty),
            (ValueBuiltin::Exp10(ty), &[Arg::Value(x)]) => {
                let ten = self.ast_node(Expr::FloatLit {
                    bits: 10.0f64.to_bits(),
                    ty,
                });
                let library = if ty == Ty::Float as i64 {
                    "powf"
                } else if is_long_double_ty(ty) {
                    "powl"
                } else {
                    "pow"
                };
                return self.emit_builtin_libcall(library, &[ten, x], ty);
            }
            _ => unreachable!("`{name}` operands follow its parameters"),
        };
        // The value is never an array, whatever an operand decayed from.
        self.drop_operand_array_decay();
        self.ast_acc = Some(value);
        self.ty = ty;
        Ok(())
    }

    fn parse_builtin_operand(
        &mut self,
        name: &str,
        pos: usize,
        param: Param,
    ) -> Result<Arg, C5Error> {
        match param {
            Param::Value(ty) => self.parse_builtin_value(name, pos, ty).map(Arg::Value),
            Param::Constant(max) => self.builtin_constant(name, pos, max).map(|_| Arg::Constant),
            Param::Int => self
                .builtin_int_constant(name, pos)
                .map(|v| Arg::Int(v as i32 as i64)),
            Param::Floating(Some(ty)) => {
                let value = self.parse_builtin_value(name, pos, ty)?;
                Ok(Arg::Floating(value, ty))
            }
            Param::Floating(None) => {
                self.expr(Token::Assign as i64)?;
                self.reject_void_value(self.ty)?;
                match self.ast_acc.take() {
                    Some(value) if is_floating_scalar(self.ty) => {
                        Ok(Arg::Floating(value, self.real_floating_ty(self.ty)))
                    }
                    _ => Err(self.non_floating_argument(name)),
                }
            }
            Param::TypeClass => self.parse_type_class().map(Arg::Int),
            Param::Unevaluated => {
                let ty = self.discard_operand(|c| c.expr(Token::Assign as i64), |c| c.ty)?;
                self.reject_void_value(ty)?;
                if is_struct_ty(ty) && !is_pointer_ty(ty) {
                    let text = format!("argument {} of `{name}` is not of scalar type", pos + 1);
                    return Err(self.compile_err(Code::INVALID_ARGUMENTS, text));
                }
                Ok(Arg::Constant)
            }
            Param::Payload(..) => {
                let string = pointer_to_const(plain_char_ty(self.lex.char_signed));
                self.parse_builtin_value(name, pos, string).map(Arg::Value)
            }
        }
    }

    /// A value operand at `pos` of `name`, converted to `want` as an
    /// argument for a parameter of that type is, with the same diagnostics.
    pub(super) fn parse_builtin_value(
        &mut self,
        name: &str,
        pos: usize,
        want: i64,
    ) -> Result<ExprId, C5Error> {
        let at = self.site();
        self.expr(Token::Assign as i64)?;
        self.reject_void_value(self.ty)?;
        self.convert_builtin_value(name, pos, want, at)
    }

    /// The operand just parsed, at `pos` of `name` from `at`, converted
    /// as [`Self::parse_builtin_value`] converts it.
    pub(super) fn convert_builtin_value(
        &mut self,
        name: &str,
        pos: usize,
        want: i64,
        at: crate::badc_codegen::diag::Site,
    ) -> Result<ExprId, C5Error> {
        let zero = self.value_is_null_pointer_constant();
        let untyped = self.last_emit_was_indirect_call();
        let lax = self.lax_vectors;
        if let Some(m) =
            Self::type_warning_with_flags(&self.structs, want, self.ty, zero, untyped, lax)
        {
            let text = format!(
                "{} in argument {} of `{name}` (param={}, arg={})",
                m.reason,
                pos + 1,
                self.typed_text(want, &None),
                self.typed_text(self.ty, &None),
            );
            if m.no_conversion {
                return Err(self.compile_err_at(Code::INCOMPATIBLE_TYPES, at.line, text));
            }
            self.report_mismatch(&m, at, text)?;
        }
        self.check_value_conversion_of(self.ast_acc, want, 0, at);
        self.convert_assign_rhs(want);
        let Some(value) = self.ast_acc.take() else {
            let text = format!("argument {} of `{name}` has no value", pos + 1);
            return Err(self.compile_err_at(Code::INVALID_ARGUMENTS, at.line, text));
        };
        let converted = super::super::ast::expr_ty(self.ast.expr(value)) == Some(want);
        Ok(if converted {
            value
        } else {
            self.ast_node(Expr::Cast {
                child: value,
                to_ty: want,
            })
        })
    }

    /// GCC's class of the type name or the unevaluated expression at the cursor.
    fn parse_type_class(&mut self) -> Result<i64, C5Error> {
        if self.lex_is_type_start() {
            let t = self.parse_type_name()?;
            let function = t.fn_ty.as_ref().is_some_and(|f| f.at_depth().1 == 0);
            let class = if !t.dims.is_empty() {
                TypeClass::Array
            } else if function {
                TypeClass::Function
            } else {
                self.type_class(t.ty, false)
            };
            return Ok(class as i64);
        }
        let (ty, function) = self.discard_operand(
            |c| c.expr(Token::Assign as i64),
            |c| (c.ty, c.ast_acc.and_then(|id| c.expr_fn(id)).is_some()),
        )?;
        self.reject_void_value(ty)?;
        let class = if function {
            TypeClass::Pointer
        } else {
            self.type_class(ty, true)
        };
        Ok(class as i64)
    }

    /// GCC's class of `ty`, no array or function type; `promoted` takes
    /// a `_Bool` or an enumerated type as the `int` it promotes to.
    fn type_class(&self, ty: i64, promoted: bool) -> TypeClass {
        use crate::badc_codegen::types::{enum_id_of, is_vector_ty, is_void_ty, struct_id_of};
        if is_pointer_ty(ty) {
            TypeClass::Pointer
        } else if is_void_ty(ty) {
            TypeClass::Void
        } else if is_vector_ty(&self.structs, ty) {
            TypeClass::Vector
        } else if is_struct_ty(ty) && self.structs[struct_id_of(ty)].is_union {
            TypeClass::Union
        } else if is_struct_ty(ty) {
            TypeClass::Record
        } else if is_floating_scalar(ty) {
            TypeClass::Real
        } else if !promoted && enum_id_of(ty).is_some() {
            TypeClass::Enumeral
        } else if !promoted && strip_unsigned(ty) == Ty::Bool as i64 {
            TypeClass::Boolean
        } else {
            TypeClass::Integer
        }
    }

    /// `FLT_ROUNDS` of `mode`, a value `fegetround` returns: 0 toward zero, 1
    /// to nearest, 2 upward, 3 downward, and -1 for any other.
    fn ast_flt_rounds(&mut self, mode: ExprId) -> ExprId {
        let int = Ty::Int as i64;
        // The target's `<fenv.h>` values, to nearest being 0 on each.
        let (zero, up, down) = if self.target.is_windows() {
            (0x300, 0x200, 0x100)
        } else if self.target.is_aarch64() {
            (0xc0_0000, 0x40_0000, 0x80_0000)
        } else {
            (0xc00, 0x800, 0x400)
        };
        let (set, (sym, slot)) = self.bind_temp(mode, int);
        let mut value = self.ast_node(Expr::IntLit { val: -1, ty: int });
        for (mode, rounds) in [(down, 3), (up, 2), (zero, 0), (0, 1)] {
            let m = self.temp_ident(sym, slot, int);
            let k = self.ast_node(Expr::IntLit { val: mode, ty: int });
            let cond = self.ast_binary(BinOp::Eq, m, k, int);
            let then_e = self.ast_node(Expr::IntLit {
                val: rounds,
                ty: int,
            });
            value = self.ast_node(Expr::Ternary {
                cond,
                then_e,
                else_e: value,
                ty: int,
                elvis: false,
            });
        }
        self.ast_node(Expr::Comma {
            lhs: set,
            rhs: value,
            ty: int,
        })
    }

    fn non_floating_argument(&self, name: &str) -> C5Error {
        let text = format!("non-floating-point argument in call to `{name}`");
        self.compile_err(Code::INVALID_ARGUMENTS, text)
    }

    /// The unqualified type of the real floating type `ty`.
    fn real_floating_ty(&self, ty: i64) -> i64 {
        if is_long_double_ty(ty) {
            long_double_ty()
        } else if strip_unsigned(ty) == Ty::Float as i64 {
            Ty::Float as i64
        } else {
            Ty::Double as i64
        }
    }

    /// The encoding of the real floating type `ty`.
    fn fp_layout(&self, ty: i64) -> FpLayout {
        use crate::badc_codegen::target::LongDoubleKind;
        if strip_unsigned(ty) == Ty::Float as i64 {
            return FpLayout::Single;
        }
        match self.target.long_double() {
            LongDoubleKind::X87 if is_long_double_ty(ty) => FpLayout::X87,
            LongDoubleKind::Binary128 if is_long_double_ty(ty) => FpLayout::Binary128,
            _ => FpLayout::Double,
        }
    }

    /// `((word *)&t)[at / sizeof(word)]` for the temporary `t` of type `ty`.
    fn temp_bytes(&mut self, (sym, slot): (usize, i64), ty: i64, word: i64, at: i64) -> ExprId {
        let t = self.temp_ident(sym, slot, ty);
        let addr = self.ast_node(Expr::Unary {
            op: UnOp::AddrOf,
            child: t,
            ty: add_ptr_level(ty),
        });
        let array = self.ast_node(Expr::Cast {
            child: addr,
            to_ty: add_ptr_level(word),
        });
        let idx = self.ast_node(Expr::IntLit {
            val: at,
            ty: Ty::Long as i64,
        });
        self.ast_node(Expr::Index {
            array,
            idx,
            ty: word,
        })
    }

    fn ast_u64(&mut self, val: i64) -> ExprId {
        let ty = unsigned_ty(Ty::LongLong as i64);
        self.ast_node(Expr::IntLit { val, ty })
    }

    pub(super) fn ast_cast(&mut self, child: ExprId, to_ty: i64) -> ExprId {
        self.ast_node(Expr::Cast { child, to_ty })
    }

    /// The unsigned 64-bit class key of the temporary `t` of real floating
    /// type `ty`, with the least normal and the infinite key: a zero's is 0
    /// and a NaN's is above the infinite one. An x87 encoding with its integer
    /// bit clear under a non-zero exponent is a NaN, a pseudo-denormal normal.
    fn fp_key(&mut self, t: (usize, i64), ty: i64) -> (ExprId, i64, i64) {
        let (u64t, int) = (unsigned_ty(Ty::LongLong as i64), Ty::Int as i64);
        let word = |c: &mut Self, at: i64| c.temp_bytes(t, ty, u64t, at);
        let bin = |c: &mut Self, op: BinOp, a: ExprId, b: ExprId| c.ast_binary(op, a, b, u64t);
        let flag = |c: &mut Self, op: BinOp, a: ExprId, b: ExprId| {
            let f = c.ast_binary(op, a, b, int);
            c.ast_cast(f, u64t)
        };
        match self.fp_layout(ty) {
            FpLayout::Single => {
                let w = self.temp_bytes(t, ty, unsigned_ty(int), 0);
                let w = self.ast_cast(w, u64t);
                let mask = self.ast_u64(0x7fff_ffff);
                (bin(self, BinOp::And, w, mask), 1 << 23, 0xff << 23)
            }
            FpLayout::Double => {
                let w = word(self, 0);
                let mask = self.ast_u64(i64::MAX);
                (bin(self, BinOp::And, w, mask), 1 << 52, 0x7ff << 52)
            }
            FpLayout::Binary128 => {
                let (lo, hi) = (word(self, 0), word(self, 8));
                let mask = self.ast_u64(i64::MAX);
                let high = bin(self, BinOp::And, hi, mask);
                let zero = self.ast_u64(0);
                let low = flag(self, BinOp::Ne, lo, zero);
                (bin(self, BinOp::Or, high, low), 1 << 48, 0x7fff << 48)
            }
            FpLayout::X87 => {
                // `e | (int > nz)` above `(m << 1) != 0`, and bit 63 for `nz > int`.
                let exp = |c: &mut Self| {
                    let se = c.temp_bytes(t, ty, unsigned_ty(Ty::Short as i64), 8);
                    let se = c.ast_cast(se, u64t);
                    let mask = c.ast_u64(0x7fff);
                    c.ast_binary(BinOp::And, se, mask, u64t)
                };
                let int_bit = |c: &mut Self| {
                    let m = c.temp_bytes(t, ty, u64t, 0);
                    let at = c.ast_u64(63);
                    c.ast_binary(BinOp::Shru, m, at, u64t)
                };
                let nonzero = |c: &mut Self, e: ExprId| {
                    let zero = c.ast_u64(0);
                    let f = c.ast_binary(BinOp::Ne, e, zero, int);
                    c.ast_cast(f, u64t)
                };
                let (e, i, nz) = (exp(self), int_bit(self), exp(self));
                let nz = nonzero(self, nz);
                let pseudo_denormal = flag(self, BinOp::Ugt, i, nz);
                let e = bin(self, BinOp::Or, e, pseudo_denormal);
                let at = self.ast_u64(48);
                let high = bin(self, BinOp::Shl, e, at);
                let m = word(self, 0);
                let one = self.ast_u64(1);
                let frac = bin(self, BinOp::Shl, m, one);
                let frac = nonzero(self, frac);
                let (i, nz) = (int_bit(self), exp(self));
                let nz = nonzero(self, nz);
                let invalid = flag(self, BinOp::Ugt, nz, i);
                let at = self.ast_u64(63);
                let invalid = bin(self, BinOp::Shl, invalid, at);
                let key = bin(self, BinOp::Or, high, frac);
                (bin(self, BinOp::Or, key, invalid), 1 << 48, 0x7fff << 48)
            }
        }
    }

    /// The sign bit of the temporary `t` of real floating type `ty`, as an `int`.
    fn fp_sign(&mut self, t: (usize, i64), ty: i64) -> ExprId {
        let (word, at, top) = match self.fp_layout(ty) {
            FpLayout::Single => (unsigned_ty(Ty::Int as i64), 0, 31),
            FpLayout::Double => (unsigned_ty(Ty::LongLong as i64), 0, 63),
            FpLayout::Binary128 => (unsigned_ty(Ty::LongLong as i64), 8, 63),
            FpLayout::X87 => (unsigned_ty(Ty::Short as i64), 8, 15),
        };
        let u64t = unsigned_ty(Ty::LongLong as i64);
        let w = self.temp_bytes(t, ty, word, at);
        let w = self.ast_cast(w, u64t);
        let top = self.ast_u64(top);
        let bit = self.ast_binary(BinOp::Shru, w, top, u64t);
        self.ast_cast(bit, Ty::Int as i64)
    }

    /// `test` of `x`, of real floating type `ty`, as an `int`.
    fn ast_fp_test(&mut self, test: FpTest, x: ExprId, ty: i64) -> ExprId {
        let int = Ty::Int as i64;
        let (set, t) = self.bind_temp(x, ty);
        let value = if test == FpTest::SignBit {
            self.fp_sign(t, ty)
        } else {
            let (key, min, inf) = self.fp_key(t, ty);
            let (op, key, bound) = match test {
                FpTest::Nan => (BinOp::Ugt, key, inf),
                FpTest::Inf | FpTest::InfSign => (BinOp::Eq, key, inf),
                FpTest::Finite => (BinOp::Ult, key, inf),
                FpTest::Normal | FpTest::SignBit => {
                    let least = self.ast_u64(min);
                    let u64t = unsigned_ty(Ty::LongLong as i64);
                    let above = self.ast_binary(BinOp::Sub, key, least, u64t);
                    (BinOp::Ult, above, inf - min)
                }
            };
            let bound = self.ast_u64(bound);
            let holds = self.ast_binary(op, key, bound, int);
            if test == FpTest::InfSign {
                // `holds * (1 - 2 * sign)`
                let sign = self.fp_sign(t, ty);
                let one = self.ast_node(Expr::IntLit { val: 1, ty: int });
                let twice = self.ast_binary(BinOp::Shl, sign, one, int);
                let one = self.ast_node(Expr::IntLit { val: 1, ty: int });
                let unit = self.ast_binary(BinOp::Sub, one, twice, int);
                self.ast_binary(BinOp::Mul, holds, unit, int)
            } else {
                holds
            }
        };
        self.ast_node(Expr::Comma {
            lhs: set,
            rhs: value,
            ty: int,
        })
    }

    /// `fpclassify` of `x`, of real floating type `ty`: the one of `classes`
    /// naming its class.
    fn ast_fp_classify(&mut self, classes: [i64; 5], x: ExprId, ty: i64) -> ExprId {
        let (int, u64t) = (Ty::Int as i64, unsigned_ty(Ty::LongLong as i64));
        let (set, t) = self.bind_temp(x, ty);
        let (key, min, inf) = self.fp_key(t, ty);
        let (set_key, (sym, slot)) = self.bind_temp(key, u64t);
        let tests = [
            (BinOp::Ugt, inf),
            (BinOp::Eq, inf),
            (BinOp::Uge, min),
            (BinOp::Ne, 0),
        ];
        let mut value = self.ast_node(Expr::IntLit {
            val: classes[4],
            ty: int,
        });
        for (&(op, bound), &class) in tests.iter().zip(&classes).rev() {
            let key = self.temp_ident(sym, slot, u64t);
            let bound = self.ast_u64(bound);
            let cond = self.ast_binary(op, key, bound, int);
            let then_e = self.ast_node(Expr::IntLit {
                val: class,
                ty: int,
            });
            value = self.ast_node(Expr::Ternary {
                cond,
                then_e,
                else_e: value,
                ty: int,
                elvis: false,
            });
        }
        let value = self.ast_node(Expr::Comma {
            lhs: set_key,
            rhs: value,
            ty: int,
        });
        self.ast_node(Expr::Comma {
            lhs: set,
            rhs: value,
            ty: int,
        })
    }

    /// `|x|` for `x` of signed integer type `ty`, evaluated once: `(x ^ m) -
    /// m`, `m` the sign spread across the width, in the unsigned type so the
    /// most negative value wraps.
    fn ast_int_abs(&mut self, x: ExprId, ty: i64) -> ExprId {
        let unsigned = unsigned_ty(ty);
        let (set, (sym, slot)) = self.bind_temp(x, ty);
        let width = self.size_of_type(ty) as i64 * 8;
        let mut sign = || {
            let t = self.temp_ident(sym, slot, ty);
            let top = self.ast_node(Expr::IntLit {
                val: width - 1,
                ty: Ty::Int as i64,
            });
            let m = self.ast_binary(BinOp::Shr, t, top, ty);
            self.ast_node(Expr::Cast {
                child: m,
                to_ty: unsigned,
            })
        };
        let (m, m2) = (sign(), sign());
        let t = self.temp_ident(sym, slot, ty);
        let t = self.ast_node(Expr::Cast {
            child: t,
            to_ty: unsigned,
        });
        let flipped = self.ast_binary(BinOp::Xor, t, m, unsigned);
        let magnitude = self.ast_binary(BinOp::Sub, flipped, m2, unsigned);
        let value = self.ast_node(Expr::Cast {
            child: magnitude,
            to_ty: ty,
        });
        self.ast_node(Expr::Comma {
            lhs: set,
            rhs: value,
            ty,
        })
    }

    /// `x` of real floating type `ty` with its sign clear; `long double`
    /// values are `double`s.
    fn ast_fp_abs(&mut self, x: ExprId, ty: i64) -> ExprId {
        use crate::badc_codegen::op::Intrinsic;
        let float = Ty::Float as i64;
        let wide = is_long_double_ty(ty) && self.target.long_double().computes_wide();
        let (kind, op_ty) = if ty == float {
            (Intrinsic::Fabsf, float)
        } else if wide {
            (Intrinsic::Fabs, ty)
        } else {
            (Intrinsic::Fabs, Ty::Double as i64)
        };
        let arg = if ty == op_ty {
            x
        } else {
            self.ast_node(Expr::Cast {
                child: x,
                to_ty: op_ty,
            })
        };
        let value = self.ast_node(Expr::Intrinsic {
            kind: kind as i64,
            args: alloc::vec![arg],
            ty: op_ty,
        });
        if ty == op_ty {
            value
        } else {
            self.ast_node(Expr::Cast {
                child: value,
                to_ty: ty,
            })
        }
    }

    pub(super) fn ast_node(&mut self, e: Expr) -> ExprId {
        let pos = self.ast_src_pos();
        self.ast.push_expr(e, pos)
    }

    pub(super) fn ast_binary(&mut self, op: BinOp, lhs: ExprId, rhs: ExprId, ty: i64) -> ExprId {
        self.ast_node(Expr::Binary { op, lhs, rhs, ty })
    }

    /// `value` of type `ty` after a non-constant `effect` is evaluated.
    fn ast_after(&mut self, effect: ExprId, value: ExprId, ty: i64) -> ExprId {
        if self.expr_const_int(effect).is_some() {
            return value;
        }
        self.ast_node(Expr::Comma {
            lhs: effect,
            rhs: value,
            ty,
        })
    }

    /// Fold a value builtin's call at the cursor in a constant expression;
    /// `None`, the cursor unmoved, for anything else.
    pub(super) fn try_fold_value_builtin(&mut self) -> Result<Option<ConstVal>, C5Error> {
        if self.lex.tk != Token::Id {
            return Ok(None);
        }
        let name = self.symbols[self.lex.curr_id_idx].name.clone();
        // A hint has no value to fold.
        let Some(kind) = ValueBuiltin::of(&name).filter(|k| {
            !matches!(
                k,
                ValueBuiltin::Prefetch | ValueBuiltin::Assume | ValueBuiltin::FltRounds
            )
        }) else {
            return Ok(None);
        };
        let snap = self.lex.snapshot();
        self.next()?;
        if self.lex.tk != '(' {
            self.restore_lex(snap);
            return Ok(None);
        }
        self.next()?;
        let (params, required) = self.value_builtin_params(kind);
        if let ValueBuiltin::Compare(op) = kind {
            return self
                .fold_relation_builtin(op, &name, (&params, required))
                .map(Some);
        }
        let args = self.builtin_operands(&name, (&params, required), |c, pos, param| {
            c.fold_builtin_operand(&name, pos, param)
        })?;
        let classify = |c: &Self, f: fn(i32) -> i32| -> Result<ConstVal, C5Error> {
            let v = c.require_integer_const(args[0])?.as_i128() as i32;
            Ok(ConstVal::Int {
                val: i128::from(f(v)),
                ty: Ty::Int as i64,
                enumeration: None,
            })
        };
        let floating = |c: &Self, v: &ConstVal| match *v {
            ConstVal::Float { val, ty } => Ok((val, float_format(ty, c.ld_format()))),
            _ => Err(c.non_floating_argument(&name)),
        };
        Ok(Some(match kind {
            ValueBuiltin::Expect | ValueBuiltin::Nan(..) => args[0],
            ValueBuiltin::Classify(test, _) => {
                let (val, fmt) = floating(self, &args[0])?;
                ConstVal::Int {
                    val: i128::from(fp_test(test, val, fmt)),
                    ty: Ty::Int as i64,
                    enumeration: None,
                }
            }
            ValueBuiltin::FpClassify => {
                let (val, fmt) = floating(self, &args[5])?;
                args[fp_class(val, fmt) as usize]
            }
            ValueBuiltin::ClassifyType => args[0],
            ValueBuiltin::Assume | ValueBuiltin::FltRounds => unreachable!("no value folds"),
            ValueBuiltin::AssumeAligned | ValueBuiltin::ReturnAddr | ValueBuiltin::Prefetch => {
                self.const_void_pointer(args[0])
            }
            ValueBuiltin::Inf(ty) => ConstVal::Float {
                val: F128::INFINITY,
                ty,
            },
            ValueBuiltin::IsDigit => classify(self, |c| {
                i32::from((c as u32).wrapping_sub(u32::from(b'0')) < 10)
            })?,
            ValueBuiltin::IsAscii => classify(self, |c| i32::from(c & !0x7f == 0))?,
            ValueBuiltin::ToAscii => classify(self, |c| c & 0x7f)?,
            ValueBuiltin::Compare(_) => unreachable!("folded above"),
            ValueBuiltin::Abs(t) => {
                let ty = self.abs_operand_ty(t);
                let v = self.require_integer_const(args[0])?.as_i128();
                let val = if self.size_of_type(ty) == 4 {
                    i128::from((v as i32).wrapping_abs())
                } else {
                    i128::from((v as i64).wrapping_abs())
                };
                ConstVal::Int {
                    val,
                    ty,
                    enumeration: None,
                }
            }
            ValueBuiltin::FAbs(ty) => match args[0] {
                ConstVal::Float { val, .. } => ConstVal::Float { val: val.abs(), ty },
                _ => {
                    let text = format!("argument 1 of `{name}` is not an arithmetic constant");
                    return Err(self.compile_err(Code::INVALID_ARGUMENTS, text));
                }
            },
            ValueBuiltin::Exp10(ty) => match args[0] {
                ConstVal::Float { val, .. } => {
                    let val = val.to_f64();
                    let out = if ty == Ty::Float as i64 {
                        f64::from(crate::math::powf(10.0, val as f32))
                    } else {
                        crate::math::pow(10.0, val)
                    };
                    ConstVal::from_f64(out, ty, self.ld_format())
                }
                _ => {
                    let text = format!("argument 1 of `{name}` is not an arithmetic constant");
                    return Err(self.compile_err(Code::INVALID_ARGUMENTS, text));
                }
            },
        }))
    }

    /// The common real floating type of a comparison builtin's operands,
    /// after the usual arithmetic conversions (C99 6.3.1.8). Both must be
    /// arithmetic and one floating.
    fn relation_common_ty(&self, name: &str, a: i64, b: i64) -> Result<i64, C5Error> {
        use crate::badc_codegen::types::{is_floating_scalar, is_integer_scalar_ty};
        let arithmetic = |t: i64| is_floating_scalar(t) || is_integer_scalar_ty(t);
        if !(arithmetic(a) && arithmetic(b)) || !(is_floating_scalar(a) || is_floating_scalar(b)) {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("non-floating-point arguments in call to `{name}`"),
            ));
        }
        Ok(crate::badc_codegen::types::fp_result_ty(a, b))
    }

    /// A call to a C99 7.12.14 comparison builtin, the `(` consumed: each
    /// operand converted to the pair's common type, then compared by `op`.
    fn parse_relation_builtin(
        &mut self,
        op: BinOp,
        name: &str,
        params: (&[Param], usize),
    ) -> Result<(), C5Error> {
        let args = self.builtin_operands(name, params, |c, pos, _| {
            c.expr(Token::Assign as i64)?;
            c.reject_void_value(c.ty)?;
            let ty = c.ty;
            let value = c.ast_acc.take().ok_or_else(|| {
                let text = format!("argument {} of `{name}` has no value", pos + 1);
                c.compile_err(Code::INVALID_ARGUMENTS, text)
            })?;
            Ok((value, ty))
        })?;
        let [(a, a_ty), (b, b_ty)] = args[..] else {
            unreachable!("`{name}` takes two operands")
        };
        let ty = self.relation_common_ty(name, a_ty, b_ty)?;
        let convert = |c: &mut Self, v: ExprId, from: i64| {
            if from == ty {
                v
            } else {
                c.ast_node(Expr::Cast {
                    child: v,
                    to_ty: ty,
                })
            }
        };
        let (a, b) = (convert(self, a, a_ty), convert(self, b, b_ty));
        self.mark_emit_other();
        let int = Ty::Int as i64;
        let value = self.ast_binary(op, a, b, int);
        self.drop_operand_array_decay();
        self.ast_acc = Some(value);
        self.ty = int;
        Ok(())
    }

    /// A comparison builtin in a constant expression, the `(` consumed:
    /// the `int` result of `op` over the converted operands.
    fn fold_relation_builtin(
        &mut self,
        op: BinOp,
        name: &str,
        params: (&[Param], usize),
    ) -> Result<ConstVal, C5Error> {
        let args = self.builtin_operands(name, params, |c, _, _| c.parse_const_expr_cond_val())?;
        let [a, b] = args[..] else {
            unreachable!("`{name}` takes two operands")
        };
        let ty_of = |v: &ConstVal| match *v {
            ConstVal::Float { ty, .. } | ConstVal::Int { ty, .. } => Some(ty),
            _ => None,
        };
        let (Some(a_ty), Some(b_ty)) = (ty_of(&a), ty_of(&b)) else {
            return Err(self.compile_err(
                Code::INVALID_ARGUMENTS,
                format!("non-floating-point arguments in call to `{name}`"),
            ));
        };
        let ty = self.relation_common_ty(name, a_ty, b_ty)?;
        let (x, y) = (
            self.const_convert(a, ty).as_f128(),
            self.const_convert(b, ty).as_f128(),
        );
        use core::cmp::Ordering::{Equal, Greater, Less};
        let order = x.compare(y);
        let holds = match op {
            BinOp::FgtQuiet => order == Some(Greater),
            BinOp::FgeQuiet => matches!(order, Some(Greater | Equal)),
            BinOp::FltQuiet => order == Some(Less),
            BinOp::FleQuiet => matches!(order, Some(Less | Equal)),
            BinOp::Fone => matches!(order, Some(Less | Greater)),
            _ => order.is_none(),
        };
        Ok(ConstVal::Int {
            val: i128::from(holds),
            ty: Ty::Int as i64,
            enumeration: None,
        })
    }

    fn fold_builtin_operand(
        &mut self,
        name: &str,
        pos: usize,
        param: Param,
    ) -> Result<ConstVal, C5Error> {
        let int = |v: i64| ConstVal::Int {
            val: i128::from(v),
            ty: Ty::Int as i64,
            enumeration: None,
        };
        match param {
            Param::Value(ty) => {
                let v = self.parse_const_expr_cond_val()?;
                Ok(if is_pointer_ty(ty) {
                    v
                } else {
                    self.const_convert(v, ty)
                })
            }
            Param::Constant(max) => self.builtin_constant(name, pos, max).map(int),
            Param::Int => self
                .builtin_int_constant(name, pos)
                .map(|v| int(v as i32 as i64)),
            Param::TypeClass => self.parse_type_class().map(int),
            Param::Unevaluated => unreachable!("no value folds"),
            Param::Floating(ty) => {
                let v = self.parse_const_expr_cond_val()?;
                let v = match ty {
                    Some(ty) => self.const_convert(v, ty),
                    None => v,
                };
                match v {
                    ConstVal::Float { .. } => Ok(v),
                    _ => Err(self.non_floating_argument(name)),
                }
            }
            Param::Payload(ty, signaling) => {
                let fmt = float_format(ty, self.ld_format());
                let value = match self.try_take_narrow_string_literal()? {
                    Some((start, len)) => {
                        let text = &self.data[start..start + len];
                        let end = text.iter().position(|&b| b == 0).unwrap_or(len);
                        let value = nan_value(&text[..end], fmt, signaling);
                        self.truncate_data(start);
                        value
                    }
                    None => None,
                };
                let Some(value) = value else {
                    let text = format!("`{name}` is constant only for a literal spelling a number");
                    return Err(self.compile_err(Code::CONSTANT_EXPRESSION, text));
                };
                Ok(ConstVal::float(value, ty, self.ld_format()))
            }
        }
    }

    /// `v` converted to `void *`: a symbol's address keeps its relocation.
    fn const_void_pointer(&self, v: ConstVal) -> ConstVal {
        let ty = void_ptr_ty();
        match v {
            ConstVal::Addr(mut a) if a.root.is_symbolic() => {
                a.ty = ty;
                a.function = false;
                a.pointee = Some(void_ty());
                a.elem_size = 1;
                ConstVal::Addr(a)
            }
            v => self.const_pointer_of(v.as_i128(), ty, false),
        }
    }
}
