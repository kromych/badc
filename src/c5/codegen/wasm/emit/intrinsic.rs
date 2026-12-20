//! Compiler-builtin intrinsic lowering for WebAssembly (`alloca`, `va_*`,
//! floating-point math, traps, frame/stack pointers, and fences).

use super::FuncEmitter;
use crate::c5::codegen::wasm::abi::va_arg_wasm_layout;
use crate::c5::codegen::wasm::encode::{MemArg, ValType, op};
use crate::c5::error::C5Error;
use crate::c5::ir::{Inst, ValueId};
use crate::c5::op::{Intrinsic, VaArgDesc};

impl<'p, 'a, 'm> FuncEmitter<'p, 'a, 'm> {
    pub(crate) fn emit_intrinsic(
        &mut self,
        v: ValueId,
        kind: i64,
        args: &[ValueId],
    ) -> Result<(), C5Error> {
        let Some(intr) = Intrinsic::from_i64(kind) else {
            return Err(self.unsupported("unknown intrinsic"));
        };
        match intr {
            Intrinsic::Alloca => {
                // Bump `$__stack_pointer` down by `(n + 15) & !15` and return new SP.
                let sz = self.scratch_i32(0);
                self.emit_i32(args[0]);
                self.enc.i32_const(15);
                self.enc.op(op::I32_ADD);
                self.enc.i32_const(-16);
                self.enc.op(op::I32_AND);
                self.enc.local_set(sz);

                self.emit_sp_get();
                self.enc.local_get(sz);
                self.enc.op(op::I32_SUB);
                self.enc.local_tee(sz);
                self.emit_sp_set();

                self.enc.local_get(sz);
                if self.val_type(v) == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_U);
                }
                self.store_dst(v);
            }
            Intrinsic::AllocaSave => {
                self.emit_sp_get();
                if self.val_type(v) == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_U);
                }
                self.store_dst(v);
            }
            Intrinsic::AllocaRestore => {
                self.emit_i32(args[0]);
                self.emit_sp_set();
            }
            Intrinsic::VaStart => {
                let va_param = self
                    .abi
                    .varargs_wasm_param
                    .ok_or_else(|| C5Error::internal("wasm: VaStart in non-variadic function"))?;
                self.emit_addr(args[0]);
                self.enc.local_get(va_param);
                self.enc.i32_store(MemArg::new(2, 0));
            }
            Intrinsic::VaEnd => {}
            Intrinsic::VaCopy => {
                self.emit_addr(args[0]);
                self.emit_addr(args[1]);
                self.enc.i32_load(MemArg::new(2, 0));
                self.enc.i32_store(MemArg::new(2, 0));
            }
            Intrinsic::VaArg => {
                let raw_desc = match args.get(1).and_then(|&id| self.func.insts.get(id as usize)) {
                    Some(Inst::Imm(d)) => *d,
                    _ => 0,
                };
                let desc = VaArgDesc::unpack(raw_desc);
                let layout = va_arg_wasm_layout(desc);
                if layout.is_empty {
                    self.emit_addr(args[0]);
                    if self.val_type(v) == ValType::I64 {
                        self.enc.op(op::I64_EXTEND_I32_U);
                    }
                    self.store_dst(v);
                    return Ok(());
                }
                let ap_ptr = self.scratch_i32(0);
                let slot_ptr = self.scratch_i32(1);

                self.emit_addr(args[0]);
                self.enc.local_tee(ap_ptr);
                self.enc.i32_load(MemArg::new(2, 0));
                if layout.align > 4 {
                    self.enc.i32_const((layout.align - 1) as i32);
                    self.enc.op(op::I32_ADD);
                    self.enc.i32_const(-(layout.align as i32));
                    self.enc.op(op::I32_AND);
                }
                self.enc.local_set(slot_ptr);

                // Advance `*ap = slot_ptr + stride`.
                self.enc.local_get(ap_ptr);
                self.enc.local_get(slot_ptr);
                self.enc.i32_const(layout.stride as i32);
                self.enc.op(op::I32_ADD);
                self.enc.i32_store(MemArg::new(2, 0));

                // Yield either the dereferenced indirect pointer (`by_ref`) or `slot_ptr`.
                self.enc.local_get(slot_ptr);
                if layout.by_ref {
                    self.enc.i32_load(MemArg::new(2, 0));
                }
                if self.val_type(v) == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_U);
                }
                self.store_dst(v);
            }
            Intrinsic::Trap => {
                self.enc.unreachable();
            }
            Intrinsic::Sqrt => {
                self.emit_val_as(args[0], ValType::F64);
                self.enc.op(op::F64_SQRT);
                self.store_dst(v);
            }
            Intrinsic::Sqrtf => {
                self.emit_val_as(args[0], ValType::F32);
                self.enc.op(op::F32_SQRT);
                self.store_dst(v);
            }
            Intrinsic::Fabs => {
                self.emit_val_as(args[0], ValType::F64);
                self.enc.op(op::F64_ABS);
                self.store_dst(v);
            }
            Intrinsic::Fabsf => {
                self.emit_val_as(args[0], ValType::F32);
                self.enc.op(op::F32_ABS);
                self.store_dst(v);
            }
            Intrinsic::Floor => {
                self.emit_val_as(args[0], ValType::F64);
                self.enc.op(op::F64_FLOOR);
                self.store_dst(v);
            }
            Intrinsic::Floorf => {
                self.emit_val_as(args[0], ValType::F32);
                self.enc.op(op::F32_FLOOR);
                self.store_dst(v);
            }
            Intrinsic::Ceil => {
                self.emit_val_as(args[0], ValType::F64);
                self.enc.op(op::F64_CEIL);
                self.store_dst(v);
            }
            Intrinsic::Ceilf => {
                self.emit_val_as(args[0], ValType::F32);
                self.enc.op(op::F32_CEIL);
                self.store_dst(v);
            }
            Intrinsic::Trunc => {
                self.emit_val_as(args[0], ValType::F64);
                self.enc.op(op::F64_TRUNC);
                self.store_dst(v);
            }
            Intrinsic::Truncf => {
                self.emit_val_as(args[0], ValType::F32);
                self.enc.op(op::F32_TRUNC);
                self.store_dst(v);
            }
            Intrinsic::FrameAddress => {
                let level = match args
                    .first()
                    .and_then(|&id| self.func.insts.get(id as usize))
                {
                    Some(Inst::Imm(lvl)) => *lvl,
                    _ => 0,
                };
                if level == 0 {
                    if let Some(fp) = self.layout.fp_local {
                        self.enc.local_get(fp);
                    } else {
                        self.emit_sp_get();
                    }
                    if self.val_type(v) == ValType::I64 {
                        self.enc.op(op::I64_EXTEND_I32_U);
                    }
                } else {
                    // WebAssembly hides caller frames from linear memory; non-zero
                    // levels return NULL (matching Clang `--target=wasm32`).
                    self.emit_zero(self.val_type(v));
                }
                self.store_dst(v);
            }
            Intrinsic::StackPointer => {
                self.emit_sp_get();
                if self.val_type(v) == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_U);
                }
                self.store_dst(v);
            }
            Intrinsic::WasmMemorySize | Intrinsic::WasmMemoryGrow => {
                if !matches!(
                    args.first()
                        .and_then(|&id| self.func.insts.get(id as usize)),
                    Some(Inst::Imm(0))
                ) {
                    return Err(self.unsupported("WebAssembly memory index != constant 0"));
                }
                if intr == Intrinsic::WasmMemoryGrow {
                    let delta = *args
                        .get(1)
                        .ok_or_else(|| self.unsupported("missing memory.grow delta operand"))?;
                    self.emit_i32(delta);
                    self.enc.memory_grow();
                } else {
                    self.enc.memory_size();
                }
                if self.val_type(v) == ValType::I64 {
                    self.enc.op(op::I64_EXTEND_I32_U);
                }
                self.store_dst(v);
            }
            Intrinsic::CpuRelax
            | Intrinsic::AtomicThreadFence
            | Intrinsic::AtomicAcquireFence
            | Intrinsic::AtomicReleaseFence
            | Intrinsic::AtomicSignalFence => {}
            Intrinsic::ReturnAddress => {
                return Err(self.unsupported("`__builtin_return_address`"));
            }
            Intrinsic::SetjmpAArch64 | Intrinsic::LongjmpAArch64 => {
                return Err(self.unsupported("`setjmp`/`longjmp`"));
            }
            Intrinsic::CoroInit | Intrinsic::CoroSwitch => {
                return Err(self.unsupported("coroutines"));
            }
            Intrinsic::PlatformRegister | Intrinsic::FuncletFrame | Intrinsic::EstablisherFrame => {
                return Err(self.unsupported("native platform register/SEH intrinsic"));
            }
            Intrinsic::ConstantP
            | Intrinsic::ObjectSize
            | Intrinsic::SubobjectBound
            | Intrinsic::BuiltinArg => {
                return Err(C5Error::internal(
                    "wasm: unresolved deferred query intrinsic reached emitter",
                ));
            }
            _ => {
                return Err(self.unsupported("target-specific intrinsic"));
            }
        }
        Ok(())
    }
}
