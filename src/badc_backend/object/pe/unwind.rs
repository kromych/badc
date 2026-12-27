//! Windows runtime function tables and unwind codes.

use super::{
    ARM64_PACKED_FUNCTION_MAX_BYTES, C5Error, EntryStub, Machine, Pdata, Seh, String, Vec, format,
};

/// `.pdata` Exception Directory dispatcher. `foreign` are the functions
/// the inputs' own `.pdata` describes: their entries join the table as
/// they are, and no entry of the writer's covers them.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_pdata(
    machine: Machine,
    text_rva: u32,
    text_size: u32,
    text_prologue_len: u32,
    stub: (u32, u32, &EntryStub),
    fn_unwind: &[super::super::FnUnwind],
    a64_unwind: &[super::super::A64Unwind],
    early_returns: &[super::super::EarlyReturn],
    foreign: &[super::super::PeUnwindRange],
    seh: Seh,
) -> Result<Pdata, C5Error> {
    let (stub_at, stub_len, stub) = stub;
    match machine {
        Machine::X86_64 => build_x86_64_pdata(
            text_rva,
            text_size,
            text_prologue_len,
            (stub_at, stub_len, &stub.x64_prologue),
            fn_unwind,
            early_returns,
            foreign,
            seh,
        ),
        Machine::Aarch64 => build_aarch64_pdata(
            text_rva,
            text_size,
            text_prologue_len,
            (stub_at, stub_len, &stub.a64_prologue),
            a64_unwind,
            early_returns,
            foreign,
            seh,
        ),
    }
}

pub(super) const UWOP_PUSH_NONVOL: u8 = 0;
pub(super) const UWOP_ALLOC_LARGE: u8 = 1;
pub(super) const UWOP_ALLOC_SMALL: u8 = 2;
pub(super) const UWOP_SET_FPREG: u8 = 3;
/// Non-volatile GPR save at a scaled RSP offset.
#[cfg(all(test, badc_x86_64))]
pub(super) const UWOP_SAVE_NONVOL: u8 = 4;
/// 128-bit non-volatile xmm save at an RSP offset scaled by 16.
pub(super) const UWOP_SAVE_XMM128: u8 = 8;
pub(super) const UNWIND_REG_RBP: u8 = 5;

/// Append one `UWOP_ALLOC_SMALL` / `UWOP_ALLOC_LARGE` to a reversed
/// (descending-`CodeOffset`) `UNWIND_CODE` list for a `sub rsp,size` at
/// prolog offset `code_offset`.
fn push_alloc_code(codes: &mut Vec<u8>, code_offset: u8, size: u32) {
    debug_assert!(size != 0 && size.is_multiple_of(8));
    if (8..=128).contains(&size) {
        codes.push(code_offset);
        codes.push((UWOP_ALLOC_SMALL & 0x0F) | (((size / 8 - 1) as u8) << 4));
    } else if size < 512 * 1024 {
        codes.push(code_offset);
        codes.push(UWOP_ALLOC_LARGE & 0x0F);
        codes.extend_from_slice(&((size / 8) as u16).to_le_bytes());
    } else {
        codes.push(code_offset);
        codes.push((UWOP_ALLOC_LARGE & 0x0F) | (1 << 4));
        codes.extend_from_slice(&size.to_le_bytes());
    }
}

/// Build the `UNWIND_CODE` byte stream for one function, in the
/// ABI-required descending-`CodeOffset` order, one code per prologue step.
/// Returns `(codes, size_of_prolog, frame)`; `frame` is the
/// `UNWIND_INFO` byte holding FrameRegister (rbp) and FrameOffset, 0 for a
/// frameless leaf.
///
/// `RtlVirtualUnwind` processes the codes in array order. Whatever follows
/// `UWOP_SET_FPREG` in the prologue -- the System V frame allocation --
/// runs first and is overwritten by it (`RSP = RBP - FrameOffset * 16`),
/// which makes the recovery exact even though the body moves RSP for
/// outgoing-call scratch. The Win64 save block precedes it, so its
/// `UWOP_SAVE_XMM128` offsets and `UWOP_PUSH_NONVOL` pops apply to the RSP
/// it recovers. A frame of a page or more lowers to a stack-probe loop with
/// no single `sub`, which runs after rbp is set and is left out. A frame
/// with no pointer states no frame register: its xmm saves follow the
/// allocation, so their offsets are from the body's RSP, where the codes
/// start.
pub(super) fn build_unwind_codes(
    uw: &super::super::FnUnwind,
    frame_start: u32,
) -> (Vec<u8>, u8, u8) {
    use super::super::PrologueStep as S;
    if uw.leaf {
        return (Vec::new(), 0, 0);
    }
    // The step offsets count from the function's first byte, CodeOffset
    // from the table entry's, `frame_start` (`build_x86_64_pdata`).
    let at = |end: u32| (end - frame_start) as u8;
    let mut codes = Vec::new();
    let mut frame = 0;
    for &(end, step) in uw.steps.iter().rev() {
        match step {
            S::Push(r) => codes.extend([at(end), UWOP_PUSH_NONVOL | (r << 4)]),
            S::Alloc(n) => push_alloc_code(&mut codes, at(end), n),
            S::SaveXmm { xmm, off } => {
                codes.extend([at(end), UWOP_SAVE_XMM128 | (xmm << 4)]);
                codes.extend(((off / 16) as u16).to_le_bytes());
            }
            S::SetFrame(off) => {
                codes.extend([at(end), UWOP_SET_FPREG]);
                frame = UNWIND_REG_RBP | ((off / 16) as u8) << 4;
            }
        }
    }
    let size_of_prolog = uw.steps.last().map_or(0, |&(end, _)| at(end));
    (codes, size_of_prolog, frame)
}

/// x86_64 `.pdata` builder.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_x86_64_pdata(
    text_rva: u32,
    text_size: u32,
    text_prologue_len: u32,
    stub: (u32, u32, &[(u32, crate::badc_codegen::PrologueStep)]),
    fn_unwind: &[super::super::FnUnwind],
    early_returns: &[super::super::EarlyReturn],
    foreign: &[super::super::PeUnwindRange],
    seh: Seh,
) -> Result<Pdata, C5Error> {
    const RUNTIME_FUNCTION_SIZE: u32 = 12;
    let (stub_at, stub_len, stub_steps) = stub;
    if fn_unwind.is_empty() && foreign.is_empty() && stub_steps.is_empty() {
        let mut bytes = Vec::with_capacity(RUNTIME_FUNCTION_SIZE as usize);
        bytes.extend_from_slice(&text_rva.to_le_bytes());
        bytes.extend_from_slice(&(text_rva + text_size).to_le_bytes());
        bytes.extend_from_slice(&0u32.to_le_bytes());
        return Ok(Pdata {
            bytes,
            info_slots: Vec::new(),
            xdata: alloc::vec![0x01, 0x00, 0x00, 0x00],
            xdata_slots: alloc::vec![8],
        });
    }
    if let Some(uw) = fn_unwind.iter().find(|u| !u.leaf && u.steps.is_empty()) {
        return Err(C5Error::internal(format!(
            "the function at {:#x} has a frame and no recorded unwind steps",
            uw.begin
        )));
    }

    // Sort by begin so the RUNTIME_FUNCTION array is ascending (the loader
    // binary-searches it); the emitter already produces them in order, but
    // the link path collects from a name-keyed map.
    let mut entries: Vec<&super::super::FnUnwind> = fn_unwind.iter().collect();
    entries.sort_by_key(|u| u.begin);

    // A test ahead of the frame and the return it branches to are left out
    // of the entry, which covers the frame path alone: code no entry covers
    // is a leaf, its return address at rsp.
    let early = crate::badc_codegen::by_begin(early_returns, |e| e.begin);
    let spans: Vec<(u32, u32)> = entries
        .iter()
        .map(|uw| {
            early.get(&uw.begin).map_or((uw.begin, uw.end), |e| {
                (uw.begin + e.frame, uw.begin + e.exit)
            })
        })
        .collect();
    // CodeOffset and SizeOfProlog are bytes from the entry's start.
    let long = (entries.iter().zip(&spans))
        .find(|(uw, (begin, _))| (uw.steps.last()).is_some_and(|s| uw.begin + s.0 - begin > 255));
    if let Some((uw, _)) = long {
        return Err(C5Error::internal(format!(
            "the prologue of the function at {:#x} runs past the 255 bytes its unwind codes reach",
            uw.begin
        )));
    }
    let array_size = (entries.len() + foreign.len() + 1) as u32 * RUNTIME_FUNCTION_SIZE;
    let mut blobs: Vec<u8> = Vec::new();
    // An UNWIND_INFO, version 1, with the handler flags where a language
    // handler follows; its offset in `blobs`.
    let mut info =
        |uw: &super::super::FnUnwind, frame_start: u32, language: Option<(u8, Vec<u8>)>| {
            let at = blobs.len() as u32;
            let (codes, size_of_prolog, frame) = build_unwind_codes(uw, frame_start);
            blobs.push(0x01 | language.as_ref().map_or(0, |l| l.0) << 3);
            blobs.push(size_of_prolog);
            blobs.push((codes.len() / 2) as u8);
            blobs.push(frame);
            blobs.extend_from_slice(&codes);
            // The codes array holds an even number of slots; each slot is 2
            // bytes, so the blob is already u16-aligned.
            while !blobs.len().is_multiple_of(4) {
                blobs.push(0);
            }
            blobs.extend(language.map(|l| l.1).unwrap_or_default());
            at
        };
    let body = text_rva + text_prologue_len;
    let info_offsets: Vec<u32> = (entries.iter().zip(&spans))
        .map(|(uw, &(begin, _))| info(uw, begin - uw.begin, seh.language_data(uw.begin, body)))
        .collect();

    // The loader binary-searches the array, so the inputs' entries take
    // their places among the writer's by start. Each row's unwind data is
    // the writer's record at an offset in `blobs`, or an input's.
    let mut rows: Vec<(u32, u32, Result<u32, Option<u64>>)> = (spans.iter().zip(&info_offsets))
        .map(|(&(begin, end), &info)| (body + begin, body + end, Ok(info)))
        .collect();
    if !stub_steps.is_empty() {
        let uw = super::super::FnUnwind {
            begin: 0,
            end: stub_len,
            leaf: false,
            steps: stub_steps.to_vec(),
            ..super::super::FnUnwind::default()
        };
        let stub_rva = text_rva + stub_at;
        rows.push((stub_rva, stub_rva + stub_len, Ok(info(&uw, 0, None))));
    }
    rows.extend(foreign.iter().map(|r| {
        let info = match r.data {
            super::super::PeUnwindRef::Info(off) => Some(off),
            super::super::PeUnwindRef::Packed(_) => None,
        };
        (body + r.begin as u32, body + r.end as u32, Err(info))
    }));
    rows.sort_by_key(|r| r.0);
    let mut bytes = Vec::with_capacity(array_size as usize);
    let (mut info_slots, mut xdata_slots) = (Vec::new(), Vec::new());
    for (begin, end, info) in rows {
        bytes.extend_from_slice(&begin.to_le_bytes());
        bytes.extend_from_slice(&end.to_le_bytes());
        match info {
            Ok(_) => xdata_slots.push(bytes.len()),
            Err(Some(off)) => info_slots.push((bytes.len(), off)),
            Err(None) => {}
        }
        bytes.extend_from_slice(&info.unwrap_or(0).to_le_bytes());
    }
    Ok(Pdata {
        bytes,
        info_slots,
        xdata: blobs,
        xdata_slots,
    })
}

/// AArch64 `.pdata`: an entry with an `.xdata` record for each prologue `a64`
/// describes, over the frame path alone where a return precedes the frame,
/// the inputs' entries, packed frameless ones over the rest.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_aarch64_pdata(
    text_rva: u32,
    text_size: u32,
    text_prologue_len: u32,
    stub: (u32, u32, &[crate::badc_codegen::A64Step]),
    a64: &[super::super::A64Unwind],
    early_returns: &[super::super::EarlyReturn],
    foreign: &[super::super::PeUnwindRange],
    seh: Seh,
) -> Result<Pdata, C5Error> {
    enum Data {
        Packed(u32),
        Info(u64),
        Xdata(Vec<u8>),
    }
    let body = text_prologue_len;
    let body_rva = text_rva + text_prologue_len;
    let mut rows: Vec<(u32, u32, Data)> = (foreign.iter())
        .map(|r| {
            let data = match r.data {
                super::super::PeUnwindRef::Packed(word) => Data::Packed(word),
                super::super::PeUnwindRef::Info(off) => Data::Info(off),
            };
            (body + r.begin as u32, body + r.end as u32, data)
        })
        .collect();
    let early = crate::badc_codegen::by_begin(early_returns, |e| e.begin);
    for u in a64.iter().filter(|u| !u.steps.is_empty()) {
        let describe = |what: &str, at: u32, steps: &[crate::badc_codegen::A64Step]| {
            super::super::arm64_unwind::step_codes(steps).ok_or_else(|| {
                C5Error::internal(format!(
                    "no unwind code describes a step of the {what} at {at:#x}: {steps:?}"
                ))
            })
        };
        let codes = describe("prologue", u.begin, &u.steps)?;
        let (begin, end) = (early.get(&u.begin))
            .map_or((u.begin, u.end), |e| (u.begin + e.frame, u.begin + e.exit));
        let mut exits = Vec::with_capacity(u.exits.len());
        for e in &u.exits {
            let at = u.begin + e.at;
            let ret = at + 4 * e.steps.len() as u32;
            if at < begin || ret >= end {
                return Err(C5Error::internal(format!(
                    "the epilogue at {at:#x} lies outside its unwind record [{begin:#x}, {end:#x})"
                )));
            }
            exits.push((at - begin, describe("epilogue", at, &e.steps)?));
        }
        let Some(mut x) = super::super::arm64_unwind::xdata(end - begin, &codes, &exits) else {
            continue;
        };
        // The X bit (header bit 20): the language handler and its data follow.
        if let Some((_, language)) = seh.language_data(u.begin, body_rva) {
            x[2] |= 0x10;
            x.extend(language);
        }
        rows.push((body + begin, body + end, Data::Xdata(x)));
    }
    // The entry stub's prologue, with no epilogue.
    let (stub_at, stub_len, stub_steps) = stub;
    if !stub_steps.is_empty() {
        let codes = super::super::arm64_unwind::step_codes(stub_steps)
            .ok_or_else(|| C5Error::internal(String::from("the entry stub's prologue codes")))?;
        let x = super::super::arm64_unwind::xdata(stub_len, &codes, &[])
            .ok_or_else(|| C5Error::internal(String::from("the entry stub's unwind record")))?;
        rows.push((stub_at, stub_at + stub_len, Data::Xdata(x)));
    }
    rows.sort_by_key(|r| r.0);
    let mut entries: Vec<(u32, Data)> = Vec::new();
    let leaf = |entries: &mut Vec<(u32, Data)>, from: u32, to: u32| {
        let mut covered = from;
        while covered < to {
            let chunk = (to - covered).min(ARM64_PACKED_FUNCTION_MAX_BYTES);
            let function_length = (chunk / 4) & 0x7FF; // 11 bits
            entries.push((covered, Data::Packed((function_length << 2) | 0b01)));
            covered += chunk;
        }
    };
    let mut covered = 0u32;
    for (begin, end, data) in rows {
        leaf(&mut entries, covered, begin);
        entries.push((begin, data));
        covered = end;
    }
    leaf(&mut entries, covered, text_size);
    let mut bytes = Vec::with_capacity(entries.len() * 8);
    let mut xdata: Vec<u8> = Vec::new();
    let (mut info_slots, mut xdata_slots) = (Vec::new(), Vec::new());
    for (begin, data) in entries {
        bytes.extend_from_slice(&(text_rva + begin).to_le_bytes());
        let word = match data {
            Data::Packed(word) => word,
            Data::Info(off) => {
                info_slots.push((bytes.len(), off));
                0
            }
            Data::Xdata(x) => {
                xdata_slots.push(bytes.len());
                let offset = xdata.len() as u32;
                xdata.extend_from_slice(&x);
                offset
            }
        };
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    Ok(Pdata {
        bytes,
        info_slots,
        xdata,
        xdata_slots,
    })
}

impl Seh<'_> {
    /// The handler RVA and the scope table that follow the unwind codes of
    /// the function at `func`, or nothing for a function without regions:
    /// Count, then per row Begin, End, HandlerAddress -- the filter or
    /// `__finally` funclet, or 1 for the constant filter
    /// EXCEPTION_EXECUTE_HANDLER -- and JumpTarget, 0 for a `__finally`, all
    /// RVAs. With them the x64 UNW_FLAG_EHANDLER (1) when a row has a
    /// target and UNW_FLAG_UHANDLER (2) when one has none.
    fn language_data(&self, func: u32, body: u32) -> Option<(u8, Vec<u8>)> {
        let rows: Vec<&super::super::SehRow> =
            self.rows.iter().filter(|r| r.func == func).collect();
        if rows.is_empty() {
            return None;
        }
        let mut out = Vec::with_capacity(8 + 16 * rows.len());
        out.extend((body + self.handler).to_le_bytes());
        out.extend((rows.len() as u32).to_le_bytes());
        let mut flags = 0;
        for r in rows {
            flags |= if r.target.is_some() { 1 } else { 2 };
            let handler = r.handler.map_or(1, |f| body + f);
            let target = r.target.map_or(0, |t| body + t);
            for field in [body + r.begin, body + r.end, handler, target] {
                out.extend(field.to_le_bytes());
            }
        }
        Some((flags, out))
    }
}
