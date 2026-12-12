//! Compile-time Fortran `FORMAT(...)` parser, flattener, and reversion step planner.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::fortran::hir::*;
use crate::fortran::types::*;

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
pub(super) const MAX_FMT_WIDTH: usize = 1024;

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
pub(super) fn flatten_format(items: &[FmtItem]) -> (Vec<FmtItem>, usize) {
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
pub(super) struct FmtStep {
    /// Non-data items emitted if format scan ends at this step (before any `:`).
    pub(super) trail_items: Vec<FmtItem>,
    pub(super) trail_no_advance: bool,
    /// All non-data items emitted when another data item arrives at this step.
    pub(super) data_prefix: Vec<FmtItem>,
    pub(super) data_no_advance: bool,
    pub(super) data: FmtItem,
}

#[derive(Debug, Clone)]
pub(super) struct FmtStepRun {
    pub(super) start_idx: usize,
    pub(super) end_idx: usize,
    pub(super) step: FmtStep,
}

pub(super) struct FmtPlan {
    pub(super) steps: Vec<FmtStep>,
    pub(super) runs: Vec<FmtStepRun>,
    pub(super) pass1_end: usize,
    pub(super) revert_step: usize,
    pub(super) tail_trail: Vec<FmtItem>,
    pub(super) tail_trail_no_advance: bool,
    pub(super) tail_revert: Vec<FmtItem>,
    pub(super) tail_revert_no_advance: bool,
    pub(super) has_no_advance: bool,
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

pub(super) fn build_fmt_plan(flat: &[FmtItem], revert_idx: usize) -> FmtPlan {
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
    pub(super) fn is_split(&self) -> bool {
        self.revert_step > self.pass1_end
    }

    pub(super) fn rev_end(&self) -> usize {
        if self.is_split() {
            self.steps.len() + 1
        } else {
            self.steps.len()
        }
    }

    pub(super) fn step_for_idx(&self, idx: usize) -> Option<&FmtStep> {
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

    pub(super) fn needs_revert(&self, idx: usize) -> bool {
        idx == self.pass1_end || idx >= self.rev_end()
    }
}

pub(super) fn derived_has_dynamic_io_count(
    types: &TypeTable,
    did: DerivedId,
    depth: usize,
) -> bool {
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

pub(super) fn io_items_have_dynamic_count(types: &TypeTable, items: &[HirIoItem]) -> bool {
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

pub(super) fn fixed_read_width(desc: Option<&FmtItem>) -> Option<usize> {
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

pub(super) fn const_char_upper(e: &HirExpr) -> Option<String> {
    if let HirExprKind::Const(ConstVal::Char(bytes)) = &e.kind {
        core::str::from_utf8(bytes)
            .ok()
            .map(|s| s.trim().to_ascii_uppercase())
    } else {
        None
    }
}
