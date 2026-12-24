//! Fortran formatted, list-directed, internal-file, and unformatted I/O lowering.

mod open;
mod read;
mod write;

use crate::badc_backend::debug_info::VOID_PTR;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::target::CallConv;
use crate::badc_codegen::types::Ty;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::expr::RVal;
use super::runtime::{
    emit_ftell_i64, emit_unit_to_slot_idx, ensure_io_backspace, ensure_io_sync_mode,
};
use super::stmt::FuncIrGen;
use super::{NEWUNIT_BASE, TOTAL_UNIT_SLOTS, USER_UNIT_SLOTS, load_store_for_scalar};

use self::open::UnitAccess;

/// Bytes a statement reserves for the state of the format engine
/// (`libc/lib/fortran_fmt.c`), which reads its record from offsets 0 and 8.
pub(super) const FMT_STATE_SIZE: i64 = 160;

/// The offset of the record's length in the engine state, past the record.
pub(super) const FMT_STATE_LEN: i64 = 8;

/// The offset of the condition message in the engine state: past the record's
/// 64-bit fields and two pointers of `ptr_size` bytes.
pub(super) fn fmt_state_msg(ptr_size: u32) -> i64 {
    48 + 2 * i64::from(ptr_size)
}

/// The offset of the byte that is set in the decimal mode COMMA in the engine
/// state: past the message, seven `int`s and two `char`s.
pub(super) fn fmt_state_comma(ptr_size: u32) -> i64 {
    fmt_state_msg(ptr_size) + i64::from(ptr_size) + 30
}

/// The text of a format; the engine copies what it keeps, so `temps`, the array
/// temporaries (descriptor, buffer, rank, base) holding it, are freed once it is parsed.
pub(super) struct FormatText {
    pub(super) ptr: ValueId,
    pub(super) len: ValueId,
    pub(super) temps: Vec<(ValueId, ValueId, usize, BaseType)>,
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    pub(super) fn emit_desc_total_elems(&mut self, desc_ptr: ValueId, rank: usize) -> ValueId {
        let mut total = self.b.imm(1);
        for d in 0..rank {
            let ext = self.desc_load_i64(desc_ptr, desc_dim_extent_off(d));
            let ext_nn = self.clamp_min_i64(ext, 0);
            total = self.b.binop(BinOp::Mul, total, ext_nn);
        }
        total
    }

    pub(super) fn emit_desc_elem_at_linear(
        &mut self,
        desc_ptr: ValueId,
        rank: usize,
        lin_idx: ValueId,
    ) -> ValueId {
        let mut ptr = self.b.load(desc_ptr, LoadKind::I64);
        let mut rem = lin_idx;
        for d in 0..rank {
            let stride = self.desc_load_i64(desc_ptr, desc_dim_stride_off(d));
            let idx_d = if d + 1 < rank {
                let ext = self.desc_load_i64(desc_ptr, desc_dim_extent_off(d));
                let cur = self.b.binop(BinOp::Mod, rem, ext);
                rem = self.b.binop(BinOp::Div, rem, ext);
                cur
            } else {
                rem
            };
            let byte_off = self.b.binop(BinOp::Mul, idx_d, stride);
            ptr = self.b.binop(BinOp::Add, ptr, byte_off);
        }
        ptr
    }

    pub(super) fn emit_internal_copy(
        &mut self,
        buf: ValueId,
        cap: ValueId,
        pos_slot: i64,
        ptr: ValueId,
        len: ValueId,
    ) {
        let pos = self.b.load_local(pos_slot, LoadKind::I64);
        let rem = self.b.binop(BinOp::Sub, cap, pos);
        let has_rem = self.b.binop_imm(BinOp::Gt, rem, 0);
        let copy_bb = self.b.new_block();
        let skip_bb = self.b.new_block();
        self.b.branch_nonzero(has_rem, copy_bb, skip_bb);

        self.b.switch_to(copy_bb);
        let len_cl = self.clamp_min_i64(len, 0);
        let n = self.min_i64(len_cl, rem);
        let dst = self.b.binop(BinOp::Add, buf, pos);
        self.emit_guarded_memcpy(dst, ptr, n);
        let new_pos = self.b.binop(BinOp::Add, pos, n);
        self.b.store_local(pos_slot, new_pos, StoreKind::I64);
        self.b.jmp(skip_bb);

        self.b.switch_to(skip_bb);
    }

    /// Bring unit `unit` to transfer `mode`; a WRITE gives its status `st`.
    pub(super) fn emit_sync_unit_mode(&mut self, unit: ValueId, mode: i64, st: Option<ValueId>) {
        let sync_pc = ensure_io_sync_mode(self.m);
        let mv = self.b.imm(mode);
        let st = st.unwrap_or_else(|| self.b.imm(0));
        self.b.call(
            sync_pc,
            alloc::vec![unit, mv, st],
            3,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
    }

    /// The status `[status, message, stream, connection]` of a statement on a unit, which
    /// `__badc_f90_io_check` (libc/lib/fortran_ioerr.c) completes: none yet, on the stream
    /// `fp` and the connection row `row`. Returns its address.
    pub(super) fn emit_io_status(&mut self, fp: ValueId, row: ValueId) -> ValueId {
        let slot = self.b.alloc_synthetic_struct(32, 8);
        let st = self.b.local_addr(slot);
        let z = self.b.imm(0);
        self.store_io_status(st, z, z);
        self.store_io_stream(st, fp, row);
        st
    }

    pub(super) fn store_io_status(&mut self, st: ValueId, status: ValueId, msg: ValueId) {
        self.b.store(st, status, StoreKind::I64);
        let p = self.b.binop_imm(BinOp::Add, st, 8);
        self.b.store(p, msg, StoreKind::I64);
    }

    pub(super) fn store_io_stream(&mut self, st: ValueId, fp: ValueId, row: ValueId) {
        let p = self.b.binop_imm(BinOp::Add, st, 16);
        self.b.store(p, fp, StoreKind::I64);
        let p = self.b.binop_imm(BinOp::Add, st, 24);
        self.b.store(p, row, StoreKind::I64);
    }

    /// Complete the status `st` with the `status` and `msg` of the transfer and the state
    /// of its stream, for the statement kind `op` that `__badc_f90_io_check` takes.
    pub(super) fn emit_io_check(
        &mut self,
        st: ValueId,
        status: ValueId,
        msg: ValueId,
        op: ValueId,
    ) {
        let args = alloc::vec![st, status, msg, op];
        self.fmt_call("__badc_f90_io_check", args, FpMask::EMPTY);
    }

    /// Complete the statement whose status is `st` with its condition specifiers `cond`.
    pub(super) fn complete_io_status(&mut self, st: ValueId, cond: &HirIoCond) {
        let status = self.b.load(st, LoadKind::I64);
        let p = self.b.binop_imm(BinOp::Add, st, 8);
        let msg = self.b.load(p, LoadKind::I64);
        self.complete_io(status, msg, cond, false);
    }

    /// The address of the connection row of the unit in `slot_idx` (libc/lib/fortran_unit.c).
    pub(super) fn emit_unit_conn_row(&mut self, slot_idx: ValueId) -> ValueId {
        let conn_g = self.m.ensure_unit_conn_table();
        let conn = self.m.emit_runtime_global(&mut self.b, conn_g);
        let off = self.b.binop_imm(BinOp::Shl, slot_idx, 4);
        self.b.binop(BinOp::Add, conn, off)
    }

    pub(super) fn emit_reset_slot_mode(&mut self, slot_idx: ValueId) {
        self.emit_set_slot_mode(slot_idx, 0);
    }

    /// Set the mode of the unit in `slot_idx`, as `__f90_io_sync_mode` numbers them.
    fn emit_set_slot_mode(&mut self, slot_idx: ValueId, mode: i64) {
        let modes_g = self.m.ensure_unit_modes_table();
        let modes_base = self.m.emit_runtime_global(&mut self.b, modes_g);
        let mode_slot = self.b.binop(BinOp::Add, modes_base, slot_idx);
        let v = self.b.imm(mode);
        self.b.store(mode_slot, v, StoreKind::I8);
    }

    /// The mode of the unit in `slot_idx`, as `__f90_io_sync_mode` numbers them.
    fn emit_slot_mode(&mut self, slot_idx: ValueId) -> ValueId {
        let modes_g = self.m.ensure_unit_modes_table();
        let modes_base = self.m.emit_runtime_global(&mut self.b, modes_g);
        let mode_slot = self.b.binop(BinOp::Add, modes_base, slot_idx);
        self.b.load(mode_slot, LoadKind::U8)
    }

    pub(super) fn field_array_desc(
        &mut self,
        f: &DerivedField,
        fptr: ValueId,
    ) -> (ValueId, ValueId) {
        if f.is_allocatable || f.is_pointer || f.ty.uses_descriptor() {
            (fptr, self.load_desc_elem_size(fptr))
        } else {
            let esz = self.elem_size_bytes(f.ty.base);
            let sdims =
                f.ty.array
                    .as_ref()
                    .map(|a| a.dims.as_slice())
                    .unwrap_or(&[]);
            let dp = self.alloc_static_contiguous_desc(fptr, esz, sdims);
            (dp, self.b.imm(esz))
        }
    }

    pub(super) fn emit_derived_leaf_foreach(
        &mut self,
        did: DerivedId,
        agg_ptr: ValueId,
        depth: usize,
        on_leaf: &mut impl FnMut(&mut Self, ValueId, BaseType, Option<ValueId>),
    ) {
        if depth >= 16 {
            return;
        }
        let fields = self.m.hir.types.get_derived(did).fields.clone();
        for f in fields {
            let fptr = self.b.binop_imm(BinOp::Add, agg_ptr, f.offset as i64);
            if f.ty.is_array() {
                let (desc_ptr, esz) = self.field_array_desc(&f, fptr);
                let bt = f.ty.base;
                let cl = bt.is_character().then_some(esz);
                self.emit_array_foreach(desc_ptr, f.ty.rank(), |this, elem_ptr| {
                    if let BaseType::Derived(sub_did) = bt {
                        this.emit_derived_leaf_foreach(sub_did, elem_ptr, depth + 1, on_leaf);
                    } else {
                        on_leaf(this, elem_ptr, bt, cl);
                    }
                });
            } else {
                let (p, cl) = self.derived_scalar_field_ptr_and_len(&f, fptr);
                let guard_bb = if f.is_pointer || f.is_allocatable {
                    let run_bb = self.b.new_block();
                    let skip_bb = self.b.new_block();
                    self.b.branch_nonzero(p, run_bb, skip_bb);
                    self.b.switch_to(run_bb);
                    Some(skip_bb)
                } else {
                    None
                };
                if let BaseType::Derived(sub_did) = f.ty.base {
                    self.emit_derived_leaf_foreach(sub_did, p, depth + 1, on_leaf);
                } else {
                    on_leaf(self, p, f.ty.base, cl);
                }
                if let Some(skip_bb) = guard_bb {
                    self.b.jmp(skip_bb);
                    self.b.switch_to(skip_bb);
                }
            }
        }
    }

    /// The address and length of the format `fmt` names: a FORMAT statement's or a
    /// character constant's text, or a character variable's value. A format given at run
    /// time is checked first against the rules of F2018 13.3 that the engine does not need to
    /// read it (`libc/lib/fortran_fmtcheck.c`): one that breaks a rule gets the length 0, an
    /// invalid format. A constant one is checked at compile time.
    pub(super) fn format_spec(&mut self, fmt: &HirIoFmt) -> Option<FormatText> {
        let text = match fmt {
            HirIoFmt::Label(lbl) => format!("({})", self.proc.formats.get(lbl)?),
            HirIoFmt::Expr(e) => match &e.kind {
                HirExprKind::Const(ConstVal::Char(bytes)) => {
                    String::from_utf8_lossy(bytes).into_owned()
                }
                // F2018 13.2.2: the elements of a character array, concatenated in
                // array element order.
                _ if e.ty.is_array() => {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    else {
                        return None;
                    };
                    let (rank, base) = (e.ty.rank(), e.ty.base);
                    let (tdesc, tbuf) = self.clone_array_to_temp(desc_ptr, rank, base);
                    let esz = self.load_desc_elem_size(desc_ptr);
                    let n = self.emit_desc_total_elems(desc_ptr, rank);
                    let len = self.b.binop(BinOp::Mul, esz, n);
                    let len = self.fmt_call(
                        "__badc_f90_fmt_check",
                        alloc::vec![tbuf, len],
                        FpMask::EMPTY,
                    );
                    let mut temps = alloc::vec![(tdesc, tbuf, rank, base)];
                    temps.extend(owned_buf.map(|ob| (desc_ptr, ob, rank, base)));
                    return Some(FormatText {
                        ptr: tbuf,
                        len,
                        temps,
                    });
                }
                _ => match self.eval_expr(e) {
                    RVal::Char { ptr, len } => {
                        let len = self.fmt_call(
                            "__badc_f90_fmt_check",
                            alloc::vec![ptr, len],
                            FpMask::EMPTY,
                        );
                        let temps = Vec::new();
                        return Some(FormatText { ptr, len, temps });
                    }
                    _ => return None,
                },
            },
            _ => return None,
        };
        let off = self.m.intern_bytes(text.as_bytes(), false);
        let (ptr, len) = (self.b.imm_data(off), self.b.imm(text.len() as i64));
        let temps = Vec::new();
        Some(FormatText { ptr, len, temps })
    }

    /// Call engine entry `name` with `args`, `double` where `fp` has the bit.
    pub(super) fn fmt_call(
        &mut self,
        name: &'static str,
        args: Vec<ValueId>,
        fp: FpMask,
    ) -> ValueId {
        let (_, callee) = self.m.runtime_c_fn(name);
        self.b.call_c(callee, args, fp, false)
    }

    /// Bounds-checked lookup in `units_table`; returns `(slot_idx, slot_ptr, fp)`
    /// with `slot_idx = -1`, `slot_ptr = 0`, and `fp = 0` when out of range.
    pub(super) fn load_unit_slot_and_fp(&mut self, unit: ValueId) -> (ValueId, ValueId, ValueId) {
        let units_g = self.m.ensure_units_table();
        let slot_idx = emit_unit_to_slot_idx(&mut self.b, unit);
        let slot_s = self.b.alloc_synthetic_local();
        let fp_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(slot_s, z, StoreKind::I64);
        self.b.store_local(fp_s, z, StoreKind::I64);
        let in_range = self.b.binop_imm(BinOp::Ge, slot_idx, 0);
        let load_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(in_range, load_bb, done_bb);
        self.b.switch_to(load_bb);
        let base = self.m.emit_runtime_global(&mut self.b, units_g);
        let off = self.b.binop_imm(BinOp::Shl, slot_idx, 3);
        let slot = self.b.binop(BinOp::Add, base, off);
        let fp = self.b.load(slot, LoadKind::I64);
        self.b.store_local(slot_s, slot, StoreKind::I64);
        self.b.store_local(fp_s, fp, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        (
            slot_idx,
            self.b.load_local(slot_s, LoadKind::I64),
            self.b.load_local(fp_s, LoadKind::I64),
        )
    }

    pub(super) fn store_iostat(&mut self, ios: &HirExpr, val: ValueId) {
        let ptr = self.eval_lvalue_ptr(ios);
        let (_, sk, _, _, _) = load_store_for_scalar(ios.ty.base);
        self.b.store(ptr, val, sk);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lower_open_stmt(
        &mut self,
        unit: &HirExpr,
        file: Option<&HirExpr>,
        status: Option<&HirExpr>,
        form: Option<&HirExpr>,
        (access, recl): (Option<&HirExpr>, Option<&HirExpr>),
        action: Option<&HirExpr>,
        position: Option<&HirExpr>,
        (cond, newunit): (&HirIoCond, Option<&HirExpr>),
        modes: &HirIoModes,
    ) {
        let units_g = self.m.ensure_units_table();
        let (slot_idx, in_range, assigned_unit) = if newunit.is_some() {
            // Scan `units_table[256..512]` for a free NULL slot; assign negative NEWUNIT (-10..-265).
            let cand_s = self.b.alloc_synthetic_local();
            let c_start = self.b.imm(USER_UNIT_SLOTS);
            self.b.store_local(cand_s, c_start, StoreKind::I64);
            let scan_head = self.b.new_block();
            let scan_body = self.b.new_block();
            let scan_next = self.b.new_block();
            let scan_done = self.b.new_block();
            self.b.jmp(scan_head);
            self.b.switch_to(scan_head);
            let cand = self.b.load_local(cand_s, LoadKind::I64);
            let lt_end = self.b.binop_imm(BinOp::Lt, cand, TOTAL_UNIT_SLOTS);
            self.b.branch_nonzero(lt_end, scan_body, scan_done);
            self.b.switch_to(scan_body);
            let base = self.m.emit_runtime_global(&mut self.b, units_g);
            let off = self.b.binop_imm(BinOp::Shl, cand, 3);
            let slot = self.b.binop(BinOp::Add, base, off);
            let fp_cur = self.b.load(slot, LoadKind::I64);
            self.b.branch_nonzero(fp_cur, scan_next, scan_done);
            self.b.switch_to(scan_next);
            let ncand = self.b.binop_imm(BinOp::Add, cand, 1);
            self.b.store_local(cand_s, ncand, StoreKind::I64);
            self.b.jmp(scan_head);
            self.b.switch_to(scan_done);
            let chosen = self.b.load_local(cand_s, LoadKind::I64);
            let ok = self.b.binop_imm(BinOp::Ult, chosen, TOTAL_UNIT_SLOTS);
            let nu_origin = self.b.imm(NEWUNIT_BASE + USER_UNIT_SLOTS);
            let u_val = self.b.binop(BinOp::Sub, nu_origin, chosen);
            (chosen, ok, u_val)
        } else {
            let u = self.eval_scalar_i64(unit);
            let ok = self.b.binop_imm(BinOp::Ult, u, USER_UNIT_SLOTS);
            (u, ok, u)
        };

        let z = self.b.imm(0);
        let st = self.emit_io_status(z, z);
        let one = self.b.imm(1);
        let failed_msg = self.cstr("OPEN failed");
        self.store_io_status(st, one, failed_msg);

        let open_bb = self.b.new_block();
        let after_bb = self.b.new_block();
        self.b.branch_nonzero(in_range, open_bb, after_bb);

        self.b.switch_to(open_bb);
        let base = self.m.emit_runtime_global(&mut self.b, units_g);
        let off = self.b.binop_imm(BinOp::Shl, slot_idx, 3);
        let slot = self.b.binop(BinOp::Add, base, off);
        let names_g = self.m.ensure_unit_names_table();
        let names_base = self.m.emit_runtime_global(&mut self.b, names_g);
        let name_slot = self.b.binop(BinOp::Add, names_base, off);
        // Status codes: 0=UNKNOWN, 1=NEW, 2=OLD, 3=REPLACE, 4=SCRATCH, -1=INVALID.
        let status_code = self.eval_open_spec_code(
            status,
            0,
            &[
                (b"unknown", 0),
                (b"new", 1),
                (b"old", 2),
                (b"replace", 3),
                (b"scratch", 4),
            ],
        );
        // Action codes: 0=READWRITE, 1=READ, 2=WRITE, -1=INVALID.
        let action_code =
            self.eval_open_spec_code(action, 0, &[(b"readwrite", 0), (b"read", 1), (b"write", 2)]);
        // Position codes: 0=ASIS, 1=REWIND, 2=APPEND, -1=INVALID.
        let pos_code =
            self.eval_open_spec_code(position, 0, &[(b"asis", 0), (b"rewind", 1), (b"append", 2)]);
        // Access codes: 0=SEQUENTIAL, 1=DIRECT, 2=STREAM, -1=INVALID. A direct-access
        // connection takes a positive record length (F2018 12.5.6.15).
        let access_code = self.eval_open_spec_code(
            access,
            0,
            &[(b"sequential", 0), (b"direct", 1), (b"stream", 2)],
        );
        let recl_v = match recl {
            Some(e) => self.eval_scalar_i64(e),
            None => self.b.imm(0),
        };
        // Form codes: 0=FORMATTED, 1=UNFORMATTED, by default per the access (F2018 12.5.6.11).
        let form_code = match form {
            Some(_) => self.eval_open_spec_code(form, 0, &[(b"formatted", 0), (b"unformatted", 1)]),
            None => self.b.binop_imm(BinOp::Ne, access_code, 0),
        };
        let given = file.map(|fe| self.eval_trimmed_cstr(fe));
        let fname = given.or_else(|| {
            newunit.is_none().then(|| {
                let buf = self.b.alloc_synthetic_struct(24, 8);
                let buf = self.b.local_addr(buf);
                let args = alloc::vec![buf, assigned_unit];
                self.fmt_call("__badc_f90_unit_file", args, FpMask::EMPTY)
            })
        });
        let scratch = match fname {
            Some(_) => self.b.binop_imm(BinOp::Eq, status_code, 4),
            None => self.b.imm(1),
        };
        let spec = self.open_spec_word(
            [
                (access.is_some(), access_code),
                (form.is_some(), form_code),
                (action.is_some(), action_code),
                (position.is_some(), pos_code),
                (status.is_some(), status_code),
            ],
            scratch,
            (recl.is_some(), recl_v),
        );
        // A unit connected to the file keeps its connection (F2018 12.5.6.1).
        let held_fp = self.b.load(slot, LoadKind::I64);
        let name = given.unwrap_or_else(|| self.b.imm(0));
        let modes = self.io_mode_word(modes, false);
        let row = self.emit_unit_conn_row(slot_idx);
        let args = alloc::vec![held_fp, row, name, spec, modes];
        let held = self.fmt_call("__badc_f90_open_held", args, FpMask::EMPTY);
        let trunc_g = self.m.ensure_unit_trunc();
        let trunc_p = self.m.emit_runtime_global(&mut self.b, trunc_g);
        let trunc = self
            .b
            .imm_code(self.m.ensure_runtime_c_fn("__badc_f90_trunc"));
        self.b.store(trunc_p, trunc, StoreKind::I64);
        let kept = self.b.binop_imm(BinOp::Ge, held, 0);
        let kept_bb = self.b.new_block();
        let reconnect_bb = self.b.new_block();
        self.b.branch_nonzero(kept, kept_bb, reconnect_bb);
        self.b.switch_to(kept_bb);
        self.b.store(st, held, StoreKind::I64);
        self.b.jmp(after_bb);
        self.b.switch_to(reconnect_bb);
        self.b.store(st, z, StoreKind::I64);
        let old_name = self.b.load(name_slot, LoadKind::I64);
        let free_name_bb = self.b.new_block();
        let chk_old_fp_bb = self.b.new_block();
        self.b.branch_nonzero(old_name, free_name_bb, chk_old_fp_bb);
        self.b.switch_to(free_name_bb);
        self.emit_free(old_name);
        let z_nm = self.b.imm(0);
        self.b.store(name_slot, z_nm, StoreKind::I64);
        self.b.jmp(chk_old_fp_bb);

        self.b.switch_to(chk_old_fp_bb);
        let old_fp = self.b.load(slot, LoadKind::I64);
        let close_old_bb = self.b.new_block();
        let do_open_bb = self.b.new_block();
        self.b.branch_nonzero(old_fp, close_old_bb, do_open_bb);
        self.b.switch_to(close_old_bb);
        let fclose_b = self
            .m
            .ensure_libc_fn("fclose", &[VOID_PTR], Ty::Int as i64, false);
        self.store_io_stream(st, old_fp, z);
        let close = self.b.imm(2);
        self.emit_io_check(st, z, z, close);
        self.b.store(slot, z, StoreKind::I64);
        self.b.jmp(do_open_bb);

        self.b.switch_to(do_open_bb);
        // Open all unit files in C binary mode so Windows avoids CRLF translation that breaks
        // BACKSPACE byte scanning and INQUIRE(SIZE=); readline strips '\r' explicitly.
        let is_direct = self.b.binop_imm(BinOp::Eq, access_code, 1);
        let direct_recl = self.b.binop(BinOp::Mul, is_direct, recl_v);
        let no_recl = self.b.binop_imm(BinOp::Le, direct_recl, 0);
        let recl_bad = self.b.binop(BinOp::And, is_direct, no_recl);

        let fp_s = self.b.alloc_synthetic_local();
        let fname_s = self.b.alloc_synthetic_local();
        // STATUS='NEW' and a file that exists.
        let exists_s = self.b.alloc_synthetic_local();
        let z0 = self.b.imm(0);
        self.b.store_local(fp_s, z0, StoreKind::I64);
        self.b.store_local(fname_s, z0, StoreKind::I64);
        self.b.store_local(exists_s, z0, StoreKind::I64);

        let s_ok = self.b.binop_imm(BinOp::Ge, status_code, 0);
        let a_ok = self.b.binop_imm(BinOp::Ge, action_code, 0);
        let p_ok = self.b.binop_imm(BinOp::Ge, pos_code, 0);
        let f_ok = self.b.binop_imm(BinOp::Ge, form_code, 0);
        let p_ok = self.b.binop(BinOp::And, p_ok, f_ok);
        let sa_ok = self.b.binop(BinOp::And, s_ok, a_ok);
        let specs_ok = self.b.binop(BinOp::And, sa_ok, p_ok);
        let ac_ok = self.b.binop_imm(BinOp::Ge, access_code, 0);
        let specs_ok = self.b.binop(BinOp::And, specs_ok, ac_ok);
        let recl_ok = self.b.binop_imm(BinOp::Eq, recl_bad, 0);
        let specs_ok = self.b.binop(BinOp::And, specs_ok, recl_ok);
        let valid_specs_bb = self.b.new_block();
        let open_done_bb = self.b.new_block();
        self.b
            .branch_nonzero(specs_ok, valid_specs_bb, open_done_bb);

        self.b.switch_to(valid_specs_bb);
        let is_scratch = self.b.binop_imm(BinOp::Eq, status_code, 4);
        let scratch_bb = self.b.new_block();
        let file_bb = self.b.new_block();
        if fname.is_some() {
            self.b.branch_nonzero(is_scratch, scratch_bb, file_bb);
        } else {
            self.b.jmp(scratch_bb);
        }

        self.b.switch_to(scratch_bb);
        let tfp = self.emit_unit_open(None, UnitAccess::Replace);
        self.b.store_local(fp_s, tfp, StoreKind::I64);
        self.b.jmp(open_done_bb);

        self.b.switch_to(file_bb);
        if let Some(fname_cstr) = fname {
            self.b.store_local(fname_s, fname_cstr, StoreKind::I64);
            let open_mode = |this: &mut Self, access: UnitAccess| -> ValueId {
                this.emit_unit_open(Some(fname_cstr), access)
            };
            let is_read = self.b.binop_imm(BinOp::Eq, action_code, 1);
            let is_write = self.b.binop_imm(BinOp::Eq, action_code, 2);
            let not_append = self.b.binop_imm(BinOp::Ne, pos_code, 2);
            let write_trunc = self.b.binop(BinOp::And, is_write, not_append);

            let is_new = self.b.binop_imm(BinOp::Eq, status_code, 1);
            let is_old = self.b.binop_imm(BinOp::Eq, status_code, 2);
            let is_rep = self.b.binop_imm(BinOp::Eq, status_code, 3);
            let new_bb = self.b.new_block();
            let chk_old_bb = self.b.new_block();
            let old_bb = self.b.new_block();
            let chk_rep_bb = self.b.new_block();
            let rep_bb = self.b.new_block();
            let unk_bb = self.b.new_block();

            self.b.branch_nonzero(is_new, new_bb, chk_old_bb);

            // STATUS='NEW': fail if file exists, otherwise create with "w+b".
            self.b.switch_to(new_bb);
            let probe_new = open_mode(self, UnitAccess::Read);
            let exists_bb = self.b.new_block();
            let create_bb = self.b.new_block();
            self.b.branch_nonzero(probe_new, exists_bb, create_bb);
            self.b.switch_to(exists_bb);
            self.b
                .call_c(fclose_b, alloc::vec![probe_new], FpMask::EMPTY, false);
            self.b.store_local(exists_s, one, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(create_bb);
            let nf_new = open_mode(self, UnitAccess::Replace);
            self.b.store_local(fp_s, nf_new, StoreKind::I64);
            self.b.jmp(open_done_bb);

            // STATUS='OLD': file must exist.
            self.b.switch_to(chk_old_bb);
            self.b.branch_nonzero(is_old, old_bb, chk_rep_bb);
            self.b.switch_to(old_bb);
            let old_r_bb = self.b.new_block();
            let old_chk_w = self.b.new_block();
            let old_w_bb = self.b.new_block();
            let old_rw_bb = self.b.new_block();
            self.b.branch_nonzero(is_read, old_r_bb, old_chk_w);
            self.b.switch_to(old_r_bb);
            let f_or = open_mode(self, UnitAccess::Read);
            self.b.store_local(fp_s, f_or, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(old_chk_w);
            self.b.branch_nonzero(write_trunc, old_w_bb, old_rw_bb);
            self.b.switch_to(old_w_bb);
            let probe_old = open_mode(self, UnitAccess::Read);
            let old_ok_bb = self.b.new_block();
            self.b.branch_nonzero(probe_old, old_ok_bb, open_done_bb);
            self.b.switch_to(old_ok_bb);
            self.b
                .call_c(fclose_b, alloc::vec![probe_old], FpMask::EMPTY, false);
            let f_ow = open_mode(self, UnitAccess::Replace);
            self.b.store_local(fp_s, f_ow, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(old_rw_bb);
            let f_orw = open_mode(self, UnitAccess::Update);
            self.b.store_local(fp_s, f_orw, StoreKind::I64);
            self.b.jmp(open_done_bb);

            // STATUS='REPLACE': truncate/create unless READ-only.
            self.b.switch_to(chk_rep_bb);
            self.b.branch_nonzero(is_rep, rep_bb, unk_bb);
            self.b.switch_to(rep_bb);
            let rep_r_bb = self.b.new_block();
            let rep_w_bb = self.b.new_block();
            self.b.branch_nonzero(is_read, rep_r_bb, rep_w_bb);
            self.b.switch_to(rep_r_bb);
            let f_rr = open_mode(self, UnitAccess::Read);
            self.b.store_local(fp_s, f_rr, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(rep_w_bb);
            let f_rw = open_mode(self, UnitAccess::Replace);
            self.b.store_local(fp_s, f_rw, StoreKind::I64);
            self.b.jmp(open_done_bb);

            // STATUS='UNKNOWN': open existing without truncating, creating only if missing.
            self.b.switch_to(unk_bb);
            let unk_r_bb = self.b.new_block();
            let unk_chk_w = self.b.new_block();
            let unk_w_bb = self.b.new_block();
            let unk_rw_bb = self.b.new_block();
            self.b.branch_nonzero(is_read, unk_r_bb, unk_chk_w);
            self.b.switch_to(unk_r_bb);
            let f_ur = open_mode(self, UnitAccess::Read);
            self.b.store_local(fp_s, f_ur, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(unk_chk_w);
            self.b.branch_nonzero(write_trunc, unk_w_bb, unk_rw_bb);
            self.b.switch_to(unk_w_bb);
            let f_uw = open_mode(self, UnitAccess::Replace);
            self.b.store_local(fp_s, f_uw, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(unk_rw_bb);
            let ex = open_mode(self, UnitAccess::Update);
            self.b.store_local(fp_s, ex, StoreKind::I64);
            let mk_bb = self.b.new_block();
            self.b.branch_zero(ex, mk_bb, open_done_bb);
            self.b.switch_to(mk_bb);
            let nf_u = open_mode(self, UnitAccess::Replace);
            self.b.store_local(fp_s, nf_u, StoreKind::I64);
            self.b.jmp(open_done_bb);
        } else {
            self.b.jmp(open_done_bb);
        }

        self.b.switch_to(open_done_bb);
        let fp = self.b.load_local(fp_s, LoadKind::I64);
        let is_append_v = self.b.binop_imm(BinOp::Eq, pos_code, 2);
        let fp_ok = self.b.binop_imm(BinOp::Ne, fp, 0);
        let do_seek = self.b.binop(BinOp::And, is_append_v, fp_ok);
        let seek_bb = self.b.new_block();
        let after_seek_bb = self.b.new_block();
        self.b.branch_nonzero(do_seek, seek_bb, after_seek_bb);
        self.b.switch_to(seek_bb);
        let fseek_b = self.m.ensure_fseek();
        let z_off = self.b.imm(0);
        let seek_end = self.b.imm(2);
        self.b.call_c(
            fseek_b,
            alloc::vec![fp, z_off, seek_end],
            FpMask::EMPTY,
            false,
        );
        self.b.jmp(after_seek_bb);
        self.b.switch_to(after_seek_bb);

        self.b.store(slot, fp, StoreKind::I64);
        self.emit_reset_slot_mode(slot_idx);
        let recl_g = self.m.ensure_unit_recl_table();
        let recl_base = self.m.emit_runtime_global(&mut self.b, recl_g);
        let recl_slot = self.b.binop(BinOp::Add, recl_base, off);
        self.b.store(recl_slot, direct_recl, StoreKind::I64);
        let fname_cstr = self.b.load_local(fname_s, LoadKind::I64);
        let has_fname = self.b.binop_imm(BinOp::Ne, fname_cstr, 0);
        let save_nm_cond = self.b.binop(BinOp::And, fp_ok, has_fname);
        let save_nm_bb = self.b.new_block();
        let after_nm_bb = self.b.new_block();
        self.b.branch_nonzero(save_nm_cond, save_nm_bb, after_nm_bb);
        self.b.switch_to(save_nm_bb);
        let strlen_b = self
            .m
            .ensure_libc_fn("strlen", &[VOID_PTR], self.m.size_tag(), false);
        let slen = self
            .b
            .call_c(strlen_b, alloc::vec![fname_cstr], FpMask::EMPTY, false);
        let alloc_n = self.b.binop_imm(BinOp::Add, slen, 1);
        let heap_p = self.emit_malloc(alloc_n);
        let copy_nm_bb = self.b.new_block();
        self.b.branch_nonzero(heap_p, copy_nm_bb, after_nm_bb);
        self.b.switch_to(copy_nm_bb);
        self.emit_guarded_memcpy(heap_p, fname_cstr, alloc_n);
        self.b.store(name_slot, heap_p, StoreKind::I64);
        self.b.jmp(after_nm_bb);
        self.b.switch_to(after_nm_bb);
        let fail_bb = self.b.new_block();
        let os_bb = self.b.new_block();
        let spec_bb = self.b.new_block();
        let opened_bb = self.b.new_block();
        self.b.branch_nonzero(fp, opened_bb, fail_bb);
        self.b.switch_to(fail_bb);
        self.b.branch_nonzero(specs_ok, os_bb, spec_bb);
        self.b.switch_to(os_bb);
        let exists = self.b.load_local(exists_s, LoadKind::I64);
        let args = alloc::vec![fname_cstr, exists, st];
        self.fmt_call("__badc_f90_open_fail", args, FpMask::EMPTY);
        self.b.jmp(opened_bb);
        self.b.switch_to(spec_bb);
        self.store_io_status(st, one, failed_msg);
        self.b.jmp(opened_bb);
        self.b.switch_to(opened_bb);
        if let Some(nu) = newunit {
            let set_nu = self.b.new_block();
            self.b.branch_nonzero(fp, set_nu, after_bb);
            self.b.switch_to(set_nu);
            self.store_iostat(nu, assigned_unit);
            self.b.jmp(after_bb);
        } else {
            self.b.jmp(after_bb);
        }

        self.b.switch_to(after_bb);
        self.complete_io_status(st, cond);
    }

    /// The mode word of `modes` (libc/lib/fortran_fmt.c), in the order of [`IO_MODES`];
    /// an internal file takes no PAD= (`internal`), as in gfortran.
    pub(super) fn io_mode_word(&mut self, modes: &HirIoModes, internal: bool) -> ValueId {
        let mut word = self.b.imm(0);
        for (k, (m, (_, values))) in modes.iter().zip(IO_MODES).enumerate() {
            let Some(e) = m.as_ref().filter(|_| !(internal && k == 3)) else {
                continue;
            };
            let cases: Vec<(&[u8], i64)> = (values.iter().zip(1..))
                .map(|(v, c)| (v.as_bytes(), c))
                .collect();
            let code = self.eval_open_spec_code(Some(e), 0, &cases);
            let field = self.b.binop_imm(BinOp::And, code, 15);
            let field = self.b.binop_imm(BinOp::Shl, field, 4 * k as i64);
            word = self.or_folded(word, field);
        }
        word
    }

    /// Give the engine state `st` the modes of its statement, `modes`, over those of the
    /// connection of `unit`; nothing for an internal file under no mode specifier.
    pub(super) fn emit_fmt_modes(&mut self, st: ValueId, unit: Option<ValueId>, modes: ValueId) {
        if unit.is_some() || self.b.peek_imm(modes) != Some(0) {
            self.fmt_modes_call(st, unit, modes);
        }
    }

    /// `__badc_f90_fmt_modes` of the state `st`, the connection of `unit`, or none for an
    /// internal file, and the statement's mode word `modes`: 0, or IOSTAT 5002.
    pub(super) fn fmt_modes_call(
        &mut self,
        st: ValueId,
        unit: Option<ValueId>,
        modes: ValueId,
    ) -> ValueId {
        let (conn, unit) = match unit {
            Some(u) => {
                let g = self.m.ensure_unit_conn_table();
                (self.m.emit_runtime_global(&mut self.b, g), u)
            }
            None => (self.b.imm(0), self.b.imm(-1)),
        };
        let args = alloc::vec![st, conn, unit, modes];
        self.fmt_call("__badc_f90_fmt_modes", args, FpMask::EMPTY)
    }

    /// `a | b`, a constant when both are.
    fn or_folded(&mut self, a: ValueId, b: ValueId) -> ValueId {
        match (self.b.peek_imm(a), self.b.peek_imm(b)) {
            (_, Some(k)) => self.b.binop_imm(BinOp::Or, a, k),
            (Some(k), None) => self.b.binop_imm(BinOp::Or, b, k),
            (None, None) => self.b.binop(BinOp::Or, a, b),
        }
    }

    /// The OPEN `__badc_f90_open_held` takes (libc/lib/fortran_unit.c): the ACCESS=,
    /// FORM=, ACTION=, and POSITION= codes in 2 bits each, whether the file is a scratch
    /// file in bit 8, the STATUS= code in bits 9-11, which of these five and RECL= are
    /// given in bits 12-17, and RECL= from bit 20. Constant codes give a constant.
    fn open_spec_word(
        &mut self,
        codes: [(bool, ValueId); 5],
        scratch: ValueId,
        (recl_given, recl): (bool, ValueId),
    ) -> ValueId {
        let mut given = i64::from(recl_given) << 5;
        let mut fields = alloc::vec![(scratch, 1, 8), (recl, -1, 20)];
        for (k, (is_given, code)) in codes.into_iter().enumerate() {
            given |= i64::from(is_given) << k;
            fields.push(if k < 4 {
                (code, 3, 2 * k as i64)
            } else {
                (code, 7, 9)
            });
        }
        let mut word = self.b.imm(given << 12);
        for (v, mask, shift) in fields {
            let v = self.b.binop_imm(BinOp::And, v, mask);
            let v = self.b.binop_imm(BinOp::Shl, v, shift);
            word = self.or_folded(word, v);
        }
        word
    }

    /// Complete an I/O statement with the condition specifiers `cond`, whose IOSTAT= value
    /// is `status` and whose message is the C string `msg`, 0 for the default one (F2018
    /// 12.11): IOSTAT= takes the value and IOMSG= the message of a condition, which then
    /// branches to its ERR= or END= label. A condition that no specifier handles ends the
    /// program here unless `ended` says the runtime has done so.
    pub(super) fn complete_io(
        &mut self,
        status: ValueId,
        msg: ValueId,
        cond: &HirIoCond,
        ended: bool,
    ) {
        if let Some(ios) = &cond.iostat {
            self.store_iostat(ios, status);
        }
        if let Some(m) = &cond.iomsg
            && let RVal::Char { ptr, len } = self.eval_expr(m)
        {
            let set_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(status, set_bb, done_bb);
            self.b.switch_to(set_bb);
            let args = alloc::vec![ptr, len, status, msg];
            self.fmt_call("__badc_f90_iomsg", args, FpMask::EMPTY);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        }
        // An error is positive, an end of file -1, an end of record -2.
        let unhandled = match (cond.err, cond.end) {
            _ if ended || cond.iostat.is_some() => None,
            (None, None) => Some(status),
            (None, Some(_)) => {
                let not_end = self.b.binop_imm(BinOp::Ne, status, -1);
                let some = self.b.binop_imm(BinOp::Ne, status, 0);
                Some(self.b.binop(BinOp::And, not_end, some))
            }
            (Some(_), None) => Some(self.b.binop_imm(BinOp::Lt, status, 0)),
            (Some(_), Some(_)) => Some(self.b.binop_imm(BinOp::Lt, status, -1)),
        };
        if let Some(u) = unhandled {
            let fail_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_nonzero(u, fail_bb, done_bb);
            self.b.switch_to(fail_bb);
            self.fmt_call(
                "__badc_f90_io_fail",
                alloc::vec![status, msg],
                FpMask::EMPTY,
            );
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
        }
        if let Some(l) = cond.err {
            let is_err = self.b.binop_imm(BinOp::Gt, status, 0);
            self.emit_branch_to_label(is_err, l);
        }
        if let Some(l) = cond.end {
            let is_end = self.b.binop_imm(BinOp::Eq, status, -1);
            self.emit_branch_to_label(is_end, l);
        }
    }

    /// The engine's `handled` bits for `cond`: 1 for an error, 2 for an end of file, 4 for
    /// an end of record.
    pub(super) fn engine_handled(cond: &HirIoCond) -> i64 {
        let ios = cond.iostat.is_some();
        i64::from(ios || cond.err.is_some())
            | i64::from(ios || cond.end.is_some()) << 1
            | i64::from(ios) << 2
    }

    /// Runtime case-insensitive equality check against a lowercase ASCII literal.
    pub(super) fn emit_cstr_eq_ascii_ci(&mut self, cstr: ValueId, target_lower: &[u8]) -> ValueId {
        let res_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(res_s, z, StoreKind::I64);
        let strlen_b = self
            .m
            .ensure_libc_fn("strlen", &[VOID_PTR], self.m.size_tag(), false);
        let slen = self
            .b
            .call_c(strlen_b, alloc::vec![cstr], FpMask::EMPTY, false);
        let len_ok = self.b.binop_imm(BinOp::Eq, slen, target_lower.len() as i64);
        let chk_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(len_ok, chk_bb, done_bb);
        self.b.switch_to(chk_bb);
        let mut cond = self.b.imm(1);
        for (i, &want) in target_lower.iter().enumerate() {
            let p = self.b.binop_imm(BinOp::Add, cstr, i as i64);
            let ch = self.b.load(p, LoadKind::U8);
            let eq_lo = self.b.binop_imm(BinOp::Eq, ch, i64::from(want));
            let eq_hi = if want.is_ascii_lowercase() {
                self.b.binop_imm(BinOp::Eq, ch, i64::from(want - 32))
            } else {
                eq_lo
            };
            let eq = self.b.binop(BinOp::Or, eq_lo, eq_hi);
            cond = self.b.binop(BinOp::And, cond, eq);
        }
        self.b.store_local(res_s, cond, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(res_s, LoadKind::I64)
    }

    pub(super) fn eval_open_spec_code(
        &mut self,
        expr: Option<&HirExpr>,
        default_code: i64,
        cases: &[(&[u8], i64)],
    ) -> ValueId {
        let Some(e) = expr else {
            return self.b.imm(default_code);
        };
        if let Some(s) = const_char_upper(e) {
            let low = s.to_ascii_lowercase();
            for &(pat, code) in cases {
                if low.as_bytes() == pat {
                    return self.b.imm(code);
                }
            }
            return self.b.imm(-1);
        }
        let cstr = self.eval_trimmed_cstr(e);
        let code_s = self.b.alloc_synthetic_local();
        let m1 = self.b.imm(-1);
        self.b.store_local(code_s, m1, StoreKind::I64);
        let done_bb = self.b.new_block();
        for &(pat, code) in cases {
            let eq = self.emit_cstr_eq_ascii_ci(cstr, pat);
            let hit_bb = self.b.new_block();
            let next_bb = self.b.new_block();
            self.b.branch_nonzero(eq, hit_bb, next_bb);
            self.b.switch_to(hit_bb);
            let cv = self.b.imm(code);
            self.b.store_local(code_s, cv, StoreKind::I64);
            self.b.jmp(done_bb);
            self.b.switch_to(next_bb);
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(code_s, LoadKind::I64)
    }

    pub(crate) fn lower_close_stmt(
        &mut self,
        unit: &HirExpr,
        status: Option<&HirExpr>,
        cond: &HirIoCond,
    ) {
        let u = self.eval_scalar_i64(unit);
        let delete_flag = match status {
            None => None,
            Some(se) => match const_char_upper(se) {
                Some(ref s) if s == "DELETE" => Some(self.b.imm(1)),
                Some(_) => None,
                None => {
                    let cstr = self.eval_trimmed_cstr(se);
                    Some(self.emit_cstr_eq_ascii_ci(cstr, b"delete"))
                }
            },
        };
        let (slot_idx, slot, fp) = self.load_unit_slot_and_fp(u);
        let z = self.b.imm(0);
        let st = self.emit_io_status(fp, z);
        let do_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(fp, do_bb, done_bb);

        self.b.switch_to(do_bb);
        let close = self.b.imm(2);
        self.emit_io_check(st, z, z, close);
        self.b.store(slot, z, StoreKind::I64);
        self.emit_reset_slot_mode(slot_idx);
        let names_g = self.m.ensure_unit_names_table();
        let names_base = self.m.emit_runtime_global(&mut self.b, names_g);
        let off = self.b.binop_imm(BinOp::Shl, slot_idx, 3);
        let name_slot = self.b.binop(BinOp::Add, names_base, off);
        let np = self.b.load(name_slot, LoadKind::I64);
        let has_name_bb = self.b.new_block();
        self.b.branch_nonzero(np, has_name_bb, done_bb);

        self.b.switch_to(has_name_bb);
        self.b.store(name_slot, z, StoreKind::I64);
        if let Some(df) = delete_flag {
            let del_bb = self.b.new_block();
            let free_bb = self.b.new_block();
            self.b.branch_nonzero(df, del_bb, free_bb);
            self.b.switch_to(del_bb);
            let remove_b = self
                .m
                .ensure_libc_fn("remove", &[VOID_PTR], Ty::Int as i64, false);
            self.b
                .call_c(remove_b, alloc::vec![np], FpMask::EMPTY, false);
            self.b.jmp(free_bb);
            self.b.switch_to(free_bb);
        }
        self.emit_free(np);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        self.complete_io_status(st, cond);
    }

    /// Whether `unit`, a unit with no file, is not one of the preconnected units 0, 5,
    /// and 6: a statement other than OPEN, CLOSE, and INQUIRE refers to a connected unit
    /// (F2018 12.5.4 p2, 12.5.5).
    pub(super) fn emit_unit_unconnected(&mut self, unit: ValueId) -> ValueId {
        let mut pre = self.b.binop_imm(BinOp::Eq, unit, 0);
        for u in [5, 6] {
            let is = self.b.binop_imm(BinOp::Eq, unit, u);
            pre = self.b.binop(BinOp::Or, pre, is);
        }
        self.b.binop_imm(BinOp::Eq, pre, 0)
    }

    pub(crate) fn lower_file_pos_stmt(&mut self, op: FilePosOp, unit: &HirExpr, cond: &HirIoCond) {
        let u = self.eval_scalar_i64(unit);
        let (slot_idx, _, fp) = self.load_unit_slot_and_fp(u);
        // ENDFILE writes, which a connection for reading only does not take.
        let row = match op {
            FilePosOp::Endfile => self.emit_unit_conn_row(slot_idx),
            _ => self.b.imm(0),
        };
        let st = self.emit_io_status(fp, row);
        let z = self.b.imm(0);
        let do_bb = self.b.new_block();
        let none_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(fp, do_bb, none_bb);
        self.b.switch_to(none_bb);
        let unconnected = self.emit_unit_unconnected(u);
        let msg = self.cstr("unit not connected");
        // FLUSH of a preconnected unit delivers standard output.
        if op == FilePosOp::Flush {
            let flush = self.b.imm(1);
            self.emit_io_check(st, unconnected, msg, flush);
        } else {
            self.store_io_status(st, unconnected, msg);
        }
        self.b.jmp(done_bb);

        self.b.switch_to(do_bb);
        let mut check = z;
        match op {
            // fseek, as rewind clears the error indicator of the stream.
            FilePosOp::Rewind => {
                let fseek_b = self.m.ensure_fseek();
                self.b
                    .call_c(fseek_b, alloc::vec![fp, z, z], FpMask::EMPTY, false);
                self.emit_reset_slot_mode(slot_idx);
            }
            // No flush after input: C17 7.21.5.2 leaves that undefined, and msvcrt then
            // drops the buffered input without moving the file position back.
            FilePosOp::Flush => {
                let mode = self.emit_slot_mode(slot_idx);
                let after_input = self.b.binop_imm(BinOp::And, mode, 1);
                check = self.b.binop_imm(BinOp::Xor, after_input, 1);
            }
            FilePosOp::Endfile => {
                let codes = self.b.load(row, LoadKind::I64);
                let action = self.b.binop_imm(BinOp::And, codes, 0x30);
                let args = alloc::vec![fp, action, st];
                self.fmt_call("__badc_f90_trunc", args, FpMask::EMPTY);
                self.emit_set_slot_mode(slot_idx, 3);
            }
            // After the endfile record, BACKSPACE leaves the file before it (F2018 12.8.2).
            FilePosOp::Backspace => {
                let mode = self.emit_slot_mode(slot_idx);
                let after_end = self.b.binop_imm(BinOp::Eq, mode, 3);
                let step_bb = self.b.new_block();
                let reset_bb = self.b.new_block();
                self.b.branch_nonzero(after_end, reset_bb, step_bb);
                self.b.switch_to(step_bb);
                // Sequential unformatted records end in their length.
                let row = self.emit_unit_conn_row(slot_idx);
                let codes = self.b.load(row, LoadKind::I64);
                let kind = self.b.binop_imm(BinOp::And, codes, 15);
                let unf = self.b.binop_imm(BinOp::Eq, kind, 4);
                let unf_bb = self.b.new_block();
                let text_bb = self.b.new_block();
                self.b.branch_nonzero(unf, unf_bb, text_bb);
                self.b.switch_to(unf_bb);
                self.fmt_call("__badc_f90_rec_back", alloc::vec![fp], FpMask::EMPTY);
                self.b.jmp(reset_bb);
                self.b.switch_to(text_bb);
                let bs_pc = ensure_io_backspace(self.m);
                self.b.call(
                    bs_pc,
                    alloc::vec![fp],
                    1,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                self.b.jmp(reset_bb);
                self.b.switch_to(reset_bb);
                self.emit_reset_slot_mode(slot_idx);
            }
        }
        self.emit_io_check(st, z, z, check);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        self.complete_io_status(st, cond);
    }

    pub(crate) fn lower_inquire_stmt(
        &mut self,
        unit: Option<&HirExpr>,
        file: Option<&HirExpr>,
        exist: Option<&HirExpr>,
        opened: Option<&HirExpr>,
        size: Option<&HirExpr>,
        cond: &HirIoCond,
    ) {
        let file_cstr = file
            .filter(|_| exist.is_some() || opened.is_some() || size.is_some())
            .map(|fe| self.eval_trimmed_cstr(fe));
        let unit_fp = unit
            .filter(|_| opened.is_some() || (file.is_none() && size.is_some()))
            .map(|ue| {
                let u = self.eval_scalar_i64(ue);
                self.load_unit_slot_and_fp(u).2
            });

        if let Some(ex) = exist {
            if let Some(cstr) = file_cstr {
                let fclose_b = self
                    .m
                    .ensure_libc_fn("fclose", &[VOID_PTR], Ty::Int as i64, false);
                let fp = self.emit_unit_open(Some(cstr), UnitAccess::Read);
                let has = self.b.binop_imm(BinOp::Ne, fp, 0);
                let cl_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(has, cl_bb, done_bb);
                self.b.switch_to(cl_bb);
                self.b
                    .call_c(fclose_b, alloc::vec![fp], FpMask::EMPTY, false);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                self.store_iostat(ex, has);
            } else {
                let one = self.b.imm(1);
                self.store_iostat(ex, one);
            }
        }
        if let Some(op) = opened {
            if let Some(fp) = unit_fp {
                let is_open = self.b.binop_imm(BinOp::Ne, fp, 0);
                self.store_iostat(op, is_open);
            } else if let Some(cstr) = file_cstr {
                let names_g = self.m.ensure_unit_names_table();
                let strcmp_b =
                    self.m
                        .ensure_libc_fn("strcmp", &[VOID_PTR, VOID_PTR], Ty::Int as i64, false);
                let found_s = self.b.alloc_synthetic_local();
                let idx_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(found_s, z, StoreKind::I64);
                self.b.store_local(idx_s, z, StoreKind::I64);
                let head_bb = self.b.new_block();
                let body_bb = self.b.new_block();
                let cmp_bb = self.b.new_block();
                let hit_bb = self.b.new_block();
                let next_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.jmp(head_bb);

                self.b.switch_to(head_bb);
                let iv = self.b.load_local(idx_s, LoadKind::I64);
                let lt = self.b.binop_imm(BinOp::Lt, iv, TOTAL_UNIT_SLOTS);
                self.b.branch_nonzero(lt, body_bb, done_bb);

                self.b.switch_to(body_bb);
                let names_base = self.m.emit_runtime_global(&mut self.b, names_g);
                let off = self.b.binop_imm(BinOp::Shl, iv, 3);
                let nslot = self.b.binop(BinOp::Add, names_base, off);
                let np = self.b.load(nslot, LoadKind::I64);
                self.b.branch_nonzero(np, cmp_bb, next_bb);

                self.b.switch_to(cmp_bb);
                let cmp = self
                    .b
                    .call_c(strcmp_b, alloc::vec![np, cstr], FpMask::EMPTY, false);
                let cmp64 = self.b.extend(cmp, LoadKind::I32);
                let eq = self.b.binop_imm(BinOp::Eq, cmp64, 0);
                self.b.branch_nonzero(eq, hit_bb, next_bb);

                self.b.switch_to(hit_bb);
                let one = self.b.imm(1);
                self.b.store_local(found_s, one, StoreKind::I64);
                self.b.jmp(done_bb);

                self.b.switch_to(next_bb);
                let ni = self.b.binop_imm(BinOp::Add, iv, 1);
                self.b.store_local(idx_s, ni, StoreKind::I64);
                self.b.jmp(head_bb);

                self.b.switch_to(done_bb);
                let found = self.b.load_local(found_s, LoadKind::I64);
                self.store_iostat(op, found);
            } else {
                let z = self.b.imm(0);
                self.store_iostat(op, z);
            }
        }
        if let Some(sz_expr) = size {
            let sz_s = self.b.alloc_synthetic_local();
            let m1 = self.b.imm(-1);
            self.b.store_local(sz_s, m1, StoreKind::I64);
            let fseek_b = self.m.ensure_fseek();
            let z = self.b.imm(0);
            let seek_end = self.b.imm(2);
            if let Some(cstr) = file_cstr {
                let fclose_b = self
                    .m
                    .ensure_libc_fn("fclose", &[VOID_PTR], Ty::Int as i64, false);
                let fp = self.emit_unit_open(Some(cstr), UnitAccess::Read);
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(fp, ok_bb, done_bb);
                self.b.switch_to(ok_bb);
                self.b
                    .call_c(fseek_b, alloc::vec![fp, z, seek_end], FpMask::EMPTY, false);
                let sz = emit_ftell_i64(self.m, &mut self.b, fp);
                self.b.store_local(sz_s, sz, StoreKind::I64);
                self.b
                    .call_c(fclose_b, alloc::vec![fp], FpMask::EMPTY, false);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            } else if let Some(fp) = unit_fp {
                // The seek to the end delivers pending output before the size is read.
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(fp, ok_bb, done_bb);
                self.b.switch_to(ok_bb);
                let cur = emit_ftell_i64(self.m, &mut self.b, fp);
                self.b
                    .call_c(fseek_b, alloc::vec![fp, z, seek_end], FpMask::EMPTY, false);
                let sz = emit_ftell_i64(self.m, &mut self.b, fp);
                self.b
                    .call_c(fseek_b, alloc::vec![fp, cur, z], FpMask::EMPTY, false);
                self.b.store_local(sz_s, sz, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
            let final_sz = self.b.load_local(sz_s, LoadKind::I64);
            self.store_iostat(sz_expr, final_sz);
        }
        let z = self.b.imm(0);
        self.complete_io(z, z, cond, true);
    }

    /// Convert a Fortran CHARACTER expression into a trimmed NUL-terminated stack C string.
    pub(crate) fn eval_trimmed_cstr(&mut self, expr: &HirExpr) -> ValueId {
        let RVal::Char { ptr, len } = self.eval_expr(expr) else {
            let empty = self.m.intern_cstr("");
            return self.b.imm_data(empty);
        };
        let lt_pc = super::runtime::ensure_len_trim(self.m);
        let tlen = self.b.call(
            lt_pc,
            alloc::vec![ptr, len],
            2,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        let buf_slot = self.b.alloc_synthetic_struct(512, 8);
        let buf = self.b.local_addr(buf_slot);
        let cl = self.clamp_max_i64(tlen, 511);
        let n = self.clamp_min_i64(cl, 0);
        self.emit_guarded_memcpy(buf, ptr, n);
        let end_p = self.b.binop(BinOp::Add, buf, n);
        let nul = self.b.imm(0);
        self.b.store(end_p, nul, StoreKind::I8);
        buf
    }
}

fn const_char_upper(e: &HirExpr) -> Option<String> {
    if let HirExprKind::Const(ConstVal::Char(bytes)) = &e.kind {
        core::str::from_utf8(bytes)
            .ok()
            .map(|s| s.trim().to_ascii_uppercase())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    /// The engine asserts that its state fits the bytes a statement reserves for it and
    /// holds its message where the frontend reads it.
    #[test]
    fn the_format_engine_checks_its_state_against_the_reserved_size() {
        let src = include_str!("../../../../libc/lib/fortran_fmt.c");
        let size = alloc::format!("sizeof(struct fmt) <= {}", super::FMT_STATE_SIZE);
        let len = alloc::format!("offsetof(struct fmt, len) == {}", super::FMT_STATE_LEN);
        let msg = "offsetof(struct fmt, msg) == 48 + 2 * sizeof(void *)".into();
        let comma =
            "offsetof(struct fmt, comma) == offsetof(struct fmt, msg) + sizeof(void *) + 30".into();
        let lp64 = (super::fmt_state_msg(8), super::fmt_state_comma(8));
        assert_eq!(lp64, (64, 102));
        let ilp32 = (super::fmt_state_msg(4), super::fmt_state_comma(4));
        assert_eq!(ilp32, (56, 90));
        for check in [size, len, msg, comma] {
            assert!(src.contains(&check), "fortran_fmt.c lacks `{check}`");
        }
    }

    /// The engine maps a unit to its row of the connection table as the frontend does.
    #[test]
    fn the_format_engine_maps_units_to_slots_as_the_frontend_does() {
        let src = include_str!("../../../../libc/lib/fortran_fmt.c");
        use super::super::{NEWUNIT_BASE, NEWUNIT_SLOTS, USER_UNIT_SLOTS};
        let defs = [
            ("USER_UNIT_SLOTS", USER_UNIT_SLOTS),
            ("NEWUNIT_SLOTS", NEWUNIT_SLOTS),
            ("NEWUNIT_BASE", NEWUNIT_BASE),
        ];
        for (name, v) in defs {
            let def = alloc::format!("#define {name} ({v})");
            assert!(src.contains(&def), "fortran_fmt.c lacks `{def}`");
        }
    }
}
