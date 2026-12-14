//! WebAssembly 2.0 128-bit SIMD operation table (`0xFD` prefix).

use super::simd::{Cvt, Form, Ret, Sem, SimdOp};

const fn row(
    name: &'static str,
    mnem: &'static str,
    form: Form,
    ret: Ret,
    sem: Sem,
) -> SimdOp {
    SimdOp {
        name,
        mnem,
        form,
        ret,
        sem,
        int_width: 0,
        bytes: 16,
    }
}

pub(crate) const OPS: &[SimdOp] = &[
    row("wasm_i8x16_shl", "i8x16.shl", Form::Shift, Ret::V16qi, Sem::Shl(1)),
    row("wasm_i8x16_shr_s", "i8x16.shr_s", Form::Shift, Ret::V16qi, Sem::Sar(1)),
    row("wasm_i8x16_shr_u", "i8x16.shr_u", Form::Shift, Ret::V16qi, Sem::Shr(1)),
    row("wasm_i16x8_shl", "i16x8.shl", Form::Shift, Ret::V8hi, Sem::Shl(2)),
    row("wasm_i16x8_shr_s", "i16x8.shr_s", Form::Shift, Ret::V8hi, Sem::Sar(2)),
    row("wasm_i16x8_shr_u", "i16x8.shr_u", Form::Shift, Ret::V8hi, Sem::Shr(2)),
    row("wasm_i32x4_shl", "i32x4.shl", Form::Shift, Ret::V4si, Sem::Shl(4)),
    row("wasm_i32x4_shr_s", "i32x4.shr_s", Form::Shift, Ret::V4si, Sem::Sar(4)),
    row("wasm_i32x4_shr_u", "i32x4.shr_u", Form::Shift, Ret::V4si, Sem::Shr(4)),
    row("wasm_i64x2_shl", "i64x2.shl", Form::Shift, Ret::V2di, Sem::Shl(8)),
    row("wasm_i64x2_shr_s", "i64x2.shr_s", Form::Shift, Ret::V2di, Sem::Sar(8)),
    row("wasm_i64x2_shr_u", "i64x2.shr_u", Form::Shift, Ret::V2di, Sem::Shr(8)),
    row("wasm_i8x16_neg", "i8x16.neg", Form::V, Ret::V16qi, Sem::Neg(1)),
    row("wasm_i16x8_neg", "i16x8.neg", Form::V, Ret::V8hi, Sem::Neg(2)),
    row("wasm_i32x4_neg", "i32x4.neg", Form::V, Ret::V4si, Sem::Neg(4)),
    row("wasm_i64x2_neg", "i64x2.neg", Form::V, Ret::V2di, Sem::Neg(8)),
    row("wasm_f32x4_neg", "f32x4.neg", Form::V, Ret::V4sf, Sem::FNeg(4)),
    row("wasm_f64x2_neg", "f64x2.neg", Form::V, Ret::V2df, Sem::FNeg(8)),
    row("wasm_v128_not", "v128.not", Form::V, Ret::V16qi, Sem::Not),
    row("wasm_i8x16_eq", "i8x16.eq", Form::Vv, Ret::V16qi, Sem::CmpEq(1)),
    row("wasm_i16x8_eq", "i16x8.eq", Form::Vv, Ret::V8hi, Sem::CmpEq(2)),
    row("wasm_i32x4_eq", "i32x4.eq", Form::Vv, Ret::V4si, Sem::CmpEq(4)),
    row("wasm_i64x2_eq", "i64x2.eq", Form::Vv, Ret::V2di, Sem::CmpEq(8)),
    row("wasm_i8x16_gt_s", "i8x16.gt_s", Form::Vv, Ret::V16qi, Sem::CmpGt(1)),
    row("wasm_i16x8_gt_s", "i16x8.gt_s", Form::Vv, Ret::V8hi, Sem::CmpGt(2)),
    row("wasm_i32x4_gt_s", "i32x4.gt_s", Form::Vv, Ret::V4si, Sem::CmpGt(4)),
    row("wasm_i64x2_gt_s", "i64x2.gt_s", Form::Vv, Ret::V2di, Sem::CmpGt(8)),
    row("wasm_i8x16_ge_s", "i8x16.ge_s", Form::Vv, Ret::V16qi, Sem::CmpGe(1)),
    row("wasm_i16x8_ge_s", "i16x8.ge_s", Form::Vv, Ret::V8hi, Sem::CmpGe(2)),
    row("wasm_i32x4_ge_s", "i32x4.ge_s", Form::Vv, Ret::V4si, Sem::CmpGe(4)),
    row("wasm_i64x2_ge_s", "i64x2.ge_s", Form::Vv, Ret::V2di, Sem::CmpGe(8)),
    row("wasm_i8x16_gt_u", "i8x16.gt_u", Form::Vv, Ret::V16qi, Sem::CmpHi(1)),
    row("wasm_i16x8_gt_u", "i16x8.gt_u", Form::Vv, Ret::V8hi, Sem::CmpHi(2)),
    row("wasm_i32x4_gt_u", "i32x4.gt_u", Form::Vv, Ret::V4si, Sem::CmpHi(4)),
    row("wasm_i8x16_ge_u", "i8x16.ge_u", Form::Vv, Ret::V16qi, Sem::CmpHs(1)),
    row("wasm_i16x8_ge_u", "i16x8.ge_u", Form::Vv, Ret::V8hi, Sem::CmpHs(2)),
    row("wasm_i32x4_ge_u", "i32x4.ge_u", Form::Vv, Ret::V4si, Sem::CmpHs(4)),
    row("wasm_f32x4_eq", "f32x4.eq", Form::Vv, Ret::V4si, Sem::FloatRel(4, 0)),
    row("wasm_f32x4_ge", "f32x4.ge", Form::Vv, Ret::V4si, Sem::FloatRel(4, 13)),
    row("wasm_f32x4_gt", "f32x4.gt", Form::Vv, Ret::V4si, Sem::FloatRel(4, 14)),
    row("wasm_f64x2_eq", "f64x2.eq", Form::Vv, Ret::V2di, Sem::FloatRel(8, 0)),
    row("wasm_f64x2_ge", "f64x2.ge", Form::Vv, Ret::V2di, Sem::FloatRel(8, 13)),
    row("wasm_f64x2_gt", "f64x2.gt", Form::Vv, Ret::V2di, Sem::FloatRel(8, 14)),
    row("wasm_v128_bitselect", "v128.bitselect", Form::Vvv, Ret::V16qi, Sem::BitSelect),
    row(
        "wasm_f32x4_convert_i32x4_s",
        "f32x4.convert_i32x4_s",
        Form::V,
        Ret::V4sf,
        Sem::Convert(Cvt::IntToSingle),
    ),
    row(
        "wasm_f64x2_convert_low_i32x4_s",
        "f64x2.convert_low_i32x4_s",
        Form::V,
        Ret::V2df,
        Sem::Convert(Cvt::IntToDouble),
    ),
    row("wasm_shr_bytes", "wasm.shr_bytes", Form::Shift, Ret::V16qi, Sem::ShrBytes),
    row("wasm_i64x2_mul", "i64x2.mul", Form::Vv, Ret::V2di, Sem::MulLo(8)),
    row(
        "wasm_i16x8_extadd_pairwise_i8x16_u",
        "i16x8.extadd_pairwise_i8x16_u",
        Form::V,
        Ret::V8hi,
        Sem::PairAddLong(1, false),
    ),
    row(
        "wasm_i32x4_extadd_pairwise_i16x8_u",
        "i32x4.extadd_pairwise_i16x8_u",
        Form::V,
        Ret::V4si,
        Sem::PairAddLong(2, false),
    ),
    row(
        "wasm_i64x2_pair_add_long_acc_u32",
        "wasm.pair_add_long_acc_u32",
        Form::Vv,
        Ret::V2di,
        Sem::PairAddLongAcc(4, false),
    ),
];

pub(crate) fn get(idx: usize) -> &'static SimdOp {
    &OPS[idx]
}
