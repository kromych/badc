//! Intrinsic instructions, vector operations and atomic access.

use super::{
    AccessKind, BINARY32, BINARY64, BinOp, C5Error, CODE_ADDR_MASK, Format, FpEnv, Frame, LoadKind,
    Memory, StoreKind, TRAPPED, ToString, ValueId, eval, format, host_index, round_if_f32,
    run_sve_governed,
};

/// Whether an evaluation at translation time runs the intrinsic: one whose
/// value is a function of its operands alone. A return or frame address, the
/// stack pointer, a vector length, a fence or what the compiler knows of an
/// object is the machine's or the compiler's, not the operands'.
pub(super) fn ctfe_runs_intrinsic(kind: i64) -> bool {
    use crate::badc_codegen::op::Intrinsic as I;
    matches!(
        I::from_i64(kind),
        Some(
            I::Fma
                | I::Fmaf
                | I::Sqrt
                | I::Sqrtf
                | I::Fabs
                | I::Fabsf
                | I::Floor
                | I::Floorf
                | I::Ceil
                | I::Ceilf
                | I::Trunc
                | I::Truncf
                | I::Clz
                | I::Ctz
                | I::Popcount
                | I::Clzll
                | I::Ctzll
                | I::Popcountll
                | I::Clrsb
                | I::Clrsbll
                | I::Parity
                | I::Parityll
                | I::Ffs
                | I::Ffsll
                | I::Bswap16
                | I::Bswap32
                | I::Bswap64
                | I::Alloca
                | I::AllocaSave
                | I::AllocaRestore
                | I::Trap
        )
    )
}

/// Dispatch a compiler-builtin `Intrinsic`. `kind` matches the
/// discriminant of `crate::badc_codegen::op::Intrinsic`; the SSA-VM
/// implements the targets that survive on every host:
///
/// * `Alloca(n)` -- bumps the per-frame `Memory::stack_top` by
///   `n` (16-byte rounded) and returns the previous top as the
///   new pointer. The arena auto-releases when `release_frame`
///   restores `stack_top` at the enclosing function's return.
/// * `VaStart(&ap, &last)` -- writes `&last + 8` into `*&ap`.
///   c5 stages variadic args at an 8-byte stride above the
///   last fixed arg.
/// * `VaArg(&ap)` -- reads `*&ap`, advances `*&ap` by 8, returns
///   the captured cursor as the variadic value.
/// * `VaEnd(&ap)` -- no-op on every supported host.
/// * `VaCopy(&dst, &src)` -- `*dst = *src`.
pub(super) fn run_intrinsic(
    mem: &mut Memory,
    frame: &mut Frame<'_>,
    v: ValueId,
    kind: i64,
    args: &[ValueId],
) -> Result<(), C5Error> {
    use crate::badc_codegen::op::Intrinsic;
    let intr = Intrinsic::from_i64(kind).ok_or_else(|| {
        C5Error::Runtime(format!("vm_ssa: unknown Intrinsic discriminant {kind}"))
    })?;
    match intr {
        Intrinsic::FunctionPrefix | Intrinsic::FunctionBounds => Err(C5Error::Runtime(
            "vm_ssa: FunctionPrefix is answered where the program is in reach".to_string(),
        )),
        Intrinsic::CycleCounter => Err(C5Error::Runtime(
            "vm_ssa: CycleCounter is answered where the host is in reach".to_string(),
        )),
        Intrinsic::Alloca => {
            let n_raw = args
                .first()
                .map(|&a| frame.regs[a as usize])
                .ok_or_else(|| C5Error::Runtime("vm_ssa: Alloca expects 1 argument".to_string()))?;
            if n_raw < 0 {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: Alloca: negative size {n_raw}",
                )));
            }
            // 16-byte size rounding and base alignment, matching the native
            // lowering where sp stays 16-aligned: the storage is suitably
            // aligned for any object type (C11 6.2.8), 16-aligned VLA
            // element types included.
            let rounded = (host_index(n_raw) + 15) & !15;
            let base = mem.alloc_aligned_frame(16, rounded)?;
            frame.regs[v as usize] = base as i64;
            Ok(())
        }
        // VLA block reclamation (C99 6.7.6.2): snapshot / restore the
        // frame's bump-allocation cursor so a VLA declared in a block
        // (or a loop body, once per iteration) frees on exit.
        Intrinsic::AllocaSave => {
            frame.regs[v as usize] = mem.stack_top as i64;
            Ok(())
        }
        Intrinsic::SveVlBytes => {
            frame.regs[v as usize] = mem.sve_vl_bytes as i64;
            Ok(())
        }
        Intrinsic::SvePlBytes => {
            frame.regs[v as usize] = (mem.sve_vl_bytes / 8) as i64;
            Ok(())
        }
        Intrinsic::SveLoadZ | Intrinsic::SveLoadP => {
            let n = if intr == Intrinsic::SveLoadZ {
                mem.sve_vl_bytes
            } else {
                mem.sve_vl_bytes / 8
            };
            let [src] = args else {
                return Err(C5Error::Runtime(
                    "vm_ssa: an SVE load expects 1 argument".to_string(),
                ));
            };
            let bytes = mem.read_bytes(host_index(frame.regs[*src as usize]), n)?;
            frame.sregs.insert(v, bytes.to_vec());
            Ok(())
        }
        Intrinsic::SveLd1B
        | Intrinsic::SveLd1H
        | Intrinsic::SveLd1W
        | Intrinsic::SveLd1D
        | Intrinsic::SveSt1B
        | Intrinsic::SveSt1H
        | Intrinsic::SveSt1W
        | Intrinsic::SveSt1D => run_sve_governed(mem, frame, v, intr, args),
        Intrinsic::SveStoreZ | Intrinsic::SveStoreP => {
            let [dst, value] = args else {
                return Err(C5Error::Runtime(
                    "vm_ssa: an SVE store expects 2 arguments".to_string(),
                ));
            };
            let bytes = frame
                .sregs
                .get(value)
                .ok_or_else(|| C5Error::Runtime(format!("vm_ssa: v{value} is not an SVE value")))?;
            mem.write_bytes(host_index(frame.regs[*dst as usize]), bytes)
        }
        Intrinsic::AllocaRestore => {
            let saved = args
                .first()
                .map(|&a| frame.regs[a as usize])
                .ok_or_else(|| {
                    C5Error::Runtime("vm_ssa: AllocaRestore expects 1 argument".to_string())
                })?;
            mem.release_frame(host_index(saved));
            Ok(())
        }
        Intrinsic::VaStart => {
            let ap_addr = host_index(frame.regs[args[0] as usize]);
            let first = frame.stack_base + (frame.locals + frame.func.n_params) * 8;
            let store = if mem.ptr_width() == 4 {
                StoreKind::I32
            } else {
                StoreKind::I64
            };
            store_to_memory(mem, ap_addr, first as i64, store)
        }
        Intrinsic::VaArg => {
            // `__builtin_va_arg(self, descriptor)` returns the cursor's
            // current value (the address of the next variadic slot) and
            // advances `*self` by the argument's eightbyte span. A
            // scalar occupies one eightbyte; a by-value aggregate spans
            // `ceil(size/8)`, matching how the caller laid it down in the
            // flat single-region va_list. `args[1]` is the packed
            // `VaArgDesc`.
            let descriptor = args.get(1).map(|&a| frame.regs[a as usize]).unwrap_or(0);
            let desc = crate::badc_codegen::op::VaArgDesc::unpack(descriptor);
            let size = if desc.by_ref { 8 } else { i64::from(desc.size) };
            let stride = ((size + 7) & !7).max(8);
            let ap_addr = host_index(frame.regs[args[0] as usize]);
            if desc.kind == crate::badc_codegen::op::VaArgDesc::NONE {
                frame.regs[v as usize] = ap_addr as i64;
                return Ok(());
            }
            let (load, store) = if mem.ptr_width() == 4 {
                (LoadKind::U32, StoreKind::I32)
            } else {
                (LoadKind::I64, StoreKind::I64)
            };
            let cursor = load_from_memory(mem, ap_addr, load)?;
            store_to_memory(mem, ap_addr, cursor + stride, store)?;
            frame.regs[v as usize] = if desc.by_ref {
                load_from_memory(mem, host_index(cursor), LoadKind::I64)?
            } else {
                cursor
            };
            Ok(())
        }
        Intrinsic::VaEnd => Ok(()),
        Intrinsic::VaCopy => {
            let dst_addr = host_index(frame.regs[args[0] as usize]);
            let src_addr = host_index(frame.regs[args[1] as usize]);
            let (load, store) = if mem.ptr_width() == 4 {
                (LoadKind::U32, StoreKind::I32)
            } else {
                (LoadKind::I64, StoreKind::I64)
            };
            let cursor = load_from_memory(mem, src_addr, load)?;
            store_to_memory(mem, dst_addr, cursor, store)
        }
        Intrinsic::SetjmpAArch64
        | Intrinsic::LongjmpAArch64
        | Intrinsic::CoroInit
        | Intrinsic::CoroSwitch => Err(C5Error::Runtime(format!(
            "vm_ssa: Intrinsic::{intr:?} does not run at translation time",
        ))),
        Intrinsic::Fma | Intrinsic::Fmaf => Err(C5Error::Runtime(format!(
            "vm_ssa: Intrinsic::{intr:?} lowers to Inst::Fma, not Inst::Intrinsic",
        ))),
        // The walker answers 0 on the unoptimized SSA the interpreter
        // runs; the node exists only inside the `-O` pass pipeline.
        Intrinsic::ConstantP
        | Intrinsic::ObjectSize
        | Intrinsic::SubobjectBound
        | Intrinsic::BuiltinArg
        | Intrinsic::BuiltinArgFp => Err(C5Error::Runtime(
            "vm_ssa: a deferred builtin is resolved before execution".to_string(),
        )),
        Intrinsic::Sqrt | Intrinsic::Sqrtf => {
            let x = frame.regs[args[0] as usize] as u64;
            let f = if matches!(intr, Intrinsic::Sqrtf) {
                BINARY32
            } else {
                BINARY64
            };
            frame.regs[v as usize] = mem.fp.sqrt(x, f) as i64;
            Ok(())
        }
        Intrinsic::Fabs | Intrinsic::Fabsf => {
            // Clear the IEEE 754 sign bit. The value is held as an f64
            // bit pattern; an f32 value occupies the same sign position.
            let raw = frame.regs[args[0] as usize];
            frame.regs[v as usize] = round_if_f32(
                raw & 0x7fff_ffff_ffff_ffff,
                frame.func.f32_values.get(v as usize),
            );
            Ok(())
        }
        Intrinsic::Floor
        | Intrinsic::Floorf
        | Intrinsic::Ceil
        | Intrinsic::Ceilf
        | Intrinsic::Trunc
        | Intrinsic::Truncf => {
            let x = f64::from_bits(frame.regs[args[0] as usize] as u64);
            let r = match intr {
                Intrinsic::Floor | Intrinsic::Floorf => crate::math::floor(x),
                Intrinsic::Ceil | Intrinsic::Ceilf => crate::math::ceil(x),
                _ => crate::math::trunc(x),
            };
            frame.regs[v as usize] =
                round_if_f32(r.to_bits() as i64, frame.func.f32_values.get(v as usize));
            Ok(())
        }
        // A trap instruction raises an exception on the native targets;
        // the interpreter cannot continue past it.
        Intrinsic::Trap => Err(C5Error::Runtime(TRAPPED.to_string())),
        Intrinsic::VaArgPackLen => {
            frame.regs[v as usize] = frame.pack_len as i64;
            Ok(())
        }
        Intrinsic::VaArgPack => Err(C5Error::Runtime(
            "vm_ssa: `__builtin_va_arg_pack` outside a call's arguments".to_string(),
        )),
        // A spin-loop hint with no architectural effect; the
        // interpreter need do nothing.
        Intrinsic::CpuRelax => {
            frame.regs[v as usize] = 0;
            Ok(())
        }
        // A fence has no effect in the single-threaded interpreter; no
        // operand, no result.
        Intrinsic::AtomicThreadFence
        | Intrinsic::AtomicAcquireFence
        | Intrinsic::AtomicReleaseFence
        | Intrinsic::AtomicSignalFence => Ok(()),
        Intrinsic::FrameAddress => {
            // The interpreter has no native frame pointer; return this
            // frame's record in the byte arena. It is non-zero, stable
            // within a frame, distinct across nested calls, and links to
            // the caller's record at offset 0, so the load chain the
            // parser emits for a level above 0 walks callers as it does
            // natively and reads 0 past the entry frame. (The arena grows
            // up, so a deeper frame has a larger address than on a native
            // stack.)
            frame.regs[v as usize] = frame.record as i64;
            Ok(())
        }
        Intrinsic::StackPointer | Intrinsic::SpEntry => {
            // No native stack pointer in the interpreter; return this
            // frame's arena base, where the caller's frame ended. It
            // is non-zero and stable within a frame, enough for callers
            // that store or compare it.
            frame.regs[v as usize] = frame.stack_base as i64;
            Ok(())
        }
        // No unwinder walks the interpreter's frames, so `setjmp` stores
        // the frame that makes `longjmp` restore without unwinding.
        Intrinsic::EstablisherFrame => {
            frame.regs[v as usize] = 0;
            Ok(())
        }
        Intrinsic::FuncletFrame => Err(C5Error::Runtime(
            "vm_ssa: a `__try` region does not run under the interpreter".to_string(),
        )),
        // The OS's value in x18 (the Windows TEB) has no interpreter
        // counterpart.
        Intrinsic::PlatformRegister => Err(C5Error::Runtime(
            "vm_ssa: the platform register x18 is not modeled under --interp".to_string(),
        )),
        Intrinsic::WasmMemorySize | Intrinsic::WasmMemoryGrow if mem.target.is_wasm() => {
            if !matches!(args.first(), Some(&index) if frame.regs[index as usize] == 0) {
                return Err(C5Error::Runtime(
                    "vm_ssa: expected WebAssembly memory index 0".to_string(),
                ));
            }
            frame.regs[v as usize] = if intr == Intrinsic::WasmMemorySize {
                mem.wasm_pages() as i64
            } else {
                let &delta = args.get(1).ok_or_else(|| {
                    C5Error::Runtime("vm_ssa: missing memory.grow delta".to_string())
                })?;
                let raw = frame.regs[delta as usize];
                let pages = if mem.ptr_width() == 4 {
                    raw as u32 as u64
                } else {
                    raw as u64
                };
                let failure = if mem.ptr_width() == 4 {
                    u32::MAX as i64
                } else {
                    -1
                };
                mem.wasm_grow(pages).map_or(failure, |n| n as i64)
            };
            Ok(())
        }
        Intrinsic::WasmMemoryCopy | Intrinsic::WasmMemoryFill if mem.target.is_wasm() => {
            let &[to, from, size] = args else {
                return Err(C5Error::Runtime(
                    "vm_ssa: a transfer has three operands".to_string(),
                ));
            };
            let word = |v: ValueId| match (frame.regs[v as usize], mem.ptr_width()) {
                (raw, 4) => raw as u32 as usize,
                (raw, _) => raw as usize,
            };
            let (to, size) = (word(to), word(size));
            if intr == Intrinsic::WasmMemoryCopy {
                let from = word(from);
                mem.check_data_access(from, size, AccessKind::Read)?;
                mem.check_data_access(to, size, AccessKind::Write)?;
                mem.copy_within(to, from, size)
            } else {
                let byte = frame.regs[from as usize] as u8;
                mem.check_data_access(to, size, AccessKind::Write)?;
                mem.fill_bytes(to, byte, size)
            }
        }
        Intrinsic::WasmMemorySize
        | Intrinsic::WasmMemoryGrow
        | Intrinsic::WasmMemoryCopy
        | Intrinsic::WasmMemoryFill => Err(C5Error::Runtime(format!(
            "vm_ssa: Intrinsic::{intr:?} is WebAssembly-only and not supported here",
        ))),
        Intrinsic::ReturnAddress => {
            // The return slot of a frame record: this frame's without an
            // operand, the walked-to frame's with one, as natively.
            let record = match args {
                [] => frame.record,
                [walked] => host_index(frame.regs[*walked as usize]),
                _ => {
                    return Err(C5Error::Runtime(
                        "vm_ssa: ReturnAddress: expected at most 1 arg".to_string(),
                    ));
                }
            };
            frame.regs[v as usize] = load_from_memory(mem, record + 8, LoadKind::I64)?;
            Ok(())
        }
        // The walker lowers the bit-count and byte-swap builtins to
        // `Inst::BitCount` / `Inst::Bswap`; they never reach the VM as an
        // `Inst::Intrinsic`.
        Intrinsic::Clz
        | Intrinsic::Ctz
        | Intrinsic::Popcount
        | Intrinsic::Clzll
        | Intrinsic::Ctzll
        | Intrinsic::Popcountll
        | Intrinsic::Clrsb
        | Intrinsic::Clrsbll
        | Intrinsic::Parity
        | Intrinsic::Parityll
        | Intrinsic::Ffs
        | Intrinsic::Ffsll
        | Intrinsic::Bswap16
        | Intrinsic::Bswap32
        | Intrinsic::Bswap64 => Err(C5Error::Runtime(
            "vm_ssa: bit builtin reached the intrinsic dispatch".to_string(),
        )),
    }
}

/// Read a typed value out of byte-addressed memory at `addr`.
/// Sign / zero extension follows C99 6.3.1.3 per the LoadKind's
/// signedness. Bounds errors trip a runtime error so a stray
/// pointer doesn't read uninitialised state.
/// `Inst::VecBinop` over the little-endian lane images of its operands:
/// integer lanes wrap, floating ones round as the scalar operation does.
pub(super) fn vec_binop(
    op: crate::badc_codegen::ir::BinOp,
    lane: crate::badc_codegen::ir::VecLane,
    a: [u8; 16],
    b: [u8; 16],
) -> [u8; 16] {
    use crate::badc_codegen::ir::{BinOp, VecLane};
    let w = lane.bytes() as usize;
    let mut out = [0u8; 16];
    for i in (0..16).step_by(w) {
        let mut x = [0u8; 8];
        let mut y = [0u8; 8];
        x[..w].copy_from_slice(&a[i..i + w]);
        y[..w].copy_from_slice(&b[i..i + w]);
        let (x, y) = (u64::from_le_bytes(x), u64::from_le_bytes(y));
        let r = match (lane, op) {
            (VecLane::F32, _) => {
                let (p, q) = (f32::from_bits(x as u32), f32::from_bits(y as u32));
                u64::from(
                    match op {
                        BinOp::Fadd => p + q,
                        BinOp::Fsub => p - q,
                        BinOp::Fmul => p * q,
                        _ => p / q,
                    }
                    .to_bits(),
                )
            }
            (VecLane::F64, _) => {
                let (p, q) = (f64::from_bits(x), f64::from_bits(y));
                match op {
                    BinOp::Fadd => p + q,
                    BinOp::Fsub => p - q,
                    BinOp::Fmul => p * q,
                    _ => p / q,
                }
                .to_bits()
            }
            (_, BinOp::Add) => x.wrapping_add(y),
            (_, BinOp::Sub) => x.wrapping_sub(y),
            (_, BinOp::Mul) => x.wrapping_mul(y),
            (_, BinOp::And) => x & y,
            (_, BinOp::Or) => x | y,
            _ => x ^ y,
        };
        out[i..i + w].copy_from_slice(&r.to_le_bytes()[..w]);
    }
    out
}

pub(super) fn load_width(kind: LoadKind) -> usize {
    match kind {
        // The x87 read covers the 10 significant bytes of the 16 the
        // object takes.
        LoadKind::F80 => 10,
        k => usize::from(k.bytes()),
    }
}

pub(super) fn load_from_memory(mem: &Memory, addr: usize, kind: LoadKind) -> Result<i64, C5Error> {
    let n = load_width(kind);
    let slice = mem.read_bytes(addr, n)?;
    let val: i64 = match kind {
        LoadKind::I64 => i64::from_le_bytes(slice.try_into().unwrap()),
        LoadKind::I32 => i32::from_le_bytes(slice.try_into().unwrap()) as i64,
        LoadKind::U32 => u32::from_le_bytes(slice.try_into().unwrap()) as i64,
        // C99 6.3.1.5: a `float` loaded into a `double`-shaped
        // register widens to the corresponding f64 value. The c5
        // accumulator carries f64 bit patterns, so the load
        // expands the in-memory f32 to f64 and returns its bits.
        LoadKind::F32 => {
            super::super::fenv::f32_to_reg(u32::from_le_bytes(slice.try_into().unwrap())) as i64
        }
        // `double` is already 8 bytes; the c5 accumulator carries
        // f64 bit patterns, so the load returns the raw 64-bit value.
        LoadKind::F64 => i64::from_le_bytes(slice.try_into().unwrap()),
        // The wide `long double` formats narrow to the f64 the
        // compute path carries (round to nearest, ties to even).
        LoadKind::F80 => {
            let frac = u64::from_le_bytes(slice[..8].try_into().unwrap());
            let se = u16::from_le_bytes(slice[8..10].try_into().unwrap());
            crate::badc_codegen::softfp::f80_to_f64(frac, se) as i64
        }
        LoadKind::F128 => {
            let lo = u64::from_le_bytes(slice[..8].try_into().unwrap());
            let hi = u64::from_le_bytes(slice[8..16].try_into().unwrap());
            crate::badc_codegen::softfp::f128_to_f64(lo, hi) as i64
        }
        LoadKind::I16 => i16::from_le_bytes(slice.try_into().unwrap()) as i64,
        LoadKind::U16 => u16::from_le_bytes(slice.try_into().unwrap()) as i64,
        LoadKind::I8 => slice[0] as i8 as i64,
        LoadKind::U8 => slice[0] as i64,
        // The -O vector promotion producing this kind never reaches the VM.
        LoadKind::V128
        | LoadKind::V256
        | LoadKind::V512
        | LoadKind::SveVector
        | LoadKind::SvePredicate => {
            return Err(C5Error::Runtime("vector load in the interpreter".into()));
        }
    };
    Ok(val)
}

/// Write a typed value into byte-addressed memory. `value` is
/// already narrowed via `narrow_store` so the low `n` bytes
/// carry the storable bit pattern.
pub(super) fn store_to_memory(
    mem: &mut Memory,
    addr: usize,
    value: i64,
    kind: StoreKind,
) -> Result<(), C5Error> {
    match kind {
        StoreKind::I64 => mem.write_bytes(addr, &value.to_le_bytes()),
        StoreKind::I32 => mem.write_bytes(addr, &(value as i32).to_le_bytes()),
        StoreKind::I16 => mem.write_bytes(addr, &(value as i16).to_le_bytes()),
        StoreKind::I8 => mem.write_bytes(addr, &(value as i8).to_le_bytes()),
        // C99 6.3.1.5: a `double` stored through an lvalue of
        // type `float` is narrowed to single precision. The c5
        // accumulator carries f64 bit patterns, so the store
        // collapses to f32 before writing the 4 bytes.
        StoreKind::F32 => {
            let f = super::super::fenv::reg_to_f32(value as u64);
            mem.write_bytes(addr, &f.to_le_bytes())
        }
        // `double` is 8 bytes; write the raw f64 bit pattern.
        StoreKind::F64 => mem.write_bytes(addr, &value.to_le_bytes()),
        // The wide `long double` formats widen the f64 exactly.
        StoreKind::F80 => {
            let (frac, se) = crate::badc_codegen::softfp::f64_to_f80(value as u64);
            let mut b = [0u8; 10];
            b[..8].copy_from_slice(&frac.to_le_bytes());
            b[8..].copy_from_slice(&se.to_le_bytes());
            mem.write_bytes(addr, &b)
        }
        StoreKind::F128 => {
            let (lo, hi) = crate::badc_codegen::softfp::f64_to_f128(value as u64);
            let mut b = [0u8; 16];
            b[..8].copy_from_slice(&lo.to_le_bytes());
            b[8..].copy_from_slice(&hi.to_le_bytes());
            mem.write_bytes(addr, &b)
        }
        StoreKind::V128 | StoreKind::V256 | StoreKind::V512 => {
            Err(C5Error::Runtime("vector store in the interpreter".into()))
        }
    }
}

/// Load / store kinds for a `width`-byte atomic object (C11 7.17.7).
/// The load is signed at the access width so the prior-value result
/// matches a signed read; an unsigned C type's user re-narrows it.
pub(super) fn atomic_kinds(width: u8) -> (LoadKind, StoreKind) {
    match width {
        1 => (LoadKind::I8, StoreKind::I8),
        2 => (LoadKind::I16, StoreKind::I16),
        4 => (LoadKind::I32, StoreKind::I32),
        _ => (LoadKind::I64, StoreKind::I64),
    }
}

/// The zero-extending load of `width` bytes an `Inst::AtomicLoad`
/// performs.
pub(super) fn atomic_load_kind(width: u8) -> LoadKind {
    match width {
        1 => LoadKind::U8,
        2 => LoadKind::U16,
        4 => LoadKind::U32,
        _ => LoadKind::I64,
    }
}

/// Reject a code pointer or negative address for an atomic access,
/// mirroring the `Load` / `Store` checks.
pub(super) fn atomic_addr_check(addr: i64, op: &str) -> Result<(), C5Error> {
    if addr & CODE_ADDR_MASK != 0
        || addr < 0
        || (host_index(addr) >= crate::badc_codegen::CODE_BASE
            && host_index(addr) < crate::badc_codegen::CODE_BASE + crate::badc_codegen::CODE_WINDOW)
    {
        return Err(C5Error::Runtime(format!(
            "vm_ssa: {op}: addr 0x{addr:016x} is not a data pointer (code is not data)",
        )));
    }
    Ok(())
}

/// Truncate a value to the store kind's width; the high bits
/// the byte write doesn't touch keep their previous contents.
pub(super) fn narrow_store(value: i64, kind: StoreKind) -> i64 {
    match kind {
        StoreKind::I64 => value,
        StoreKind::I32 => (value as i32) as i64,
        StoreKind::I16 => (value as i16) as i64,
        StoreKind::I8 => (value as i8) as i64,
        StoreKind::F32
        | StoreKind::F64
        | StoreKind::F80
        | StoreKind::F128
        | StoreKind::V128
        | StoreKind::V256
        | StoreKind::V512 => value,
    }
}

/// Binop dispatch: floating arithmetic rounds and raises in the program's
/// environment, which a comparison checks for a signaling NaN; the rest is
/// shared with the compile-time constant folder (`crate::badc_codegen::ir::eval`), whose
/// division trap re-wraps as the VM's runtime error.
pub(super) fn binop(
    fp: &mut FpEnv,
    op: BinOp,
    lhs: i64,
    rhs: i64,
    f: Format,
) -> Result<i64, C5Error> {
    let (a, b) = (lhs as u64, rhs as u64);
    let r = match op {
        BinOp::Fadd => fp.add(a, b, f),
        BinOp::Fsub => fp.sub(a, b, f),
        BinOp::Fmul | BinOp::FmulContractible => fp.mul(a, b, f),
        BinOp::Fdiv => fp.div(a, b, f),
        _ => {
            if crate::badc_codegen::ir::fp_compare_signals(op) {
                fp.compare_signaling(a, b);
            } else if crate::badc_codegen::ir::is_fp_op(op) {
                fp.compare_operands(a, b);
            }
            return eval::apply_binop(op, lhs, rhs)
                .map_err(|t| C5Error::Runtime(t.message().to_string()));
        }
    };
    Ok(r as i64)
}
