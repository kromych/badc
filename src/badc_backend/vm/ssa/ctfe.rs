//! Compile-time evaluation and pointer provenance.

use super::{
    BinOp, C5Error, Frame, FunctionSsa, Host, Inst, LEAST_STACK_BYTES, MEMORY_LIMIT, Memory,
    Program, STDIO_BYTES, ToString, Vec, engine, entry_index, format, host_index,
};

/// Track address provenance for SSA value `v` during CTFE so VM-internal
/// data/code/stack/TLS offsets cannot escape as raw integer constants or
/// undergo address-dependent bitwise/arithmetic operations.
pub(super) fn ctfe_track_addr(
    mem: &mut Memory,
    frame: &mut Frame<'_>,
    v: u32,
) -> Result<(), C5Error> {
    let idx = v as usize;
    match &frame.func.insts[idx] {
        Inst::ImmData(_)
        | Inst::ImmCode(_)
        | Inst::ImmExtCode(_)
        | Inst::LocalAddr(_)
        | Inst::TlsAddr(_) => {
            frame.is_addr[idx] = true;
        }
        Inst::ParamRef { idx: pi, .. } => {
            frame.is_addr[idx] = frame
                .arg_is_addr
                .get(*pi as usize)
                .copied()
                .unwrap_or(false);
        }
        Inst::LoadLocal { off, disp, .. } => {
            if let Some(base) = frame.slot_addr(*off) {
                let addr = host_index((base as i64).wrapping_add(i64::from(*disp)));
                frame.is_addr[idx] = mem.ctfe_addr_slots.contains(&addr)
                    || (*off >= 2
                        && *disp == 0
                        && frame
                            .arg_is_addr
                            .get(host_index(*off - 2))
                            .copied()
                            .unwrap_or(false));
            }
        }
        Inst::Load { addr, disp, .. } => {
            let a = host_index(frame.regs[*addr as usize].wrapping_add(i64::from(*disp)));
            frame.is_addr[idx] = mem.ctfe_addr_slots.contains(&a);
        }
        Inst::LoadIndexed {
            base,
            index,
            scale,
            disp,
            index_ext,
            ..
        } => {
            let idx_val = match index_ext {
                crate::badc_codegen::ir::IndexExt::None => frame.regs[*index as usize],
                crate::badc_codegen::ir::IndexExt::Sxtw => {
                    frame.regs[*index as usize] as i32 as i64
                }
                crate::badc_codegen::ir::IndexExt::Uxtw => {
                    frame.regs[*index as usize] as u32 as i64
                }
            };
            let a = host_index(
                frame.regs[*base as usize]
                    .wrapping_add(idx_val.wrapping_mul(i64::from(*scale)))
                    .wrapping_add(i64::from(*disp)),
            );
            frame.is_addr[idx] = mem.ctfe_addr_slots.contains(&a);
        }
        Inst::Copy { value, .. } | Inst::Extend { value, .. } | Inst::NonZero(value) => {
            frame.is_addr[idx] = frame.is_addr[*value as usize];
        }
        Inst::Select { cond, a, b, .. } => {
            let c = frame.regs[*cond as usize];
            let low_word = matches!(frame.func.cmp32.get(idx), Some(true));
            let pick = if (if low_word { c as u32 as i64 } else { c }) != 0 {
                *a
            } else {
                *b
            };
            frame.is_addr[idx] = frame.is_addr[pick as usize];
        }
        Inst::Binop { op, lhs, rhs } => {
            let la = frame.is_addr[*lhs as usize];
            let ra = frame.is_addr[*rhs as usize];
            if la || ra {
                match op {
                    BinOp::Add if !(la && ra) => frame.is_addr[idx] = true,
                    BinOp::Sub if la && !ra => frame.is_addr[idx] = true,
                    BinOp::Sub if la && ra => frame.is_addr[idx] = false,
                    BinOp::Eq
                    | BinOp::Ne
                    | BinOp::Lt
                    | BinOp::Le
                    | BinOp::Gt
                    | BinOp::Ge
                    | BinOp::Ult
                    | BinOp::Ule
                    | BinOp::Ugt
                    | BinOp::Uge => {
                        if la != ra {
                            let int_val = if la {
                                frame.regs[*rhs as usize]
                            } else {
                                frame.regs[*lhs as usize]
                            };
                            if int_val != 0 {
                                return Err(C5Error::Runtime(
                                    "CTFE: comparing address with non-zero integer".to_string(),
                                ));
                            }
                        }
                        frame.is_addr[idx] = false;
                    }
                    _ => {
                        return Err(C5Error::Runtime(
                            "CTFE: non-additive operation on address".to_string(),
                        ));
                    }
                }
            }
        }
        Inst::BinopI { op, lhs, rhs_imm } => {
            if frame.is_addr[*lhs as usize] {
                match op {
                    BinOp::Add | BinOp::Sub => frame.is_addr[idx] = true,
                    BinOp::Eq | BinOp::Ne if *rhs_imm == 0 => frame.is_addr[idx] = false,
                    _ => {
                        return Err(C5Error::Runtime(
                            "CTFE: non-additive immediate operation on address".to_string(),
                        ));
                    }
                }
            }
        }
        Inst::ShiftOp { lhs, rhs, .. } => {
            if frame.is_addr[*lhs as usize] || frame.is_addr[*rhs as usize] {
                return Err(C5Error::Runtime(
                    "CTFE: shift operation on address".to_string(),
                ));
            }
        }
        Inst::StoreLocal {
            off,
            disp,
            value,
            kind,
            ..
        } => {
            if let Some(base) = frame.slot_addr(*off) {
                let a = host_index((base as i64).wrapping_add(i64::from(*disp)));
                let w = kind.object_bytes() as usize;
                if frame.is_addr[*value as usize] {
                    mem.ctfe_addr_slots.insert(a);
                } else {
                    mem.ctfe_addr_slots
                        .retain(|&p| p < a || p >= a.saturating_add(w));
                }
            }
        }
        Inst::Store {
            addr,
            disp,
            value,
            kind,
            ..
        } => {
            let a = host_index(frame.regs[*addr as usize].wrapping_add(i64::from(*disp)));
            let w = kind.object_bytes() as usize;
            if frame.is_addr[*value as usize] {
                mem.ctfe_addr_slots.insert(a);
            } else {
                mem.ctfe_addr_slots
                    .retain(|&p| p < a || p >= a.saturating_add(w));
            }
        }
        Inst::StoreIndexed {
            base,
            index,
            scale,
            disp,
            index_ext,
            value,
            kind,
            ..
        } => {
            let idx_val = match index_ext {
                crate::badc_codegen::ir::IndexExt::None => frame.regs[*index as usize],
                crate::badc_codegen::ir::IndexExt::Sxtw => {
                    frame.regs[*index as usize] as i32 as i64
                }
                crate::badc_codegen::ir::IndexExt::Uxtw => {
                    frame.regs[*index as usize] as u32 as i64
                }
            };
            let a = host_index(
                frame.regs[*base as usize]
                    .wrapping_add(idx_val.wrapping_mul(i64::from(*scale)))
                    .wrapping_add(i64::from(*disp)),
            );
            let w = kind.object_bytes() as usize;
            if frame.is_addr[*value as usize] {
                mem.ctfe_addr_slots.insert(a);
            } else {
                mem.ctfe_addr_slots
                    .retain(|&p| p < a || p >= a.saturating_add(w));
            }
        }
        Inst::Mcpy { dst, src, size, .. } => {
            let d = host_index(frame.regs[*dst as usize]);
            let s = host_index(frame.regs[*src as usize]);
            let sz = host_index((*size).max(0));
            let copied: Vec<usize> = mem
                .ctfe_addr_slots
                .range(s..s.saturating_add(sz))
                .map(|&p| d + (p - s))
                .collect();
            mem.ctfe_addr_slots
                .retain(|&p| p < d || p >= d.saturating_add(sz));
            mem.ctfe_addr_slots.extend(copied);
        }
        Inst::Call { .. } | Inst::CallIndirect { .. } => {
            frame.is_addr[idx] = mem.ctfe_ret_is_addr;
        }
        _ => {}
    }
    Ok(())
}

use crate::badc_codegen::passes::ipsccp::CtfeConfig;

/// Pure, no-I/O host used during CTFE.
struct CtfeHost;

impl Host for CtfeHost {
    fn open(&mut self, _name: &str) -> i64 {
        -1
    }
    fn close(&mut self, _fd: i64) -> i64 {
        -1
    }
    fn read(&mut self, _fd: i64, _buf: &mut [u8]) -> i64 {
        -1
    }
    fn write(&mut self, _fd: i64, _buf: &[u8]) -> i64 {
        -crate::badc_backend::host::EBADF
    }
    fn getenv(&mut self, _name: &str) -> Option<alloc::string::String> {
        None
    }
    fn setenv(
        &mut self,
        _name: &str,
        _value: &str,
        _overwrite: crate::badc_backend::host::Overwrite,
    ) {
    }
    fn dlopen(&mut self, _path: Option<&str>, _flags: i64) -> i64 {
        0
    }
    fn dlsym(&mut self, _handle: i64, _name: &str) -> i64 {
        0
    }
    fn dlclose(&mut self, _handle: i64) -> i64 {
        -1
    }
    fn dlerror(&mut self) -> Option<alloc::string::String> {
        None
    }
}

/// Execute a single `constexpr` function call in a deterministic, side-effect-free
/// sandbox. Returns the raw scalar result (`i64`, or `f64::to_bits() as i64` for
/// floating-point returns) or an error if the call performs an impure operation
/// or exceeds the step / recursion budget.
pub fn run_ctfe_call(
    funcs: &[FunctionSsa],
    data: &[u8],
    entry_pc: usize,
    args: &[i64],
    target: crate::badc_codegen::target::Target,
    cfg: &CtfeConfig<'_>,
) -> Result<i64, C5Error> {
    let own;
    let index = match cfg.index {
        Some(index) => index,
        None => {
            own = entry_index(funcs);
            &own
        }
    };
    let prog = ctfe_program(funcs, index, entry_pc, target, cfg)?;
    let mut mem = ctfe_memory(data, target, cfg)?;
    let ret = ctfe_run(
        &prog,
        &mut mem,
        entry_pc,
        args,
        cfg.arg_is_addr.to_vec(),
        cfg,
    )?;
    if mem.ctfe_ret_is_addr {
        return Err(C5Error::Runtime(
            "CTFE: cannot fold address return value to integer constant".to_string(),
        ));
    }
    Ok(ret)
}

/// Execute a struct-returning `constexpr` function call in the CTFE sandbox
/// and return the raw bytes of the returned aggregate.
#[allow(clippy::too_many_arguments)]
pub fn run_ctfe_agg_call(
    funcs: &[FunctionSsa],
    data: &[u8],
    entry_pc: usize,
    args: &[i64],
    ret_size: usize,
    indirect_outptr: bool,
    target: crate::badc_codegen::target::Target,
    cfg: &CtfeConfig<'_>,
) -> Result<Vec<u8>, C5Error> {
    let own;
    let index = match cfg.index {
        Some(index) => index,
        None => {
            own = entry_index(funcs);
            &own
        }
    };
    let prog = ctfe_program(funcs, index, entry_pc, target, cfg)?;
    let mut mem = ctfe_memory(data, target, cfg)?;
    let base = if indirect_outptr {
        let out_addr = mem.alloc_frame(ret_size.max(8))?;
        let mut full_args = Vec::with_capacity(args.len() + 1);
        full_args.push(out_addr as i64);
        full_args.extend_from_slice(args);
        let mut full_is_addr = Vec::with_capacity(args.len() + 1);
        full_is_addr.push(true);
        for i in 0..args.len() {
            full_is_addr.push(cfg.arg_is_addr.get(i).copied().unwrap_or(false));
        }
        ctfe_run(&prog, &mut mem, entry_pc, &full_args, full_is_addr, cfg)?;
        out_addr
    } else {
        let ret_addr = ctfe_run(
            &prog,
            &mut mem,
            entry_pc,
            args,
            cfg.arg_is_addr.to_vec(),
            cfg,
        )?;
        host_index(ret_addr)
    };
    if mem
        .ctfe_addr_slots
        .range(base..base.saturating_add(ret_size))
        .next()
        .is_some()
    {
        return Err(C5Error::Runtime(
            "CTFE: aggregate return value contains address".to_string(),
        ));
    }
    Ok(mem.read_bytes(base, ret_size)?.to_vec())
}

/// The program an evaluation at translation time runs, which must define
/// the function at `entry_pc`.
fn ctfe_program<'a>(
    funcs: &'a [FunctionSsa],
    index: &'a alloc::collections::BTreeMap<usize, usize>,
    entry_pc: usize,
    target: crate::badc_codegen::target::Target,
    cfg: &CtfeConfig<'a>,
) -> Result<Program<'a>, C5Error> {
    let mut prog = Program::new(funcs, index, target);
    if prog.lookup(entry_pc).is_none() {
        return Err(C5Error::Runtime(format!(
            "CTFE: callee at ent_pc {entry_pc} has no lowered body"
        )));
    }
    prog.enable_ctfe(cfg.undefined_callees);
    Ok(prog)
}

/// The memory of an evaluation at translation time: the static image to
/// `cfg.static_end`, read-only, with the stdio block past it. An image the
/// interpreter's memory cannot hold fails the evaluation, not the
/// compilation.
fn ctfe_memory(
    data: &[u8],
    target: crate::badc_codegen::target::Target,
    cfg: &CtfeConfig<'_>,
) -> Result<Memory, C5Error> {
    let stdio = data.len().max(cfg.static_end).checked_next_multiple_of(16);
    let image_len = stdio.and_then(|s| s.checked_add(STDIO_BYTES));
    let (Some(stdio), Some(image_len)) = (stdio, image_len) else {
        return Err(C5Error::Runtime(
            "CTFE: the static image passes the end of the address space".to_string(),
        ));
    };
    let mut mem = Memory::try_new(
        data,
        image_len,
        stdio,
        target,
        MEMORY_LIMIT,
        LEAST_STACK_BYTES,
    )?
    .with_track_pointers(true);
    mem.ctfe_readonly_data = true;
    mem.ctfe_mutable_ranges = cfg.mutable_data_ranges.to_vec();
    Ok(mem)
}

/// Run the evaluation's entry `entry_pc` with `args` to its result.
fn ctfe_run(
    prog: &Program<'_>,
    mem: &mut Memory,
    entry_pc: usize,
    args: &[i64],
    arg_is_addr: Vec<bool>,
    cfg: &CtfeConfig<'_>,
) -> Result<i64, C5Error> {
    let entry = prog.lookup(entry_pc).expect("checked by ctfe_program");
    let mut monitor = engine::Ctfe::new(cfg.step_limit, cfg.call_depth_limit, cfg.opaque);
    let mut active = engine::Stack::root();
    let mut coros = alloc::collections::BTreeMap::new();
    let mut machine = engine::Machine {
        prog,
        mem,
        host: &mut CtfeHost,
        active: &mut active,
        coros: &mut coros,
    };
    machine.push_root(&mut monitor, entry, args, arg_is_addr)?;
    match machine.run(&mut monitor)? {
        engine::Outcome::Returned(r) => Ok(r),
        engine::Outcome::Stopped | engine::Outcome::Suspended(_) => {
            unreachable!("the evaluation does not stop")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::badc_codegen::ir::{Block, Terminator};
    use crate::badc_codegen::target::Target;

    /// `for (;;) {}` without an instruction in its body.
    #[test]
    fn a_loop_of_empty_blocks_uses_up_the_steps() {
        let empty = Block {
            start_pc: 0,
            inst_range: 0..0,
            terminator: Terminator::Jmp(0),
            term_src: Default::default(),
        };
        let func = FunctionSsa {
            blocks: alloc::vec![empty].into(),
            ..FunctionSsa::default()
        };
        let cfg = CtfeConfig {
            step_limit: 100,
            call_depth_limit: 8,
            mutable_data_ranges: &[],
            arg_is_addr: &[],
            opaque: &Default::default(),
            static_end: 0,
            undefined_callees: &Default::default(),
            index: None,
        };
        let result = run_ctfe_call(&[func], &[], 0, &[], Target::LinuxX64, &cfg);
        assert!(result.unwrap_err().to_string().contains("step limit"));
    }
}
