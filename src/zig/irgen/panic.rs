//! The panic path of the run-time safety checks: one function per module
//! writes `panic: `, the message with its operands in decimal, and a newline
//! to standard error and aborts, as Zig's default panic handler.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::ModuleIrGen;
use crate::badc_codegen::ir::{ArgWidths, BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::symbol::Linkage;
use crate::badc_codegen::symbol::Symbol;
use crate::badc_codegen::symbol::SymbolClass;
use crate::badc_codegen::{ArgPlacement, plan_param_regs_aggs};
use crate::zig::diag::{Phase, ZigError, ZigNote};
use crate::zig::hir::{FnId, HirReloc};
use crate::zig::sema::comptime_val::tag_value;
use crate::zig::span::Span;
use crate::zig::types::{TypeId, TypeKind};

/// The panic function's arguments: the first text's address and length,
/// the first operand, the second text's address and length, the second
/// operand, and how many operands the message has, plus, shifted by an
/// operand's position, `STR_OPERAND` for one that is the address of a
/// NUL-terminated string and `SIGNED_OPERAND` for a signed number. The
/// message is the first text, then the first operand and the second text,
/// then the second operand.
pub(crate) const PANIC_ARGS: usize = 7;

pub(crate) const STR_OPERAND: i64 = 4;
pub(crate) const SIGNED_OPERAND: i64 = 16;

const DIGITS: i64 = 20;

/// A dense table of name pointers indexed by the tag less the least tag.
#[derive(Clone, Copy)]
pub(super) struct TagNameTable {
    pub offset: i64,
    pub least: i64,
    pub count: usize,
}

impl ModuleIrGen<'_> {
    /// The entry of the module's panic function, which is built after the
    /// module's functions once one of them calls it.
    pub(crate) fn panic_fn_pc(&mut self) -> usize {
        match self.panic_fn {
            Some(pc) => pc,
            None => {
                let pc = self.alloc_ent_pc();
                self.panic_fn = Some(pc);
                pc
            }
        }
    }

    /// Use a table only when the tags of union `ty` fit a word and the
    /// range spans at most 65536 entries.
    pub(super) fn tag_name_table(&mut self, ty: TypeId) -> Option<TagNameTable> {
        if let Some(&t) = self.tag_name_tables.get(&ty) {
            return t;
        }
        let types = &self.hir.types;
        let names: Vec<(i128, String)> = match types.get(ty) {
            TypeKind::Union(u) => match u.runtime_tag() {
                Some(t) if types.wide_int_signed(t).is_none() => (u.fields.iter())
                    .filter_map(|f| Some((tag_value(types, t, f.tag()).to_i128()?, f.name.clone())))
                    .collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        let lo = names.iter().map(|n| n.0).min();
        let hi = names.iter().map(|n| n.0).max();
        let table = match (lo, hi) {
            (Some(lo), Some(hi)) if hi - lo < 1 << 16 => {
                let n = (hi - lo + 1) as usize;
                let mut entries = alloc::vec![Vec::from([0u8]); n];
                for (v, name) in names {
                    entries[(v - lo) as usize] = [name.as_bytes(), &[0]].concat();
                }
                let psz = self.ptr_size();
                let relocs: Vec<HirReloc> = (entries.into_iter().enumerate())
                    .map(|(i, bytes)| HirReloc::Bytes {
                        offset: i * psz,
                        bytes,
                        align: 1,
                        addend: 0,
                        sub_relocs: Vec::new(),
                    })
                    .collect();
                Some(TagNameTable {
                    offset: self.alloc_const_blob(&alloc::vec![0; n * psz], psz, &relocs),
                    least: lo as i64,
                    count: n,
                })
            }
            _ => None,
        };
        self.tag_name_tables.insert(ty, table);
        table
    }

    /// Reports a check in the naked function `f` that would call the panic
    /// handler, once per function.
    pub(crate) fn refuse_naked_check(&mut self, f: FnId, file: u32, at: Span, unreachable: bool) {
        if !self.refused_fns.insert(f) {
            return;
        }
        let path = self
            .hir
            .debug_sources
            .get(file as usize)
            .map(|(p, _)| p.clone());
        let note = |message: &str| ZigNote {
            span: at,
            file: path.clone(),
            message: String::from(message),
        };
        let mut notes = alloc::vec![note("use @setRuntimeSafety to disable runtime safety")];
        if unreachable {
            notes.push(note(
                "the end of a naked function is implicitly unreachable",
            ));
        }
        let message = "runtime safety check not allowed in naked function";
        self.errors.push(ZigError {
            file: path.clone(),
            notes,
            ..ZigError::new(Phase::Lower, at, message)
        });
    }

    /// Reports a defect in badc found while lowering the expression at
    /// `at`, which the analysis should have rejected or resolved.
    pub(crate) fn internal_error(&mut self, file: u32, at: Span, message: String) {
        let path = self.hir.debug_sources.get(file as usize);
        let path = path.map(|(p, _)| p.clone());
        let message = format!("internal compiler error: {message}");
        self.errors.push(ZigError {
            file: path,
            ..ZigError::new(Phase::Internal, at, message)
        });
    }

    pub(crate) fn emit_panic_fn(&mut self) {
        let Some(pc) = self.panic_fn else {
            return;
        };
        let name = String::from("__zig_panic");
        let mut sym = Symbol::named(name.clone());
        sym.class = SymbolClass::Fun as i64;
        sym.val = pc as i64;
        sym.defined_here = true;
        sym.type_ = crate::badc_codegen::types::void_ty();
        sym.linkage = Linkage::Internal;
        sym.artificial = true;
        self.symbols.push(sym);

        if matches!(self.target, crate::Target::Wasm32 | crate::Target::Wasm64) {
            let mut b = SsaBuilder::hand_built(pc, PANIC_ARGS, false);
            b.set_name(name);
            let mut widths = ArgWidths::default();
            for i in 0..PANIC_ARGS {
                widths.set(i, 8);
            }
            b.set_param_widths(widths);
            b.set_ret_type_tag(crate::badc_codegen::types::void_ty(), self.target);
            let _ = b.intrinsic(crate::badc_codegen::op::Intrinsic::Trap as i64, Vec::new());
            b.unreachable();
            b.place_region_members();
            b.set_end_pc(pc + 1);
            self.ssa_funcs.push(b.finish());
            return;
        }

        // Windows takes the bytes through kernel32's `WriteFile`, as Zig's
        // handler does: the C runtime's `_write` turns a newline into CR LF.
        let is_wasm = self.target.is_wasm();
        let (usize, u32) = (TypeId::USIZE, TypeId::U32);
        let (write, std_handle) = match self.target.is_windows() {
            true => {
                let get = self.ensure_kernel32_binding("GetStdHandle", &[u32], usize);
                let params = [usize, usize, u32, usize, usize];
                let write = self.ensure_kernel32_binding("WriteFile", &params, TypeId::I32);
                (write, Some(get))
            }
            false => {
                let params = [TypeId::I32, usize, usize];
                let write = self.ensure_c_binding_typed("write", &params, TypeId::ISIZE, false);
                (write, None)
            }
        };
        let abort = self.ensure_c_binding("abort");
        let prefix = self.intern_bytes(b"panic: ", false);
        let newline = self.intern_bytes(b"\n", false);
        let dash = self.intern_bytes(b"-", false);

        let mut b = SsaBuilder::with_movable_slots(pc, PANIC_ARGS, false, 0);
        b.set_name(name);
        let mut widths = ArgWidths::default();
        for i in 0..PANIC_ARGS {
            widths.set(i, 8);
        }
        b.set_param_widths(widths);
        b.set_ret_type_tag(crate::badc_codegen::types::void_ty(), self.target);
        let aggs = [const { None }; PANIC_ARGS];
        let plan =
            plan_param_regs_aggs(PANIC_ARGS, &FpMask::EMPTY, self.target.abi(), &aggs, widths);
        let p: Vec<ValueId> = (0..PANIC_ARGS)
            .map(|i| {
                if is_wasm {
                    b.param_ref(i as u32, LoadKind::I64)
                } else {
                    match plan.placements.get(i) {
                        Some(ArgPlacement::IntReg(_)) => b.param_ref(i as u32, LoadKind::I64),
                        _ => b.load_local(2 + i as i64, LoadKind::I64),
                    }
                }
            })
            .collect();
        let buf = b.alloc_synthetic_struct(DIGITS, 8);
        let (n_slot, i_slot) = (b.alloc_synthetic_local(), b.alloc_synthetic_local());
        let written = b.alloc_synthetic_struct(8, 8);
        let out = match std_handle {
            // STD_ERROR_HANDLE.
            Some(get) => {
                let which = b.imm(-12);
                b.call_c(get, Vec::from([which]), FpMask::EMPTY, false)
            }
            None => b.imm(2),
        };
        let write_bytes = |b: &mut SsaBuilder, ptr: ValueId, len: ValueId| {
            let args = match std_handle {
                Some(_) => {
                    let (count, none) = (b.local_addr(written), b.imm(0));
                    Vec::from([out, ptr, len, count, none])
                }
                None => Vec::from([out, ptr, len]),
            };
            let _ = b.call_c(write, args, FpMask::EMPTY, false);
        };

        let (ptr, len) = (b.imm_data(prefix), b.imm(7));
        write_bytes(&mut b, ptr, len);
        write_bytes(&mut b, p[0], p[1]);
        let tail = b.new_block();
        let count = b.binop_imm(BinOp::And, p[6], STR_OPERAND - 1);
        for (k, value) in [p[2], p[5]].into_iter().enumerate() {
            let more = b.binop_imm(BinOp::Gt, count, k as i64);
            let next = b.new_block();
            b.branch_nonzero(more, next, tail);
            b.switch_to(next);
            let flag = b.binop_imm(BinOp::And, p[6], STR_OPERAND << k);
            let (string, number, after) = (b.new_block(), b.new_block(), b.new_block());
            b.branch_nonzero(flag, string, number);
            // A string's length is that of the bytes before its NUL.
            b.switch_to(string);
            let zero = b.imm(0);
            b.store_local(i_slot, zero, StoreKind::I64);
            let (scan, found) = (b.new_block(), b.new_block());
            b.jmp(scan);
            b.switch_to(scan);
            let i = b.load_local(i_slot, LoadKind::I64);
            let at = b.binop(BinOp::Add, value, i);
            let byte = b.load(at, LoadKind::U8);
            let i_next = b.binop_imm(BinOp::Add, i, 1);
            b.store_local(i_slot, i_next, StoreKind::I64);
            b.branch_nonzero(byte, scan, found);
            b.switch_to(found);
            let len = b.load_local(i_slot, LoadKind::I64);
            let len = b.binop_imm(BinOp::Sub, len, 1);
            write_bytes(&mut b, value, len);
            b.jmp(after);
            b.switch_to(number);
            let signed = b.binop_imm(BinOp::And, p[6], SIGNED_OPERAND << k);
            let signed = b.binop_imm(BinOp::Ne, signed, 0);
            let negative = b.binop_imm(BinOp::Lt, value, 0);
            let minus = b.binop(BinOp::And, signed, negative);
            b.store_local(n_slot, value, StoreKind::I64);
            let (sign, digits) = (b.new_block(), b.new_block());
            b.branch_nonzero(minus, sign, digits);
            b.switch_to(sign);
            let (ptr, len) = (b.imm_data(dash), b.imm(1));
            write_bytes(&mut b, ptr, len);
            let zero = b.imm(0);
            let magnitude = b.binop(BinOp::Sub, zero, value);
            b.store_local(n_slot, magnitude, StoreKind::I64);
            b.jmp(digits);
            // The digits of the magnitude, last first, end at the buffer's end.
            b.switch_to(digits);
            let end = b.imm(DIGITS);
            b.store_local(i_slot, end, StoreKind::I64);
            let (body, done) = (b.new_block(), b.new_block());
            b.jmp(body);
            b.switch_to(body);
            let n = b.load_local(n_slot, LoadKind::I64);
            let i = b.load_local(i_slot, LoadKind::I64);
            let i = b.binop_imm(BinOp::Sub, i, 1);
            let ten = b.imm(10);
            let digit = b.binop(BinOp::Modu, n, ten);
            let digit = b.binop_imm(BinOp::Add, digit, i64::from(b'0'));
            let base = b.local_addr(buf);
            let at = b.binop(BinOp::Add, base, i);
            b.store(at, digit, StoreKind::I8);
            let q = b.binop(BinOp::Divu, n, ten);
            b.store_local(n_slot, q, StoreKind::I64);
            b.store_local(i_slot, i, StoreKind::I64);
            b.branch_nonzero(q, body, done);
            b.switch_to(done);
            let i = b.load_local(i_slot, LoadKind::I64);
            let base = b.local_addr(buf);
            let at = b.binop(BinOp::Add, base, i);
            let end = b.imm(DIGITS);
            let len = b.binop(BinOp::Sub, end, i);
            write_bytes(&mut b, at, len);
            b.jmp(after);
            b.switch_to(after);
            if k == 0 {
                write_bytes(&mut b, p[3], p[4]);
            }
        }
        b.jmp(tail);
        b.switch_to(tail);
        let (ptr, len) = (b.imm_data(newline), b.imm(1));
        write_bytes(&mut b, ptr, len);
        let _ = b.call_c(abort, Vec::new(), FpMask::EMPTY, false);
        b.unreachable();
        b.place_region_members();
        b.set_end_pc(pc + 1);
        self.ssa_funcs.push(b.finish());
    }
}
