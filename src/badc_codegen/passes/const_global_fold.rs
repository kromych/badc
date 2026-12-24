//! Folds over the storage of a `const` object with static duration.
//!
//! C99 6.7.3p5 makes modifying an object defined with a const-qualified
//! type undefined, so such an object holds what its initializer put there
//! for the whole execution. Two folds follow, both `-O` only (a `const`
//! object is not a constant expression, C99 6.6):
//!
//!   * [`fold_loads`] replaces a non-volatile integer load from the
//!     object's image with the initializer's value: the image bytes, or
//!     for a slot a relocation patches, the address constant (C99 6.6p9)
//!     the slot receives at link time. A pointer object then has no
//!     reader left, and the data compaction drops it.
//!   * [`run`] replaces `load(member) == 0` with `0` and `!= 0` with `1`
//!     when `member` carries a data relocation: the member holds a
//!     link-time address, which is never null. The load stays, so any
//!     other use of the loaded value is unaffected.
//!
//! Both feed `constfold_branch`, which then deletes the arm a guard on
//! the value makes unreachable -- the shape a build-time assertion, or a
//! call to an `__attribute__((error))` helper, is compiled into.

use crate::badc_codegen::ir::CallOperands;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::badc_codegen::ir::{BinOp, FunctionSsa, Inst, LoadKind, ValueId};
use crate::badc_codegen::program::Program;
use crate::badc_codegen::ssa::tape::{self, At, Insertion};
use crate::badc_codegen::symbol::Linkage;
use crate::badc_codegen::symbol::SymbolClass;

/// An address constant a relocated slot receives at link time, in the
/// form the IR materializes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AddrConst {
    /// `disp` bytes past the object at `base` in this unit's data.
    Data { base: i64, disp: i64 },
    /// `disp` bytes past a data symbol the link resolves, by symbol index.
    Extern { sym: u32, disp: i64 },
    /// A function, by entry pc.
    Code(usize),
    /// An imported function, by binding index.
    Import(i64),
}

impl AddrConst {
    fn disp(self) -> i64 {
        match self {
            AddrConst::Data { disp, .. } | AddrConst::Extern { disp, .. } => disp,
            AddrConst::Code(_) | AddrConst::Import(_) => 0,
        }
    }

    pub(crate) fn displaced(self, by: i64) -> Self {
        match self {
            AddrConst::Data { base, disp } => AddrConst::Data {
                base,
                disp: disp.wrapping_add(by),
            },
            AddrConst::Extern { sym, disp } => AddrConst::Extern {
                sym,
                disp: disp.wrapping_add(by),
            },
            AddrConst::Code(_) | AddrConst::Import(_) => self,
        }
    }

    /// The base as the walker materializes the same address; an
    /// `Extern` base also needs the reference-table entry [`bind`] adds.
    fn base(self) -> Inst {
        match self {
            AddrConst::Data { base, .. } => Inst::ImmData(base),
            AddrConst::Extern { .. } => Inst::ImmData(0),
            AddrConst::Code(pc) => Inst::ImmCode(pc),
            AddrConst::Import(binding) => Inst::ImmExtCode(binding),
        }
    }
}

/// The value of a byte range of const data: the image bytes, zero-extended
/// to eight, or the address a relocation patches into the range.
pub(crate) enum ConstValue {
    Bytes([u8; 8]),
    Addr(AddrConst),
}

/// Const-data view for folding loads of `const` objects: the `[lo, hi)`
/// byte ranges of const-qualified, defined, initialized static-duration
/// objects -- scalar, aggregate or array -- whose image already holds
/// their value, the data-segment offsets a relocation patches with the
/// address each receives, and the data image itself.
pub(crate) struct ConstData<'a> {
    /// Ascending and disjoint: overlapping ranges are merged.
    intervals: Vec<(i64, i64)>,
    /// Every object this unit defines in the data image, `[start, end)`
    /// ascending: the objects `__builtin_object_size` measures.
    objects: Vec<(i64, i64)>,
    /// Ascending by offset. `None` marks a slot whose value has no IR
    /// form: a `&&label`, an unresolvable symbol.
    relocs: Vec<(i64, Option<AddrConst>)>,
    /// The C library `strlen`: its binding and its extern entry.
    strlen: (Option<i64>, Option<usize>),
    /// The unit lets a `strlen` call fold; `-fno-builtin` folds only the
    /// builtin spelling's.
    strlen_folds: bool,
    /// Pointer byte width of the target unit (`4` on wasm32, `8` elsewhere).
    ptr_width: i64,
    data: &'a [u8],
}

impl<'a> ConstData<'a> {
    pub(crate) fn build(program: &'a Program) -> Self {
        let mut intervals: Vec<(i64, i64)> = program
            .symbols
            .iter()
            .filter(|s| {
                s.class == SymbolClass::Glo as i64
                    && s.storage_is_const
                    && s.has_initializer
                    && s.defined_here
                    && s.reserved_data_bytes > 0
                    // A thread-local object's bytes live in `tls_data`;
                    // `val` would index the wrong image here.
                    && !s.is_thread_local
                    // An object filled by stores at its declaration point
                    // (a `&&label` element) leaves the image zeroed.
                    && !s.runtime_initialized
                    // A strong definition elsewhere replaces a weak one at
                    // link time, so this image is not necessarily the
                    // object's value.
                    && !s.is_weak
            })
            .map(|s| (s.val, s.val + s.reserved_data_bytes))
            .collect();
        // Anonymous immutable data: string literals (C99 6.4.5p6),
        // `__func__` arrays, and staged local-initializer templates.
        // Nothing can write them; their image is their value.
        intervals.extend(program.const_data_ranges.iter().copied());
        let intervals = disjoint(intervals);
        let data_len = program.image_len() as i64;
        // A data symbol's address by link name, as the walker resolves a
        // reference: this unit's definition, else the extern declaration.
        let mut by_name: BTreeMap<&str, AddrConst> = BTreeMap::new();
        for (i, s) in program.symbols.iter().enumerate() {
            if s.class != SymbolClass::Glo as i64 || s.is_thread_local {
                continue;
            }
            if s.defined_here && !s.is_weak && (0..data_len).contains(&s.val) {
                by_name.insert(
                    s.link_name(),
                    AddrConst::Data {
                        base: s.val,
                        disp: 0,
                    },
                );
            } else if s.is_extern_decl
                && s.linkage == Linkage::External
                && !s.defined_here
                && s.val == 0
            {
                by_name.entry(s.link_name()).or_insert(AddrConst::Extern {
                    sym: i as u32,
                    disp: 0,
                });
            }
        }
        // Every form of data relocation: the slot's value is the address.
        let mut relocs: Vec<(i64, Option<AddrConst>)> = Vec::new();
        for r in &program.data_relocs {
            let (base, target) = (r.target_anchor as i64, r.target_offset as i64);
            let disp = target.wrapping_sub(base);
            let by_symbol = r.target_sym.filter(|&i| {
                program.weak_refs_by_name && program.symbols[i as usize].is_weak_definition()
            });
            let addr = match by_symbol {
                Some(sym) => Some(AddrConst::Extern { sym, disp }),
                None => (0..data_len)
                    .contains(&base)
                    .then_some(AddrConst::Data { base, disp }),
            };
            relocs.push((r.data_offset as i64, addr));
        }
        for r in &program.extern_data_relocs {
            let addr = by_name
                .get(r.symbol_name.as_str())
                .map(|a| a.displaced(r.addend));
            relocs.push((r.data_offset as i64, addr));
        }
        // A code slot names a body of this unit or an import placeholder
        // the emitters resolve by name, as `ImmCode` does either way.
        // A slot the loader binds holds the import's own address.
        for r in &program.code_relocs {
            let addr = match program.bound_trampoline(r.target_ent_pc) {
                Some(binding) => AddrConst::Import(binding),
                None => AddrConst::Code(r.target_ent_pc as usize),
            };
            relocs.push((r.data_offset as i64, (r.addend == 0).then_some(addr)));
        }
        relocs.extend(
            program
                .label_data_slots()
                .map(|(off, _)| (off as i64, None)),
        );
        relocs.sort_unstable_by_key(|&(off, _)| off);
        let mut objects: Vec<(i64, i64)> = (program.symbols.iter())
            .filter(|s| {
                s.class == SymbolClass::Glo as i64
                    && s.defined_here
                    && !s.is_weak
                    && !s.is_thread_local
                    && s.data_byte_size > 0
            })
            .map(|s| (s.val, s.val + s.data_byte_size))
            .chain(program.const_data_ranges.iter().copied())
            .collect();
        objects.sort_unstable();
        let strlen = (
            (program.symbols.iter())
                .find(|s| s.name == "strlen" && s.class == SymbolClass::Sys as i64)
                .map(|s| s.val),
            (program.extern_function_imports.iter())
                .find(|(_, name)| name == "strlen")
                .map(|&(pc, _)| pc),
        );
        ConstData {
            intervals,
            objects,
            relocs,
            strlen,
            strlen_folds: program.strlen_folds,
            ptr_width: program.target.ptr_width_bytes() as i64,
            data: &program.data,
        }
    }

    /// The bytes from data offset `off` to the end of the object holding
    /// it, `None` outside every object this unit defines.
    fn remaining(&self, off: i64) -> Option<i64> {
        let i = self.objects.partition_point(|&(start, _)| start <= off);
        let (start, end) = *self.objects.get(i.checked_sub(1)?)?;
        (start..=end).contains(&off).then_some(end - off)
    }

    /// The length of the string at data offset `off` when it and its NUL
    /// lie in one const interval and overlap no relocation slot.
    fn string_len(&self, off: i64) -> Option<i64> {
        let hi = self.interval_end(off).filter(|&hi| off < hi)?;
        let image = self.data.len() as i64;
        let len = match self.data.get(off as usize..hi.min(image) as usize) {
            _ if off >= image => 0,
            Some(bytes) => match bytes.iter().position(|&b| b == 0) {
                Some(n) => n as i64,
                None if hi > image => image - off,
                None => return None,
            },
            None => return None,
        };
        let i = self
            .relocs
            .partition_point(|&(r, _)| r + self.ptr_width <= off);
        (self.relocs.get(i))
            .is_none_or(|&(r, _)| r > off + len)
            .then_some(len)
    }

    pub(crate) fn contains_offset(&self, off: i64) -> bool {
        self.interval_end(off).is_some_and(|hi| off < hi)
    }

    /// The end of the last const interval starting at or before `off`.
    fn interval_end(&self, off: i64) -> Option<i64> {
        let i = self.intervals.partition_point(|&(lo, _)| lo <= off);
        Some(self.intervals.get(i.checked_sub(1)?)?.1)
    }

    /// The value of `[off, off + width)` when the whole read sits inside
    /// one const interval: the image bytes, zero-extended to eight, when
    /// it overlaps no relocation slot; the patched address when it is
    /// exactly one slot. An offset at or past the image end belongs to a
    /// wholly-zero, relocation-free object the data compaction moved to
    /// the `.bss` region, which every writer maps to a zero-filled vaddr
    /// range; its value is zero.
    pub(crate) fn read(&self, off: i64, width: i64) -> Option<ConstValue> {
        if self.interval_end(off).is_none_or(|hi| off + width > hi) {
            return None;
        }
        // A relocation patches `ptr_width` bytes at its offset with a link-time
        // address; a partial read of one has no value here.
        let i = self
            .relocs
            .partition_point(|&(r, _)| r + self.ptr_width <= off);
        if let Some(&(r, addr)) = self.relocs.get(i).filter(|&&(r, _)| r < off + width) {
            return (r == off && width == self.ptr_width)
                .then_some(addr)
                .flatten()
                .map(ConstValue::Addr);
        }
        let mut raw = [0u8; 8];
        if off >= self.data.len() as i64 {
            return Some(ConstValue::Bytes(raw));
        }
        let bytes = self.data.get(off as usize..(off + width) as usize)?;
        raw[..width as usize].copy_from_slice(bytes);
        Some(ConstValue::Bytes(raw))
    }
}

/// `ranges` ascending, with overlapping ones merged; adjacent ones stay
/// apart, so no read spans two objects.
fn disjoint(mut ranges: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    ranges.sort_unstable();
    ranges.dedup_by(|next, kept| {
        let overlaps = next.0 < kept.1;
        if overlaps {
            kept.1 = kept.1.max(next.1);
        }
        overlaps
    });
    ranges
}

/// What a folded load becomes.
#[derive(Clone, Copy)]
enum Folded {
    Imm(i64),
    Addr(AddrConst),
}

impl Folded {
    /// Every emission target is little-endian; `kind` sets the extension.
    fn of(value: ConstValue, kind: LoadKind) -> Self {
        let raw = match value {
            ConstValue::Addr(a) => return Folded::Addr(a),
            ConstValue::Bytes(raw) => raw,
        };
        let u = u64::from_le_bytes(raw);
        Folded::Imm(match kind {
            LoadKind::I8 => u as u8 as i8 as i64,
            LoadKind::I16 => u as u16 as i16 as i64,
            LoadKind::I32 => u as u32 as i32 as i64,
            _ => u as i64,
        })
    }
}

/// An `Extern` base names its symbol through the reference table.
fn bind(func: &mut FunctionSsa, v: ValueId, a: AddrConst) {
    if let AddrConst::Extern { sym, .. } = a {
        func.extern_imm_data_refs.push((v, sym));
    }
}

/// Rewrite each folded load. A displaced address is its base plus an
/// add; inserting the base ahead of the load renumbers the tape, so the
/// rewrites go through the remap. Returns whether any load was rewritten.
fn apply(func: &mut FunctionSsa, folds: &mut [(ValueId, Folded)]) -> bool {
    if folds.is_empty() {
        return false;
    }
    folds.sort_unstable_by_key(|&(at, _)| at);
    let ins: Vec<Insertion> = folds
        .iter()
        .filter_map(|&(at, f)| match f {
            Folded::Addr(a) if a.disp() != 0 => Some(Insertion {
                at: At::Before(at),
                inst: a.base(),
                is_f32: false,
                copy_of: None,
            }),
            _ => None,
        })
        .collect();
    let rewrite = (!ins.is_empty()).then(|| tape::insert(func, &ins));
    let mut bases = rewrite
        .as_ref()
        .map_or(&[][..], |r| r.ids.as_slice())
        .iter();
    for &(at, f) in folds.iter() {
        let i = rewrite.as_ref().map_or(at, |r| r.remap[at as usize]);
        let inst = match f {
            Folded::Imm(v) => Inst::Imm(v),
            Folded::Addr(a) if a.disp() == 0 => {
                bind(func, i, a);
                a.base()
            }
            Folded::Addr(a) => {
                let base = *bases
                    .next()
                    .expect("one inserted base per displaced address");
                bind(func, base, a);
                Inst::BinopI {
                    op: BinOp::Add,
                    lhs: base,
                    rhs_imm: a.disp(),
                }
            }
        };
        func.insts[i as usize] = inst;
    }
    true
}

/// Instruction indices whose `Inst::ImmData` payload is a link-time
/// placeholder for an extern symbol rather than an offset into this
/// unit's data. `extern_imm_data_refs` is the emitter's own record of
/// which `ImmData` instructions the linker retargets.
fn extern_imm_data(func: &FunctionSsa) -> BTreeSet<u32> {
    func.extern_imm_data_refs.iter().map(|&(i, _)| i).collect()
}

/// Resolve `v` to a data-segment offset when it is an `ImmData` plus a
/// folded constant displacement chain. An `ImmData` naming an extern symbol resolves to
/// nothing: its payload is a placeholder, so the bytes at that offset
/// belong to an unrelated object of this unit.
fn data_addr(func: &FunctionSsa, ext: &BTreeSet<u32>, mut v: ValueId, mut off: i64) -> Option<i64> {
    for _ in 0..16 {
        match func.insts.get(v as usize)? {
            Inst::ImmData(_) if ext.contains(&v) => return None,
            Inst::ImmData(base) => return Some(base.wrapping_add(off)),
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } => {
                off = off.wrapping_add(*rhs_imm);
                v = *lhs;
            }
            Inst::BinopI {
                op: BinOp::Sub,
                lhs,
                rhs_imm,
            } => {
                off = off.wrapping_sub(*rhs_imm);
                v = *lhs;
            }
            Inst::Intrinsic { kind, args } if is_wrapper(*kind) => v = args[0],
            _ => return None,
        }
    }
    None
}

/// [`data_addr`] where an added displacement is a value `folded` gives,
/// the loads this sweep folds ahead of it included, so a chain of loads
/// each indexing by the one before folds in one sweep.
fn data_addr_folded(
    func: &FunctionSsa,
    ext: &BTreeSet<u32>,
    folded: &BTreeMap<ValueId, Option<i64>>,
    mut v: ValueId,
    mut off: i64,
) -> Option<i64> {
    let value = |x: ValueId| {
        let mut cache = BTreeMap::new();
        super::unroll::eval_value(func, x, folded, &mut cache, 0, &func.cmp32)
    };
    for _ in 0..16 {
        match func.insts.get(v as usize)? {
            Inst::Binop {
                op: BinOp::Add,
                lhs,
                rhs,
            } => {
                let (base, k) = match value(*rhs) {
                    Some(k) => (*lhs, k),
                    None => (*rhs, value(*lhs)?),
                };
                off = off.wrapping_add(k);
                v = base;
            }
            Inst::Binop {
                op: BinOp::Sub,
                lhs,
                rhs,
            } => {
                off = off.wrapping_sub(value(*rhs)?);
                v = *lhs;
            }
            _ => return data_addr(func, ext, v, off),
        }
    }
    None
}

const SUBOBJECT_BOUND: i64 = crate::badc_codegen::op::Intrinsic::SubobjectBound as i64;

/// A marker the walk sees through to the pointer it wraps.
fn is_wrapper(kind: i64) -> bool {
    kind == SUBOBJECT_BOUND || crate::badc_codegen::op::Intrinsic::is_builtin_arg(kind)
}

/// Whether a library call on `arg` folds: the unit lets the library name
/// fold, or the call was spelled as the builtin.
fn folds_as_builtin(func: &FunctionSsa, arg: ValueId, library_folds: bool) -> bool {
    library_folds
        || matches!(func.insts.get(arg as usize), Some(Inst::Intrinsic { kind, .. }) if crate::badc_codegen::op::Intrinsic::is_builtin_arg(*kind))
}

/// The bytes left in the subobject `v` points into by its call-site bound:
/// none past its end, unknown ahead of its start.
fn subobject_left(func: &FunctionSsa, v: ValueId, depth: u32) -> Option<i64> {
    match func.insts.get(v as usize)? {
        Inst::Intrinsic { kind, args } if *kind == SUBOBJECT_BOUND => {
            match func.insts.get(*args.get(1)? as usize)? {
                Inst::Imm(n) => Some(*n),
                _ => None,
            }
        }
        Inst::Copy {
            value,
            is_fp: false,
        } if depth > 0 => subobject_left(func, *value, depth - 1),
        Inst::BinopI { op, lhs, rhs_imm } if depth > 0 => {
            let step = match op {
                BinOp::Add => *rhs_imm,
                BinOp::Sub => rhs_imm.checked_neg()?,
                _ => return None,
            };
            let left = subobject_left(func, *lhs, depth - 1)?;
            (step >= 0).then(|| (left - step).max(0))
        }
        _ => None,
    }
}

/// The data offset `v` addresses: an `ImmData` plus constants. An extern
/// symbol's `ImmData`, in `ext`, addresses no offset of this unit, as for
/// [`data_addr`].
fn data_offset(func: &FunctionSsa, ext: &BTreeSet<u32>, v: ValueId, depth: u32) -> Option<i64> {
    match func.insts.get(v as usize)? {
        Inst::ImmData(_) if ext.contains(&v) => None,
        Inst::ImmData(off) => Some(*off),
        Inst::Copy {
            value,
            is_fp: false,
        } if depth > 0 => data_offset(func, ext, *value, depth - 1),
        Inst::Intrinsic { kind, args } if is_wrapper(*kind) && depth > 0 => {
            data_offset(func, ext, args[0], depth - 1)
        }
        Inst::BinopI { op, lhs, rhs_imm } if depth > 0 => {
            let base = data_offset(func, ext, *lhs, depth - 1)?;
            match op {
                BinOp::Add => base.checked_add(*rhs_imm),
                BinOp::Sub => base.checked_sub(*rhs_imm),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Fold each deferred `__builtin_object_size` whose pointer is a defined
/// object's address plus a constant: the bytes that remain past it. Only
/// the whole object is known here: an upper bound for the closest
/// subobject, so type 3, the subobject's minimum, keeps its fallback.
/// A library `strlen` of a constant string folds to its length, and a
/// deferred `__builtin_constant_p` of a load to 1 when the read is
/// const data.
pub(crate) fn fold_data_queries(func: &mut FunctionSsa, cd: &ConstData<'_>) -> bool {
    use crate::badc_codegen::op::Intrinsic as I;
    let (size, constant_p) = (I::ObjectSize as i64, I::ConstantP as i64);
    let ext = extern_imm_data(func);
    let mut changed = false;
    for i in 0..func.insts.len() {
        let folded = match &func.insts[i] {
            Inst::Intrinsic { kind, args } if *kind == constant_p && args.len() == 2 => {
                let width = match func.insts[args[1] as usize] {
                    Inst::Imm(w) => w,
                    _ => continue,
                };
                data_offset(func, &ext, args[0], 8)
                    .and_then(|o| cd.read(o, width))
                    .and_then(|v| matches!(v, ConstValue::Bytes(_)).then_some(1))
            }
            Inst::Intrinsic { kind, args } if *kind == size && args.len() == 2 => {
                let p = args[0];
                let whole = || data_offset(func, &ext, p, 8).and_then(|o| cd.remaining(o));
                match func.insts[args[1] as usize] {
                    Inst::Imm(0 | 2) => whole(),
                    Inst::Imm(1) => match (subobject_left(func, p, 8), whole()) {
                        (Some(sub), Some(all)) => Some(sub.min(all)),
                        (sub, all) => sub.or(all),
                    },
                    Inst::Imm(3) => subobject_left(func, p, 8),
                    _ => None,
                }
            }
            Inst::CallExt {
                binding_idx,
                call: cop,
                ..
            } if Some(*binding_idx) == cd.strlen.0
                && cop.args.len() == 1
                && folds_as_builtin(func, cop.args[0], cd.strlen_folds) =>
            {
                let CallOperands { args, .. } = &**cop;
                data_offset(func, &ext, args[0], 8).and_then(|o| cd.string_len(o))
            }
            Inst::Call {
                target_pc,
                call: cop,
                ..
            } if Some(*target_pc) == cd.strlen.1
                && cop.args.len() == 1
                && folds_as_builtin(func, cop.args[0], cd.strlen_folds) =>
            {
                let CallOperands { args, .. } = &**cop;
                data_offset(func, &ext, args[0], 8).and_then(|o| cd.string_len(o))
            }
            _ => None,
        };
        if let Some(n) = folded {
            func.insts[i] = Inst::Imm(n);
            changed = true;
        }
    }
    changed
}

/// Fold non-volatile integer loads from const, initialized data, and lanes
/// of vectors loaded from it, into the initializer's value (C99 6.7.3: a const object's stored value cannot
/// be modified, so the image is the object's value for the whole
/// execution). Returns true when any load folded. Runs inside the branch
/// fold's fixed point so a load whose address becomes constant only
/// after a phi collapses still folds.
/// `0` or `-1` when the `bytes` of const data at `off` are all zero or all
/// one bits.
fn uniform_fill(cd: &ConstData<'_>, off: i64, bytes: i64) -> Option<i64> {
    let mut fill = None;
    for k in (0..bytes).step_by(8) {
        let ConstValue::Bytes(b) = cd.read(off + k, 8)? else {
            return None;
        };
        let word = i64::from_le_bytes(b);
        if (word != 0 && word != -1) || fill.is_some_and(|f| f != word) {
            return None;
        }
        fill = Some(word);
    }
    fill
}

pub(crate) fn fold_loads(func: &mut FunctionSsa, cd: &ConstData<'_>) -> bool {
    let ext = extern_imm_data(func);
    // A SIMD row over vectors loaded from constant data, and the lanes
    // read of it.
    let rows = {
        let ext = &ext;
        let load = |func: &FunctionSsa, addr: ValueId, disp: i32| -> Option<[u8; 16]> {
            let off = data_addr(func, ext, addr, i64::from(disp))?;
            let mut o = [0u8; 16];
            for (k, half) in o.as_chunks_mut::<8>().0.iter_mut().enumerate() {
                let ConstValue::Bytes(b) = cd.read(off + 8 * k as i64, 8)? else {
                    return None;
                };
                *half = b;
            }
            Some(o)
        };
        super::constfold::fold_constant_rows_with(func, &load)
    };
    let mut changed_vectors = rows;
    let mut folds: Vec<(ValueId, Folded)> = Vec::new();
    // The integers this sweep folds loads to, which a later load's address
    // may add.
    let mut folded: BTreeMap<ValueId, Option<i64>> = BTreeMap::new();
    for i in func.blocks.iter().flat_map(|b| b.inst_range.clone()) {
        let (addr, disp, kind) = match func.insts[i as usize] {
            // A whole vector of zero or all-one bytes is a constant splat,
            // which the targets form without the load.
            Inst::Load {
                addr,
                disp,
                kind: kind @ (LoadKind::V128 | LoadKind::V256),
                volatile: false,
                ..
            } => {
                let bytes: u8 = if kind == LoadKind::V128 { 16 } else { 32 };
                if let Some(off) = data_addr(func, &ext, addr, i64::from(disp))
                    && let Some(fill) = uniform_fill(cd, off, i64::from(bytes))
                {
                    func.insts[i as usize] = Inst::VecConst {
                        imm: fill,
                        kind: crate::badc_codegen::ir::StoreKind::I64,
                        bytes,
                    };
                    changed_vectors = true;
                }
                continue;
            }
            Inst::Load {
                addr,
                disp,
                kind,
                volatile: false,
                ..
            } => (addr, i64::from(disp), kind),
            // A lane of a vector loaded whole reads the same bytes.
            Inst::VecExtract { vec, off, kind, .. } => match func.insts[vec as usize] {
                Inst::Load {
                    addr,
                    disp,
                    volatile: false,
                    ..
                } => (addr, i64::from(disp) + i64::from(off), kind),
                _ => continue,
            },
            _ => continue,
        };
        let Some(width) = kind.int_bytes().map(i64::from) else {
            continue;
        };
        let Some(off) = data_addr_folded(func, &ext, &folded, addr, disp) else {
            continue;
        };
        let Some(value) = cd.read(off, width) else {
            continue;
        };
        if matches!(value, ConstValue::Addr(_))
            && kind != LoadKind::I64
            && !(cd.ptr_width == 4 && kind == LoadKind::U32)
        {
            continue;
        }
        let f = Folded::of(value, kind);
        if let Folded::Imm(k) = f {
            folded.insert(i, Some(k));
        }
        folds.push((i, f));
    }
    apply(func, &mut folds) | changed_vectors | fold_copies(func, cd)
}

/// Rewrite a copy of up to eight bytes out of const data, whose own value
/// nothing reads, into a store of those bytes as an immediate: a struct
/// assignment from a `const` object of static duration stores its
/// initializer (C17 6.7.3p6). A copy into a frame object stays, as
/// [`fold_template_loads`] reads the object's later loads from the image.
fn fold_copies(func: &mut FunctionSsa, cd: &ConstData<'_>) -> bool {
    use crate::badc_codegen::ir::StoreKind;
    let ext = extern_imm_data(func);
    let mut read = alloc::vec![false; func.insts.len()];
    let mut mark = |v: ValueId| {
        if let Some(r) = read.get_mut(v as usize) {
            *r = true;
        }
    };
    func.insts
        .iter()
        .for_each(|i| i.for_each_operand(&mut mark));
    for b in &func.blocks {
        b.terminator.for_each_operand(&mut mark);
    }
    let mut copies: Vec<(ValueId, i64)> = Vec::new();
    for i in func.blocks.iter().flat_map(|b| b.inst_range.clone()) {
        if let Inst::Mcpy {
            dst,
            src,
            size: size @ (1 | 2 | 4 | 8),
            ..
        } = func.insts[i as usize]
            && !read[i as usize]
            && frame_addr(func, dst, 0).is_none()
            && let Some(off) = data_addr(func, &ext, src, 0)
            && let Some(ConstValue::Bytes(b)) = cd.read(off, size)
        {
            copies.push((i, i64::from_le_bytes(b)));
        }
    }
    if copies.is_empty() {
        return false;
    }
    let ins: Vec<Insertion> = (copies.iter())
        .map(|&(at, bits)| Insertion {
            at: At::Before(at),
            inst: Inst::Imm(bits),
            is_f32: false,
            copy_of: None,
        })
        .collect();
    let rewrite = tape::insert(func, &ins);
    for (&(at, _), &value) in copies.iter().zip(&rewrite.ids) {
        let i = rewrite.remap[at as usize] as usize;
        let Inst::Mcpy {
            dst, size, align, ..
        } = func.insts[i]
        else {
            continue;
        };
        func.insts[i] = Inst::Store {
            addr: dst,
            disp: 0,
            value,
            kind: match size {
                1 => StoreKind::I8,
                2 => StoreKind::I16,
                4 => StoreKind::I32,
                _ => StoreKind::I64,
            },
            volatile: false,
            align: if i64::from(align) >= size {
                0
            } else {
                align as u8
            },
            pc_rel: false,
        };
    }
    true
}

/// Resolve `v` to a frame byte coordinate: `LocalAddr(slot)` addresses
/// byte `slot * 8` of the 8-byte cell array, plus any folded constant
/// displacement.
fn frame_addr(func: &FunctionSsa, mut v: ValueId, mut off: i64) -> Option<i64> {
    for _ in 0..16 {
        match func.insts.get(v as usize)? {
            Inst::LocalAddr(slot) => return Some(slot.wrapping_mul(8).wrapping_add(off)),
            Inst::BinopI {
                op: BinOp::Add,
                lhs,
                rhs_imm,
            } => {
                off = off.wrapping_add(*rhs_imm);
                v = *lhs;
            }
            Inst::BinopI {
                op: BinOp::Sub,
                lhs,
                rhs_imm,
            } => {
                off = off.wrapping_sub(*rhs_imm);
                v = *lhs;
            }
            _ => return None,
        }
    }
    None
}

/// What fills a tracked frame range.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Filled {
    /// The data-segment image at this offset, byte for byte.
    Template(i64),
    /// Zero: the inline fill a wholly-zero initializer lowers to,
    /// which stages no template to read.
    Zero,
}

impl Filled {
    /// The value of the `w` bytes at `off` within the range.
    fn read(self, cd: &ConstData<'_>, off: i64, w: i64) -> Option<ConstValue> {
        match self {
            Filled::Template(base) => cd.read(base + off, w),
            Filled::Zero => Some(ConstValue::Bytes([0u8; 8])),
        }
    }

    /// The same fill seen from `off` bytes into the range, for a range
    /// a partial write splits.
    fn advanced(self, off: i64) -> Self {
        match self {
            Filled::Template(base) => Filled::Template(base + off),
            Filled::Zero => Filled::Zero,
        }
    }
}

/// Frame byte range `lo` -> (`hi`, what fills it): the block state of
/// [`fold_template_loads`].
type State = BTreeMap<i64, (i64, Filled)>;

/// Ranges both states agree on: the overlap of entries whose fill
/// matches at every shared byte.
fn meet(a: &State, b: &State) -> State {
    let mut out = State::new();
    for (&alo, &(ahi, af)) in a {
        for (&blo, &(bhi, bf)) in b.range(..ahi) {
            if bhi <= alo {
                continue;
            }
            let lo = alo.max(blo);
            let fill = af.advanced(lo - alo);
            if fill == bf.advanced(lo - blo) {
                out.insert(lo, (ahi.min(bhi), fill));
            }
        }
    }
    out
}

/// Walk block `b` from `state`: tracked writes update the state, and
/// with `fold` set, each load the state resolves rewrites to the
/// initializer's value. Returns whether any load folded.
/// The data offset `value` is a whole `w`-byte load from: the bytes a store
/// of it writes, as a copy of them would.
fn loaded_from(func: &FunctionSsa, ext: &BTreeSet<u32>, value: ValueId, w: i64) -> Option<i64> {
    let Inst::Load {
        addr,
        disp,
        kind,
        volatile: false,
        ..
    } = func.insts.get(value as usize)?
    else {
        return None;
    };
    let width = match kind {
        LoadKind::V128 => 16,
        LoadKind::V256 => 32,
        LoadKind::F64 => 8,
        LoadKind::F32 => 4,
        k => i64::from(k.int_bytes()?),
    };
    (width == w)
        .then(|| data_addr(func, ext, *addr, i64::from(*disp)))
        .flatten()
}

fn walk_block(
    func: &mut FunctionSsa,
    cd: &ConstData<'_>,
    ext: &BTreeSet<u32>,
    state: &mut State,
    b: usize,
    fold: bool,
    deferred: &mut Vec<(ValueId, Folded)>,
) -> bool {
    let mut changed = false;
    // A write covers part of a tracked range; what it does not reach
    // still holds what the range says, so the remainder is kept.
    let kill = |state: &mut State, lo: i64, hi: i64| {
        let hit: Vec<(i64, (i64, Filled))> = state
            .range(..hi)
            .filter(|entry| entry.1.0 > lo)
            .map(|(&s_lo, &v)| (s_lo, v))
            .collect();
        for (s_lo, (s_hi, src)) in hit {
            state.remove(&s_lo);
            if s_lo < lo {
                state.insert(s_lo, (lo, src));
            }
            if s_hi > hi {
                state.insert(hi, (s_hi, src.advanced(hi - s_lo)));
            }
        }
    };
    for i in func.blocks[b].inst_range.clone() {
        let idx = i as usize;
        match &func.insts[idx] {
            Inst::Mcpy { dst, src, size, .. } => {
                let size = *size;
                // A copy of a frame range one fill covers carries that fill.
                let carried = frame_addr(func, *src, 0).and_then(|s| {
                    let (&lo, &(hi, fill)) = state.range(..=s).next_back()?;
                    (s + size <= hi).then(|| fill.advanced(s - lo))
                });
                match frame_addr(func, *dst, 0) {
                    Some(lo) => {
                        kill(state, lo, lo + size);
                        if let Some(s) = data_addr(func, ext, *src, 0) {
                            state.insert(lo, (lo + size, Filled::Template(s)));
                        } else if let Some(fill) = carried {
                            state.insert(lo, (lo + size, fill));
                        }
                    }
                    None => state.clear(),
                }
            }
            Inst::Mzero { dst, size, .. } => match frame_addr(func, *dst, 0) {
                Some(lo) => {
                    kill(state, lo, lo + *size);
                    state.insert(lo, (lo + *size, Filled::Zero));
                }
                None => state.clear(),
            },
            Inst::Store {
                addr,
                disp,
                value,
                kind,
                volatile,
                ..
            } => {
                let (zero, w) = (
                    !*volatile && matches!(func.insts.get(*value as usize), Some(Inst::Imm(0))),
                    i64::from(kind.object_bytes()),
                );
                let loaded = (!*volatile)
                    .then(|| loaded_from(func, ext, *value, w))
                    .flatten();
                match frame_addr(func, *addr, *disp as i64) {
                    Some(a) => {
                        kill(state, a, a + w);
                        // The zero fill that replaces an all-zero
                        // template writes the same bytes the copy did.
                        if zero {
                            state.insert(a, (a + w, Filled::Zero));
                        } else if let Some(s) = loaded {
                            state.insert(a, (a + w, Filled::Template(s)));
                        }
                    }
                    None => state.clear(),
                }
            }
            Inst::StoreLocal {
                off,
                disp,
                value,
                kind,
                volatile,
                ..
            } => {
                let a = off.wrapping_mul(8) + i64::from(*disp);
                let w = i64::from(kind.object_bytes());
                kill(state, a, a + w);
                if !*volatile && matches!(func.insts.get(*value as usize), Some(Inst::Imm(0))) {
                    state.insert(a, (a + w, Filled::Zero));
                } else if let Some(s) = (!*volatile)
                    .then(|| loaded_from(func, ext, *value, w))
                    .flatten()
                {
                    state.insert(a, (a + w, Filled::Template(s)));
                }
            }
            Inst::Load {
                addr,
                disp,
                kind,
                volatile: false,
                ..
            } if fold => {
                let (kind, Some(w)) = (*kind, kind.int_bytes().map(i64::from)) else {
                    continue;
                };
                let Some(a) = frame_addr(func, *addr, *disp as i64) else {
                    continue;
                };
                let Some((&lo, &(hi, src))) = state.range(..=a).next_back() else {
                    continue;
                };
                if a + w > hi {
                    continue;
                }
                let Some(value) = src.read(cd, a - lo, w) else {
                    continue;
                };
                match Folded::of(value, kind) {
                    Folded::Imm(v) => {
                        func.insts[idx] = Inst::Imm(v);
                        changed = true;
                    }
                    f => deferred.push((i, f)),
                }
            }
            Inst::LoadLocal {
                off,
                disp: 0,
                kind,
                volatile: false,
            } if fold => {
                let (kind, Some(w)) = (*kind, kind.int_bytes().map(i64::from)) else {
                    continue;
                };
                let a = off.wrapping_mul(8);
                let Some((&lo, &(hi, src))) = state.range(..=a).next_back() else {
                    continue;
                };
                if a + w > hi {
                    continue;
                }
                let Some(value) = src.read(cd, a - lo, w) else {
                    continue;
                };
                match Folded::of(value, kind) {
                    Folded::Imm(v) => {
                        func.insts[idx] = Inst::Imm(v);
                        changed = true;
                    }
                    f => deferred.push((i, f)),
                }
            }
            // Pure value producers and reads neither write nor
            // invalidate.
            Inst::Imm(_)
            | Inst::Undef
            | Inst::ImmData(_)
            | Inst::ImmCode(_)
            | Inst::ImmExtCode(_)
            | Inst::BlockAddr(_)
            | Inst::LocalAddr(_)
            | Inst::TlsAddr(_)
            | Inst::Load { .. }
            | Inst::LoadLocal { .. }
            | Inst::LoadIndexed { .. }
            | Inst::SegLoad { .. }
            | Inst::Binop { .. }
            | Inst::BinopI { .. }
            | Inst::Neg(_)
            | Inst::Fneg(_)
            | Inst::Fma { .. }
            | Inst::MulAdd { .. }
            | Inst::ShiftOp { .. }
            | Inst::BitField { .. }
            | Inst::Udiv128 { .. }
            | Inst::Extend { .. }
            | Inst::Bswap { .. }
            | Inst::BitCount { .. }
            | Inst::FpCast { .. }
            | Inst::ParamRef { .. }
            | Inst::LifetimeEnd(_)
            | Inst::VecBinop { .. }
            | Inst::VecInsert { .. }
            | Inst::VecSplat { .. }
            | Inst::VecConst { .. }
            | Inst::VecExtract { .. }
            | Inst::SimdVal { .. }
            | Inst::Phi { .. } => {}
            // Calls, atomics, asm, indexed / segment stores,
            // intrinsics, alloca bookkeeping: may write memory the
            // walk does not model.
            _ => state.clear(),
        }
    }
    changed
}

/// Fold loads of a local whose covering write is known. An `Mcpy` from
/// resolvable data leaves those bytes in the slot, so the load reads the
/// source image under the same const rules as [`fold_loads`] -- which
/// admits the staged initializer templates a compound literal or
/// aggregate local is filled from, the shape a byte-level layout
/// assertion probes. A store of zero leaves zero, which is the same
/// initializer once the all-zero template is stored rather than copied.
/// Block input is the intersection of the predecessors' exit states -- a
/// forward must-analysis iterated to a fixed point in reverse post-order,
/// where a predecessor without a computed exit contributes nothing yet;
/// loads then rewrite in one sweep from the converged inputs.
pub(crate) fn fold_template_loads(func: &mut FunctionSsa, cd: &ConstData<'_>) -> bool {
    use alloc::vec;

    let nblocks = func.blocks.len();
    // An address rewrite renumbers the tape, so it waits for the sweep.
    let mut deferred: Vec<(ValueId, Folded)> = Vec::new();
    if nblocks == 0 {
        return false;
    }
    // Reverse post-order from the entry; an unreachable block stays out
    // of the walk and keeps its loads.
    let graph = crate::badc_codegen::ssa::mem2reg::SuccGraph::current(func);
    let mut order = graph.postorder();
    order.reverse();
    let preds = graph.preds();
    let ext = extern_imm_data(func);
    let mut in_states: Vec<Option<State>> = vec![None; nblocks];
    let mut exit_states: Vec<Option<State>> = vec![None; nblocks];
    // Exits start unknown and only shrink: the first computed value
    // replaces unknown, and later rounds meet in more predecessors, so
    // each productive round shrinks at least one exit. The bound covers
    // the longest acyclic chain; an overrun folds nothing.
    let mut rounds = nblocks + 2;
    loop {
        let mut changed_any = false;
        for &b in &order {
            let bs = b as usize;
            let mut input: Option<State> = (bs == 0).then(State::new);
            for &p in &preds[bs] {
                let Some(pe) = exit_states[p as usize].as_ref() else {
                    continue;
                };
                input = Some(match input.take() {
                    None => pe.clone(),
                    Some(cur) => meet(&cur, pe),
                });
            }
            let mut st = input.clone().unwrap_or_default();
            walk_block(func, cd, &ext, &mut st, bs, false, &mut deferred);
            if exit_states[bs].as_ref() != Some(&st) {
                exit_states[bs] = Some(st);
                changed_any = true;
            }
            in_states[bs] = input;
        }
        if !changed_any {
            break;
        }
        rounds -= 1;
        if rounds == 0 {
            return false;
        }
    }
    let mut changed = false;
    for &b in &order {
        let bs = b as usize;
        let mut st = in_states[bs].take().unwrap_or_default();
        if walk_block(func, cd, &ext, &mut st, bs, true, &mut deferred) {
            changed = true;
        }
    }
    apply(func, &mut deferred) || changed
}

pub(crate) fn run(funcs: &mut [FunctionSsa], program: &Program) {
    // [lo, hi) byte ranges of const, defined, initialized, non-preemptible
    // static-duration objects in the data segment.
    let const_intervals: Vec<(i64, i64)> = program
        .symbols
        .iter()
        .filter(|s| {
            s.class == SymbolClass::Glo as i64
                && s.storage_is_const
                && s.has_initializer
                && s.defined_here
                && s.reserved_data_bytes > 0
                && !s.is_weak
        })
        .map(|s| (s.val, s.val + s.reserved_data_bytes))
        .collect();
    if const_intervals.is_empty() {
        return;
    }
    // Data-segment byte offsets that hold a relocated pointer -- a non-null
    // runtime address -- inside one of those arrays.
    let mut const_reloc_offsets: BTreeSet<i64> = BTreeSet::new();
    for r in &program.data_relocs {
        let off = r.data_offset as i64;
        if const_intervals
            .iter()
            .any(|&(lo, hi)| off >= lo && off < hi)
        {
            const_reloc_offsets.insert(off);
        }
    }
    if const_reloc_offsets.is_empty() {
        return;
    }

    let ptr_load = if program.target.ptr_width_bytes() == 4 {
        LoadKind::U32
    } else {
        LoadKind::I64
    };
    for f in funcs.iter_mut() {
        let ext = extern_imm_data(f);
        // A value's id is its instruction index, so `insts[id]` is the
        // defining instruction.
        for i in 0..f.insts.len() {
            let (op, lhs) = match f.insts[i] {
                Inst::BinopI {
                    op: op @ (BinOp::Eq | BinOp::Ne),
                    lhs,
                    rhs_imm: 0,
                } => (op, lhs),
                _ => continue,
            };
            let (addr, disp) = match f.insts.get(lhs as usize) {
                Some(Inst::Load {
                    addr,
                    disp,
                    kind,
                    volatile: false,
                    ..
                }) if *kind == ptr_load => (*addr, *disp),
                _ => continue,
            };
            // The member address is an `ImmData(base)` plus the constant
            // displacement chain `data_addr` resolves. An `ImmData` naming
            // an extern symbol carries a link-time placeholder, so it says
            // nothing about this unit's data.
            let Some(member_off) = data_addr(f, &ext, addr, disp as i64) else {
                continue;
            };
            if !const_reloc_offsets.contains(&member_off) {
                continue;
            }
            // The member holds a non-null address; the comparison is a
            // compile-time constant.
            f.insts[i] = Inst::Imm(i64::from(op == BinOp::Ne));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A read folds when one const range, or overlapping ones, hold all its
    /// bytes, and not when it spans two adjacent objects or leaves the
    /// ranges; the ranges arrive in any order.
    #[test]
    fn a_read_folds_only_inside_one_const_range() {
        let data: Vec<u8> = (0..128).collect();
        let cd = ConstData {
            intervals: disjoint(alloc::vec![
                (48, 56),
                (70, 80),
                (8, 24),
                (0, 12),
                (40, 48),
                (60, 100)
            ]),
            objects: Vec::new(),
            relocs: Vec::new(),
            strlen: (None, None),
            strlen_folds: true,
            ptr_width: 8,
            data: &data,
        };
        assert_eq!(cd.intervals, [(0, 24), (40, 48), (48, 56), (60, 100)]);
        let folds = |off, width| cd.read(off, width).is_some();
        assert!(folds(6, 8) && folds(16, 8) && folds(76, 8) && folds(40, 8));
        assert!(!folds(44, 8) && !folds(20, 8) && !folds(30, 1) && !folds(96, 8));
        assert!(cd.contains_offset(0) && cd.contains_offset(99));
        assert!(!cd.contains_offset(-1) && !cd.contains_offset(24) && !cd.contains_offset(100));
    }

    /// An extern object's `ImmData` holds a placeholder, not an offset of the
    /// unit's data: `__builtin_object_size` past it stays unknown, although a
    /// local object ends at that placeholder offset plus the displacement.
    #[test]
    fn an_extern_address_is_no_offset_of_the_units_data() {
        use crate::badc_codegen::op::Intrinsic as I;
        let data = alloc::vec![0u8; 256];
        let cd = ConstData {
            intervals: Vec::new(),
            objects: alloc::vec![(8, 128)],
            relocs: Vec::new(),
            strlen: (None, None),
            strlen_folds: true,
            ptr_width: 8,
            data: &data,
        };
        let query = |extern_ref: bool| {
            let mut f = FunctionSsa {
                insts: alloc::vec![
                    Inst::ImmData(0),
                    Inst::BinopI {
                        op: BinOp::Add,
                        lhs: 0,
                        rhs_imm: 128,
                    },
                    Inst::Imm(1),
                    Inst::Intrinsic {
                        kind: I::ObjectSize as i64,
                        args: alloc::vec![1, 2],
                    },
                ]
                .into(),
                extern_imm_data_refs: if extern_ref {
                    alloc::vec![(0, 0)]
                } else {
                    Vec::new()
                },
                ..Default::default()
            };
            fold_data_queries(&mut f, &cd);
            f.insts[3].clone()
        };
        assert!(matches!(query(true), Inst::Intrinsic { .. }));
        assert!(matches!(query(false), Inst::Imm(0)));
    }
}
