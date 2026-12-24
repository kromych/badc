//! Operations on the 16-byte images of x87 extended and binary128 values.

use super::build::SsaBuilder;
use crate::badc_codegen::ir::{BinOp, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::softfloat::Format;

impl SsaBuilder {
    pub(crate) fn store_wide_float(&mut self, at: ValueId, image: u128) {
        let lo = self.imm(image as i64);
        self.store(at, lo, StoreKind::I64);
        let hi = self.imm((image >> 64) as i64);
        let p = self.binop_imm(BinOp::Add, at, 8);
        self.store(p, hi, StoreKind::I64);
    }

    /// Clear or flip the sign of the value at `at` in its own format.
    pub(crate) fn change_float_sign(&mut self, at: ValueId, fmt: Format, abs: bool) {
        let sign = if fmt == Format::F80 { 0x8000 } else { i64::MIN };
        let p = self.binop_imm(BinOp::Add, at, 8);
        let hi = self.load(p, LoadKind::I64);
        let hi = if abs {
            self.binop_imm(BinOp::And, hi, !sign)
        } else {
            self.binop_imm(BinOp::Xor, hi, sign)
        };
        self.store(p, hi, StoreKind::I64);
    }
}

/// The libgcc routine by its binary128 name and, for a comparison, the
/// relation of its result to zero that makes the comparison true.
pub(crate) fn routine(op: BinOp) -> (&'static str, Option<BinOp>) {
    match op {
        BinOp::Fadd | BinOp::Add => ("__addtf3", None),
        BinOp::Fsub | BinOp::Sub => ("__subtf3", None),
        // A product is not contracted: each routine rounds once.
        BinOp::Fmul | BinOp::FmulContractible | BinOp::Mul => ("__multf3", None),
        BinOp::Fdiv | BinOp::Div => ("__divtf3", None),
        BinOp::Feq | BinOp::Eq => ("__eqtf2", Some(BinOp::Eq)),
        BinOp::Fne | BinOp::Ne => ("__netf2", Some(BinOp::Ne)),
        BinOp::Flt | BinOp::Lt => ("__lttf2", Some(BinOp::Lt)),
        BinOp::Fle | BinOp::Le => ("__letf2", Some(BinOp::Le)),
        BinOp::Fgt | BinOp::Gt => ("__gttf2", Some(BinOp::Gt)),
        BinOp::Fge | BinOp::Ge => ("__getf2", Some(BinOp::Ge)),
        BinOp::Funo => ("__unordtf2", Some(BinOp::Ne)),
        _ => unreachable!("no `long double` operator {op:?}"),
    }
}
