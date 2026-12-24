//! Opening a unit's file so that no child process inherits it, as gfortran
//! opens units: the flag is set by the open itself where the C library
//! allows it.

use alloc::format;
use alloc::vec::Vec;

use crate::badc_backend::debug_info::VOID_PTR;
use crate::badc_codegen::ir::{BinOp, FpMask, LoadKind, StoreKind, ValueId};
use crate::badc_codegen::target::Target;
use crate::badc_codegen::types::Ty;

use super::super::stmt::FuncIrGen;

/// How a unit's file is opened: `fopen`'s `rb`, `r+b` or `w+b`.
#[derive(Clone, Copy)]
pub(super) enum UnitAccess {
    Read,
    Update,
    Replace,
}

impl UnitAccess {
    fn mode(self) -> &'static str {
        match self {
            Self::Read => "rb",
            Self::Update => "r+b",
            Self::Replace => "w+b",
        }
    }

    /// The `open` flags of Darwin's `<fcntl.h>` for the mode.
    fn darwin_flags(self) -> i64 {
        const O_RDWR: i64 = 2;
        const O_CREAT: i64 = 0x200;
        const O_TRUNC: i64 = 0x400;
        match self {
            Self::Read => 0,
            Self::Update => O_RDWR,
            Self::Replace => O_RDWR | O_CREAT | O_TRUNC,
        }
    }
}

/// `O_CLOEXEC` as Darwin's and Linux's `<fcntl.h>` number it.
fn o_cloexec(target: Target) -> i64 {
    if target == Target::MacOSAarch64 {
        0x100_0000
    } else {
        0o200_0000
    }
}

/// The space a SCRATCH unit's file name is built in: Linux's `PATH_MAX`; a
/// longer name fails the open.
const TEMPLATE_BYTES: i64 = 4096;

impl FuncIrGen<'_, '_> {
    /// A call of the C library's `name` with the parameters `fixed`, and
    /// the arguments past them when `variadic`; `ret` `None` is `void`.
    fn libc_call(
        &mut self,
        name: &str,
        fixed: &[i64],
        variadic: bool,
        ret: Option<i64>,
        args: Vec<ValueId>,
    ) -> ValueId {
        let f = self
            .m
            .ensure_libc_fn(name, fixed, ret.unwrap_or(0), variadic);
        let v = self.b.call_c(f, args, FpMask::EMPTY, false);
        if ret == Some(Ty::Int as i64) {
            self.b.extend(v, LoadKind::I32)
        } else {
            v
        }
    }

    pub(super) fn cstr(&mut self, s: &str) -> ValueId {
        let at = self.m.intern_cstr(s);
        self.b.imm_data(at)
    }

    /// Open the file `name` names, or with `None` a SCRATCH unit's file,
    /// closed on exec. Yields the stream, null on failure.
    pub(super) fn emit_unit_open(&mut self, name: Option<ValueId>, access: UnitAccess) -> ValueId {
        let (ptr, int) = (VOID_PTR, Ty::Int as i64);
        let target = self.m.target;
        match name {
            Some(name) if target != Target::MacOSAarch64 => {
                let letter = if target.is_windows() { 'N' } else { 'e' };
                let mode = self.cstr(&format!("{}{letter}", access.mode()));
                self.libc_call(
                    "fopen",
                    &[ptr, ptr],
                    false,
                    Some(ptr),
                    alloc::vec![name, mode],
                )
            }
            Some(name) => {
                // Darwin's `fopen` ignores the `e` mode letter.
                let flags = self.b.imm(access.darwin_flags() | o_cloexec(target));
                let perm = self.b.imm(0o666);
                let fd = self.libc_call(
                    "open",
                    &[ptr, int],
                    true,
                    Some(int),
                    alloc::vec![name, flags, perm],
                );
                self.emit_fdopen(fd, access)
            }
            None if target.is_windows() => {
                // msvcrt's `tmpfile` takes no mode, so the handle's inheritance is cleared after.
                const HANDLE_FLAG_INHERIT: i64 = 1;
                let fp = self.libc_call("tmpfile", &[], false, Some(ptr), Vec::new());
                let set_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(fp, set_bb, done_bb);
                self.b.switch_to(set_bb);
                let fd = self.libc_call("fileno", &[ptr], false, Some(int), alloc::vec![fp]);
                let h = self.libc_call(
                    "_get_osfhandle",
                    &[int],
                    false,
                    Some(Ty::LongLong as i64),
                    alloc::vec![fd],
                );
                let mask = self.b.imm(HANDLE_FLAG_INHERIT);
                let z = self.b.imm(0);
                let set =
                    (self.m).ensure_kernel32_fn("SetHandleInformation", &[ptr, int, int], int);
                self.b
                    .call_c(set, alloc::vec![h, mask, z], FpMask::EMPTY, false);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                fp
            }
            None => self.emit_scratch_open(o_cloexec(target)),
        }
    }

    /// `mkostemp` in the directory `TMPDIR` names (POSIX XBD 8.3), else
    /// `/tmp`, the name unlinked once the file is open.
    fn emit_scratch_open(&mut self, o_cloexec: i64) -> ValueId {
        let (ptr, int, size) = (VOID_PTR, Ty::Int as i64, self.m.size_tag());
        let fp_s = self.b.alloc_synthetic_local();
        let dir_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(fp_s, z, StoreKind::I64);
        let var = self.cstr("TMPDIR");
        let env = self.libc_call("getenv", &[ptr], false, Some(ptr), alloc::vec![var]);
        self.b.store_local(dir_s, env, StoreKind::I64);
        let default_bb = self.b.new_block();
        let dir_bb = self.b.new_block();
        self.b.branch_zero(env, default_bb, dir_bb);
        self.b.switch_to(default_bb);
        let tmp = self.cstr("/tmp");
        self.b.store_local(dir_s, tmp, StoreKind::I64);
        self.b.jmp(dir_bb);

        self.b.switch_to(dir_bb);
        let cap = self.b.imm(TEMPLATE_BYTES);
        let buf = self.libc_call("malloc", &[size], false, Some(ptr), alloc::vec![cap]);
        let make_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(buf, make_bb, done_bb);
        self.b.switch_to(make_bb);
        let dir = self.b.load_local(dir_s, LoadKind::I64);
        let fmt = self.cstr("%s/fortXXXXXX");
        self.libc_call(
            "snprintf",
            &[ptr, size, ptr],
            true,
            Some(int),
            alloc::vec![buf, cap, fmt, dir],
        );
        let flags = self.b.imm(o_cloexec);
        let fd = self.libc_call(
            "mkostemp",
            &[ptr, int],
            false,
            Some(int),
            alloc::vec![buf, flags],
        );
        let made = self.b.binop_imm(BinOp::Ge, fd, 0);
        let unlink_bb = self.b.new_block();
        let free_bb = self.b.new_block();
        self.b.branch_nonzero(made, unlink_bb, free_bb);
        self.b.switch_to(unlink_bb);
        self.libc_call("unlink", &[ptr], false, Some(int), alloc::vec![buf]);
        self.b.jmp(free_bb);
        self.b.switch_to(free_bb);
        self.libc_call("free", &[ptr], false, None, alloc::vec![buf]);
        let fp = self.emit_fdopen(fd, UnitAccess::Replace);
        self.b.store_local(fp_s, fp, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(fp_s, LoadKind::I64)
    }

    /// `fdopen` of a non-negative `fd`, which is closed when that fails;
    /// null for a negative one.
    fn emit_fdopen(&mut self, fd: ValueId, access: UnitAccess) -> ValueId {
        let (ptr, int) = (VOID_PTR, Ty::Int as i64);
        let fp_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(fp_s, z, StoreKind::I64);
        let ok = self.b.binop_imm(BinOp::Ge, fd, 0);
        let open_bb = self.b.new_block();
        let close_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(ok, open_bb, done_bb);
        self.b.switch_to(open_bb);
        let mode = self.cstr(access.mode());
        let fp = self.libc_call(
            "fdopen",
            &[int, ptr],
            false,
            Some(ptr),
            alloc::vec![fd, mode],
        );
        self.b.store_local(fp_s, fp, StoreKind::I64);
        self.b.branch_zero(fp, close_bb, done_bb);
        self.b.switch_to(close_bb);
        self.libc_call("close", &[int], false, Some(int), alloc::vec![fd]);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
        self.b.load_local(fp_s, LoadKind::I64)
    }
}
