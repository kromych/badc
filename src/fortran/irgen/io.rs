//! Fortran formatted, list-directed, internal-file, and unformatted I/O lowering,
//! including compile-time Fortran `FORMAT` specification parsing.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::c5::codegen::CallConv;
use crate::c5::ir::{BinOp, BlockId, FpMask, LoadKind, StoreKind, ValueId};
use crate::c5::token::Ty;

use crate::fortran::hir::*;
use crate::fortran::types::*;

use super::expr::RVal;
use super::runtime::{
    emit_ftell_i64, emit_unit_to_slot_idx, ensure_io_backspace, ensure_io_readline,
    ensure_io_rec_flush, ensure_io_rec_write, ensure_io_sync_mode, ensure_io_write_bytes,
    ensure_next_token, ensure_nml_scan, ensure_parse_real, ensure_str_copy,
};
use super::stmt::FuncIrGen;
use super::{NEWUNIT_BASE, TOTAL_UNIT_SLOTS, USER_UNIT_SLOTS, load_store_for_scalar};

/// Parsed Fortran edit descriptor from a `FORMAT(...)` specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FmtItem {
    /// `Iw[.m]`
    Int {
        width: usize,
        min_digits: Option<usize>,
    },
    /// `Fw.d`
    Fixed { width: usize, prec: usize },
    /// `Ew.d` / `Dw.d` / `ESw.d` / `ENw.d`
    Exp { width: usize, prec: usize },
    /// `Gw.d`
    General { width: usize, prec: usize },
    /// `A[w]`
    Char { width: Option<usize> },
    /// `L[w]`
    Logical { width: usize },
    /// `nX` / `TRn` relative right positioning
    Spaces(usize),
    /// `/` newline
    Newline,
    /// `'literal'` / `"literal"` / `nHliteral`
    Literal(String),
    /// `Tn` absolute tab positioning
    Tab { col: usize },
    /// `TLn` relative left tab positioning
    TabLeft(usize),
    /// `:` terminate format scan when no more I/O items remain
    Colon,
    /// `$` suppress trailing newline
    NoAdvance,
    /// Repeated group `r( ... )`
    Group { repeat: usize, items: Vec<FmtItem> },
}

const MAX_FMT_ITEMS: usize = 4096;
const MAX_FMT_DEPTH: usize = 32;
const MAX_FMT_WIDTH: usize = 1024;

/// Parse a Fortran `FORMAT` specification body (without enclosing outer `(...)`).
pub(crate) fn parse_format_spec(spec: &str) -> Vec<FmtItem> {
    let bytes = spec.as_bytes();
    let mut pos = 0usize;
    parse_fmt_list(spec, bytes, &mut pos, 0)
}

fn parse_fmt_list(spec: &str, bytes: &[u8], pos: &mut usize, depth: usize) -> Vec<FmtItem> {
    let mut items = Vec::new();
    if depth >= MAX_FMT_DEPTH {
        return items;
    }
    let len = bytes.len();

    while *pos < len && items.len() < MAX_FMT_ITEMS {
        skip_ws_commas(bytes, pos);
        if *pos >= len || bytes[*pos] == b')' {
            break;
        }
        let b = bytes[*pos];

        // String literal `'...'` or `"..."` (preserve multibyte UTF-8 slices).
        if b == b'\'' || b == b'"' {
            let q = b;
            *pos += 1;
            let mut s = String::new();
            let mut seg_start = *pos;
            while *pos < len {
                if bytes[*pos] == q {
                    s.push_str(&spec[seg_start..*pos]);
                    *pos += 1;
                    if *pos < len && bytes[*pos] == q {
                        s.push(q as char);
                        *pos += 1;
                        seg_start = *pos;
                    } else {
                        seg_start = *pos;
                        break;
                    }
                } else {
                    *pos += 1;
                }
            }
            if seg_start < *pos {
                s.push_str(&spec[seg_start..*pos]);
            }
            items.push(FmtItem::Literal(s));
            continue;
        }

        if b == b'/' {
            *pos += 1;
            items.push(FmtItem::Newline);
            continue;
        }
        if b == b':' {
            *pos += 1;
            items.push(FmtItem::Colon);
            continue;
        }
        if b == b'$' {
            *pos += 1;
            items.push(FmtItem::NoAdvance);
            continue;
        }

        // Optional leading signed scale factor `-1P` or repeat count `n`.
        if b == b'+' || b == b'-' {
            *pos += 1;
            skip_ws(bytes, pos);
        }
        let num = parse_uint(bytes, pos);
        skip_ws(bytes, pos);
        if *pos >= len {
            break;
        }
        let ch = bytes[*pos];

        // Hollerith `nH...`.
        if let Some(n) = num
            && matches!(ch, b'h' | b'H')
        {
            *pos += 1;
            let tail = &spec[*pos..];
            let end_rel = tail
                .char_indices()
                .nth(n)
                .map_or(tail.len(), |(idx, _)| idx);
            let s = tail[..end_rel].to_string();
            *pos += end_rel;
            items.push(FmtItem::Literal(s));
            continue;
        }

        // Scale factor `kP` (parsed and skipped).
        if matches!(ch, b'p' | b'P') {
            *pos += 1;
            continue;
        }

        // Group `r(...)`.
        if ch == b'(' {
            *pos += 1;
            let inner = parse_fmt_list(spec, bytes, pos, depth + 1);
            if *pos < len && bytes[*pos] == b')' {
                *pos += 1;
            }
            items.push(FmtItem::Group {
                repeat: num.unwrap_or(1).min(MAX_FMT_ITEMS),
                items: inner,
            });
            continue;
        }

        let rem = MAX_FMT_ITEMS.saturating_sub(items.len());
        let repeat = num.unwrap_or(1).min(rem);
        match ch.to_ascii_lowercase() {
            b'x' => {
                *pos += 1;
                items.push(FmtItem::Spaces(num.unwrap_or(1).min(MAX_FMT_WIDTH)));
            }
            b'/' => {
                *pos += 1;
                for _ in 0..repeat {
                    items.push(FmtItem::Newline);
                }
            }
            b'i' => {
                *pos += 1;
                let w = parse_uint(bytes, pos).unwrap_or(0);
                let m = if *pos < len && bytes[*pos] == b'.' {
                    *pos += 1;
                    parse_uint(bytes, pos)
                } else {
                    None
                };
                for _ in 0..repeat {
                    items.push(FmtItem::Int {
                        width: w,
                        min_digits: m,
                    });
                }
            }
            b'f' => {
                *pos += 1;
                let w = parse_uint(bytes, pos).unwrap_or(0);
                let d = if *pos < len && bytes[*pos] == b'.' {
                    *pos += 1;
                    parse_uint(bytes, pos).unwrap_or(0)
                } else {
                    0
                };
                for _ in 0..repeat {
                    items.push(FmtItem::Fixed { width: w, prec: d });
                }
            }
            b'e' | b'd' => {
                let use_d = ch.eq_ignore_ascii_case(&b'd');
                *pos += 1;
                // Handle ES / EN engineering & scientific variants.
                if !use_d && *pos < len && matches!(bytes[*pos], b's' | b'S' | b'n' | b'N') {
                    *pos += 1;
                }
                let w = parse_uint(bytes, pos).unwrap_or(12);
                let d = if *pos < len && bytes[*pos] == b'.' {
                    *pos += 1;
                    parse_uint(bytes, pos).unwrap_or(4)
                } else {
                    4
                };
                // Skip optional `Ee` exponent-width specifier.
                if *pos < len && matches!(bytes[*pos], b'e' | b'E') {
                    *pos += 1;
                    let _ = parse_uint(bytes, pos);
                }
                for _ in 0..repeat {
                    items.push(FmtItem::Exp { width: w, prec: d });
                }
            }
            b'g' => {
                *pos += 1;
                let w = parse_uint(bytes, pos).unwrap_or(14);
                let d = if *pos < len && bytes[*pos] == b'.' {
                    *pos += 1;
                    parse_uint(bytes, pos).unwrap_or(6)
                } else {
                    6
                };
                if *pos < len && matches!(bytes[*pos], b'e' | b'E') {
                    *pos += 1;
                    let _ = parse_uint(bytes, pos);
                }
                for _ in 0..repeat {
                    items.push(FmtItem::General { width: w, prec: d });
                }
            }
            b'a' => {
                *pos += 1;
                let w = parse_uint(bytes, pos);
                for _ in 0..repeat {
                    items.push(FmtItem::Char { width: w });
                }
            }
            b'l' => {
                *pos += 1;
                let w = parse_uint(bytes, pos).unwrap_or(1).min(MAX_FMT_WIDTH);
                for _ in 0..repeat {
                    items.push(FmtItem::Logical { width: w });
                }
            }
            b't' => {
                *pos += 1;
                if *pos < len && matches!(bytes[*pos], b'l' | b'L' | b'r' | b'R') {
                    let is_r = matches!(bytes[*pos], b'r' | b'R');
                    *pos += 1;
                    let n = parse_uint(bytes, pos).unwrap_or(1).min(MAX_FMT_WIDTH);
                    if is_r {
                        items.push(FmtItem::Spaces(n));
                    } else {
                        items.push(FmtItem::TabLeft(n));
                    }
                } else {
                    let col = parse_uint(bytes, pos).unwrap_or(1).min(MAX_FMT_WIDTH);
                    items.push(FmtItem::Tab { col });
                }
            }
            b'b' | b's' => {
                // BN, BZ, S, SP, SS control descriptors.
                *pos += 1;
                if *pos < len
                    && matches!(
                        bytes[*pos],
                        b'n' | b'N' | b'z' | b'Z' | b'p' | b'P' | b's' | b'S'
                    )
                {
                    *pos += 1;
                }
            }
            _ => {
                *pos += 1;
            }
        }
    }
    items
}

fn skip_ws(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
}

fn skip_ws_commas(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && (bytes[*pos].is_ascii_whitespace() || bytes[*pos] == b',') {
        *pos += 1;
    }
}

fn parse_uint(bytes: &[u8], pos: &mut usize) -> Option<usize> {
    let start = *pos;
    let mut val = 0usize;
    while *pos < bytes.len() && bytes[*pos].is_ascii_digit() {
        val = val
            .saturating_mul(10)
            .saturating_add((bytes[*pos] - b'0') as usize);
        *pos += 1;
    }
    if *pos > start { Some(val) } else { None }
}

/// Flatten format groups into a linear sequence (capped for safety), recording the reversion
/// start index (start of last top-level parenthesized group, or 0 per ISO 1539 10.3).
fn flatten_format(items: &[FmtItem]) -> (Vec<FmtItem>, usize) {
    let mut flat = Vec::new();
    let mut revert_idx = 0usize;
    for it in items {
        if flat.len() >= MAX_FMT_ITEMS {
            break;
        }
        if let FmtItem::Group { repeat, items: sub } = it {
            revert_idx = flat.len();
            let mut inner_flat = Vec::new();
            flatten_into(sub, &mut inner_flat);
            if inner_flat.is_empty() {
                continue;
            }
            for _ in 0..(*repeat).min(1024) {
                let rem = MAX_FMT_ITEMS.saturating_sub(flat.len());
                if rem == 0 {
                    break;
                }
                let take = inner_flat.len().min(rem);
                flat.extend(inner_flat[..take].iter().cloned());
            }
        } else {
            flat.push(it.clone());
        }
    }
    (flat, revert_idx)
}

fn flatten_into(items: &[FmtItem], out: &mut Vec<FmtItem>) {
    for it in items {
        if out.len() >= MAX_FMT_ITEMS {
            break;
        }
        match it {
            FmtItem::Group { repeat, items: sub } => {
                let mut inner = Vec::new();
                flatten_into(sub, &mut inner);
                if inner.is_empty() {
                    continue;
                }
                for _ in 0..(*repeat).min(1024) {
                    let rem = MAX_FMT_ITEMS.saturating_sub(out.len());
                    if rem == 0 {
                        break;
                    }
                    let take = inner.len().min(rem);
                    out.extend(inner[..take].iter().cloned());
                }
            }
            other => out.push(other.clone()),
        }
    }
}

fn is_data_descriptor(it: &FmtItem) -> bool {
    matches!(
        it,
        FmtItem::Int { .. }
            | FmtItem::Fixed { .. }
            | FmtItem::Exp { .. }
            | FmtItem::General { .. }
            | FmtItem::Char { .. }
            | FmtItem::Logical { .. }
    )
}

/// Remove inert `Spaces`/`Tab`/`TabLeft` descriptors right before a `Newline` or record end.
fn strip_inert_positioning(items: &[FmtItem], followed_by_data: bool) -> Vec<FmtItem> {
    let mut out = Vec::with_capacity(items.len());
    let mut seg_start = 0usize;
    for (idx, it) in items.iter().enumerate() {
        if matches!(it, FmtItem::Newline) {
            let seg = &items[seg_start..idx];
            let end = seg
                .iter()
                .rposition(|x| {
                    !matches!(
                        x,
                        FmtItem::Spaces(_) | FmtItem::Tab { .. } | FmtItem::TabLeft(_)
                    )
                })
                .map_or(0, |p| p + 1);
            out.extend_from_slice(&seg[..end]);
            out.push(FmtItem::Newline);
            seg_start = idx + 1;
        }
    }
    let tail = &items[seg_start..];
    let end = if followed_by_data {
        tail.len()
    } else {
        tail.iter()
            .rposition(|x| {
                !matches!(
                    x,
                    FmtItem::Spaces(_) | FmtItem::Tab { .. } | FmtItem::TabLeft(_)
                )
            })
            .map_or(0, |p| p + 1)
    };
    out.extend_from_slice(&tail[..end]);
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FmtStep {
    /// Non-data items emitted if format scan ends at this step (before any `:`).
    trail_items: Vec<FmtItem>,
    trail_no_advance: bool,
    /// All non-data items emitted when another data item arrives at this step.
    data_prefix: Vec<FmtItem>,
    data_no_advance: bool,
    data: FmtItem,
}

#[derive(Debug, Clone)]
struct FmtStepRun {
    start_idx: usize,
    end_idx: usize,
    step: FmtStep,
}

struct FmtPlan {
    steps: Vec<FmtStep>,
    runs: Vec<FmtStepRun>,
    pass1_end: usize,
    revert_step: usize,
    tail_trail: Vec<FmtItem>,
    tail_trail_no_advance: bool,
    tail_revert: Vec<FmtItem>,
    tail_revert_no_advance: bool,
    has_no_advance: bool,
}

fn parse_steps_slice(
    slice: &[FmtItem],
) -> (
    Vec<FmtStep>,
    Vec<usize>,
    Vec<FmtItem>,
    bool,
    Vec<FmtItem>,
    bool,
) {
    let mut steps = Vec::new();
    let mut starts = Vec::new();
    let mut cur_start = 0usize;
    let mut pre = Vec::new();
    let mut all = Vec::new();
    let mut seen_colon = false;
    let mut pre_na = false;
    let mut all_na = false;

    for (idx, it) in slice.iter().enumerate() {
        if is_data_descriptor(it) {
            steps.push(FmtStep {
                trail_items: strip_inert_positioning(&pre, false),
                trail_no_advance: pre_na,
                data_prefix: strip_inert_positioning(&all, true),
                data_no_advance: all_na,
                data: it.clone(),
            });
            starts.push(cur_start);
            cur_start = idx + 1;
            pre.clear();
            all.clear();
            seen_colon = false;
            pre_na = false;
            all_na = false;
        } else if matches!(it, FmtItem::Colon) {
            seen_colon = true;
        } else if matches!(it, FmtItem::NoAdvance) {
            all_na = true;
            if !seen_colon {
                pre_na = true;
            }
        } else {
            all.push(it.clone());
            if !seen_colon {
                pre.push(it.clone());
            }
        }
    }
    (
        steps,
        starts,
        strip_inert_positioning(&pre, false),
        pre_na,
        strip_inert_positioning(&all, false),
        all_na,
    )
}

fn build_fmt_plan(flat: &[FmtItem], revert_idx: usize) -> FmtPlan {
    let (mut steps, starts, tail_trail, tail_trail_no_advance, tail_revert, tail_revert_no_advance) =
        parse_steps_slice(flat);
    let pass1_end = steps.len();
    let mut revert_step = 0usize;

    if pass1_end > 0 {
        let rev_pos = revert_idx.min(flat.len().saturating_sub(1));
        if let Some(exact) = starts.iter().position(|&s| s == rev_pos) {
            revert_step = exact;
        } else {
            let (rev_steps, _, _, _, _, _) = parse_steps_slice(&flat[rev_pos..]);
            if !rev_steps.is_empty() {
                // Leave a sentinel index at `pass1_end` so pass 1 triggers reversion before entering `rev_steps`.
                revert_step = pass1_end + 1;
                steps.extend(rev_steps);
            }
        }
    }

    let has_no_advance = tail_trail_no_advance
        || tail_revert_no_advance
        || steps
            .iter()
            .any(|s| s.trail_no_advance || s.data_no_advance);

    let mut runs: Vec<FmtStepRun> = Vec::new();
    let is_split = revert_step > pass1_end;
    let push_range = |runs: &mut Vec<FmtStepRun>,
                      steps_slice: &[FmtStep],
                      base_idx: usize,
                      split_at: Option<usize>| {
        for (off, st) in steps_slice.iter().enumerate() {
            let idx = base_idx + off;
            let at_boundary = split_at == Some(idx);
            if !at_boundary
                && let Some(last) = runs.last_mut()
                && last.end_idx == idx
                && last.step == *st
            {
                last.end_idx += 1;
                continue;
            }
            runs.push(FmtStepRun {
                start_idx: idx,
                end_idx: idx + 1,
                step: st.clone(),
            });
        }
    };
    if is_split {
        push_range(&mut runs, &steps[..pass1_end], 0, None);
        push_range(&mut runs, &steps[pass1_end..], revert_step, None);
    } else {
        push_range(&mut runs, &steps, 0, Some(revert_step));
    }

    FmtPlan {
        steps,
        runs,
        pass1_end,
        revert_step,
        tail_trail,
        tail_trail_no_advance,
        tail_revert,
        tail_revert_no_advance,
        has_no_advance,
    }
}

impl FmtPlan {
    fn is_split(&self) -> bool {
        self.revert_step > self.pass1_end
    }

    fn rev_end(&self) -> usize {
        if self.is_split() {
            self.steps.len() + 1
        } else {
            self.steps.len()
        }
    }

    fn step_for_idx(&self, idx: usize) -> Option<&FmtStep> {
        if self.is_split() {
            if idx < self.pass1_end {
                self.steps.get(idx)
            } else if idx > self.pass1_end {
                self.steps.get(idx - 1)
            } else {
                None
            }
        } else {
            self.steps.get(idx)
        }
    }

    fn needs_revert(&self, idx: usize) -> bool {
        idx == self.pass1_end || idx >= self.rev_end()
    }
}

fn derived_has_dynamic_io_count(types: &TypeTable, did: DerivedId, depth: usize) -> bool {
    if depth >= 16 {
        return false;
    }
    types.get_derived(did).fields.iter().any(|f| {
        f.ty.is_array()
            || f.is_pointer
            || f.is_allocatable
            || matches!(
                f.ty.base,
                BaseType::Derived(sub) if derived_has_dynamic_io_count(types, sub, depth + 1)
            )
    })
}

fn io_items_have_dynamic_count(types: &TypeTable, items: &[HirIoItem]) -> bool {
    items.iter().any(|it| match it {
        HirIoItem::ImpliedDo { .. } => true,
        HirIoItem::Expr(e) => {
            e.ty.is_array()
                || matches!(
                    e.ty.base,
                    BaseType::Derived(did) if derived_has_dynamic_io_count(types, did, 0)
                )
        }
    })
}

/// Output sink target for `WRITE` / `PRINT`.
enum WriteSink {
    Unit(ValueId),
    /// Record-buffered unit sink used when the format contains `Tn` / `TLn` tab descriptors.
    BufferedUnit {
        unit: ValueId,
        rec_ptr: ValueId,
    },
    /// Internal character string: `(buf_ptr, total_len, cur_pos_slot)`.
    Internal {
        buf: ValueId,
        len: ValueId,
        pos_slot: i64,
    },
    /// Internal character array: each element in array-element order is one record.
    InternalArray {
        desc_ptr: ValueId,
        rank: usize,
        total_elems: ValueId,
        rec_len: ValueId,
        rec_idx_slot: i64,
        rec_ptr_slot: i64,
        pos_slot: i64,
        owned_buf: Option<ValueId>,
    },
}

/// Record refill source for formatted and list-directed `READ`.
#[derive(Clone, Copy)]
enum ReadSource {
    Unit(ValueId),
    InternalScalar,
    InternalArray {
        desc_ptr: ValueId,
        rank: usize,
        total_elems: ValueId,
        rec_len: ValueId,
        rec_idx_slot: i64,
    },
}

impl<'a, 'm> FuncIrGen<'a, 'm> {
    fn emit_desc_total_elems(&mut self, desc_ptr: ValueId, rank: usize) -> ValueId {
        let mut total = self.b.imm(1);
        for d in 0..rank {
            let ext = self.desc_load_i64(desc_ptr, desc_dim_extent_off(d));
            let ext_nn = self.clamp_min_i64(ext, 0);
            total = self.b.binop(BinOp::Mul, total, ext_nn);
        }
        total
    }

    fn emit_desc_elem_at_linear(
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

    fn emit_internal_copy(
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

    fn emit_sink_bytes(&mut self, sink: &WriteSink, ptr: ValueId, len: ValueId) {
        match sink {
            WriteSink::Unit(unit) => {
                let wb_pc = ensure_io_write_bytes(self.m);
                self.b.call(
                    wb_pc,
                    alloc::vec![*unit, ptr, len],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
            }
            WriteSink::BufferedUnit { rec_ptr, .. } => {
                let rw_pc = ensure_io_rec_write(self.m);
                self.b.call(
                    rw_pc,
                    alloc::vec![*rec_ptr, ptr, len],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
            }
            WriteSink::Internal {
                buf,
                len: cap,
                pos_slot,
            } => {
                self.emit_internal_copy(*buf, *cap, *pos_slot, ptr, len);
            }
            WriteSink::InternalArray {
                rec_len,
                rec_ptr_slot,
                pos_slot,
                ..
            } => {
                let cur_buf = self.b.load_local(*rec_ptr_slot, LoadKind::I64);
                let wr_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(cur_buf, wr_bb, done_bb);
                self.b.switch_to(wr_bb);
                self.emit_internal_copy(cur_buf, *rec_len, *pos_slot, ptr, len);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
        }
    }

    fn emit_sink_lit(&mut self, sink: &WriteSink, s: &str) {
        if s.is_empty() {
            return;
        }
        if s == "\n" {
            match sink {
                WriteSink::BufferedUnit { unit, rec_ptr } => {
                    let rf_pc = ensure_io_rec_flush(self.m);
                    let one = self.b.imm(1);
                    self.b.call(
                        rf_pc,
                        alloc::vec![*unit, *rec_ptr, one],
                        3,
                        false,
                        FpMask::EMPTY,
                        CallConv::Target,
                    );
                    return;
                }
                WriteSink::InternalArray {
                    desc_ptr,
                    rank,
                    total_elems,
                    rec_len,
                    rec_idx_slot,
                    rec_ptr_slot,
                    pos_slot,
                    ..
                } => {
                    let z = self.b.imm(0);
                    self.b.store_local(*pos_slot, z, StoreKind::I64);
                    let cur_idx = self.b.load_local(*rec_idx_slot, LoadKind::I64);
                    let next_idx = self.b.binop_imm(BinOp::Add, cur_idx, 1);
                    self.b.store_local(*rec_idx_slot, next_idx, StoreKind::I64);
                    let in_bounds = self.b.binop(BinOp::Lt, next_idx, *total_elems);
                    let next_bb = self.b.new_block();
                    let oob_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_nonzero(in_bounds, next_bb, oob_bb);

                    self.b.switch_to(next_bb);
                    let next_ptr = self.emit_desc_elem_at_linear(*desc_ptr, *rank, next_idx);
                    self.b.store_local(*rec_ptr_slot, next_ptr, StoreKind::I64);
                    self.emit_guarded_memset(next_ptr, i64::from(b' '), *rec_len);
                    self.b.jmp(done_bb);

                    self.b.switch_to(oob_bb);
                    self.b.store_local(*rec_ptr_slot, z, StoreKind::I64);
                    self.b.jmp(done_bb);

                    self.b.switch_to(done_bb);
                    return;
                }
                _ => {}
            }
        }
        let off = self.m.intern_bytes(s.as_bytes(), false);
        let p = self.b.imm_data(off);
        let l = self.b.imm(s.len() as i64);
        self.emit_sink_bytes(sink, p, l);
    }

    fn emit_sink_c_formatted(
        &mut self,
        sink: &WriteSink,
        cfmt: &str,
        args: Vec<ValueId>,
        fp_mask: FpMask,
    ) {
        const FMT_BUF_CAP: i64 = 2048;
        const FMT_BUF_MAX: i64 = FMT_BUF_CAP - 1;
        let buf_slot = self.b.alloc_synthetic_struct(FMT_BUF_CAP, 8);
        let buf = self.b.local_addr(buf_slot);
        let nul = self.b.imm(0);
        self.b.store(buf, nul, StoreKind::I8);
        let cap = self.b.imm(FMT_BUF_CAP);
        let fmt_off = self.m.intern_cstr(cfmt);
        let fmt_p = self.b.imm_data(fmt_off);
        let snprintf_b = self.m.ensure_libc_fn(
            "snprintf",
            &[
                Ty::LongLong as i64,
                Ty::LongLong as i64,
                Ty::LongLong as i64,
            ],
            Ty::Int as i64,
            true,
        );
        let mut call_args = Vec::with_capacity(3 + args.len());
        call_args.push(buf);
        call_args.push(cap);
        call_args.push(fmt_p);
        let mut shifted_fp = FpMask::EMPTY;
        for (i, a) in args.into_iter().enumerate() {
            if fp_mask.has(i) {
                shifted_fp.set(3 + i);
            }
            call_args.push(a);
        }
        let n32 = self.b.call_ext(snprintf_b, call_args, shifted_fp, false);
        let n64 = self.b.extend(n32, LoadKind::I32);
        // Ensure NUL-termination (Windows `_snprintf` omits NUL and returns -1 on truncation).
        let end_p = self.b.binop_imm(BinOp::Add, buf, FMT_BUF_MAX);
        self.b.store(end_p, nul, StoreKind::I8);
        let n_slot = self.b.alloc_synthetic_local();
        self.b.store_local(n_slot, n64, StoreKind::I64);
        let lt0 = self.b.binop_imm(BinOp::Lt, n64, 0);
        let neg_bb = self.b.new_block();
        let hi_chk = self.b.new_block();
        let cl_bb = self.b.new_block();
        let ok = self.b.new_block();
        self.b.branch_nonzero(lt0, neg_bb, hi_chk);

        self.b.switch_to(neg_bb);
        let strlen_b =
            self.m
                .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
        let slen = self
            .b
            .call_ext(strlen_b, alloc::vec![buf], FpMask::EMPTY, false);
        self.b.store_local(n_slot, slen, StoreKind::I64);
        self.b.jmp(ok);

        self.b.switch_to(hi_chk);
        let gt = self.b.binop_imm(BinOp::Gt, n64, FMT_BUF_MAX);
        self.b.branch_nonzero(gt, cl_bb, ok);
        self.b.switch_to(cl_bb);
        let cmax = self.b.imm(FMT_BUF_MAX);
        self.b.store_local(n_slot, cmax, StoreKind::I64);
        self.b.jmp(ok);

        self.b.switch_to(ok);
        let final_n = self.b.load_local(n_slot, LoadKind::I64);
        self.emit_sink_bytes(sink, buf, final_n);
    }

    fn emit_sync_unit_mode(&mut self, unit: ValueId, mode: i64) {
        let sync_pc = ensure_io_sync_mode(self.m);
        let mv = self.b.imm(mode);
        self.b.call(
            sync_pc,
            alloc::vec![unit, mv],
            2,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
    }

    fn emit_reset_slot_mode(&mut self, slot_idx: ValueId) {
        let modes_g = self.m.ensure_unit_modes_table();
        let modes_base = self.m.emit_runtime_global(&mut self.b, modes_g);
        let mode_slot = self.b.binop(BinOp::Add, modes_base, slot_idx);
        let z = self.b.imm(0);
        self.b.store(mode_slot, z, StoreKind::I8);
    }

    /// Lower a `WRITE` / `PRINT` statement.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lower_write_stmt(
        &mut self,
        unit: &HirIoUnit,
        fmt: &HirIoFmt,
        iostat: Option<&HirExpr>,
        advance_no: bool,
        rec: Option<&HirExpr>,
        items: &[HirIoItem],
    ) {
        if let Some(ios) = iostat {
            let z = self.b.imm(0);
            self.store_iostat(ios, z);
        }

        // Unformatted binary write to unit.
        if matches!(fmt, HirIoFmt::Unformatted) {
            if let HirIoUnit::UnitNum(ue) = unit {
                let u = self.eval_scalar_i64(ue);
                if let Some(re) = rec {
                    let _ = self.eval_scalar_i64(re);
                }
                self.emit_sync_unit_mode(u, 2);
                let sink = WriteSink::Unit(u);
                for it in items {
                    self.emit_unformatted_write_item(&sink, it);
                }
            }
            return;
        }

        // Resolve compile-time FORMAT string if available (label or constant literal).
        let compiled_plan = self.resolve_const_fmt_spec(fmt).map(|spec| {
            let parsed = parse_format_spec(&spec);
            let (flat, revert_idx) = flatten_format(&parsed);
            let has_tab = flat
                .iter()
                .any(|x| matches!(x, FmtItem::Tab { .. } | FmtItem::TabLeft(_)));
            (build_fmt_plan(&flat, revert_idx), has_tab)
        });
        let need_rec_buf = compiled_plan.as_ref().is_some_and(|(_, has_tab)| *has_tab);

        let make_unit_sink = |this: &mut Self, u: ValueId| -> WriteSink {
            this.emit_sync_unit_mode(u, 2);
            if need_rec_buf {
                let rec_slot = this.b.alloc_synthetic_struct(32, 8);
                let rec_ptr = this.b.local_addr(rec_slot);
                let z = this.b.imm(0);
                for off in [0i64, 8, 16, 24] {
                    let p = this.b.binop_imm(BinOp::Add, rec_ptr, off);
                    this.b.store(p, z, StoreKind::I64);
                }
                WriteSink::BufferedUnit { unit: u, rec_ptr }
            } else {
                WriteSink::Unit(u)
            }
        };
        let sink = match unit {
            HirIoUnit::Stdout => {
                let u = self.b.imm(6);
                make_unit_sink(self, u)
            }
            HirIoUnit::Stdin => {
                let u = self.b.imm(5);
                make_unit_sink(self, u)
            }
            HirIoUnit::UnitNum(ue) => {
                let u = self.eval_scalar_i64(ue);
                make_unit_sink(self, u)
            }
            HirIoUnit::InternalString(se) => {
                if se.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(se)
                    else {
                        return;
                    };
                    let rank = se.ty.rank();
                    let rec_len = self.load_desc_elem_size(desc_ptr);
                    let total_elems = self.emit_desc_total_elems(desc_ptr, rank);
                    let rec_idx_slot = self.b.alloc_synthetic_local();
                    let rec_ptr_slot = self.b.alloc_synthetic_local();
                    let pos_slot = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(rec_idx_slot, z, StoreKind::I64);
                    self.b.store_local(rec_ptr_slot, z, StoreKind::I64);
                    self.b.store_local(pos_slot, z, StoreKind::I64);
                    let has_rec = self.b.binop_imm(BinOp::Gt, total_elems, 0);
                    let init_bb = self.b.new_block();
                    let ready_bb = self.b.new_block();
                    self.b.branch_nonzero(has_rec, init_bb, ready_bb);
                    self.b.switch_to(init_bb);
                    let p0 = self.emit_desc_elem_at_linear(desc_ptr, rank, z);
                    self.b.store_local(rec_ptr_slot, p0, StoreKind::I64);
                    self.emit_guarded_memset(p0, i64::from(b' '), rec_len);
                    self.b.jmp(ready_bb);
                    self.b.switch_to(ready_bb);
                    WriteSink::InternalArray {
                        desc_ptr,
                        rank,
                        total_elems,
                        rec_len,
                        rec_idx_slot,
                        rec_ptr_slot,
                        pos_slot,
                        owned_buf,
                    }
                } else {
                    let RVal::Char { ptr, len } = self.eval_expr(se) else {
                        return;
                    };
                    self.emit_guarded_memset(ptr, i64::from(b' '), len);
                    let pos_slot = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(pos_slot, z, StoreKind::I64);
                    WriteSink::Internal {
                        buf: ptr,
                        len,
                        pos_slot,
                    }
                }
            }
        };

        let is_internal_sink = matches!(
            sink,
            WriteSink::Internal { .. } | WriteSink::InternalArray { .. }
        );
        if let HirIoFmt::Namelist { group, entries } = fmt {
            self.emit_sink_lit(&sink, &format!("&{}\n", group.to_ascii_uppercase()));
            for ent in entries {
                self.emit_sink_lit(&sink, &format!(" {}=", ent.name.to_ascii_uppercase()));
                let mut first = true;
                self.emit_list_write_item(&sink, &HirIoItem::Expr(ent.target.clone()), &mut first);
                self.emit_sink_lit(&sink, ",\n");
            }
            self.emit_sink_lit(&sink, "/\n");
        } else if let Some((plan, _)) = compiled_plan {
            let base_suppress_nl = advance_no || is_internal_sink;

            if io_items_have_dynamic_count(&self.m.hir.types, items) {
                let step_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(step_s, z, StoreKind::I64);
                let suppress_nl_s = if plan.has_no_advance {
                    let s = self.b.alloc_synthetic_local();
                    let init = self.b.imm(i64::from(base_suppress_nl));
                    self.b.store_local(s, init, StoreKind::I64);
                    Some(s)
                } else {
                    None
                };
                for it in items {
                    self.emit_formatted_write_item_dyn(&sink, it, &plan, step_s, suppress_nl_s);
                }
                self.emit_formatted_trail_dyn(&sink, &plan, step_s, suppress_nl_s);
                if let Some(sn_s) = suppress_nl_s {
                    let sn = self.b.load_local(sn_s, LoadKind::I64);
                    let nl_bb = self.b.new_block();
                    let done_bb = self.b.new_block();
                    self.b.branch_zero(sn, nl_bb, done_bb);
                    self.b.switch_to(nl_bb);
                    self.emit_sink_lit(&sink, "\n");
                    self.b.jmp(done_bb);
                    self.b.switch_to(done_bb);
                } else if !base_suppress_nl {
                    self.emit_sink_lit(&sink, "\n");
                }
            } else {
                let mut step_idx = 0usize;
                let mut suppress_nl = base_suppress_nl;
                for it in items {
                    self.emit_formatted_write_item_static(
                        &sink,
                        it,
                        &plan,
                        &mut step_idx,
                        &mut suppress_nl,
                    );
                }
                if let Some(st) = plan.step_for_idx(step_idx) {
                    self.emit_non_data_list(&sink, &st.trail_items);
                    if st.trail_no_advance {
                        suppress_nl = true;
                    }
                } else {
                    self.emit_non_data_list(&sink, &plan.tail_trail);
                    if plan.tail_trail_no_advance {
                        suppress_nl = true;
                    }
                }
                if !suppress_nl {
                    self.emit_sink_lit(&sink, "\n");
                }
            }
        } else {
            // List-directed output (or runtime format fallback).
            let mut first = true;
            for it in items {
                self.emit_list_write_item(&sink, it, &mut first);
            }
            if !advance_no && !is_internal_sink {
                self.emit_sink_lit(&sink, "\n");
            }
        }
        match sink {
            WriteSink::BufferedUnit { unit, rec_ptr } => {
                let rf_pc = ensure_io_rec_flush(self.m);
                let two = self.b.imm(2);
                self.b.call(
                    rf_pc,
                    alloc::vec![unit, rec_ptr, two],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
            }
            WriteSink::InternalArray {
                owned_buf: Some(ob),
                ..
            } => {
                self.emit_free(ob);
            }
            _ => {}
        }
    }

    fn emit_non_data_fmt(&mut self, sink: &WriteSink, item: &FmtItem) {
        match item {
            FmtItem::Literal(s) => self.emit_sink_lit(sink, s),
            FmtItem::Spaces(n) => {
                let delta = (*n).min(MAX_FMT_WIDTH);
                match sink {
                    WriteSink::Unit(_) => {
                        let s: String = core::iter::repeat_n(' ', delta).collect();
                        self.emit_sink_lit(sink, &s);
                    }
                    WriteSink::BufferedUnit { rec_ptr, .. } => {
                        let pos_p = self.b.binop_imm(BinOp::Add, *rec_ptr, 16);
                        let cur = self.b.load(pos_p, LoadKind::I64);
                        let np = self.b.binop_imm(BinOp::Add, cur, delta as i64);
                        self.b.store(pos_p, np, StoreKind::I64);
                    }
                    WriteSink::Internal { pos_slot, .. }
                    | WriteSink::InternalArray { pos_slot, .. } => {
                        let cur = self.b.load_local(*pos_slot, LoadKind::I64);
                        let np = self.b.binop_imm(BinOp::Add, cur, delta as i64);
                        self.b.store_local(*pos_slot, np, StoreKind::I64);
                    }
                }
            }
            FmtItem::Newline => self.emit_sink_lit(sink, "\n"),
            FmtItem::Tab { col } => {
                let target = (*col as i64).saturating_sub(1).max(0);
                let tv = self.b.imm(target);
                match sink {
                    WriteSink::Internal { pos_slot, .. }
                    | WriteSink::InternalArray { pos_slot, .. } => {
                        self.b.store_local(*pos_slot, tv, StoreKind::I64);
                    }
                    WriteSink::BufferedUnit { rec_ptr, .. } => {
                        let pos_p = self.b.binop_imm(BinOp::Add, *rec_ptr, 16);
                        self.b.store(pos_p, tv, StoreKind::I64);
                    }
                    WriteSink::Unit(_) => {}
                }
            }
            FmtItem::TabLeft(n) => {
                let delta = (*n).min(MAX_FMT_WIDTH) as i64;
                match sink {
                    WriteSink::Internal { pos_slot, .. }
                    | WriteSink::InternalArray { pos_slot, .. } => {
                        let cur = self.b.load_local(*pos_slot, LoadKind::I64);
                        let raw = self.b.binop_imm(BinOp::Sub, cur, delta);
                        let np = self.clamp_min_i64(raw, 0);
                        self.b.store_local(*pos_slot, np, StoreKind::I64);
                    }
                    WriteSink::BufferedUnit { rec_ptr, .. } => {
                        let pos_p = self.b.binop_imm(BinOp::Add, *rec_ptr, 16);
                        let cur = self.b.load(pos_p, LoadKind::I64);
                        let raw = self.b.binop_imm(BinOp::Sub, cur, delta);
                        let np = self.clamp_min_i64(raw, 0);
                        self.b.store(pos_p, np, StoreKind::I64);
                    }
                    WriteSink::Unit(_) => {}
                }
            }
            _ => {}
        }
    }

    fn emit_non_data_list(&mut self, sink: &WriteSink, items: &[FmtItem]) {
        for it in items {
            self.emit_non_data_fmt(sink, it);
        }
    }

    fn field_array_desc(&mut self, f: &DerivedField, fptr: ValueId) -> (ValueId, ValueId) {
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

    fn emit_derived_leaf_foreach(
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

    #[allow(clippy::too_many_arguments)]
    fn emit_formatted_rval_static(
        &mut self,
        sink: &WriteSink,
        rv: &RVal,
        base: BaseType,
        plan: &FmtPlan,
        step_idx: &mut usize,
        suppress_nl: &mut bool,
        depth: usize,
    ) {
        if let BaseType::Derived(did) = base {
            if let RVal::Aggregate { ptr, .. } = rv {
                self.emit_derived_leaf_foreach(did, *ptr, depth, &mut |this, ep, bt, cl| {
                    let frv = this.load_rval_from_ptr(ep, bt, cl);
                    this.emit_formatted_rval_static(
                        sink,
                        &frv,
                        bt,
                        plan,
                        step_idx,
                        suppress_nl,
                        depth + 1,
                    );
                });
            }
            return;
        }
        if let RVal::Complex { re, im, kind } = rv {
            let rbt = BaseType::Real(*kind);
            self.emit_formatted_rval_static(
                sink,
                &RVal::Scalar(*re),
                rbt,
                plan,
                step_idx,
                suppress_nl,
                depth,
            );
            self.emit_formatted_rval_static(
                sink,
                &RVal::Scalar(*im),
                rbt,
                plan,
                step_idx,
                suppress_nl,
                depth,
            );
            return;
        }
        if plan.steps.is_empty() {
            self.emit_list_rval(sink, rv, base, true, depth);
            return;
        }
        if plan.needs_revert(*step_idx) {
            self.emit_non_data_list(sink, &plan.tail_revert);
            if plan.tail_revert_no_advance {
                *suppress_nl = true;
            }
            self.emit_sink_lit(sink, "\n");
            *step_idx = plan.revert_step;
        }
        let st = plan.step_for_idx(*step_idx).expect("fmt step");
        self.emit_non_data_list(sink, &st.data_prefix);
        if st.data_no_advance {
            *suppress_nl = true;
        }
        self.emit_write_rval_with_desc(sink, rv, base, &st.data);
        *step_idx += 1;
    }

    fn emit_formatted_write_item_static(
        &mut self,
        sink: &WriteSink,
        item: &HirIoItem,
        plan: &FmtPlan,
        step_idx: &mut usize,
        suppress_nl: &mut bool,
    ) {
        if let HirIoItem::Expr(e) = item {
            let rv = self.eval_expr(e);
            self.emit_formatted_rval_static(sink, &rv, e.ty.base, plan, step_idx, suppress_nl, 0);
            self.emit_cleanup_scalar_rval(&rv);
        }
    }

    fn emit_formatted_write_item_dyn(
        &mut self,
        sink: &WriteSink,
        item: &HirIoItem,
        plan: &FmtPlan,
        step_s: i64,
        suppress_nl_s: Option<i64>,
    ) {
        match item {
            HirIoItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                self.emit_implied_do_loop(*var, start, end, step.as_ref(), |this| {
                    for sub in items {
                        this.emit_formatted_write_item_dyn(sink, sub, plan, step_s, suppress_nl_s);
                    }
                });
            }
            HirIoItem::Expr(e) => {
                if e.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    else {
                        return;
                    };
                    let bt = e.ty.base;
                    let esz = self.load_desc_elem_size(desc_ptr);
                    self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, elem_ptr| {
                        let rv = this.load_rval_from_ptr(elem_ptr, bt, Some(esz));
                        this.emit_formatted_rval_dyn(sink, &rv, bt, plan, step_s, suppress_nl_s, 0);
                    });
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &e.ty);
                    }
                    return;
                }
                let rv = self.eval_expr(e);
                self.emit_formatted_rval_dyn(sink, &rv, e.ty.base, plan, step_s, suppress_nl_s, 0);
                self.emit_cleanup_scalar_rval(&rv);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_formatted_rval_dyn(
        &mut self,
        sink: &WriteSink,
        rv: &RVal,
        base: BaseType,
        plan: &FmtPlan,
        step_s: i64,
        suppress_nl_s: Option<i64>,
        depth: usize,
    ) {
        if let BaseType::Derived(did) = base {
            if let RVal::Aggregate { ptr, .. } = rv {
                self.emit_derived_leaf_foreach(did, *ptr, depth, &mut |this, ep, bt, cl| {
                    let frv = this.load_rval_from_ptr(ep, bt, cl);
                    this.emit_formatted_rval_dyn(
                        sink,
                        &frv,
                        bt,
                        plan,
                        step_s,
                        suppress_nl_s,
                        depth + 1,
                    );
                });
            }
            return;
        }
        if let RVal::Complex { re, im, kind } = rv {
            let rbt = BaseType::Real(*kind);
            self.emit_formatted_rval_dyn(
                sink,
                &RVal::Scalar(*re),
                rbt,
                plan,
                step_s,
                suppress_nl_s,
                depth,
            );
            self.emit_formatted_rval_dyn(
                sink,
                &RVal::Scalar(*im),
                rbt,
                plan,
                step_s,
                suppress_nl_s,
                depth,
            );
            return;
        }
        if plan.runs.is_empty() {
            self.emit_list_rval(sink, rv, base, true, depth);
            return;
        }

        self.emit_fmt_dyn_dispatch(
            plan,
            step_s,
            |this| {
                this.emit_non_data_list(sink, &plan.tail_revert);
                if plan.tail_revert_no_advance
                    && let Some(sn_s) = suppress_nl_s
                {
                    let one = this.b.imm(1);
                    this.b.store_local(sn_s, one, StoreKind::I64);
                }
                this.emit_sink_lit(sink, "\n");
            },
            |this, st| {
                this.emit_non_data_list(sink, &st.data_prefix);
                if st.data_no_advance
                    && let Some(sn_s) = suppress_nl_s
                {
                    let one = this.b.imm(1);
                    this.b.store_local(sn_s, one, StoreKind::I64);
                }
                this.emit_write_rval_with_desc(sink, rv, base, &st.data);
            },
        );
    }

    fn resolve_const_fmt_spec(&self, fmt: &HirIoFmt) -> Option<String> {
        match fmt {
            HirIoFmt::Label(lbl) => self.proc.formats.get(lbl).cloned(),
            HirIoFmt::Expr(e) => match &e.kind {
                HirExprKind::Const(ConstVal::Char(bytes)) => {
                    core::str::from_utf8(bytes).ok().map(|s| {
                        let trimmed = s.trim();
                        trimmed
                            .strip_prefix('(')
                            .and_then(|x| x.strip_suffix(')'))
                            .unwrap_or(trimmed)
                            .to_string()
                    })
                }
                _ => None,
            },
            HirIoFmt::ListDirected | HirIoFmt::Unformatted | HirIoFmt::Namelist { .. } => None,
        }
    }

    fn emit_fmt_dyn_dispatch(
        &mut self,
        plan: &FmtPlan,
        step_s: i64,
        mut on_revert: impl FnMut(&mut Self),
        mut on_step: impl FnMut(&mut Self, &FmtStep),
    ) {
        let cur0 = self.b.load_local(step_s, LoadKind::I64);
        let need_rev = if plan.is_split() {
            let at_p1 = self.b.binop_imm(BinOp::Eq, cur0, plan.pass1_end as i64);
            let at_end = self.b.binop_imm(BinOp::Ge, cur0, plan.rev_end() as i64);
            self.b.binop(BinOp::Or, at_p1, at_end)
        } else {
            self.b.binop_imm(BinOp::Ge, cur0, plan.pass1_end as i64)
        };
        let rev_bb = self.b.new_block();
        let disp_bb = self.b.new_block();
        self.b.branch_nonzero(need_rev, rev_bb, disp_bb);
        self.b.switch_to(rev_bb);
        on_revert(self);
        let rstep = self.b.imm(plan.revert_step as i64);
        self.b.store_local(step_s, rstep, StoreKind::I64);
        self.b.jmp(disp_bb);

        self.b.switch_to(disp_bb);
        let cur = self.b.load_local(step_s, LoadKind::I64);
        if plan.runs.len() == 1 {
            on_step(self, &plan.runs[0].step);
        } else {
            let done_bb = self.b.new_block();
            for (ridx, run) in plan.runs.iter().enumerate() {
                let arm_bb = self.b.new_block();
                let next_bb = (ridx + 1 < plan.runs.len()).then(|| self.b.new_block());
                if let Some(nb) = next_bb {
                    let in_run = self.b.binop_imm(BinOp::Lt, cur, run.end_idx as i64);
                    self.b.branch_nonzero(in_run, arm_bb, nb);
                } else {
                    self.b.jmp(arm_bb);
                }
                self.b.switch_to(arm_bb);
                on_step(self, &run.step);
                self.b.jmp(done_bb);
                if let Some(nb) = next_bb {
                    self.b.switch_to(nb);
                }
            }
            self.b.switch_to(done_bb);
        }
        let next_step = self.b.binop_imm(BinOp::Add, cur, 1);
        self.b.store_local(step_s, next_step, StoreKind::I64);
    }

    fn emit_fmt_trail_dispatch<T>(
        &mut self,
        plan: &FmtPlan,
        step_s: i64,
        has_tail: bool,
        active_runs: &[(usize, usize, T)],
        mut emit_tail: impl FnMut(&mut Self),
        mut emit_run: impl FnMut(&mut Self, &T),
    ) {
        if !has_tail && active_runs.is_empty() {
            return;
        }
        if plan.runs.is_empty() {
            if has_tail {
                emit_tail(self);
            }
            return;
        }
        let cur = self.b.load_local(step_s, LoadKind::I64);
        let done_bb = self.b.new_block();
        if has_tail {
            let is_tail = if plan.is_split() {
                let at_p1 = self.b.binop_imm(BinOp::Eq, cur, plan.pass1_end as i64);
                let at_end = self.b.binop_imm(BinOp::Ge, cur, plan.rev_end() as i64);
                self.b.binop(BinOp::Or, at_p1, at_end)
            } else {
                self.b.binop_imm(BinOp::Ge, cur, plan.pass1_end as i64)
            };
            let t_bb = self.b.new_block();
            let next_bb = self.b.new_block();
            self.b.branch_nonzero(is_tail, t_bb, next_bb);
            self.b.switch_to(t_bb);
            emit_tail(self);
            self.b.jmp(done_bb);
            self.b.switch_to(next_bb);
        }
        for (start_idx, end_idx, payload) in active_runs {
            let ge_lo = self.b.binop_imm(BinOp::Ge, cur, *start_idx as i64);
            let lt_hi = self.b.binop_imm(BinOp::Lt, cur, *end_idx as i64);
            let in_run = self.b.binop(BinOp::And, ge_lo, lt_hi);
            let arm_bb = self.b.new_block();
            let next_bb = self.b.new_block();
            self.b.branch_nonzero(in_run, arm_bb, next_bb);
            self.b.switch_to(arm_bb);
            emit_run(self, payload);
            self.b.jmp(done_bb);
            self.b.switch_to(next_bb);
        }
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    fn emit_formatted_trail_dyn(
        &mut self,
        sink: &WriteSink,
        plan: &FmtPlan,
        step_s: i64,
        suppress_nl_s: Option<i64>,
    ) {
        let has_tail = !plan.tail_trail.is_empty() || plan.tail_trail_no_advance;
        let active_runs: Vec<(usize, usize, &FmtStep)> = plan
            .runs
            .iter()
            .filter(|r| !r.step.trail_items.is_empty() || r.step.trail_no_advance)
            .map(|r| (r.start_idx, r.end_idx, &r.step))
            .collect();
        self.emit_fmt_trail_dispatch(
            plan,
            step_s,
            has_tail,
            &active_runs,
            |this| {
                this.emit_non_data_list(sink, &plan.tail_trail);
                if plan.tail_trail_no_advance
                    && let Some(sn_s) = suppress_nl_s
                {
                    let one = this.b.imm(1);
                    this.b.store_local(sn_s, one, StoreKind::I64);
                }
            },
            |this, step| {
                this.emit_non_data_list(sink, &step.trail_items);
                if step.trail_no_advance
                    && let Some(sn_s) = suppress_nl_s
                {
                    let one = this.b.imm(1);
                    this.b.store_local(sn_s, one, StoreKind::I64);
                }
            },
        );
    }

    fn emit_write_rval_with_desc(
        &mut self,
        sink: &WriteSink,
        rv: &RVal,
        base: BaseType,
        desc: &FmtItem,
    ) {
        match (rv, desc) {
            (RVal::Scalar(v), FmtItem::Int { width, min_digits }) => {
                let iv = self.to_i64(*v, base);
                let cfmt = match (*width, *min_digits) {
                    (0, None) => String::from("%lld"),
                    (w, None) => format!("%{w}lld"),
                    (w, Some(m)) => format!("%{w}.{m}lld"),
                };
                self.emit_sink_c_formatted(sink, &cfmt, alloc::vec![iv], FpMask::EMPTY);
            }
            (RVal::Scalar(v), FmtItem::Fixed { width, prec }) => {
                let fv = self.to_f64(*v, base);
                let cfmt = if *width == 0 {
                    format!("%.{prec}f")
                } else {
                    format!("%{width}.{prec}f")
                };
                let mut fpm = FpMask::EMPTY;
                fpm.set(0);
                self.emit_sink_c_formatted(sink, &cfmt, alloc::vec![fv], fpm);
            }
            (RVal::Scalar(v), FmtItem::Exp { width, prec, .. }) => {
                let fv = self.to_f64(*v, base);
                let cfmt = if *width == 0 {
                    format!("%.{prec}E")
                } else {
                    format!("%{width}.{prec}E")
                };
                let mut fpm = FpMask::EMPTY;
                fpm.set(0);
                self.emit_sink_c_formatted(sink, &cfmt, alloc::vec![fv], fpm);
            }
            (RVal::Scalar(v), FmtItem::General { width, prec }) => {
                if base.is_integer() {
                    let iv = self.to_i64(*v, base);
                    let cfmt = if *width == 0 {
                        String::from("%lld")
                    } else {
                        format!("%{width}lld")
                    };
                    self.emit_sink_c_formatted(sink, &cfmt, alloc::vec![iv], FpMask::EMPTY);
                } else if base.is_logical() {
                    self.emit_write_logical(sink, *v, *width);
                } else {
                    let fv = self.to_f64(*v, base);
                    let cfmt = if *width == 0 {
                        format!("%.{prec}G")
                    } else {
                        format!("%{width}.{prec}G")
                    };
                    let mut fpm = FpMask::EMPTY;
                    fpm.set(0);
                    self.emit_sink_c_formatted(sink, &cfmt, alloc::vec![fv], fpm);
                }
            }
            (RVal::Scalar(v), FmtItem::Logical { width }) => {
                self.emit_write_logical(sink, *v, *width);
            }
            (RVal::Char { ptr, len }, FmtItem::Char { .. } | FmtItem::General { .. }) => {
                let width_opt = match desc {
                    FmtItem::Char { width } => *width,
                    FmtItem::General { width, .. } => (*width > 0).then_some(*width),
                    _ => None,
                };
                let len_cl = self.clamp_min_i64(*len, 0);
                if let Some(w) = width_opt {
                    let w_cap = w.min(MAX_FMT_WIDTH);
                    let wv = self.b.imm(w_cap as i64);
                    let raw_pad = self.b.binop(BinOp::Sub, wv, len_cl);
                    let pad = self.clamp_min_i64(raw_pad, 0);
                    let need_pad = self.b.binop_imm(BinOp::Gt, pad, 0);
                    let pad_bb = self.b.new_block();
                    let emit_bb = self.b.new_block();
                    self.b.branch_nonzero(need_pad, pad_bb, emit_bb);
                    self.b.switch_to(pad_bb);
                    let sp_bytes = alloc::vec![b' '; w_cap];
                    let sp_off = self.m.intern_bytes(&sp_bytes, false);
                    let sp_ptr = self.b.imm_data(sp_off);
                    self.emit_sink_bytes(sink, sp_ptr, pad);
                    self.b.jmp(emit_bb);

                    self.b.switch_to(emit_bb);
                    let olen = self.min_i64(len_cl, wv);
                    self.emit_sink_bytes(sink, *ptr, olen);
                } else {
                    self.emit_sink_bytes(sink, *ptr, len_cl);
                }
            }
            _ => self.emit_list_rval(sink, rv, base, false, 0),
        }
    }

    fn emit_write_logical(&mut self, sink: &WriteSink, val: ValueId, width: usize) {
        if width > 1 {
            let pad: String = core::iter::repeat_n(' ', (width - 1).min(MAX_FMT_WIDTH)).collect();
            self.emit_sink_lit(sink, &pad);
        }
        let t_bb = self.b.new_block();
        let f_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(val, t_bb, f_bb);
        self.b.switch_to(t_bb);
        self.emit_sink_lit(sink, "T");
        self.b.jmp(done_bb);
        self.b.switch_to(f_bb);
        self.emit_sink_lit(sink, "F");
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    fn emit_list_write_item(&mut self, sink: &WriteSink, item: &HirIoItem, first: &mut bool) {
        match item {
            HirIoItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                self.emit_implied_do_loop(*var, start, end, step.as_ref(), |this| {
                    for sub in items {
                        let mut f = false;
                        this.emit_list_write_item(sink, sub, &mut f);
                    }
                });
                *first = false;
            }
            HirIoItem::Expr(e) => {
                if e.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    else {
                        return;
                    };
                    let bt = e.ty.base;
                    let esz = self.load_desc_elem_size(desc_ptr);
                    self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, elem_ptr| {
                        let rv = this.load_rval_from_ptr(elem_ptr, bt, Some(esz));
                        this.emit_list_rval(sink, &rv, bt, true, 0);
                    });
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &e.ty);
                    }
                    *first = false;
                    return;
                }
                let rv = self.eval_expr(e);
                let sep = !*first;
                self.emit_list_rval(sink, &rv, e.ty.base, sep, 0);
                self.emit_cleanup_scalar_rval(&rv);
                *first = false;
            }
        }
    }

    fn emit_list_rval(
        &mut self,
        sink: &WriteSink,
        rv: &RVal,
        base: BaseType,
        leading_space: bool,
        depth: usize,
    ) {
        if leading_space {
            self.emit_sink_lit(sink, " ");
        }
        match rv {
            RVal::Scalar(v) => match base {
                BaseType::Integer(_) => {
                    let iv = self.to_i64(*v, base);
                    self.emit_sink_c_formatted(sink, "%lld", alloc::vec![iv], FpMask::EMPTY);
                }
                BaseType::Real(_) => {
                    let fv = self.to_f64(*v, base);
                    let mut fpm = FpMask::EMPTY;
                    fpm.set(0);
                    let fmt = if matches!(base, BaseType::Real(4)) {
                        "%.8g"
                    } else {
                        "%.17g"
                    };
                    self.emit_sink_c_formatted(sink, fmt, alloc::vec![fv], fpm);
                }
                BaseType::Logical(_) => {
                    self.emit_write_logical(sink, *v, 1);
                }
                _ => {
                    self.emit_sink_c_formatted(sink, "%lld", alloc::vec![*v], FpMask::EMPTY);
                }
            },
            RVal::Complex { re, im, kind } => {
                let r = self.to_f64(*re, BaseType::Real(*kind));
                let i = self.to_f64(*im, BaseType::Real(*kind));
                let mut fpm = FpMask::EMPTY;
                fpm.set(0);
                fpm.set(1);
                self.emit_sink_c_formatted(sink, "(%.17g,%.17g)", alloc::vec![r, i], fpm);
            }
            RVal::Char { ptr, len } => {
                self.emit_sink_bytes(sink, *ptr, *len);
            }
            RVal::Aggregate {
                ptr, derived_id, ..
            } => {
                let need_sp_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(need_sp_s, z, StoreKind::I64);
                self.emit_derived_leaf_foreach(
                    *derived_id,
                    *ptr,
                    depth,
                    &mut |this, ep, bt, cl| {
                        let need = this.b.load_local(need_sp_s, LoadKind::I64);
                        let sp_bb = this.b.new_block();
                        let go_bb = this.b.new_block();
                        this.b.branch_nonzero(need, sp_bb, go_bb);
                        this.b.switch_to(sp_bb);
                        this.emit_sink_lit(sink, " ");
                        this.b.jmp(go_bb);
                        this.b.switch_to(go_bb);
                        let one = this.b.imm(1);
                        this.b.store_local(need_sp_s, one, StoreKind::I64);
                        let rv = this.load_rval_from_ptr(ep, bt, cl);
                        this.emit_list_rval(sink, &rv, bt, false, depth + 1);
                    },
                );
            }
            _ => {}
        }
    }

    fn emit_unformatted_write_item(&mut self, sink: &WriteSink, item: &HirIoItem) {
        match item {
            HirIoItem::Expr(e) => {
                if e.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    else {
                        return;
                    };
                    let esz = self.load_desc_elem_size(desc_ptr);
                    self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, elem_ptr| {
                        this.emit_sink_bytes(sink, elem_ptr, esz);
                    });
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &e.ty);
                    }
                } else if e.ty.base.is_character() {
                    let RVal::Char { ptr, len } = self.eval_expr(e) else {
                        return;
                    };
                    self.emit_sink_bytes(sink, ptr, len);
                } else {
                    let (ptr, owned_agg) = self.eval_expr_addr_or_spill_owned(e);
                    let len = self.b.imm(self.m.hir.types.base_size_of(e.ty.base) as i64);
                    self.emit_sink_bytes(sink, ptr, len);
                    if let Some((ap, did)) = owned_agg
                        && self.m.hir.types.derived_has_allocatable(did)
                    {
                        self.emit_dealloc_derived_components(ap, did, 0);
                    }
                }
            }
            HirIoItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                self.emit_implied_do_loop(*var, start, end, step.as_ref(), |this| {
                    for sub in items {
                        this.emit_unformatted_write_item(sink, sub);
                    }
                });
            }
        }
    }

    /// Lower a `READ` statement (list-directed, formatted, internal-file, or unformatted).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn lower_read_stmt(
        &mut self,
        unit: &HirIoUnit,
        fmt: &HirIoFmt,
        iostat: Option<&HirExpr>,
        end_label: Option<u32>,
        err_label: Option<u32>,
        _rec: Option<&HirExpr>,
        items: &[HirIoItem],
    ) {
        let read_sp = self.save_alloca_stack();
        if let Some(ios) = iostat {
            let z = self.b.imm(0);
            self.store_iostat(ios, z);
        }

        // Unformatted binary read.
        if matches!(fmt, HirIoFmt::Unformatted) {
            if let HirIoUnit::UnitNum(ue) = unit {
                let u = self.eval_scalar_i64(ue);
                self.emit_sync_unit_mode(u, 1);
                let (_, _, fp) = self.load_unit_slot_and_fp(u);
                let status_s = self.b.alloc_synthetic_local();
                let z = self.b.imm(0);
                self.b.store_local(status_s, z, StoreKind::I64);
                let ok_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let after_bb = self.b.new_block();
                self.b.branch_nonzero(fp, ok_bb, bad_bb);
                self.b.switch_to(bad_bb);
                let one = self.b.imm(1);
                self.b.store_local(status_s, one, StoreKind::I64);
                self.b.jmp(after_bb);
                self.b.switch_to(ok_bb);
                for it in items {
                    self.emit_unformatted_read_item(fp, it, status_s);
                }
                self.b.jmp(after_bb);
                self.b.switch_to(after_bb);
                let st = self.b.load_local(status_s, LoadKind::I64);
                if let Some(ios) = iostat {
                    self.store_iostat(ios, st);
                }
                self.restore_alloca_stack(read_sp);
                if let Some(elbl) = end_label {
                    let is_eof = self.b.binop_imm(BinOp::Lt, st, 0);
                    self.emit_branch_to_label(is_eof, elbl);
                }
                if let Some(errlbl) = err_label {
                    let is_err = self.b.binop_imm(BinOp::Gt, st, 0);
                    self.emit_branch_to_label(is_err, errlbl);
                }
                return;
            }
            self.restore_alloca_stack(read_sp);
            return;
        }

        // Prepare line buffer + cursor (4096-byte stack buffer).
        let line_slot = self.b.alloc_synthetic_struct(4096, 8);
        let line_buf = self.b.local_addr(line_slot);
        let cur_slot = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(cur_slot, z, StoreKind::I64);
        let cur_ptr = self.b.local_addr(cur_slot);
        let eof_hit_s = self.b.alloc_synthetic_local();
        self.b.store_local(eof_hit_s, z, StoreKind::I64);
        let slash_hit_s = self.b.alloc_synthetic_local();
        self.b.store_local(slash_hit_s, z, StoreKind::I64);
        let err_hit_s = self.b.alloc_synthetic_local();
        self.b.store_local(err_hit_s, z, StoreKind::I64);
        let after_read_bb = self.b.new_block();

        let mut owned_read_buf: Option<ValueId> = None;
        let read_src: ReadSource = match unit {
            HirIoUnit::InternalString(se) => {
                if se.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(se)
                    else {
                        self.restore_alloca_stack(read_sp);
                        return;
                    };
                    owned_read_buf = owned_buf;
                    let rank = se.ty.rank();
                    let rec_len = self.load_desc_elem_size(desc_ptr);
                    let total_elems = self.emit_desc_total_elems(desc_ptr, rank);
                    let rec_idx_slot = self.b.alloc_synthetic_local();
                    self.b.store_local(rec_idx_slot, z, StoreKind::I64);
                    let has_any = self.b.binop_imm(BinOp::Gt, total_elems, 0);
                    let ok_bb = self.b.new_block();
                    let eof_bb = self.b.new_block();
                    self.b.branch_nonzero(has_any, ok_bb, eof_bb);
                    self.b.switch_to(eof_bb);
                    let m1 = self.b.imm(-1);
                    if let Some(ios) = iostat {
                        self.store_iostat(ios, m1);
                    }
                    self.emit_read_jump_or_after(end_label, owned_read_buf, read_sp, after_read_bb);
                    self.b.switch_to(ok_bb);
                    let p0 = self.emit_desc_elem_at_linear(desc_ptr, rank, z);
                    let cl = self.clamp_max_i64(rec_len, 4095);
                    let n = self.clamp_min_i64(cl, 0);
                    self.emit_guarded_memcpy(line_buf, p0, n);
                    let end_p = self.b.binop(BinOp::Add, line_buf, n);
                    let nul = self.b.imm(0);
                    self.b.store(end_p, nul, StoreKind::I8);
                    let one = self.b.imm(1);
                    self.b.store_local(rec_idx_slot, one, StoreKind::I64);
                    ReadSource::InternalArray {
                        desc_ptr,
                        rank,
                        total_elems,
                        rec_len,
                        rec_idx_slot,
                    }
                } else {
                    let RVal::Char { ptr, len } = self.eval_expr(se) else {
                        self.restore_alloca_stack(read_sp);
                        return;
                    };
                    let cl = self.clamp_max_i64(len, 4095);
                    let n = self.clamp_min_i64(cl, 0);
                    self.emit_guarded_memcpy(line_buf, ptr, n);
                    let end_p = self.b.binop(BinOp::Add, line_buf, n);
                    let nul = self.b.imm(0);
                    self.b.store(end_p, nul, StoreKind::I8);
                    ReadSource::InternalScalar
                }
            }
            HirIoUnit::Stdin | HirIoUnit::Stdout | HirIoUnit::UnitNum(_) => {
                let u = match unit {
                    HirIoUnit::UnitNum(ue) => self.eval_scalar_i64(ue),
                    _ => self.b.imm(5),
                };
                if matches!(unit, HirIoUnit::UnitNum(_)) {
                    let is_stdin = self.b.binop_imm(BinOp::Eq, u, 5);
                    let chk_open_bb = self.b.new_block();
                    let bad_unit_bb = self.b.new_block();
                    let ready_bb = self.b.new_block();
                    self.b.branch_nonzero(is_stdin, ready_bb, chk_open_bb);
                    self.b.switch_to(chk_open_bb);
                    let (_, _, fp) = self.load_unit_slot_and_fp(u);
                    self.b.branch_nonzero(fp, ready_bb, bad_unit_bb);
                    self.b.switch_to(bad_unit_bb);
                    let one = self.b.imm(1);
                    if let Some(ios) = iostat {
                        self.store_iostat(ios, one);
                    }
                    self.emit_read_jump_or_after(err_label, None, read_sp, after_read_bb);
                    self.b.switch_to(ready_bb);
                }
                self.emit_sync_unit_mode(u, 1);
                let rl_pc = ensure_io_readline(self.m);
                let cap = self.b.imm(4096);
                let got = self.b.call(
                    rl_pc,
                    alloc::vec![u, line_buf, cap],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let is_eof = self.b.binop_imm(BinOp::Lt, got, 0);
                let eof_bb = self.b.new_block();
                let ok_bb = self.b.new_block();
                self.b.branch_nonzero(is_eof, eof_bb, ok_bb);
                self.b.switch_to(eof_bb);
                let m1 = self.b.imm(-1);
                if let Some(ios) = iostat {
                    self.store_iostat(ios, m1);
                }
                self.emit_read_jump_or_after(end_label, None, read_sp, after_read_bb);
                self.b.switch_to(ok_bb);
                ReadSource::Unit(u)
            }
        };

        if let HirIoFmt::Namelist { group, entries } = fmt {
            self.emit_namelist_read(
                line_buf, cur_ptr, read_src, eof_hit_s, err_hit_s, group, entries,
            );
        } else if let Some(spec) = self.resolve_const_fmt_spec(fmt) {
            let parsed = parse_format_spec(&spec);
            let (flat, revert_idx) = flatten_format(&parsed);
            let plan = build_fmt_plan(&flat, revert_idx);
            let step_s = self.b.alloc_synthetic_local();
            let z0 = self.b.imm(0);
            self.b.store_local(step_s, z0, StoreKind::I64);
            for it in items {
                self.emit_read_item(
                    line_buf,
                    cur_ptr,
                    read_src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    it,
                    Some((&plan, step_s)),
                );
            }
            self.emit_formatted_read_trail(line_buf, cur_ptr, read_src, eof_hit_s, &plan, step_s);
        } else {
            for it in items {
                self.emit_read_item(
                    line_buf,
                    cur_ptr,
                    read_src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    it,
                    None,
                );
            }
        }
        let hit_err = self.b.load_local(err_hit_s, LoadKind::I64);
        let mid_err_bb = self.b.new_block();
        let chk_eof_bb = self.b.new_block();
        self.b.branch_nonzero(hit_err, mid_err_bb, chk_eof_bb);
        self.b.switch_to(mid_err_bb);
        if let Some(ios) = iostat {
            let one = self.b.imm(1);
            self.store_iostat(ios, one);
        }
        self.emit_read_jump_or_after(err_label, owned_read_buf, read_sp, after_read_bb);
        self.b.switch_to(chk_eof_bb);
        let hit_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
        let mid_eof_bb = self.b.new_block();
        self.b.branch_nonzero(hit_eof, mid_eof_bb, after_read_bb);
        self.b.switch_to(mid_eof_bb);
        if let Some(ios) = iostat {
            let m1 = self.b.imm(-1);
            self.store_iostat(ios, m1);
        }
        self.emit_read_jump_or_after(end_label, owned_read_buf, read_sp, after_read_bb);
        self.b.switch_to(after_read_bb);
        if let Some(ob) = owned_read_buf {
            self.emit_free(ob);
        }
        self.restore_alloca_stack(read_sp);
    }

    fn emit_read_jump_or_after(
        &mut self,
        label: Option<u32>,
        owned_read_buf: Option<ValueId>,
        read_sp: i64,
        after_read_bb: BlockId,
    ) {
        if let Some(lbl) = label {
            if let Some(ob) = owned_read_buf {
                self.emit_free(ob);
            }
            self.restore_alloca_stack(read_sp);
            self.emit_unwind_blocks_for_label(lbl);
            let tb = self.get_or_create_label_block(lbl);
            self.b.jmp(tb);
        } else {
            self.b.jmp(after_read_bb);
        }
    }

    fn emit_formatted_read_trail(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        plan: &FmtPlan,
        step_s: i64,
    ) {
        let count_nl = |items: &[FmtItem]| {
            items
                .iter()
                .filter(|it| matches!(it, FmtItem::Newline))
                .count()
        };
        let tail_nls = count_nl(&plan.tail_trail);
        let active_runs: Vec<(usize, usize, usize)> = plan
            .runs
            .iter()
            .filter_map(|r| {
                let n = count_nl(&r.step.trail_items);
                (n > 0).then_some((r.start_idx, r.end_idx, n))
            })
            .collect();
        self.emit_fmt_trail_dispatch(
            plan,
            step_s,
            tail_nls > 0,
            &active_runs,
            |this| {
                for _ in 0..tail_nls {
                    this.emit_read_next_record(line_buf, cur_ptr, src, eof_hit_s);
                }
            },
            |this, &nls| {
                for _ in 0..nls {
                    this.emit_read_next_record(line_buf, cur_ptr, src, eof_hit_s);
                }
            },
        );
    }

    /// Refill `line_buf` from the next record of `src`, resetting `*cur_ptr = 0`.
    /// Returns `1` on success, `0` on EOF (with `line_buf[0] = 0`).
    fn emit_refill_line_buf(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
    ) -> ValueId {
        match src {
            ReadSource::Unit(u) => {
                let rl_pc = ensure_io_readline(self.m);
                let cap = self.b.imm(4096);
                let got = self.b.call(
                    rl_pc,
                    alloc::vec![u, line_buf, cap],
                    3,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let z = self.b.imm(0);
                self.b.store(cur_ptr, z, StoreKind::I64);
                let ok = self.b.binop_imm(BinOp::Ge, got, 0);
                let clear_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(ok, done_bb, clear_bb);
                self.b.switch_to(clear_bb);
                self.b.store(line_buf, z, StoreKind::I8);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
                ok
            }
            ReadSource::InternalScalar => self.b.imm(0),
            ReadSource::InternalArray {
                desc_ptr,
                rank,
                total_elems,
                rec_len,
                rec_idx_slot,
            } => {
                let idx = self.b.load_local(rec_idx_slot, LoadKind::I64);
                let has_more = self.b.binop(BinOp::Lt, idx, total_elems);
                let load_bb = self.b.new_block();
                let eof_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(has_more, load_bb, eof_bb);

                self.b.switch_to(load_bb);
                let p = self.emit_desc_elem_at_linear(desc_ptr, rank, idx);
                let cl = self.clamp_max_i64(rec_len, 4095);
                let n = self.clamp_min_i64(cl, 0);
                self.emit_guarded_memcpy(line_buf, p, n);
                let end_p = self.b.binop(BinOp::Add, line_buf, n);
                let z = self.b.imm(0);
                self.b.store(end_p, z, StoreKind::I8);
                self.b.store(cur_ptr, z, StoreKind::I64);
                let nidx = self.b.binop_imm(BinOp::Add, idx, 1);
                self.b.store_local(rec_idx_slot, nidx, StoreKind::I64);
                self.b.jmp(done_bb);

                self.b.switch_to(eof_bb);
                let z2 = self.b.imm(0);
                self.b.store(line_buf, z2, StoreKind::I8);
                self.b.jmp(done_bb);

                self.b.switch_to(done_bb);
                has_more
            }
        }
    }

    fn emit_read_next_record(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
    ) {
        let already_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
        let run_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_zero(already_eof, run_bb, done_bb);
        self.b.switch_to(run_bb);
        let ok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        let set_eof_bb = self.b.new_block();
        self.b.branch_nonzero(ok, done_bb, set_eof_bb);
        self.b.switch_to(set_eof_bb);
        let one = self.b.imm(1);
        self.b.store_local(eof_hit_s, one, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    fn emit_read_non_data_list(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        items: &[FmtItem],
    ) {
        for it in items {
            match it {
                FmtItem::Spaces(n) => {
                    let cur = self.b.load(cur_ptr, LoadKind::I64);
                    let p = self.b.binop(BinOp::Add, line_buf, cur);
                    let strlen_b = self.m.ensure_libc_fn(
                        "strlen",
                        &[Ty::LongLong as i64],
                        Ty::LongLong as i64,
                        false,
                    );
                    let avail = self
                        .b
                        .call_ext(strlen_b, alloc::vec![p], FpMask::EMPTY, false);
                    let step_v = self.b.imm(*n as i64);
                    let step = self.min_i64(avail, step_v);
                    let nc = self.b.binop(BinOp::Add, cur, step);
                    self.b.store(cur_ptr, nc, StoreKind::I64);
                }
                FmtItem::Tab { col } => {
                    let strlen_b = self.m.ensure_libc_fn(
                        "strlen",
                        &[Ty::LongLong as i64],
                        Ty::LongLong as i64,
                        false,
                    );
                    let total =
                        self.b
                            .call_ext(strlen_b, alloc::vec![line_buf], FpMask::EMPTY, false);
                    let target = self.b.imm(col.saturating_sub(1) as i64);
                    let nc = self.min_i64(total, target);
                    self.b.store(cur_ptr, nc, StoreKind::I64);
                }
                FmtItem::TabLeft(n) => {
                    let cur = self.b.load(cur_ptr, LoadKind::I64);
                    let raw = self.b.binop_imm(BinOp::Sub, cur, *n as i64);
                    let nc = self.clamp_min_i64(raw, 0);
                    self.b.store(cur_ptr, nc, StoreKind::I64);
                }
                FmtItem::Newline => {
                    self.emit_read_next_record(line_buf, cur_ptr, src, eof_hit_s);
                }
                _ => {}
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_fixed_width_read(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        eof_hit_s: i64,
        err_hit_s: i64,
        w: usize,
        dst: ValueId,
        base: BaseType,
    ) {
        let already_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
        let run_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_zero(already_eof, run_bb, done_bb);
        self.b.switch_to(run_bb);

        let tok_slot = self.b.alloc_synthetic_struct(256, 8);
        let tok = self.b.local_addr(tok_slot);
        let wv = self.b.imm((w.min(255)) as i64);
        let cur = self.b.load(cur_ptr, LoadKind::I64);
        let src = self.b.binop(BinOp::Add, line_buf, cur);
        let strlen_b =
            self.m
                .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
        let avail = self
            .b
            .call_ext(strlen_b, alloc::vec![src], FpMask::EMPTY, false);
        let n = self.min_i64(avail, wv);
        self.emit_guarded_memcpy(tok, src, n);
        let end_p = self.b.binop(BinOp::Add, tok, n);
        let nul = self.b.imm(0);
        self.b.store(end_p, nul, StoreKind::I8);
        let nc = self.b.binop(BinOp::Add, cur, n);
        self.b.store(cur_ptr, nc, StoreKind::I64);
        self.parse_token_into_ptr(tok, n, dst, base, None, err_hit_s, true);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_formatted_read_with_desc(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        slash_hit_s: i64,
        err_hit_s: i64,
        dst: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
        desc: &FmtItem,
    ) {
        if base.is_character() && matches!(desc, FmtItem::Char { .. } | FmtItem::General { .. }) {
            let width = match desc {
                FmtItem::Char { width } => *width,
                FmtItem::General { width, .. } => (*width > 0).then_some(*width),
                _ => None,
            };
            let already_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
            let run_bb = self.b.new_block();
            let done_bb = self.b.new_block();
            self.b.branch_zero(already_eof, run_bb, done_bb);
            self.b.switch_to(run_bb);
            let dlen = char_len.unwrap_or_else(|| match base {
                BaseType::Character(CharLen::Const(n)) => self.b.imm(n as i64),
                _ => self.b.imm(1),
            });
            let field_w = width.map_or(dlen, |w| self.b.imm(w as i64));
            let cur = self.b.load(cur_ptr, LoadKind::I64);
            let p_src = self.b.binop(BinOp::Add, line_buf, cur);
            let strlen_b =
                self.m
                    .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
            let avail = self
                .b
                .call_ext(strlen_b, alloc::vec![p_src], FpMask::EMPTY, false);
            let raw_slen = self.min_i64(avail, field_w);
            let slen = self.clamp_min_i64(raw_slen, 0);
            let raw_skip = self.b.binop(BinOp::Sub, field_w, dlen);
            let skip0 = self.clamp_min_i64(raw_skip, 0);
            let skip = self.min_i64(skip0, slen);
            let copy_src = self.b.binop(BinOp::Add, p_src, skip);
            let copy_len = self.b.binop(BinOp::Sub, slen, skip);
            let cp_pc = ensure_str_copy(self.m);
            self.b.call(
                cp_pc,
                alloc::vec![dst, dlen, copy_src, copy_len],
                4,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            );
            let nc = self.b.binop(BinOp::Add, cur, slen);
            self.b.store(cur_ptr, nc, StoreKind::I64);
            self.b.jmp(done_bb);
            self.b.switch_to(done_bb);
            return;
        }
        if let Some(w) = fixed_read_width(Some(desc)) {
            self.emit_fixed_width_read(line_buf, cur_ptr, eof_hit_s, err_hit_s, w, dst, base);
            return;
        }
        self.read_one_token_into(
            line_buf,
            cur_ptr,
            src,
            eof_hit_s,
            slash_hit_s,
            err_hit_s,
            dst,
            base,
            char_len,
        );
    }

    fn derived_scalar_field_ptr_and_len(
        &mut self,
        f: &DerivedField,
        fptr: ValueId,
    ) -> (ValueId, Option<ValueId>) {
        if f.is_allocatable || f.is_pointer {
            let p = self.b.load(fptr, LoadKind::I64);
            let cl = if matches!(f.ty.base, BaseType::Character(CharLen::Deferred)) {
                let lp = self.b.binop_imm(BinOp::Add, fptr, 8);
                Some(self.b.load(lp, LoadKind::I64))
            } else {
                None
            };
            (p, cl)
        } else {
            (fptr, None)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_read_ptr(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        slash_hit_s: i64,
        err_hit_s: i64,
        dst: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
        fmt: Option<(&FmtPlan, i64)>,
        depth: usize,
    ) {
        if let BaseType::Derived(did) = base {
            self.emit_derived_leaf_foreach(did, dst, depth, &mut |this, ep, bt, cl| {
                this.emit_read_ptr(
                    line_buf,
                    cur_ptr,
                    src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    ep,
                    bt,
                    cl,
                    fmt,
                    depth + 1,
                );
            });
            return;
        }
        let Some((plan, step_s)) = fmt else {
            self.read_one_token_into(
                line_buf,
                cur_ptr,
                src,
                eof_hit_s,
                slash_hit_s,
                err_hit_s,
                dst,
                base,
                char_len,
            );
            return;
        };
        if let BaseType::Complex(k) = base {
            let rbt = BaseType::Real(k);
            self.emit_read_ptr(
                line_buf,
                cur_ptr,
                src,
                eof_hit_s,
                slash_hit_s,
                err_hit_s,
                dst,
                rbt,
                None,
                fmt,
                depth,
            );
            let im_ptr = self.b.binop_imm(BinOp::Add, dst, i64::from(k));
            self.emit_read_ptr(
                line_buf,
                cur_ptr,
                src,
                eof_hit_s,
                slash_hit_s,
                err_hit_s,
                im_ptr,
                rbt,
                None,
                fmt,
                depth,
            );
            return;
        }
        if plan.runs.is_empty() {
            self.read_one_token_into(
                line_buf,
                cur_ptr,
                src,
                eof_hit_s,
                slash_hit_s,
                err_hit_s,
                dst,
                base,
                char_len,
            );
            return;
        }

        let already_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
        let run_bb = self.b.new_block();
        let exit_bb = self.b.new_block();
        self.b.branch_zero(already_eof, run_bb, exit_bb);
        self.b.switch_to(run_bb);

        self.emit_fmt_dyn_dispatch(
            plan,
            step_s,
            |this| {
                this.emit_read_non_data_list(line_buf, cur_ptr, src, eof_hit_s, &plan.tail_revert);
                this.emit_read_next_record(line_buf, cur_ptr, src, eof_hit_s);
            },
            |this, st| {
                this.emit_read_non_data_list(line_buf, cur_ptr, src, eof_hit_s, &st.data_prefix);
                this.emit_formatted_read_with_desc(
                    line_buf,
                    cur_ptr,
                    src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    dst,
                    base,
                    char_len,
                    &st.data,
                );
            },
        );
        self.b.jmp(exit_bb);
        self.b.switch_to(exit_bb);
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_read_item(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        slash_hit_s: i64,
        err_hit_s: i64,
        item: &HirIoItem,
        fmt: Option<(&FmtPlan, i64)>,
    ) {
        match item {
            HirIoItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                self.emit_implied_do_loop(*var, start, end, step.as_ref(), |this| {
                    for sub in items {
                        this.emit_read_item(
                            line_buf,
                            cur_ptr,
                            src,
                            eof_hit_s,
                            slash_hit_s,
                            err_hit_s,
                            sub,
                            fmt,
                        );
                    }
                });
            }
            HirIoItem::Expr(e) => {
                if let Some(vm) = self.find_vector_subscript(e) {
                    if let Some(sec) = self.prepare_vector_section(&vm, true) {
                        let bt = e.ty.base;
                        let cl = bt.is_character().then_some(sec.esz);
                        self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |this, elem_ptr| {
                            this.emit_read_ptr(
                                line_buf,
                                cur_ptr,
                                src,
                                eof_hit_s,
                                slash_hit_s,
                                err_hit_s,
                                elem_ptr,
                                bt,
                                cl,
                                fmt,
                                0,
                            );
                        });
                        self.free_vector_section(sec);
                    }
                    return;
                }
                if e.ty.is_array() {
                    let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    else {
                        return;
                    };
                    let bt = e.ty.base;
                    let esz = self.load_desc_elem_size(desc_ptr);
                    let cl = bt.is_character().then_some(esz);
                    self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, elem_ptr| {
                        this.emit_read_ptr(
                            line_buf,
                            cur_ptr,
                            src,
                            eof_hit_s,
                            slash_hit_s,
                            err_hit_s,
                            elem_ptr,
                            bt,
                            cl,
                            fmt,
                            0,
                        );
                    });
                    if let Some(ob) = owned_buf {
                        self.emit_free(ob);
                    }
                    return;
                }
                if e.ty.base.is_character() {
                    let RVal::Char { ptr, len } = self.eval_expr(e) else {
                        return;
                    };
                    self.emit_read_ptr(
                        line_buf,
                        cur_ptr,
                        src,
                        eof_hit_s,
                        slash_hit_s,
                        err_hit_s,
                        ptr,
                        e.ty.base,
                        Some(len),
                        fmt,
                        0,
                    );
                    return;
                }
                let dst = self.eval_lvalue_ptr(e);
                self.emit_read_ptr(
                    line_buf,
                    cur_ptr,
                    src,
                    eof_hit_s,
                    slash_hit_s,
                    err_hit_s,
                    dst,
                    e.ty.base,
                    None,
                    fmt,
                    0,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn read_one_token_into(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        slash_hit_s: i64,
        err_hit_s: i64,
        dst: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
    ) {
        let already_eof = self.b.load_local(eof_hit_s, LoadKind::I64);
        let already_slash = self.b.load_local(slash_hit_s, LoadKind::I64);
        let skip_flag = self.b.binop(BinOp::Or, already_eof, already_slash);
        let run_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_zero(skip_flag, run_bb, done_bb);
        self.b.switch_to(run_bb);

        let tok_slot = self.b.alloc_synthetic_struct(256, 8);
        let tok = self.b.local_addr(tok_slot);
        let cap = self.b.imm(256);
        let nt_pc = ensure_next_token(self.m);

        let n_slot = self.b.alloc_synthetic_local();
        let try_bb = self.b.new_block();
        let neg_bb = self.b.new_block();
        let slash_bb = self.b.new_block();
        let non_slash_bb = self.b.new_block();
        let refill_bb = self.b.new_block();
        let got_bb = self.b.new_block();
        self.b.jmp(try_bb);

        self.b.switch_to(try_bb);
        let n0 = self.b.call(
            nt_pc,
            alloc::vec![line_buf, cur_ptr, tok, cap],
            4,
            false,
            FpMask::EMPTY,
            CallConv::Target,
        );
        self.b.store_local(n_slot, n0, StoreKind::I64);
        let is_neg = self.b.binop_imm(BinOp::Lt, n0, 0);
        self.b.branch_nonzero(is_neg, neg_bb, got_bb);

        self.b.switch_to(neg_bb);
        let is_slash = self.b.binop_imm(BinOp::Eq, n0, -2);
        self.b.branch_nonzero(is_slash, slash_bb, non_slash_bb);

        self.b.switch_to(slash_bb);
        let one_sl = self.b.imm(1);
        self.b.store_local(slash_hit_s, one_sl, StoreKind::I64);
        self.b.jmp(got_bb);

        self.b.switch_to(non_slash_bb);
        // `-3` denotes a Fortran null value (leading or consecutive comma): leave destination unchanged.
        let is_null_val = self.b.binop_imm(BinOp::Eq, n0, -3);
        self.b.branch_nonzero(is_null_val, got_bb, refill_bb);

        self.b.switch_to(refill_bb);
        let ok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        let eof_bb = self.b.new_block();
        self.b.branch_nonzero(ok, try_bb, eof_bb);
        self.b.switch_to(eof_bb);
        let one = self.b.imm(1);
        self.b.store_local(eof_hit_s, one, StoreKind::I64);
        self.b.jmp(got_bb);
        self.b.switch_to(got_bb);

        let n = self.b.load_local(n_slot, LoadKind::I64);
        let valid = self.b.binop_imm(BinOp::Ge, n, 0);
        let parse_bb = self.b.new_block();
        self.b.branch_nonzero(valid, parse_bb, done_bb);
        self.b.switch_to(parse_bb);
        self.parse_token_into_ptr(tok, n, dst, base, char_len, err_hit_s, false);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    #[allow(clippy::too_many_arguments)]
    fn parse_token_into_ptr(
        &mut self,
        tok: ValueId,
        tok_len: ValueId,
        dst: ValueId,
        base: BaseType,
        char_len: Option<ValueId>,
        err_hit_s: i64,
        allow_blank: bool,
    ) {
        match base {
            BaseType::Integer(k) => {
                // `strtoll` is 64-bit on all targets (mapped to `_strtoi64` on Windows).
                let strtoll_b = self.m.ensure_libc_fn(
                    "strtoll",
                    &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
                    Ty::LongLong as i64,
                    false,
                );
                let ep_slot = self.b.alloc_synthetic_struct(8, 8);
                let ep_addr = self.b.local_addr(ep_slot);
                let ten = self.b.imm(10);
                let v = self.b.call_ext(
                    strtoll_b,
                    alloc::vec![tok, ep_addr, ten],
                    FpMask::EMPTY,
                    false,
                );
                let (_, sk, _, _, _) = load_store_for_scalar(BaseType::Integer(k));
                self.b.store(dst, v, sk);
                let ep = self.b.load(ep_addr, LoadKind::I64);
                let p_s = self.b.alloc_synthetic_local();
                self.b.store_local(p_s, ep, StoreKind::I64);
                let skip_bb = self.b.new_block();
                let adv_bb = self.b.new_block();
                let chk_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.jmp(skip_bb);
                self.b.switch_to(skip_bb);
                let p = self.b.load_local(p_s, LoadKind::I64);
                let ch = self.b.load(p, LoadKind::U8);
                let is_sp = self.b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
                let is_tb = self.b.binop_imm(BinOp::Eq, ch, i64::from(b'\t'));
                let is_ws = self.b.binop(BinOp::Or, is_sp, is_tb);
                self.b.branch_nonzero(is_ws, adv_bb, chk_bb);
                self.b.switch_to(adv_bb);
                let np = self.b.binop_imm(BinOp::Add, p, 1);
                self.b.store_local(p_s, np, StoreKind::I64);
                self.b.jmp(skip_bb);
                self.b.switch_to(chk_bb);
                let is_nul = self.b.binop_imm(BinOp::Eq, ch, 0);
                let ok_int = if allow_blank {
                    is_nul
                } else {
                    let consumed = self.b.binop(BinOp::Ne, ep, tok);
                    self.b.binop(BinOp::And, is_nul, consumed)
                };
                self.b.branch_nonzero(ok_int, done_bb, bad_bb);
                self.b.switch_to(bad_bb);
                let one = self.b.imm(1);
                self.b.store_local(err_hit_s, one, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
            BaseType::Real(k) => {
                let pr_pc = ensure_parse_real(self.m);
                let ok_slot = self.b.alloc_synthetic_struct(8, 8);
                let ok_addr = self.b.local_addr(ok_slot);
                let ab = self.b.imm(i64::from(allow_blank));
                let v = self.b.call(
                    pr_pc,
                    alloc::vec![tok, ok_addr, ab],
                    3,
                    true,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                if k <= 4 {
                    let v32 = self.b.fp_narrow_to_f32(v);
                    self.b.store(dst, v32, StoreKind::F32);
                } else {
                    self.b.store(dst, v, StoreKind::F64);
                }
                let ok = self.b.load(ok_addr, LoadKind::I64);
                let bad_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(ok, done_bb, bad_bb);
                self.b.switch_to(bad_bb);
                let one = self.b.imm(1);
                self.b.store_local(err_hit_s, one, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
            BaseType::Logical(k) => {
                // Skip leading spaces/tabs and one optional `.`; `'T'/'t'` => 1, `'F'/'f'` => 0,
                // blank field => 0, anything else flags read error.
                let p_s = self.b.alloc_synthetic_local();
                self.b.store_local(p_s, tok, StoreKind::I64);
                let skip_bb = self.b.new_block();
                let adv_bb = self.b.new_block();
                let dot_bb = self.b.new_block();
                let dot_adv = self.b.new_block();
                let chk_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.jmp(skip_bb);
                self.b.switch_to(skip_bb);
                let p = self.b.load_local(p_s, LoadKind::I64);
                let ch = self.b.load(p, LoadKind::U8);
                let is_sp = self.b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
                let is_tb = self.b.binop_imm(BinOp::Eq, ch, i64::from(b'\t'));
                let is_ws = self.b.binop(BinOp::Or, is_sp, is_tb);
                self.b.branch_nonzero(is_ws, adv_bb, dot_bb);
                self.b.switch_to(adv_bb);
                let np = self.b.binop_imm(BinOp::Add, p, 1);
                self.b.store_local(p_s, np, StoreKind::I64);
                self.b.jmp(skip_bb);
                self.b.switch_to(dot_bb);
                let (_, sk, _, _, _) = load_store_for_scalar(BaseType::Logical(k));
                let is_nul0 = self.b.binop_imm(BinOp::Eq, ch, 0);
                let blank_bb = self.b.new_block();
                let nonblank_bb = self.b.new_block();
                self.b.branch_nonzero(is_nul0, blank_bb, nonblank_bb);
                self.b.switch_to(blank_bb);
                let z0 = self.b.imm(0);
                self.b.store(dst, z0, sk);
                self.b.jmp(if allow_blank { done_bb } else { bad_bb });
                self.b.switch_to(nonblank_bb);
                let is_dot = self.b.binop_imm(BinOp::Eq, ch, i64::from(b'.'));
                self.b.branch_nonzero(is_dot, dot_adv, chk_bb);
                self.b.switch_to(dot_adv);
                let np2 = self.b.binop_imm(BinOp::Add, p, 1);
                self.b.store_local(p_s, np2, StoreKind::I64);
                self.b.jmp(chk_bb);
                self.b.switch_to(chk_bb);
                let p_fin = self.b.load_local(p_s, LoadKind::I64);
                let ch_fin = self.b.load(p_fin, LoadKind::U8);
                let is_t = self.b.binop_imm(BinOp::Eq, ch_fin, i64::from(b'T'));
                let is_lt = self.b.binop_imm(BinOp::Eq, ch_fin, i64::from(b't'));
                let is_f = self.b.binop_imm(BinOp::Eq, ch_fin, i64::from(b'F'));
                let is_lf = self.b.binop_imm(BinOp::Eq, ch_fin, i64::from(b'f'));
                let v = self.b.binop(BinOp::Or, is_t, is_lt);
                let is_f_any = self.b.binop(BinOp::Or, is_f, is_lf);
                let valid = self.b.binop(BinOp::Or, v, is_f_any);
                self.b.store(dst, v, sk);
                self.b.branch_nonzero(valid, done_bb, bad_bb);
                self.b.switch_to(bad_bb);
                let one = self.b.imm(1);
                self.b.store_local(err_hit_s, one, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
            BaseType::Character(cl) => {
                let dlen = char_len.unwrap_or_else(|| match cl {
                    CharLen::Const(n) => self.b.imm(n as i64),
                    _ => self.b.imm(1),
                });
                let cp_pc = ensure_str_copy(self.m);
                self.b.call(
                    cp_pc,
                    alloc::vec![dst, dlen, tok, tok_len],
                    4,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
            }
            BaseType::Complex(k) => {
                // Parse `(re, im)` with strict syntax and numeric validation.
                let pr_pc = ensure_parse_real(self.m);
                let strchr_b = self.m.ensure_libc_fn(
                    "strchr",
                    &[Ty::LongLong as i64, Ty::Int as i64],
                    Ty::LongLong as i64,
                    false,
                );
                let re_s = self.b.alloc_synthetic_local();
                let im_s = self.b.alloc_synthetic_local();
                let zero_f = self.f64_const(0.0);
                self.b.store_local(re_s, zero_f, StoreKind::F64);
                self.b.store_local(im_s, zero_f, StoreKind::F64);
                let p_s = self.b.alloc_synthetic_local();
                self.b.store_local(p_s, tok, StoreKind::I64);
                let skip_bb = self.b.new_block();
                let adv_bb = self.b.new_block();
                let lp_bb = self.b.new_block();
                let find_bb = self.b.new_block();
                let check_rp_bb = self.b.new_block();
                let trail_bb = self.b.new_block();
                let trail_adv = self.b.new_block();
                let trail_chk = self.b.new_block();
                let parse_bb = self.b.new_block();
                let bad_bb = self.b.new_block();
                let store_bb = self.b.new_block();
                self.b.jmp(skip_bb);
                self.b.switch_to(skip_bb);
                let p = self.b.load_local(p_s, LoadKind::I64);
                let ch = self.b.load(p, LoadKind::U8);
                let is_sp = self.b.binop_imm(BinOp::Eq, ch, i64::from(b' '));
                let is_tb = self.b.binop_imm(BinOp::Eq, ch, i64::from(b'\t'));
                let is_ws = self.b.binop(BinOp::Or, is_sp, is_tb);
                self.b.branch_nonzero(is_ws, adv_bb, lp_bb);
                self.b.switch_to(adv_bb);
                let np = self.b.binop_imm(BinOp::Add, p, 1);
                self.b.store_local(p_s, np, StoreKind::I64);
                self.b.jmp(skip_bb);
                self.b.switch_to(lp_bb);
                let is_nul0 = self.b.binop_imm(BinOp::Eq, ch, 0);
                let chk_lp_bb = self.b.new_block();
                self.b.branch_nonzero(
                    is_nul0,
                    if allow_blank { store_bb } else { bad_bb },
                    chk_lp_bb,
                );
                self.b.switch_to(chk_lp_bb);
                let is_lp = self.b.binop_imm(BinOp::Eq, ch, i64::from(b'('));
                self.b.branch_nonzero(is_lp, find_bb, bad_bb);
                self.b.switch_to(find_bb);
                let start = self.b.binop_imm(BinOp::Add, p, 1);
                let comma_ch = self.b.imm(i64::from(b','));
                let comma_p =
                    self.b
                        .call_ext(strchr_b, alloc::vec![start, comma_ch], FpMask::EMPTY, false);
                self.b.branch_nonzero(comma_p, check_rp_bb, bad_bb);
                self.b.switch_to(check_rp_bb);
                let im_start = self.b.binop_imm(BinOp::Add, comma_p, 1);
                let rp_ch = self.b.imm(i64::from(b')'));
                let rp_p =
                    self.b
                        .call_ext(strchr_b, alloc::vec![im_start, rp_ch], FpMask::EMPTY, false);
                let t_s = self.b.alloc_synthetic_local();
                let after_rp = self.b.binop_imm(BinOp::Add, rp_p, 1);
                self.b.store_local(t_s, after_rp, StoreKind::I64);
                self.b.branch_nonzero(rp_p, trail_bb, bad_bb);
                self.b.switch_to(trail_bb);
                let tp = self.b.load_local(t_s, LoadKind::I64);
                let tch = self.b.load(tp, LoadKind::U8);
                let tsp = self.b.binop_imm(BinOp::Eq, tch, i64::from(b' '));
                let ttb = self.b.binop_imm(BinOp::Eq, tch, i64::from(b'\t'));
                let tws = self.b.binop(BinOp::Or, tsp, ttb);
                self.b.branch_nonzero(tws, trail_adv, trail_chk);
                self.b.switch_to(trail_adv);
                let ntp = self.b.binop_imm(BinOp::Add, tp, 1);
                self.b.store_local(t_s, ntp, StoreKind::I64);
                self.b.jmp(trail_bb);
                self.b.switch_to(trail_chk);
                let t_nul = self.b.binop_imm(BinOp::Eq, tch, 0);
                self.b.branch_nonzero(t_nul, parse_bb, bad_bb);
                self.b.switch_to(parse_bb);
                let z8 = self.b.imm(0);
                self.b.store(comma_p, z8, StoreKind::I8);
                self.b.store(rp_p, z8, StoreKind::I8);
                let ok1_slot = self.b.alloc_synthetic_struct(8, 8);
                let ok1_addr = self.b.local_addr(ok1_slot);
                let ok2_slot = self.b.alloc_synthetic_struct(8, 8);
                let ok2_addr = self.b.local_addr(ok2_slot);
                let no_blank = self.b.imm(0);
                let re_v = self.b.call(
                    pr_pc,
                    alloc::vec![start, ok1_addr, no_blank],
                    3,
                    true,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                let im_v = self.b.call(
                    pr_pc,
                    alloc::vec![im_start, ok2_addr, no_blank],
                    3,
                    true,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
                self.b.store(comma_p, comma_ch, StoreKind::I8);
                self.b.store(rp_p, rp_ch, StoreKind::I8);
                self.b.store_local(re_s, re_v, StoreKind::F64);
                self.b.store_local(im_s, im_v, StoreKind::F64);
                let ok1 = self.b.load(ok1_addr, LoadKind::I64);
                let ok2 = self.b.load(ok2_addr, LoadKind::I64);
                let both_ok = self.b.binop(BinOp::And, ok1, ok2);
                self.b.branch_nonzero(both_ok, store_bb, bad_bb);
                self.b.switch_to(bad_bb);
                let one = self.b.imm(1);
                self.b.store_local(err_hit_s, one, StoreKind::I64);
                self.b.jmp(store_bb);
                self.b.switch_to(store_bb);
                let re = self.b.load_local(re_s, LoadKind::F64);
                let im = self.b.load_local(im_s, LoadKind::F64);
                if k <= 4 {
                    let r32 = self.b.fp_narrow_to_f32(re);
                    let i32v = self.b.fp_narrow_to_f32(im);
                    self.b.store(dst, r32, StoreKind::F32);
                    let p4 = self.b.binop_imm(BinOp::Add, dst, 4);
                    self.b.store(p4, i32v, StoreKind::F32);
                } else {
                    self.b.store(dst, re, StoreKind::F64);
                    let p8 = self.b.binop_imm(BinOp::Add, dst, 8);
                    self.b.store(p8, im, StoreKind::F64);
                }
            }
            _ => {}
        }
    }

    /// Bounds-checked lookup in `units_table`; returns `(slot_idx, slot_ptr, fp)`
    /// with `slot_idx = -1`, `slot_ptr = 0`, and `fp = 0` when out of range.
    fn load_unit_slot_and_fp(&mut self, unit: ValueId) -> (ValueId, ValueId, ValueId) {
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

    fn emit_unformatted_read_bytes(
        &mut self,
        fp: ValueId,
        ptr: ValueId,
        szv: ValueId,
        status_s: i64,
    ) {
        let cur_st = self.b.load_local(status_s, LoadKind::I64);
        let ok_st = self.b.binop_imm(BinOp::Eq, cur_st, 0);
        let pos_sz = self.b.binop_imm(BinOp::Gt, szv, 0);
        let should = self.b.binop(BinOp::And, ok_st, pos_sz);
        let do_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(should, do_bb, done_bb);
        self.b.switch_to(do_bb);
        let fread_b = self.m.ensure_libc_fn(
            "fread",
            &[
                Ty::LongLong as i64,
                Ty::LongLong as i64,
                Ty::LongLong as i64,
                Ty::LongLong as i64,
            ],
            Ty::LongLong as i64,
            false,
        );
        let one = self.b.imm(1);
        let got = self.b.call_ext(
            fread_b,
            alloc::vec![ptr, one, szv, fp],
            FpMask::EMPTY,
            false,
        );
        let eof = self.b.binop(BinOp::Lt, got, szv);
        let eof_bb = self.b.new_block();
        self.b.branch_nonzero(eof, eof_bb, done_bb);
        self.b.switch_to(eof_bb);
        let m1 = self.b.imm(-1);
        self.b.store_local(status_s, m1, StoreKind::I64);
        self.b.jmp(done_bb);
        self.b.switch_to(done_bb);
    }

    fn emit_unformatted_read_item(&mut self, fp: ValueId, item: &HirIoItem, status_s: i64) {
        match item {
            HirIoItem::Expr(e) => {
                if let Some(vm) = self.find_vector_subscript(e) {
                    if let Some(sec) = self.prepare_vector_section(&vm, true) {
                        let esz = sec.esz;
                        self.emit_vector_section_loop(&sec.dims, sec.base_ptr, |this, elem_ptr| {
                            this.emit_unformatted_read_bytes(fp, elem_ptr, esz, status_s);
                        });
                        self.free_vector_section(sec);
                    }
                    return;
                }
                if e.ty.is_array() {
                    if let RVal::Array {
                        desc_ptr,
                        owned_buf,
                    } = self.eval_expr(e)
                    {
                        let esz = self.load_desc_elem_size(desc_ptr);
                        self.emit_array_foreach(desc_ptr, e.ty.rank(), |this, elem_ptr| {
                            this.emit_unformatted_read_bytes(fp, elem_ptr, esz, status_s);
                        });
                        if let Some(ob) = owned_buf {
                            self.emit_free(ob);
                        }
                    }
                } else if e.ty.base.is_character() {
                    if let RVal::Char { ptr, len } = self.eval_expr(e) {
                        self.emit_unformatted_read_bytes(fp, ptr, len, status_s);
                    }
                } else {
                    let ptr = self.eval_lvalue_ptr(e);
                    let szv = self
                        .b
                        .imm(self.m.hir.types.base_size_of(e.ty.base).max(1) as i64);
                    self.emit_unformatted_read_bytes(fp, ptr, szv, status_s);
                }
            }
            HirIoItem::ImpliedDo {
                items,
                var,
                start,
                end,
                step,
            } => {
                self.emit_implied_do_loop(*var, start, end, step.as_ref(), |this| {
                    for sub in items {
                        this.emit_unformatted_read_item(fp, sub, status_s);
                    }
                });
            }
        }
    }

    fn store_iostat(&mut self, ios: &HirExpr, val: ValueId) {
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
        _form: Option<&HirExpr>,
        action: Option<&HirExpr>,
        position: Option<&HirExpr>,
        iostat: Option<&HirExpr>,
        newunit: Option<&HirExpr>,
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

        let err_s = self.b.alloc_synthetic_local();
        let one = self.b.imm(1);
        self.b.store_local(err_s, one, StoreKind::I64);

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
        let fclose_b =
            self.m
                .ensure_libc_fn("fclose", &[Ty::LongLong as i64], Ty::Int as i64, false);
        self.b
            .call_ext(fclose_b, alloc::vec![old_fp], FpMask::EMPTY, false);
        let z = self.b.imm(0);
        self.b.store(slot, z, StoreKind::I64);
        self.b.jmp(do_open_bb);

        self.b.switch_to(do_open_bb);
        // Open all unit files in C binary mode so Windows avoids CRLF translation that breaks
        // BACKSPACE byte scanning and INQUIRE(SIZE=); readline strips '\r' explicitly.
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
        // Position codes: 0=ASIS/REWIND, 1=APPEND, -1=INVALID.
        let pos_code =
            self.eval_open_spec_code(position, 0, &[(b"asis", 0), (b"rewind", 0), (b"append", 1)]);

        let fp_s = self.b.alloc_synthetic_local();
        let fname_s = self.b.alloc_synthetic_local();
        let z0 = self.b.imm(0);
        self.b.store_local(fp_s, z0, StoreKind::I64);
        self.b.store_local(fname_s, z0, StoreKind::I64);

        let s_ok = self.b.binop_imm(BinOp::Ge, status_code, 0);
        let a_ok = self.b.binop_imm(BinOp::Ge, action_code, 0);
        let p_ok = self.b.binop_imm(BinOp::Ge, pos_code, 0);
        let sa_ok = self.b.binop(BinOp::And, s_ok, a_ok);
        let specs_ok = self.b.binop(BinOp::And, sa_ok, p_ok);
        let valid_specs_bb = self.b.new_block();
        let open_done_bb = self.b.new_block();
        self.b
            .branch_nonzero(specs_ok, valid_specs_bb, open_done_bb);

        self.b.switch_to(valid_specs_bb);
        let is_scratch = self.b.binop_imm(BinOp::Eq, status_code, 4);
        let scratch_bb = self.b.new_block();
        let file_bb = self.b.new_block();
        if file.is_some() {
            self.b.branch_nonzero(is_scratch, scratch_bb, file_bb);
        } else {
            self.b.jmp(scratch_bb);
        }

        self.b.switch_to(scratch_bb);
        let tmpfile_b = self
            .m
            .ensure_libc_fn("tmpfile", &[], Ty::LongLong as i64, false);
        let tfp = self.b.call_ext(tmpfile_b, Vec::new(), FpMask::EMPTY, false);
        self.b.store_local(fp_s, tfp, StoreKind::I64);
        self.b.jmp(open_done_bb);

        self.b.switch_to(file_bb);
        if let Some(fe) = file {
            let fname_cstr = self.eval_trimmed_cstr(fe);
            self.b.store_local(fname_s, fname_cstr, StoreKind::I64);
            let fopen_b = self.m.ensure_libc_fn(
                "fopen",
                &[Ty::LongLong as i64, Ty::LongLong as i64],
                Ty::LongLong as i64,
                false,
            );
            let open_mode = |this: &mut Self, mstr: &str| -> ValueId {
                let mo = this.m.intern_cstr(mstr);
                let mp = this.b.imm_data(mo);
                this.b
                    .call_ext(fopen_b, alloc::vec![fname_cstr, mp], FpMask::EMPTY, false)
            };
            let is_read = self.b.binop_imm(BinOp::Eq, action_code, 1);
            let is_write = self.b.binop_imm(BinOp::Eq, action_code, 2);
            let not_append = self.b.binop_imm(BinOp::Eq, pos_code, 0);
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
            let probe_new = open_mode(self, "rb");
            let exists_bb = self.b.new_block();
            let create_bb = self.b.new_block();
            self.b.branch_nonzero(probe_new, exists_bb, create_bb);
            self.b.switch_to(exists_bb);
            self.b
                .call_ext(fclose_b, alloc::vec![probe_new], FpMask::EMPTY, false);
            self.b.jmp(open_done_bb);
            self.b.switch_to(create_bb);
            let nf_new = open_mode(self, "w+b");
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
            let f_or = open_mode(self, "rb");
            self.b.store_local(fp_s, f_or, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(old_chk_w);
            self.b.branch_nonzero(write_trunc, old_w_bb, old_rw_bb);
            self.b.switch_to(old_w_bb);
            let probe_old = open_mode(self, "rb");
            let old_ok_bb = self.b.new_block();
            self.b.branch_nonzero(probe_old, old_ok_bb, open_done_bb);
            self.b.switch_to(old_ok_bb);
            self.b
                .call_ext(fclose_b, alloc::vec![probe_old], FpMask::EMPTY, false);
            let f_ow = open_mode(self, "w+b");
            self.b.store_local(fp_s, f_ow, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(old_rw_bb);
            let f_orw = open_mode(self, "r+b");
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
            let f_rr = open_mode(self, "rb");
            self.b.store_local(fp_s, f_rr, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(rep_w_bb);
            let f_rw = open_mode(self, "w+b");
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
            let f_ur = open_mode(self, "rb");
            self.b.store_local(fp_s, f_ur, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(unk_chk_w);
            self.b.branch_nonzero(write_trunc, unk_w_bb, unk_rw_bb);
            self.b.switch_to(unk_w_bb);
            let f_uw = open_mode(self, "w+b");
            self.b.store_local(fp_s, f_uw, StoreKind::I64);
            self.b.jmp(open_done_bb);
            self.b.switch_to(unk_rw_bb);
            let ex = open_mode(self, "r+b");
            self.b.store_local(fp_s, ex, StoreKind::I64);
            let mk_bb = self.b.new_block();
            self.b.branch_zero(ex, mk_bb, open_done_bb);
            self.b.switch_to(mk_bb);
            let nf_u = open_mode(self, "w+b");
            self.b.store_local(fp_s, nf_u, StoreKind::I64);
            self.b.jmp(open_done_bb);
        } else {
            self.b.jmp(open_done_bb);
        }

        self.b.switch_to(open_done_bb);
        let fp = self.b.load_local(fp_s, LoadKind::I64);
        let is_append_v = self.b.binop_imm(BinOp::Eq, pos_code, 1);
        let fp_ok = self.b.binop_imm(BinOp::Ne, fp, 0);
        let do_seek = self.b.binop(BinOp::And, is_append_v, fp_ok);
        let seek_bb = self.b.new_block();
        let after_seek_bb = self.b.new_block();
        self.b.branch_nonzero(do_seek, seek_bb, after_seek_bb);
        self.b.switch_to(seek_bb);
        let fseek_b = self.m.ensure_libc_fn(
            "fseek",
            &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
            Ty::Int as i64,
            false,
        );
        let z_off = self.b.imm(0);
        let seek_end = self.b.imm(2);
        self.b.call_ext(
            fseek_b,
            alloc::vec![fp, z_off, seek_end],
            FpMask::EMPTY,
            false,
        );
        self.b.jmp(after_seek_bb);
        self.b.switch_to(after_seek_bb);

        self.b.store(slot, fp, StoreKind::I64);
        self.emit_reset_slot_mode(slot_idx);
        let fname_cstr = self.b.load_local(fname_s, LoadKind::I64);
        let has_fname = self.b.binop_imm(BinOp::Ne, fname_cstr, 0);
        let save_nm_cond = self.b.binop(BinOp::And, fp_ok, has_fname);
        let save_nm_bb = self.b.new_block();
        let after_nm_bb = self.b.new_block();
        self.b.branch_nonzero(save_nm_cond, save_nm_bb, after_nm_bb);
        self.b.switch_to(save_nm_bb);
        let strlen_b =
            self.m
                .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
        let slen = self
            .b
            .call_ext(strlen_b, alloc::vec![fname_cstr], FpMask::EMPTY, false);
        let alloc_n = self.b.binop_imm(BinOp::Add, slen, 1);
        let heap_p = self.emit_malloc(alloc_n);
        let copy_nm_bb = self.b.new_block();
        self.b.branch_nonzero(heap_p, copy_nm_bb, after_nm_bb);
        self.b.switch_to(copy_nm_bb);
        self.emit_guarded_memcpy(heap_p, fname_cstr, alloc_n);
        self.b.store(name_slot, heap_p, StoreKind::I64);
        self.b.jmp(after_nm_bb);
        self.b.switch_to(after_nm_bb);
        let failed = self.b.binop_imm(BinOp::Eq, fp, 0);
        self.b.store_local(err_s, failed, StoreKind::I64);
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
        let err = self.b.load_local(err_s, LoadKind::I64);
        if let Some(ios) = iostat {
            self.store_iostat(ios, err);
        } else {
            let abort_bb = self.b.new_block();
            let cont_bb = self.b.new_block();
            self.b.branch_nonzero(err, abort_bb, cont_bb);
            self.b.switch_to(abort_bb);
            let exit_b = self.m.ensure_libc_fn("exit", &[Ty::Int as i64], 0, false);
            let one = self.b.imm(1);
            self.b
                .call_ext(exit_b, alloc::vec![one], FpMask::EMPTY, false);
            self.b.jmp(cont_bb);
            self.b.switch_to(cont_bb);
        }
    }

    /// Runtime case-insensitive equality check against a lowercase ASCII literal.
    fn emit_cstr_eq_ascii_ci(&mut self, cstr: ValueId, target_lower: &[u8]) -> ValueId {
        let res_s = self.b.alloc_synthetic_local();
        let z = self.b.imm(0);
        self.b.store_local(res_s, z, StoreKind::I64);
        let strlen_b =
            self.m
                .ensure_libc_fn("strlen", &[Ty::LongLong as i64], Ty::LongLong as i64, false);
        let slen = self
            .b
            .call_ext(strlen_b, alloc::vec![cstr], FpMask::EMPTY, false);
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

    fn eval_open_spec_code(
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
        iostat: Option<&HirExpr>,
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
        let fclose_b =
            self.m
                .ensure_libc_fn("fclose", &[Ty::LongLong as i64], Ty::Int as i64, false);
        let (slot_idx, slot, fp) = self.load_unit_slot_and_fp(u);
        let do_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(fp, do_bb, done_bb);

        self.b.switch_to(do_bb);
        self.b
            .call_ext(fclose_b, alloc::vec![fp], FpMask::EMPTY, false);
        let z = self.b.imm(0);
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
            let remove_b =
                self.m
                    .ensure_libc_fn("remove", &[Ty::LongLong as i64], Ty::Int as i64, false);
            self.b
                .call_ext(remove_b, alloc::vec![np], FpMask::EMPTY, false);
            self.b.jmp(free_bb);
            self.b.switch_to(free_bb);
        }
        self.emit_free(np);
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        if let Some(ios) = iostat {
            let z2 = self.b.imm(0);
            self.store_iostat(ios, z2);
        }
    }

    pub(crate) fn lower_file_pos_stmt(
        &mut self,
        op: FilePosOp,
        unit: &HirExpr,
        iostat: Option<&HirExpr>,
    ) {
        let u = self.eval_scalar_i64(unit);
        let (slot_idx, _, fp) = self.load_unit_slot_and_fp(u);
        if op == FilePosOp::Flush {
            let fflush_b =
                self.m
                    .ensure_libc_fn("fflush", &[Ty::LongLong as i64], Ty::Int as i64, false);
            self.b
                .call_ext(fflush_b, alloc::vec![fp], FpMask::EMPTY, false);
            if let Some(ios) = iostat {
                let z = self.b.imm(0);
                self.store_iostat(ios, z);
            }
            return;
        }
        let do_bb = self.b.new_block();
        let done_bb = self.b.new_block();
        self.b.branch_nonzero(fp, do_bb, done_bb);

        self.b.switch_to(do_bb);
        match op {
            FilePosOp::Rewind => {
                let rewind_b = self
                    .m
                    .ensure_libc_fn("rewind", &[Ty::LongLong as i64], 0, false);
                self.b
                    .call_ext(rewind_b, alloc::vec![fp], FpMask::EMPTY, false);
                self.emit_reset_slot_mode(slot_idx);
            }
            FilePosOp::Endfile | FilePosOp::Flush => {
                let fflush_b =
                    self.m
                        .ensure_libc_fn("fflush", &[Ty::LongLong as i64], Ty::Int as i64, false);
                self.b
                    .call_ext(fflush_b, alloc::vec![fp], FpMask::EMPTY, false);
            }
            FilePosOp::Backspace => {
                let bs_pc = ensure_io_backspace(self.m);
                self.b.call(
                    bs_pc,
                    alloc::vec![fp],
                    1,
                    false,
                    FpMask::EMPTY,
                    CallConv::Target,
                );
            }
        }
        self.b.jmp(done_bb);

        self.b.switch_to(done_bb);
        if let Some(ios) = iostat {
            let z = self.b.imm(0);
            self.store_iostat(ios, z);
        }
    }

    pub(crate) fn lower_inquire_stmt(
        &mut self,
        unit: Option<&HirExpr>,
        file: Option<&HirExpr>,
        exist: Option<&HirExpr>,
        opened: Option<&HirExpr>,
        size: Option<&HirExpr>,
        iostat: Option<&HirExpr>,
    ) {
        if let Some(ios) = iostat {
            let z = self.b.imm(0);
            self.store_iostat(ios, z);
        }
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
                let r_off = self.m.intern_cstr("rb");
                let r_p = self.b.imm_data(r_off);
                let fopen_b = self.m.ensure_libc_fn(
                    "fopen",
                    &[Ty::LongLong as i64, Ty::LongLong as i64],
                    Ty::LongLong as i64,
                    false,
                );
                let fclose_b =
                    self.m
                        .ensure_libc_fn("fclose", &[Ty::LongLong as i64], Ty::Int as i64, false);
                let fp = self
                    .b
                    .call_ext(fopen_b, alloc::vec![cstr, r_p], FpMask::EMPTY, false);
                let has = self.b.binop_imm(BinOp::Ne, fp, 0);
                let cl_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(has, cl_bb, done_bb);
                self.b.switch_to(cl_bb);
                self.b
                    .call_ext(fclose_b, alloc::vec![fp], FpMask::EMPTY, false);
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
                let strcmp_b = self.m.ensure_libc_fn(
                    "strcmp",
                    &[Ty::LongLong as i64, Ty::LongLong as i64],
                    Ty::Int as i64,
                    false,
                );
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
                    .call_ext(strcmp_b, alloc::vec![np, cstr], FpMask::EMPTY, false);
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
            let fseek_b = self.m.ensure_libc_fn(
                "fseek",
                &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
                Ty::Int as i64,
                false,
            );
            let z = self.b.imm(0);
            let seek_end = self.b.imm(2);
            if let Some(cstr) = file_cstr {
                let r_off = self.m.intern_cstr("rb");
                let r_p = self.b.imm_data(r_off);
                let fopen_b = self.m.ensure_libc_fn(
                    "fopen",
                    &[Ty::LongLong as i64, Ty::LongLong as i64],
                    Ty::LongLong as i64,
                    false,
                );
                let fclose_b =
                    self.m
                        .ensure_libc_fn("fclose", &[Ty::LongLong as i64], Ty::Int as i64, false);
                let fp = self
                    .b
                    .call_ext(fopen_b, alloc::vec![cstr, r_p], FpMask::EMPTY, false);
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(fp, ok_bb, done_bb);
                self.b.switch_to(ok_bb);
                self.b
                    .call_ext(fseek_b, alloc::vec![fp, z, seek_end], FpMask::EMPTY, false);
                let sz = emit_ftell_i64(self.m, &mut self.b, fp);
                self.b.store_local(sz_s, sz, StoreKind::I64);
                self.b
                    .call_ext(fclose_b, alloc::vec![fp], FpMask::EMPTY, false);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            } else if let Some(fp) = unit_fp {
                let fflush_b =
                    self.m
                        .ensure_libc_fn("fflush", &[Ty::LongLong as i64], Ty::Int as i64, false);
                let ok_bb = self.b.new_block();
                let done_bb = self.b.new_block();
                self.b.branch_nonzero(fp, ok_bb, done_bb);
                self.b.switch_to(ok_bb);
                self.b
                    .call_ext(fflush_b, alloc::vec![fp], FpMask::EMPTY, false);
                let cur = emit_ftell_i64(self.m, &mut self.b, fp);
                self.b
                    .call_ext(fseek_b, alloc::vec![fp, z, seek_end], FpMask::EMPTY, false);
                let sz = emit_ftell_i64(self.m, &mut self.b, fp);
                self.b
                    .call_ext(fseek_b, alloc::vec![fp, cur, z], FpMask::EMPTY, false);
                self.b.store_local(sz_s, sz, StoreKind::I64);
                self.b.jmp(done_bb);
                self.b.switch_to(done_bb);
            }
            let final_sz = self.b.load_local(sz_s, LoadKind::I64);
            self.store_iostat(sz_expr, final_sz);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_namelist_read(
        &mut self,
        line_buf: ValueId,
        cur_ptr: ValueId,
        src: ReadSource,
        eof_hit_s: i64,
        err_hit_s: i64,
        group: &str,
        entries: &[HirNamelistEntry],
    ) {
        let tok_slot = self.b.alloc_synthetic_struct(256, 8);
        let tok = self.b.local_addr(tok_slot);
        let name_slot = self.b.alloc_synthetic_struct(256, 8);
        let name_buf = self.b.local_addr(name_slot);
        let cap = self.b.imm(256);
        let nml_pc = ensure_nml_scan(self.m);
        let strcmp_b = self.m.ensure_libc_fn(
            "strcmp",
            &[Ty::LongLong as i64, Ty::LongLong as i64],
            Ty::Int as i64,
            false,
        );
        let strtoll_b = self.m.ensure_libc_fn(
            "strtoll",
            &[Ty::LongLong as i64, Ty::LongLong as i64, Ty::Int as i64],
            Ty::LongLong as i64,
            false,
        );

        let nml_done_bb = self.b.new_block();
        let eof_exit_bb = self.b.new_block();
        let assign_loop_bb = self.b.new_block();

        let scan_next = |this: &mut Self, mode: i64| -> ValueId {
            let mv = this.b.imm(mode);
            this.b.call(
                nml_pc,
                alloc::vec![line_buf, cur_ptr, tok, cap, mv],
                5,
                false,
                FpMask::EMPTY,
                CallConv::Target,
            )
        };

        // Phase 1: locate `&<group>` or `$<group>` (case-insensitive via mode 1).
        let grp_str = self.m.intern_cstr(&group.to_ascii_lowercase());
        let find_bb = self.b.new_block();
        let find_refill_bb = self.b.new_block();
        let find_chk_bb = self.b.new_block();
        let find_cmp_bb = self.b.new_block();
        self.b.jmp(find_bb);

        self.b.switch_to(find_bb);
        let fn0 = scan_next(self, 1);
        let is_eol = self.b.binop_imm(BinOp::Eq, fn0, -1);
        self.b.branch_nonzero(is_eol, find_refill_bb, find_chk_bb);

        self.b.switch_to(find_refill_bb);
        let ok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        self.b.branch_nonzero(ok, find_bb, eof_exit_bb);

        self.b.switch_to(find_chk_bb);
        let has2 = self.b.binop_imm(BinOp::Ge, fn0, 2);
        let c0 = self.b.load(tok, LoadKind::U8);
        let is_amp = self.b.binop_imm(BinOp::Eq, c0, i64::from(b'&'));
        let is_dol = self.b.binop_imm(BinOp::Eq, c0, i64::from(b'$'));
        let is_pfx = self.b.binop(BinOp::Or, is_amp, is_dol);
        let try_grp = self.b.binop(BinOp::And, has2, is_pfx);
        self.b.branch_nonzero(try_grp, find_cmp_bb, find_bb);

        self.b.switch_to(find_cmp_bb);
        let tok1 = self.b.binop_imm(BinOp::Add, tok, 1);
        let gptr = self.b.imm_data(grp_str);
        let cmp = self
            .b
            .call_ext(strcmp_b, alloc::vec![tok1, gptr], FpMask::EMPTY, false);
        self.b.branch_zero(cmp, assign_loop_bb, find_bb);

        // Phase 2: loop reading `name[(idx)] = val [, ...]` until `/` or `&end`/`$end`.
        let end1_cstr = self.m.intern_cstr("&end");
        let end2_cstr = self.m.intern_cstr("$end");
        let has_sub_s = self.b.alloc_synthetic_local();
        let sub_idx_s = self.b.alloc_synthetic_local();
        let assign_refill_bb = self.b.new_block();
        let assign_non_eol_bb = self.b.new_block();
        let assign_non_sl_bb = self.b.new_block();
        let assign_end2_bb = self.b.new_block();
        let assign_save_bb = self.b.new_block();
        let expect_eq_bb = self.b.new_block();
        let eq_refill_bb = self.b.new_block();
        let eq_chk_bb = self.b.new_block();
        let eq_chk_eq_bb = self.b.new_block();
        let eq_chk_lp_bb = self.b.new_block();
        let sub_read_bb = self.b.new_block();
        let sub_refill_bb = self.b.new_block();
        let sub_parse_bb = self.b.new_block();
        let dispatch_bb = self.b.new_block();

        self.b.switch_to(assign_loop_bb);
        let an = scan_next(self, 1);
        let a_eol = self.b.binop_imm(BinOp::Eq, an, -1);
        self.b
            .branch_nonzero(a_eol, assign_refill_bb, assign_non_eol_bb);

        self.b.switch_to(assign_refill_bb);
        let ok2 = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        self.b.branch_nonzero(ok2, assign_loop_bb, eof_exit_bb);

        self.b.switch_to(assign_non_eol_bb);
        let a_sl = self.b.binop_imm(BinOp::Eq, an, -2);
        self.b.branch_nonzero(a_sl, nml_done_bb, assign_non_sl_bb);

        self.b.switch_to(assign_non_sl_bb);
        let a_pos = self.b.binop_imm(BinOp::Gt, an, 0);
        let a_end_chk = self.b.new_block();
        self.b.branch_nonzero(a_pos, a_end_chk, assign_loop_bb);

        self.b.switch_to(a_end_chk);
        let e1p = self.b.imm_data(end1_cstr);
        let c1 = self
            .b
            .call_ext(strcmp_b, alloc::vec![tok, e1p], FpMask::EMPTY, false);
        self.b.branch_zero(c1, nml_done_bb, assign_end2_bb);

        self.b.switch_to(assign_end2_bb);
        let e2p = self.b.imm_data(end2_cstr);
        let c2 = self
            .b
            .call_ext(strcmp_b, alloc::vec![tok, e2p], FpMask::EMPTY, false);
        self.b.branch_zero(c2, nml_done_bb, assign_save_bb);

        self.b.switch_to(assign_save_bb);
        self.b.mcpy(name_buf, tok, 256, 8);
        let z0 = self.b.imm(0);
        self.b.store_local(has_sub_s, z0, StoreKind::I64);
        self.b.store_local(sub_idx_s, z0, StoreKind::I64);
        self.b.jmp(expect_eq_bb);

        self.b.switch_to(expect_eq_bb);
        let kn = scan_next(self, 1);
        let k_eol = self.b.binop_imm(BinOp::Eq, kn, -1);
        self.b.branch_nonzero(k_eol, eq_refill_bb, eq_chk_bb);

        self.b.switch_to(eq_refill_bb);
        let ok3 = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        self.b.branch_nonzero(ok3, expect_eq_bb, eof_exit_bb);

        self.b.switch_to(eq_chk_bb);
        let k_sl = self.b.binop_imm(BinOp::Eq, kn, -2);
        self.b.branch_nonzero(k_sl, nml_done_bb, eq_chk_eq_bb);

        self.b.switch_to(eq_chk_eq_bb);
        let k_eq = self.b.binop_imm(BinOp::Eq, kn, -3);
        self.b.branch_nonzero(k_eq, dispatch_bb, eq_chk_lp_bb);

        self.b.switch_to(eq_chk_lp_bb);
        let k_lp = self.b.binop_imm(BinOp::Eq, kn, -4);
        let k_rp_chk = self.b.new_block();
        self.b.branch_nonzero(k_lp, sub_read_bb, k_rp_chk);

        self.b.switch_to(k_rp_chk);
        let k_rp = self.b.binop_imm(BinOp::Eq, kn, -5);
        self.b.branch_nonzero(k_rp, expect_eq_bb, assign_loop_bb);

        self.b.switch_to(sub_read_bb);
        let sn = scan_next(self, 0);
        let s_eol = self.b.binop_imm(BinOp::Eq, sn, -1);
        self.b.branch_nonzero(s_eol, sub_refill_bb, sub_parse_bb);

        self.b.switch_to(sub_refill_bb);
        let ok4 = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        self.b.branch_nonzero(ok4, sub_read_bb, eof_exit_bb);

        self.b.switch_to(sub_parse_bb);
        let nul_p = self.b.imm(0);
        let ten = self.b.imm(10);
        let idx_v = self.b.call_ext(
            strtoll_b,
            alloc::vec![tok, nul_p, ten],
            FpMask::EMPTY,
            false,
        );
        let one_v = self.b.imm(1);
        self.b.store_local(has_sub_s, one_v, StoreKind::I64);
        self.b.store_local(sub_idx_s, idx_v, StoreKind::I64);
        self.b.jmp(expect_eq_bb);

        // Dispatch `name_buf` to matching namelist entry.
        self.b.switch_to(dispatch_bb);
        for ent in entries {
            let match_bb = self.b.new_block();
            let next_bb = self.b.new_block();
            let ename = self.m.intern_cstr(&ent.name);
            let eptr = self.b.imm_data(ename);
            let mc = self
                .b
                .call_ext(strcmp_b, alloc::vec![name_buf, eptr], FpMask::EMPTY, false);
            self.b.branch_zero(mc, match_bb, next_bb);

            self.b.switch_to(match_bb);
            if ent.target.ty.is_scalar() {
                let vread_bb = self.b.new_block();
                let vrefill_bb = self.b.new_block();
                let vchk_bb = self.b.new_block();
                let vparse_bb = self.b.new_block();
                self.b.jmp(vread_bb);

                self.b.switch_to(vread_bb);
                let vn = scan_next(self, 0);
                let veol = self.b.binop_imm(BinOp::Eq, vn, -1);
                self.b.branch_nonzero(veol, vrefill_bb, vchk_bb);

                self.b.switch_to(vrefill_bb);
                let vok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
                self.b.branch_nonzero(vok, vread_bb, eof_exit_bb);

                self.b.switch_to(vchk_bb);
                let vsl = self.b.binop_imm(BinOp::Eq, vn, -2);
                self.b.branch_nonzero(vsl, nml_done_bb, vparse_bb);

                self.b.switch_to(vparse_bb);
                if ent.target.ty.base.is_character() {
                    if let RVal::Char { ptr, len } = self.eval_expr(&ent.target) {
                        self.parse_token_into_ptr(
                            tok,
                            vn,
                            ptr,
                            ent.target.ty.base,
                            Some(len),
                            err_hit_s,
                            false,
                        );
                    }
                } else {
                    let dst = self.eval_lvalue_ptr(&ent.target);
                    self.parse_token_into_ptr(
                        tok,
                        vn,
                        dst,
                        ent.target.ty.base,
                        None,
                        err_hit_s,
                        false,
                    );
                }
                self.b.jmp(assign_loop_bb);
            } else {
                let rank = ent.target.ty.rank();
                if let RVal::Array {
                    desc_ptr,
                    owned_buf,
                } = self.eval_expr(&ent.target)
                {
                    let total_elems = self.emit_desc_total_elems(desc_ptr, rank);
                    let elem_sz = self.load_desc_elem_size(desc_ptr);
                    let base_ptr = self.b.load(desc_ptr, LoadKind::I64);
                    let lo0 = self.desc_load_i64(desc_ptr, desc_dim_lower_off(0));
                    let elem_s = self.b.alloc_synthetic_local();
                    let saved_cur_s = self.b.alloc_synthetic_local();
                    let z = self.b.imm(0);
                    self.b.store_local(elem_s, z, StoreKind::I64);
                    let has_s = self.b.load_local(has_sub_s, LoadKind::I64);
                    let sub_set_bb = self.b.new_block();
                    let arr_loop_bb = self.b.new_block();
                    let arr_done_bb = self.b.new_block();
                    let arr_sl_bb = self.b.new_block();
                    let arr_eof_bb = self.b.new_block();
                    self.b.branch_nonzero(has_s, sub_set_bb, arr_loop_bb);

                    self.b.switch_to(sub_set_bb);
                    let si = self.b.load_local(sub_idx_s, LoadKind::I64);
                    let diff = self.b.binop(BinOp::Sub, si, lo0);
                    let clamped = self.clamp_min_i64(diff, 0);
                    self.b.store_local(elem_s, clamped, StoreKind::I64);
                    self.b.jmp(arr_loop_bb);

                    let arr_scan_bb = self.b.new_block();
                    let arr_refill_bb = self.b.new_block();
                    let arr_chk_sl_bb = self.b.new_block();
                    let arr_chk_lhs_bb = self.b.new_block();
                    let arr_restore_bb = self.b.new_block();
                    let arr_store_bb = self.b.new_block();

                    self.b.switch_to(arr_loop_bb);
                    let cur_el = self.b.load_local(elem_s, LoadKind::I64);
                    let more = self.b.binop(BinOp::Lt, cur_el, total_elems);
                    self.b.branch_nonzero(more, arr_scan_bb, arr_done_bb);

                    self.b.switch_to(arr_scan_bb);
                    let sc = self.b.load(cur_ptr, LoadKind::I64);
                    self.b.store_local(saved_cur_s, sc, StoreKind::I64);
                    let avn = scan_next(self, 0);
                    let aeol = self.b.binop_imm(BinOp::Eq, avn, -1);
                    self.b.branch_nonzero(aeol, arr_refill_bb, arr_chk_sl_bb);

                    self.b.switch_to(arr_refill_bb);
                    let aok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
                    self.b.branch_nonzero(aok, arr_scan_bb, arr_eof_bb);

                    self.b.switch_to(arr_chk_sl_bb);
                    let asl = self.b.binop_imm(BinOp::Eq, avn, -2);
                    self.b.branch_nonzero(asl, arr_sl_bb, arr_chk_lhs_bb);

                    self.b.switch_to(arr_chk_lhs_bb);
                    let pk = scan_next(self, 2);
                    let tc0 = self.b.load(tok, LoadKind::U8);
                    let t_amp = self.b.binop_imm(BinOp::Eq, tc0, i64::from(b'&'));
                    let t_dol = self.b.binop_imm(BinOp::Eq, tc0, i64::from(b'$'));
                    let t_end = self.b.binop(BinOp::Or, t_amp, t_dol);
                    let is_next_lhs = self.b.binop(BinOp::Or, pk, t_end);
                    self.b
                        .branch_nonzero(is_next_lhs, arr_restore_bb, arr_store_bb);

                    self.b.switch_to(arr_restore_bb);
                    let rc = self.b.load_local(saved_cur_s, LoadKind::I64);
                    self.b.store(cur_ptr, rc, StoreKind::I64);
                    self.b.jmp(arr_done_bb);

                    self.b.switch_to(arr_store_bb);
                    let mut rem = self.b.load_local(elem_s, LoadKind::I64);
                    let mut byte_off = self.b.imm(0);
                    for d in 0..rank {
                        let stride_d = self.desc_load_i64(desc_ptr, desc_dim_stride_off(d));
                        let idx_d = if d + 1 == rank {
                            rem
                        } else {
                            let ext_d = self.desc_load_i64(desc_ptr, desc_dim_extent_off(d));
                            let ext_nz = self.clamp_min_i64(ext_d, 1);
                            let q = self.b.binop(BinOp::Div, rem, ext_nz);
                            let prod = self.b.binop(BinOp::Mul, q, ext_nz);
                            let r = self.b.binop(BinOp::Sub, rem, prod);
                            rem = q;
                            r
                        };
                        let term = self.b.binop(BinOp::Mul, idx_d, stride_d);
                        byte_off = self.b.binop(BinOp::Add, byte_off, term);
                    }
                    let dst = self.b.binop(BinOp::Add, base_ptr, byte_off);
                    self.parse_token_into_ptr(
                        tok,
                        avn,
                        dst,
                        ent.target.ty.base,
                        ent.target.ty.base.is_character().then_some(elem_sz),
                        err_hit_s,
                        false,
                    );
                    let cur_el2 = self.b.load_local(elem_s, LoadKind::I64);
                    let next_el = self.b.binop_imm(BinOp::Add, cur_el2, 1);
                    self.b.store_local(elem_s, next_el, StoreKind::I64);
                    self.b.jmp(arr_loop_bb);

                    self.b.switch_to(arr_sl_bb);
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &ent.target.ty);
                    }
                    self.b.jmp(nml_done_bb);

                    self.b.switch_to(arr_eof_bb);
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &ent.target.ty);
                    }
                    self.b.jmp(eof_exit_bb);

                    self.b.switch_to(arr_done_bb);
                    if let Some(ob) = owned_buf {
                        self.emit_free_array_temp(desc_ptr, ob, &ent.target.ty);
                    }
                    self.b.jmp(assign_loop_bb);
                } else {
                    self.b.jmp(assign_loop_bb);
                }
            }
            self.b.switch_to(next_bb);
        }

        // Unknown variable name: skip one value token and continue.
        let skip_v_bb = self.b.new_block();
        let skip_v_refill = self.b.new_block();
        let skip_v_chk = self.b.new_block();
        self.b.jmp(skip_v_bb);
        self.b.switch_to(skip_v_bb);
        let svn = scan_next(self, 0);
        let sveol = self.b.binop_imm(BinOp::Eq, svn, -1);
        self.b.branch_nonzero(sveol, skip_v_refill, skip_v_chk);
        self.b.switch_to(skip_v_refill);
        let svok = self.emit_refill_line_buf(line_buf, cur_ptr, src);
        self.b.branch_nonzero(svok, skip_v_bb, eof_exit_bb);
        self.b.switch_to(skip_v_chk);
        let svsl = self.b.binop_imm(BinOp::Eq, svn, -2);
        self.b.branch_nonzero(svsl, nml_done_bb, assign_loop_bb);

        self.b.switch_to(eof_exit_bb);
        let one_eof = self.b.imm(1);
        self.b.store_local(eof_hit_s, one_eof, StoreKind::I64);
        self.b.jmp(nml_done_bb);

        self.b.switch_to(nml_done_bb);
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

fn fixed_read_width(desc: Option<&FmtItem>) -> Option<usize> {
    match desc {
        Some(
            FmtItem::Int { width, .. }
            | FmtItem::Fixed { width, .. }
            | FmtItem::Exp { width, .. }
            | FmtItem::General { width, .. }
            | FmtItem::Logical { width },
        ) if *width > 0 => Some(*width),
        _ => None,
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
