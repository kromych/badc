//! ABI classification for a variadic argument read from a va_list.

use super::abi_classify::{AggClass, RegClass, arg_align, classify_aggregate, register_slots};
use crate::badc_codegen::ir::AggDesc;
use crate::badc_codegen::op::VaArgDesc;
use crate::badc_codegen::target::{CallConv, Target};

impl VaArgDesc {
    pub fn new(size: u32, kind: u8, align: u32) -> Self {
        Self {
            size,
            kind,
            align,
            by_ref: false,
            elements: 0,
            eightbytes: 0,
            list: None,
        }
    }

    /// Classify the argument and indicate whether the backend gathers
    /// pieces from separate register save slots into a temporary.
    pub fn aggregate(agg: &AggDesc, target: Target, wasm_by_ref: bool) -> (Self, bool) {
        let abi_obj = target.abi();
        let row = target.abi_row(CallConv::Target);
        let by_ref = match row {
            Target::ElfAarch64(_) | Target::MacOSAarch64 => {
                agg.size > 16 && agg.homogeneous.is_none()
            }
            Target::PeAarch64(_) => agg.size > 16,
            Target::PeX64(_) => !matches!(agg.size, 1 | 2 | 4 | 8),
            Target::ElfX64(_) => false,
            Target::Wasm32 | Target::Wasm32Wasi | Target::Wasm64 | Target::Wasm64Wasi => {
                wasm_by_ref
            }
        };
        let slot_align = abi_obj.stack_arg_align(arg_align(agg.align, agg.member_align, abi_obj));
        if by_ref {
            let mut d = VaArgDesc::new(agg.size, VaArgDesc::INT, 8);
            d.by_ref = true;
            return (d, false);
        }
        if abi_obj.aarch64_host_variadic()
            && let Some(hfa) = agg.homogeneous
        {
            let mut d = VaArgDesc::new(agg.size, VaArgDesc::HOMOGENEOUS, slot_align);
            d.elements = hfa.count() as u8;
            return (d, true);
        }
        if abi_obj.sysv_host_variadic() {
            let AggClass::Regs(classes) = classify_aggregate(agg, abi_obj, false) else {
                return (
                    VaArgDesc::new(agg.size, VaArgDesc::MEMORY, slot_align),
                    false,
                );
            };
            return match classes.as_slice() {
                [RegClass::Sse] => (
                    VaArgDesc::new(agg.size, VaArgDesc::FLOAT, slot_align),
                    false,
                ),
                [RegClass::Vector] => (
                    VaArgDesc::new(agg.size, VaArgDesc::VECTOR, slot_align),
                    false,
                ),
                [RegClass::Vector256] => (
                    VaArgDesc::new(agg.size, VaArgDesc::MEMORY, slot_align),
                    false,
                ),
                c if c.iter().all(|c| *c == RegClass::Integer)
                    && c.len() == agg.size.div_ceil(8) as usize =>
                {
                    (VaArgDesc::new(agg.size, VaArgDesc::INT, slot_align), false)
                }
                _ => {
                    let codes = register_slots(&classes).fold(0u8, |codes, (class, off)| {
                        let k = 2 * (off / 8);
                        codes
                            | match class {
                                RegClass::Integer => VaArgDesc::EB_INTEGER << k,
                                RegClass::Sse => VaArgDesc::EB_SSE << k,
                                RegClass::Vector => {
                                    (VaArgDesc::EB_SSE << k) | (VaArgDesc::EB_SSEUP << (k + 2))
                                }
                                _ => 0,
                            }
                    });
                    let mut d = VaArgDesc::new(agg.size, VaArgDesc::EIGHTBYTES, slot_align);
                    d.eightbytes = codes;
                    (d, true)
                }
            };
        }
        (VaArgDesc::new(agg.size, VaArgDesc::INT, slot_align), false)
    }
}
