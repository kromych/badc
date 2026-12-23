use super::*;

/// Placeholder for a `$LABEL` immediate: outside the signed-byte range, so
/// form selection takes the 32-bit immediate field the relocation needs, and
/// distinctive enough to confirm the field landed at the end of the encoding.
const ABS_LABEL_PLACEHOLDER: i64 = 0x1234_5678;
const ABS_LABEL_PLACEHOLDER_BYTES: [u8; 4] = (ABS_LABEL_PLACEHOLDER as u32).to_le_bytes();

/// Block-target branch context for an `asm goto` statement. A `%lK`
/// reference leaves the statement, so it must run the register-restore
/// sequence first; each referenced label gets a local trampoline
/// (restore + jump) whose final jump rides the enclosing function's
/// `BranchFixup` machinery to the target block. A section field
/// publishing the label's address takes the trampoline as well, so a
/// branch patched in at run time restores what the template's own does.
pub(super) struct AsmGotoCtx<'a> {
    /// `jump_tables` row: `[fall_through, label targets...]`.
    pub(super) row: &'a [super::super::ir::BlockId],
    pub(super) branch_fixups: &'a mut alloc::vec::Vec<BranchFixup>,
    pub(super) branch_short: &'a [bool],
}

/// Access width of a template memory operand. A memory reference carries no
/// width of its own: a `%N` size modifier wins, else the AT&T size suffix,
/// else a GP register operand of the same instruction but a shift's count,
/// `%cl`, else the one width the catalog gives the instruction's memory
/// operand. `None` leaves the choice to the caller's default.
fn asm_mem_size(
    modifier: Option<super::super::ir::AsmRegSize>,
    insn: &super::asm::AsmInsn,
    operands: &[super::super::ir::AsmOperand],
    op_reg: &[Option<u8>],
) -> Option<super::super::ir::AsmRegSize> {
    use super::super::ir::{AsmConstraint, AsmRegSize};
    use super::asm::AsmOpnd;
    let counted = super::asm::shifts_by_count(insn.mnemonic) && insn.operands.len() > 1;
    let sizing = &insn.operands[usize::from(counted)..];
    modifier
        .or(insn.suffix)
        .or_else(|| {
            sizing.iter().find_map(|o| match *o {
                AsmOpnd::Reg { reg, size } if reg < super::asm::XMM_BASE => Some(size),
                AsmOpnd::HighReg(_) | AsmOpnd::HighRef(_) => Some(AsmRegSize::Byte),
                AsmOpnd::Ref { idx, size }
                    if op_reg.get(idx as usize).copied().flatten().is_some()
                        && !matches!(
                            operands[idx as usize].constraint,
                            AsmConstraint::Fp | AsmConstraint::Mem
                        ) =>
                {
                    Some(size.unwrap_or(AsmRegSize::from_width(operands[idx as usize].width)))
                }
                _ => None,
            })
        })
        .or_else(|| match insn.mnemonic {
            super::asm::Mnemonic::Table(name) => {
                super::table::sole_memory_width(name).map(AsmRegSize::from_width)
            }
            _ => None,
        })
}

/// The width of a memory operand nothing in the instruction sizes, as
/// [`super::table::unsized_memory_width`] gives it under `mode`.
fn unsized_mem_size(
    insn: &super::asm::AsmInsn,
    mode: super::table::Mode,
) -> Option<super::super::ir::AsmRegSize> {
    super::asm::table_name(insn.mnemonic)
        .and_then(|name| super::table::unsized_memory_width(name, mode))
        .map(super::super::ir::AsmRegSize::from_width)
}

/// The warning for an instruction encoded at a default width: it has a
/// memory operand its operation takes in more than one width, and neither
/// a suffix nor a register operand (`sized`) picks one.
fn defaulted_width_warning(
    insn: &super::asm::AsmInsn,
    ops: &[super::asm::Concrete],
    sized: bool,
    mode: super::table::Mode,
) -> Option<alloc::string::String> {
    use super::asm::{Concrete, MemRm, Mnemonic};
    if !ops.iter().any(|o| MemRm::of(o).is_some()) {
        return None;
    }
    let (name, form) = match insn.mnemonic {
        Mnemonic::X87 { op, width: None } => (op.name, op.defaulted_form()?),
        Mnemonic::X87 { .. } => return None,
        // The accumulator operand sizes a string operation; `(%dx)` does not.
        Mnemonic::StringOp { opcode, opw: 0, .. } => {
            if ops
                .iter()
                .any(|o| matches!(o, Concrete::Reg { reg: 0, .. }))
            {
                return None;
            }
            let name = super::asm::string_op_name(opcode)?;
            (name, alloc::format!("{name}l"))
        }
        m => {
            let name = super::asm::table_name(m)?;
            if sized || insn.suffix.is_some() || !super::table::memory_width_is_defaulted(name) {
                return None;
            }
            let suffix = match mode.opsize() {
                2 => 'w',
                8 => 'q',
                _ => 'l',
            };
            (name, alloc::format!("{name}{suffix}"))
        }
    };
    Some(alloc::format!(
        "no suffix or register operand sizes the memory operand of `{name}`; encoded as `{form}`"
    ))
}

/// RIP-relative target of an inline-asm `%a` address operand: an
/// `i`-class operand naming a link-time data address (`&global`,
/// optionally offset by a constant).
enum AsmRipSym {
    /// Cross-TU global: `offset` is the constant byte offset added to the
    /// named symbol.
    Extern {
        name: alloc::string::String,
        offset: i64,
    },
    /// Global defined in this unit: `data_offset` is its byte offset in the
    /// merged data segment.
    Local { data_offset: i64 },
    /// Function defined in this unit, named by its entry PC. Resolved
    /// through the same channel as an `Inst::ImmCode` function-pointer
    /// literal, so the reference reaches the function's own body.
    Text { ent_pc: usize },
}

/// Resolve an inline-asm `%a` / `%c` address operand to a RIP-relative
/// relocation target. `arg` is the operand's SSA value-id; the accepted
/// shape is a C99 6.6p9 address constant -- the address of a static-storage
/// object or of a function, plus a constant byte offset. Returns `None`
/// when the operand is not a link-time address.
fn asm_riprel_target(
    func: &FunctionSsa,
    name2entpc: &alloc::collections::BTreeMap<alloc::string::String, usize>,
    extern_data_names: &alloc::collections::BTreeMap<u32, alloc::string::String>,
    extern_code_names: &alloc::collections::BTreeMap<u32, alloc::string::String>,
    arg: u32,
) -> Option<AsmRipSym> {
    use crate::badc_codegen::asm::{asm_operand_code_base, asm_operand_data_target};
    if let Some((target, addend)) =
        asm_operand_data_target(func, arg, &|v| extern_data_names.get(&v).cloned())
    {
        use crate::badc_codegen::asm::AsmSectionTarget;
        return Some(match target {
            AsmSectionTarget::Symbol(name) => AsmRipSym::Extern {
                name,
                offset: addend,
            },
            AsmSectionTarget::Data(off) => AsmRipSym::Local {
                data_offset: off as i64,
            },
            _ => return None,
        });
    }
    let (base_vid, ent_pc, offset) = asm_operand_code_base(func, arg)?;
    // `name2entpc` holds the unit's own definitions. One of them takes the
    // entry-PC channel, which reaches the emitted body; every other name is
    // cross-TU and relocates by name. The in-unit channel names the entry,
    // so a byte offset into the body has nowhere to ride.
    if name2entpc.values().any(|&pc| pc == ent_pc) {
        return (offset == 0).then_some(AsmRipSym::Text { ent_pc });
    }
    extern_code_names
        .get(&base_vid)
        .map(|name| AsmRipSym::Extern {
            name: name.clone(),
            offset,
        })
}

/// Byte offset within `body` of the disp32 field of its symbolic
/// RIP-relative operand, and the count of bytes trailing the field (an
/// immediate). Re-encodes with a distinct displacement in that operand,
/// keeping its form; exactly the field's four bytes differ.
fn riprel_field(
    body: &[u8],
    concrete: &[super::asm::Concrete],
    addr: u8,
    insn: &super::asm::AsmInsn,
) -> Option<(usize, usize)> {
    let idx = concrete
        .iter()
        .position(|c| matches!(c, super::asm::Concrete::RipRel { .. }))?;
    let super::asm::Concrete::RipRel { size, .. } = concrete[idx] else {
        return None;
    };
    let mut probe = concrete.to_vec();
    probe[idx] = super::asm::Concrete::RipRel {
        disp: RIPREL_PROBE_DISP,
        size,
    };
    let mut probe_bytes = alloc::vec::Vec::new();
    super::asm::encode(&mut probe_bytes, addr, insn.mnemonic, insn.suffix, &probe).ok()?;
    let (field, width) = differing_run(body, &probe_bytes)?;
    (width == 4).then(|| (field, body.len() - field - 4))
}

/// Encode the replacement instructions of an executable inline-asm section
/// (`.pushsection <name>,"ax"`) to bytes and relocations,
/// each `Code` item becoming `CodeBytes`. Only a direct `call` / `jmp` to a
/// symbol, a `jmp` / `jcc` to an `asm goto` label (via `goto_block`) and
/// self-contained instructions assemble; a replacement referencing a
/// register operand or a memory location is rejected.
fn encode_x86_asm_section_code(
    blocks: &mut [crate::badc_codegen::asm::AsmSectionBlock],
    func: &FunctionSsa,
    args: &[u32],
    name2entpc: &alloc::collections::BTreeMap<alloc::string::String, usize>,
    extern_data_names: &alloc::collections::BTreeMap<u32, alloc::string::String>,
    extern_code_names: &alloc::collections::BTreeMap<u32, alloc::string::String>,
    goto_block: &dyn Fn(u8) -> Option<u32>,
    op_reg: &[Option<u8>],
    operands: &[super::super::ir::AsmOperand],
    basic: bool,
) -> Result<alloc::vec::Vec<crate::badc_codegen::asm::AsmError>, crate::badc_codegen::asm::AsmErrors>
{
    use super::super::ir::Inst;
    use crate::badc_codegen::asm::AsmSectionTarget;
    // A same-TU function operand is an `ImmCode` whose ent_pc reverses to its
    // name here; a cross-TU one carries its name in `extern_code_names`. The
    // reverse map is over the unit's functions: built for a statement that
    // has such an operand.
    let entpc2name = core::cell::OnceCell::new();
    let function_named = |pc: usize| -> Option<&str> {
        let by_pc = entpc2name.get_or_init(|| {
            let mut by_pc = alloc::collections::BTreeMap::new();
            for (n, &pc) in name2entpc {
                by_pc.entry(pc).or_insert(n.as_str());
            }
            by_pc
        });
        by_pc.get(&pc).copied()
    };
    let operand_target = |idx: u8| -> Option<AsmSectionTarget> {
        let arg = *args.get(idx as usize)?;
        if let Some(name) = extern_code_names.get(&arg) {
            return Some(AsmSectionTarget::Symbol(name.clone()));
        }
        match func.insts.get(arg as usize) {
            Some(Inst::ImmCode(pc)) => function_named(*pc)
                .map(|n| AsmSectionTarget::Symbol(alloc::string::String::from(n))),
            _ => crate::badc_codegen::asm::asm_operand_data_target(func, arg, &|v| {
                extern_data_names.get(&v).cloned()
            })
            .map(|(t, _)| t),
        }
    };
    // A `%N` naming an `i`-class operand with a compile-time constant.
    let imm_of = |idx: u8| -> Option<i64> {
        crate::badc_codegen::asm::asm_operand_const(func, *args.get(idx as usize)?)
    };
    let form = |idx: u8| -> alloc::string::String {
        args.get(idx as usize).map_or_else(
            || alloc::string::String::from("past the operand list"),
            |&a| crate::badc_codegen::asm::asm_operand_form(func, a),
        )
    };
    // A `%a[N]` operand naming a link-time data address (`&global`): its reloc
    // target and the constant byte offset added to it.
    let addr_of = |idx: u8| -> Option<(AsmSectionTarget, i64)> {
        let arg = *args.get(idx as usize)?;
        crate::badc_codegen::asm::asm_operand_data_target(func, arg, &|v| {
            extern_data_names.get(&v).cloned()
        })
    };
    let mut mode = super::table::Mode::Bits64;
    let mut fold = crate::badc_codegen::asm::AsmParseFold::default();
    let mut errors = alloc::vec::Vec::new();
    for b in blocks.iter_mut() {
        fold.enter_block(&*b);
        for li in b.items.iter_mut() {
            let f = |e: &str| fold.fold(e, &imm_of);
            let refs = SectionOperandRefs {
                op_reg,
                operands,
                imm_of: &imm_of,
                addr_of: &addr_of,
                form: &form,
                fold: &f,
                file_scope: basic,
            };
            crate::badc_codegen::asm::encode_code_item(
                &mut li.item,
                li.line,
                &mut errors,
                |text| {
                    encode_one_x86_section_insn(text, &mut mode, &operand_target, goto_block, &refs)
                },
            );
            note_x86_align_mode(&mut li.item, mode);
            fold.note_item(&li.item, &imm_of);
        }
    }
    crate::badc_codegen::asm::AsmErrors::split(errors)
}

/// Encode a file-scope inline-asm section's instructions with an empty
/// operand context: no numbered operands, `asm goto` labels or register
/// assignments. The `.code16` / `.code32` / `.code64` state is a property
/// of the assembler's input stream, so it carries across sections in walk
/// order.
pub(crate) fn encode_x86_file_asm_section_code(
    blocks: &mut [crate::badc_codegen::asm::AsmSectionBlock],
    class: crate::badc_codegen::ElfClass,
) -> Result<alloc::vec::Vec<crate::badc_codegen::asm::AsmError>, crate::badc_codegen::asm::AsmErrors>
{
    use crate::badc_codegen::asm::{AsmError, AsmSectionItem, AsmSectionTarget, encode_code_item};
    let operand_target = |_: u8| -> Option<AsmSectionTarget> { None };
    let goto_block = |_: u8| -> Option<u32> { None };
    let imm_of = |_: u8| -> Option<i64> { None };
    let addr_of = |_: u8| -> Option<(AsmSectionTarget, i64)> { None };
    let form = |_: u8| alloc::string::String::from("not an operand of this statement");
    let mut mode = if class.is32() {
        super::table::Mode::Bits32
    } else {
        super::table::Mode::Bits64
    };
    // Inside a deferred `.rept` nothing folds: the count, and with it every
    // offset the body's copies take, is settled by the layout.
    fn encode_rept(
        items: &mut [crate::badc_codegen::asm::AsmSectionItem],
        line: u32,
        errors: &mut alloc::vec::Vec<AsmError>,
        mode: &mut super::table::Mode,
        operand_target: &dyn Fn(u8) -> Option<crate::badc_codegen::asm::AsmSectionTarget>,
        goto_block: &dyn Fn(u8) -> Option<u32>,
        refs: &SectionOperandRefs<'_>,
    ) {
        use crate::badc_codegen::asm::AsmSectionItem;
        for it in items {
            if let AsmSectionItem::Rept { items, .. } = it {
                encode_rept(items, line, errors, mode, operand_target, goto_block, refs);
            }
            encode_code_item(it, line, errors, |text| {
                encode_one_x86_section_insn(text, mode, operand_target, goto_block, refs)
            });
            note_x86_align_mode(it, *mode);
        }
    }
    let mut fold = crate::badc_codegen::asm::AsmParseFold::default();
    let mut errors = alloc::vec::Vec::new();
    for b in blocks.iter_mut() {
        fold.enter_block(&*b);
        for li in b.items.iter_mut() {
            if let AsmSectionItem::Rept { items, .. } = &mut li.item {
                let none = |_: &str| None;
                let refs = SectionOperandRefs {
                    op_reg: &[],
                    operands: &[],
                    imm_of: &imm_of,
                    addr_of: &addr_of,
                    form: &form,
                    fold: &none,
                    file_scope: true,
                };
                encode_rept(
                    items,
                    li.line,
                    &mut errors,
                    &mut mode,
                    &operand_target,
                    &goto_block,
                    &refs,
                );
            }
            let f = |e: &str| fold.fold(e, &imm_of);
            let refs = SectionOperandRefs {
                op_reg: &[],
                operands: &[],
                imm_of: &imm_of,
                addr_of: &addr_of,
                form: &form,
                fold: &f,
                file_scope: true,
            };
            encode_code_item(&mut li.item, li.line, &mut errors, |text| {
                encode_one_x86_section_insn(text, &mut mode, &operand_target, &goto_block, &refs)
            });
            note_x86_align_mode(&mut li.item, mode);
            fold.note_item(&li.item, &imm_of);
        }
    }
    crate::badc_codegen::asm::AsmErrors::split(errors)
}

/// Record on an alignment directive the encoding mode it stands in, which
/// selects the no-op forms its default fill takes.
fn note_x86_align_mode(
    item: &mut crate::badc_codegen::asm::AsmSectionItem,
    mode: super::table::Mode,
) {
    if let crate::badc_codegen::asm::AsmSectionItem::Align { nops, .. } = item {
        *nops = if mode == super::table::Mode::Bits16 {
            crate::badc_codegen::asm::AlignNops::X86Bits16
        } else {
            crate::badc_codegen::asm::AlignNops::X86
        };
    }
}

/// Opcode of a branch whose displacement field is rel8 only.
pub(crate) fn short_branch_opcode(mnem: &str) -> Option<u8> {
    Some(match mnem {
        "loopne" | "loopnz" => 0xE0,
        "loope" | "loopz" => 0xE1,
        "loop" => 0xE2,
        "jrcxz" | "jecxz" | "jcxz" => 0xE3,
        _ => return None,
    })
}

/// Address-size prefix of an `E3 rel8` branch. The counter the name spells is
/// the instruction's address size: the mode's default takes no prefix, the
/// mode's other address size takes `67`, and a width the mode cannot address
/// has no encoding.
fn e3_branch_prefix(
    mnem: &str,
    mode: super::table::Mode,
) -> Result<Option<u8>, alloc::string::String> {
    let width: u8 = match mnem {
        "jcxz" => 2,
        "jecxz" => 4,
        "jrcxz" => 8,
        _ => return Ok(None),
    };
    let dflt = mode.addrsize();
    let alt = if dflt == 2 { 4 } else { dflt / 2 };
    if width == dflt {
        Ok(None)
    } else if width == alt {
        Ok(Some(0x67))
    } else {
        Err(alloc::format!(
            "inline asm: `{mnem}` does not encode in {}-bit mode",
            dflt * 8
        ))
    }
}

/// A branch target's section target: a bare name resolves through the label,
/// section and `.set` maps; an expression over them (`jmp sym + 4`) is valued
/// where the section materializes.
fn branch_section_target(text: &str) -> crate::badc_codegen::asm::AsmSectionTarget {
    use crate::badc_codegen::asm::{AsmSectionTarget, parse_asm_symbol};
    if let Some(sym) = parse_asm_symbol(text) {
        AsmSectionTarget::Symbol(sym)
    } else {
        AsmSectionTarget::Expr(alloc::string::String::from(text))
    }
}

/// The `rel8` encoding of a direct branch: `EB` for `jmp`, `70+cc` for a
/// `jcc`, taken whenever the target is a label of the branch's own section
/// within a signed-byte displacement, in every code-size mode; the
/// layout makes that choice, so both forms are handed to it. A `call` has no
/// short form.
fn short_branch_form(
    opcode: u8,
    target: &crate::badc_codegen::asm::AsmSectionTarget,
) -> crate::badc_codegen::asm::AsmShortBranch {
    use crate::badc_codegen::asm::{AsmRelocKind, AsmSectionReloc, AsmShortBranch};
    AsmShortBranch {
        bytes: alloc::vec![opcode, 0],
        reloc: AsmSectionReloc {
            offset: 1,
            width: 1,
            kind: AsmRelocKind::JumpRel,
            pcrel: true,
            branch: false,
            signed: false,
            target: target.clone(),
            addend: -1,
        },
    }
}

/// Legacy prefixes in the order segment, address size, operand size, then
/// repeat / lock. `body` carries the size prefixes at its front and `pending`
/// the bytes prefix statements deposited. Returns the count of `body` bytes
/// taken; the rest is the caller's to append.
fn push_legacy_prefixes(
    out: &mut alloc::vec::Vec<u8>,
    body: &[u8],
    seg: Option<u8>,
    pending: &[u8],
) -> usize {
    let is_seg = |b: u8| matches!(b, 0x26 | 0x2E | 0x36 | 0x3E | 0x64 | 0x65);
    let sizes = body.iter().take_while(|b| matches!(b, 0x66 | 0x67)).count();
    out.extend(seg);
    out.extend(pending.iter().copied().filter(|&b| is_seg(b)));
    out.extend_from_slice(&body[..sizes]);
    out.extend(pending.iter().copied().filter(|&b| !is_seg(b)));
    sizes
}

/// Byte width of a near-branch displacement and whether the operand-size
/// prefix selects it. The displacement follows the operand size, which is 32
/// in long and 32-bit modes and 16 in 16-bit mode; an AT&T size suffix
/// (`calll` in a `.code16` stub) names the other one.
fn branch_rel_width(
    mode: super::table::Mode,
    suffix: Option<super::super::ir::AsmRegSize>,
) -> (u8, bool) {
    let dflt: u8 = if mode == super::table::Mode::Bits16 {
        2
    } else {
        4
    };
    let want = match suffix.map(|s| s.bytes()) {
        Some(2) => 2,
        Some(4) => 4,
        _ => dflt,
    };
    (want, want != dflt)
}

/// Template-operand resolution for a replacement instruction: the register
/// assignments, `i`-class constant immediates, and link-time data addresses
/// (`%a`) its operand references resolve through. Built by
/// `encode_x86_asm_section_code` from the enclosing statement's operand list.
struct SectionOperandRefs<'a> {
    op_reg: &'a [Option<u8>],
    operands: &'a [super::super::ir::AsmOperand],
    imm_of: &'a dyn Fn(u8) -> Option<i64>,
    addr_of: &'a dyn Fn(u8) -> Option<(crate::badc_codegen::asm::AsmSectionTarget, i64)>,
    /// The form of an operand that is neither a register nor a constant.
    form: &'a dyn Fn(u8) -> alloc::string::String,
    /// The value an operand expression already has at this point of the
    /// stream, when the walk's [`AsmParseFold`](crate::badc_codegen::asm::AsmParseFold) can prove it is a constant.
    /// A folded immediate or displacement encodes as a literal, taking the
    /// narrow field.
    fold: &'a dyn Fn(&str) -> Option<i64>,
    /// File-scope / `.S`-unit text is basic asm, where `%kN` is an opmask
    /// register; an extended-asm statement's section text keeps the
    /// `%k<N>` operand-modifier reading.
    file_scope: bool,
}

/// Encode one replacement instruction to a `CodeBytes` item: a direct
/// `call` / `jmp` to a symbol as `E8` / `E9` with a `PLT32` relocation
/// (addend -4), a `jmp` / `jcc` to an `asm goto` label with a `PC32`
/// relocation to the label's block, otherwise the operands resolved to
/// registers, immediates and memory references, a `%a[N]` link-time
/// address becoming a RIP-relative reference with a `PC32` relocation.
fn encode_one_x86_section_insn(
    text: &str,
    mode: &mut super::table::Mode,
    operand_target: &dyn Fn(u8) -> Option<crate::badc_codegen::asm::AsmSectionTarget>,
    goto_block: &dyn Fn(u8) -> Option<u32>,
    refs: &SectionOperandRefs<'_>,
) -> Result<crate::badc_codegen::asm::Encoded, alloc::string::String> {
    use super::asm::{AsmOpnd, Mnemonic};
    use crate::badc_codegen::asm::AsmSectionItem;
    // An encoding-mode directive sets the state the rest of the stream
    // assembles under and deposits no bytes.
    if let Some(m) = match text {
        ".code16" => Some(super::table::Mode::Bits16),
        ".code32" => Some(super::table::Mode::Bits32),
        ".code64" => Some(super::table::Mode::Bits64),
        _ => None,
    } {
        *mode = m;
        return Ok(AsmSectionItem::CodeBytes {
            bytes: alloc::vec::Vec::new(),
            relocs: alloc::vec::Vec::new(),
            short: None,
        }
        .into());
    }
    let mode = *mode;
    let insns = if refs.file_scope {
        super::asm::parse_file_template(text.as_bytes())
    } else {
        super::asm::parse_template(text.as_bytes())
    }?;
    // Each leading `lock` / `rep` / segment prefix parses as its own entry and
    // rides in front of the instruction's bytes. A prefix statement standing
    // alone is the instruction, so the run stops one short of the end.
    let prefix: alloc::vec::Vec<u8> = insns
        .split_last()
        .map_or(&[][..], |(_, head)| head)
        .iter()
        .map_while(|i| match i.mnemonic {
            Mnemonic::Prefix(b) => Some(b),
            _ => None,
        })
        .collect();
    let [insn] = &insns[prefix.len()..] else {
        return Err(alloc::string::String::from(
            "inline asm: more than one instruction",
        ));
    };
    let si = SectionInsn {
        mode,
        insn,
        prefix: &prefix,
        mnem: match insn.mnemonic {
            Mnemonic::Table(n) => n,
            _ => "",
        },
        refs,
    };
    // REX is a 64-bit-mode prefix; the other modes read the byte as an
    // instruction, so it is refused there.
    if mode != super::table::Mode::Bits64
        && (insn.rex.is_some()
            || matches!(insn.mnemonic, Mnemonic::Prefix(b) if (0x40..=0x4F).contains(&b)))
    {
        return Err(si.err("a `rex` prefix outside 64-bit mode"));
    }
    // A prefixed branch or symbol push has no meaning; the prefix applies
    // on the general operand path below. The direct-branch forms are built
    // by hand and carry neither prefix byte, so one on them would be
    // dropped rather than encoded.
    if (!prefix.is_empty() || insn.rex.is_some())
        && (matches!(
            insn.operands.first(),
            Some(AsmOpnd::GotoLabel(_) | AsmOpnd::ImmSym { .. } | AsmOpnd::Label { .. })
        ) || (!insn.sym_exprs.is_empty() && insn.operands.is_empty()))
    {
        return Err(si.err("prefix on a branch"));
    }
    if let Some(item) = si.goto_branch(goto_block)? {
        return Ok(item.into());
    }
    if let Some(item) = si.short_branch()? {
        return Ok(item.into());
    }
    if let Some(item) = si.direct_branch(operand_target)? {
        return Ok(item.into());
    }
    let ops = si.resolve_operands()?;
    let sized = asm_mem_size(None, insn, refs.operands, refs.op_reg).is_some();
    let warning = defaulted_width_warning(insn, &ops.concrete, sized, mode);
    Ok(crate::badc_codegen::asm::Encoded {
        item: si.encode(ops)?,
        warning,
    })
}

/// One replacement instruction of a section, parsed, with the mode it
/// assembles under.
struct SectionInsn<'a> {
    mode: super::table::Mode,
    insn: &'a super::asm::AsmInsn,
    prefix: &'a [u8],
    /// The catalog mnemonic, empty for the other mnemonic kinds.
    mnem: &'a str,
    refs: &'a SectionOperandRefs<'a>,
}

/// The operands of a replacement instruction resolved for encoding.
struct SectionOperands {
    concrete: alloc::vec::Vec<super::asm::Concrete>,
    /// A symbolic disp32 operand: its reloc target, the symbol addend, the
    /// operand's index in `concrete`, and whether the reference is
    /// PC-relative (a RIP-relative `%a` / `%c`) or absolute (a no-base
    /// scaled-index `sym(,%index,scale)`). At most one per instruction.
    sym_disp: Option<(crate::badc_codegen::asm::AsmSectionTarget, i64, usize, bool)>,
    /// A `$symbol` immediate: its reloc target, the symbol addend, and the
    /// operand's index in `concrete`. At most one per instruction.
    sym_imm: Option<(crate::badc_codegen::asm::AsmSectionTarget, i64, usize)>,
    /// A `__seg_gs` / `__seg_fs` memory operand's segment override; a
    /// template `%%gs:` rides `insn.seg` instead, and the two never conflict.
    operand_seg: Option<u8>,
}

impl SectionInsn<'_> {
    fn err(&self, what: &str) -> alloc::string::String {
        alloc::format!("inline asm: {what}")
    }

    /// A jmp / jcc to an `asm goto` label (`%lK`), as `jmp %l[t_no]` in a
    /// pushed executable section: the rel32 form with a `PC32` relocation
    /// deferred as `TextBlock` and rewritten to the block's text offset after
    /// layout, as a cross-section branch (addend -4).
    fn goto_branch(
        &self,
        goto_block: &dyn Fn(u8) -> Option<u32>,
    ) -> Result<Option<crate::badc_codegen::asm::AsmSectionItem>, alloc::string::String> {
        use crate::badc_codegen::asm::{
            AsmRelocKind, AsmSectionItem, AsmSectionReloc, AsmSectionTarget,
        };
        let Some(&super::asm::AsmOpnd::GotoLabel(k)) = self.insn.operands.first() else {
            return Ok(None);
        };
        let cc = jcc_cond(self.mnem);
        if cc.is_none() && !matches!(self.mnem, "jmp" | "jmpq") {
            return Err(self.err("label operand on a non-jump"));
        }
        let bid = goto_block(k)
            .ok_or_else(|| self.err(&alloc::format!("`%l{k}` names no `asm goto` label")))?;
        let mut bytes = CodeBuf::default();
        let offset = match cc {
            Some(cc) => {
                super::encode::emit_jcc_rel32(&mut bytes, cc, 0);
                2
            }
            None => {
                super::encode::emit_jmp_rel32(&mut bytes, 0);
                1
            }
        };
        let reloc = AsmSectionReloc {
            offset,
            width: 4,
            kind: AsmRelocKind::Data,
            pcrel: true,
            branch: false,
            signed: false,
            target: AsmSectionTarget::TextBlock(bid),
            addend: -4,
        };
        Ok(Some(AsmSectionItem::CodeBytes {
            bytes: bytes.into_bytes(),
            relocs: alloc::vec![reloc],
            short: None,
        }))
    }

    /// The count- and rcx-conditional branches take a rel8 field only, so
    /// a label target resolves to a one-byte displacement rather than the
    /// mode-width one the other branches take.
    fn short_branch(
        &self,
    ) -> Result<Option<crate::badc_codegen::asm::AsmSectionItem>, alloc::string::String> {
        use crate::badc_codegen::asm::{
            AsmRelocKind, AsmSectionItem, AsmSectionReloc, AsmSectionTarget,
        };
        let Some(op) = short_branch_opcode(self.mnem) else {
            return Ok(None);
        };
        let prefix = e3_branch_prefix(self.mnem, self.mode)?;
        let target = if let Some(&super::asm::AsmOpnd::Label { num, forward }) =
            self.insn.operands.first()
        {
            Some(AsmSectionTarget::Symbol(local_label_name(num, forward)))
        } else {
            self.insn
                .sym_exprs
                .first()
                .filter(|n| self.insn.operands.is_empty() && !n.contains('%'))
                .map(|t| branch_section_target(t))
        };
        if let Some(target) = target {
            let mut bytes = alloc::vec::Vec::new();
            bytes.extend(prefix);
            bytes.extend([op, 0]);
            return Ok(Some(AsmSectionItem::CodeBytes {
                relocs: alloc::vec![AsmSectionReloc {
                    offset: bytes.len() as u32 - 1,
                    width: 1,
                    // Not `JumpRel`: these have no wider form, so they are
                    // fixed up rather than relaxed, and a global target keeps
                    // its relocation as for `call`.
                    kind: AsmRelocKind::Data,
                    pcrel: true,
                    branch: false,
                    signed: false,
                    target,
                    addend: -1,
                }],
                bytes,
                short: None,
            }));
        }
        // `jcxz` / `jecxz` have no catalog row to fall back to.
        if matches!(self.mnem, "jcxz" | "jecxz") {
            return Err(alloc::format!(
                "inline asm: `{}` takes a label target",
                self.mnem
            ));
        }
        Ok(None)
    }

    /// A `call` / `jmp` / `jcc` to a symbol or a numeric label: the mode-width
    /// rel form with a branch relocation the writer resolves against the
    /// label's symbol (a same-section target patches at materialize time). An
    /// indirect target encodes on the operand path.
    fn direct_branch(
        &self,
        operand_target: &dyn Fn(u8) -> Option<crate::badc_codegen::asm::AsmSectionTarget>,
    ) -> Result<Option<crate::badc_codegen::asm::AsmSectionItem>, alloc::string::String> {
        use super::asm::AsmOpnd;
        use crate::badc_codegen::asm::{AsmRelocKind, AsmSectionTarget};
        let insn = self.insn;
        let is_call = self.mnem.starts_with("call");
        let is_jmp = matches!(self.mnem, "jmp" | "jmpq");
        // XBEGIN's operand is the abort handler, a relative target too.
        let is_xbegin = self.mnem == "xbegin";
        let cc = jcc_cond(self.mnem);
        if !is_call && !is_jmp && !is_xbegin && cc.is_none() {
            return Ok(None);
        }
        // A bare-symbol target carries no operands; `@PLT` names the PLT
        // slot a long-mode branch to a symbol takes anyway.
        let mut plt = false;
        let target = if let Some(name) = insn.sym_exprs.first().filter(|_| insn.operands.is_empty())
        {
            if name.contains('%') {
                let what = if cc.is_some() { "branch" } else { "call" };
                return Err(self.err(&alloc::format!("{what} target embeds an operand")));
            }
            let name = match crate::badc_codegen::asm::split_reloc_op(name) {
                Some((bare, crate::badc_codegen::asm::AsmRelocOp::Plt)) => {
                    plt = true;
                    bare
                }
                Some(_) => return Err(self.err("branch through a relocation other than `@PLT`")),
                None => name.clone(),
            };
            Some(branch_section_target(&name))
        } else if let Some(&AsmOpnd::RefConst { idx, .. }) = insn.operands.first()
            && cc.is_none()
        {
            Some(operand_target(idx).ok_or_else(|| self.err("call target is not a symbol"))?)
        } else if let Some(&AsmOpnd::Label { num, forward }) = insn.operands.first() {
            // A numeric-label target resolves at materialize time against
            // this statement's section labels.
            Some(AsmSectionTarget::Symbol(local_label_name(num, forward)))
        } else {
            None
        };
        let Some(target) = target else {
            return Ok(None);
        };
        use super::table::Mnem;
        let mut item = match cc {
            Some(cc) => self.rel_branch(cc.mnem()[2], AsmRelocKind::JumpRel, target),
            None if is_call => self.rel_branch(Mnem::Call, AsmRelocKind::Data, target),
            None if is_xbegin => self.rel_branch(Mnem::Xbegin, AsmRelocKind::JumpRel, target),
            None => self.rel_branch(Mnem::Jmp, AsmRelocKind::JumpRel, target),
        };
        if let crate::badc_codegen::asm::AsmSectionItem::CodeBytes { relocs, short, .. } = &mut item
            && plt
        {
            relocs.iter_mut().for_each(|r| r.branch = true);
            if let Some(s) = short {
                s.reloc.branch = true;
            }
        }
        // An abort handler is code the displacement reaches, not a function
        // entry a PLT slot stands in for.
        if let crate::badc_codegen::asm::AsmSectionItem::CodeBytes { relocs, .. } = &mut item
            && is_xbegin
            && !plt
        {
            relocs.iter_mut().for_each(|r| r.branch = false);
        }
        Ok(Some(item))
    }

    /// The direct branch `m` in its mode-width rel form with a relocation to
    /// `target`, and its rel8 form, when it has one, for the section
    /// relaxation to substitute.
    fn rel_branch(
        &self,
        m: super::table::Mnem,
        kind: crate::badc_codegen::asm::AsmRelocKind,
        target: crate::badc_codegen::asm::AsmSectionTarget,
    ) -> crate::badc_codegen::asm::AsmSectionItem {
        use crate::badc_codegen::asm::{AsmSectionItem, AsmSectionReloc};
        let (rel, prefixed) = branch_rel_width(self.mode, self.insn.suffix);
        let mut bytes = alloc::vec::Vec::new();
        if prefixed {
            bytes.push(0x66);
        }
        let opcode = super::table::rel_opcode(m, false).expect("a direct-branch form");
        bytes.extend_from_slice(opcode.as_slice());
        let offset = bytes.len() as u32;
        bytes.resize(bytes.len() + rel as usize, 0);
        let reloc = AsmSectionReloc {
            offset,
            width: rel,
            kind,
            pcrel: true,
            // Only long mode reaches a call target through a PLT slot.
            branch: self.mode == super::table::Mode::Bits64,
            signed: false,
            target,
            addend: -(rel as i64),
        };
        let short = super::table::rel_opcode(m, true)
            .filter(|_| !prefixed && !self.insn.disp32)
            .map(|op| short_branch_form(op.as_slice()[0], &reloc.target));
        AsmSectionItem::CodeBytes {
            bytes,
            relocs: alloc::vec![reloc],
            short,
        }
    }

    /// The access width of a memory reference with no width of its own: the
    /// mode's default operand size, which the near-branch and stack group
    /// promotes to 64 bits in long mode and leaves at 32 or 16 outside it.
    fn mem_size(&self) -> super::super::ir::AsmRegSize {
        use super::super::ir::AsmRegSize;
        asm_mem_size(None, self.insn, self.refs.operands, self.refs.op_reg)
            .or_else(|| unsized_mem_size(self.insn, self.mode))
            .unwrap_or(AsmRegSize::from_width(self.mode.stack_opsize()))
    }

    /// A template operand's register, or its `i`-class constant.
    fn reg_of(
        &self,
        idx: u8,
        modifier: Option<super::super::ir::AsmRegSize>,
    ) -> Option<super::asm::Concrete> {
        use super::super::ir::{AsmConstraint, AsmRegSize};
        use super::asm::Concrete;
        let refs = self.refs;
        let width = refs.operands.get(idx as usize)?.width;
        let size = modifier.unwrap_or(AsmRegSize::from_width(width));
        match refs.op_reg.get(idx as usize).copied().flatten() {
            Some(r)
                if matches!(
                    super::super::ir::asm_operand_class(refs.operands, idx as usize),
                    AsmConstraint::Fp
                ) =>
            {
                Some(Concrete::Reg {
                    reg: super::asm::XMM_BASE + r,
                    size,
                })
            }
            Some(r) => Some(Concrete::Reg { reg: r, size }),
            None => (refs.imm_of)(idx).map(Concrete::Imm),
        }
    }

    /// A memory base / index that names an operand resolves to its assigned
    /// GP register (an FP operand is not an address register).
    fn base_reg(&self, b: super::asm::AsmMemBase) -> Option<u8> {
        use super::super::ir::AsmConstraint;
        use super::asm::AsmMemBase;
        match b {
            AsmMemBase::Reg { num, .. } => Some(num),
            AsmMemBase::Ref(i) => {
                self.refs
                    .op_reg
                    .get(i as usize)
                    .copied()
                    .flatten()
                    .filter(|_| {
                        (i as usize) < self.refs.operands.len()
                            && super::super::ir::asm_operand_class(self.refs.operands, i as usize)
                                != AsmConstraint::Fp
                    })
            }
        }
    }

    fn index_reg(&self, i: super::asm::AsmMemBase) -> Result<u8, alloc::string::String> {
        self.base_reg(i)
            .ok_or_else(|| self.err("memory index is not a register"))
    }

    /// The relocation target of the operand expression an operand names:
    /// the section engine evaluates it against the layout when the section
    /// materializes.
    fn expr_target(
        &self,
        i: u8,
    ) -> Result<crate::badc_codegen::asm::AsmSectionTarget, alloc::string::String> {
        self.insn
            .sym_exprs
            .get(i as usize)
            .map(|e| {
                let bare =
                    crate::badc_codegen::asm::split_reloc_op(e).map_or_else(|| e.clone(), |b| b.0);
                crate::badc_codegen::asm::AsmSectionTarget::Expr(bare)
            })
            .ok_or_else(|| self.err("operand expression is missing"))
    }

    /// The relocation operator an operand expression carries, by the text
    /// [`Self::expr_target`] made of it.
    fn expr_op(&self, bare: &str) -> Option<crate::badc_codegen::asm::AsmRelocOp> {
        (self.insn.sym_exprs.iter())
            .filter_map(|e| crate::badc_codegen::asm::split_reloc_op(e))
            .find(|(b, _)| b == bare)
            .map(|(_, op)| op)
    }

    /// The value an operand expression already has at this point of the
    /// stream, when the walk can prove it is a constant.
    fn folded(&self, expr: u8) -> Option<i64> {
        self.insn
            .sym_exprs
            .get(expr as usize)
            .filter(|e| crate::badc_codegen::asm::split_reloc_op(e).is_none())
            .and_then(|e| (self.refs.fold)(e))
    }

    /// Resolve each operand to a concrete register, immediate or memory
    /// reference: a template operand takes its register or its `i`-class
    /// constant; a `%a[N]` operand naming a link-time address resolves to no
    /// register and becomes a RIP-relative reference.
    fn resolve_operands(&self) -> Result<SectionOperands, alloc::string::String> {
        use super::asm::AsmOpnd;
        let mut ops = SectionOperands {
            concrete: alloc::vec::Vec::new(),
            sym_disp: None,
            sym_imm: None,
            operand_seg: None,
        };
        for o in &self.insn.operands {
            let c = match *o {
                AsmOpnd::Imm(v) => super::asm::Concrete::Imm(v),
                AsmOpnd::ImmSym { expr } => self.resolve_imm_sym(expr, &mut ops)?,
                AsmOpnd::Reg { reg, size } => super::asm::Concrete::Reg { reg, size },
                AsmOpnd::HighReg(n) => super::asm::Concrete::HighReg(n),
                AsmOpnd::HighRef(idx) => {
                    super::asm::resolve_high_ref(idx, self.refs.operands, self.refs.op_reg)?
                }
                AsmOpnd::Ref { idx, size } => self.resolve_ref(idx, size, &mut ops)?,
                AsmOpnd::Mem {
                    base,
                    index,
                    scale,
                    disp,
                } => self.resolve_mem(base, index, scale, disp, &mut ops)?,
                // `disp(%%rip)` with a literal displacement: the address is
                // `rip + disp`, computed at run time.
                AsmOpnd::RipRel { disp } => super::asm::Concrete::RipRel {
                    disp,
                    size: self.mem_size(),
                },
                AsmOpnd::RipRelRef { idx, symbolic } => {
                    self.resolve_const_ref_mem(idx, true, symbolic, &mut ops)?
                }
                AsmOpnd::AbsMem { disp, sym } => self.resolve_abs_mem(disp, sym, &mut ops)?,
                AsmOpnd::Vsib {
                    base,
                    index,
                    scale,
                    disp,
                } => super::asm::Concrete::Vsib {
                    base: self
                        .base_reg(base)
                        .ok_or_else(|| self.err("a VSIB base must be a register"))?,
                    index,
                    scale,
                    disp,
                },
                AsmOpnd::AbsMemRef { idx, symbolic } => {
                    self.resolve_const_ref_mem(idx, false, symbolic, &mut ops)?
                }
                AsmOpnd::IndexMem {
                    index,
                    scale,
                    disp,
                    sym,
                } => self.resolve_index_mem(index, scale, disp, sym, &mut ops)?,
                AsmOpnd::SymMem {
                    base,
                    index,
                    scale,
                    expr,
                } => self.resolve_sym_mem(base, index, scale, expr, &mut ops)?,
                // `sym(%%rip)` / `(sym - 1b)(%%rip)`: a RIP-relative reference
                // to what the displacement expression leaves symbolic; the
                // disp32 takes a PC-relative relocation.
                AsmOpnd::SymRipRel { expr } => {
                    let size = self.mem_size();
                    ops.set_sym_disp(self, self.expr_target(expr), 0, true)?;
                    super::asm::Concrete::RipRel { disp: 0, size }
                }
                // `Nf(%%rip)`: the address of a section label, a `lea` source.
                // The materializer values the label, so the reference is a
                // PC-relative relocation against it like any other symbolic
                // displacement.
                AsmOpnd::LabelAddr { num, forward } => {
                    let target = crate::badc_codegen::asm::AsmSectionTarget::Symbol(
                        local_label_name(num, forward),
                    );
                    ops.set_sym_disp(self, Ok(target), 0, true)?;
                    super::asm::Concrete::RipRel {
                        disp: 0,
                        size: self.mem_size(),
                    }
                }
                // `$Nf`: the label's address as an absolute immediate.
                AsmOpnd::ImmLabel { num, forward } => {
                    let target = crate::badc_codegen::asm::AsmSectionTarget::Symbol(
                        local_label_name(num, forward),
                    );
                    ops.set_sym_imm(self, Ok(target), 0)?;
                    super::asm::Concrete::Imm(IMM_PROBE[0].1)
                }
                // A bare `Nf` outside a branch is AT&T's absolute memory
                // address (the boot stubs patch their own operands through
                // one). The displacement is the address size wide and takes
                // an absolute relocation against the label.
                AsmOpnd::Label { num, forward } => {
                    let target = crate::badc_codegen::asm::AsmSectionTarget::Symbol(
                        local_label_name(num, forward),
                    );
                    ops.set_sym_disp(self, Ok(target), 0, false)?;
                    self.abs_probe_operand()
                }
                _ => {
                    return Err(self.err("operand is not a register or immediate"));
                }
            };
            ops.concrete.push(c);
        }
        Ok(ops)
    }

    /// A `$expr` immediate: an expression that is already a constant
    /// encodes as the literal, taking the operand's narrowest form; a
    /// symbolic one takes the probe that settles its field.
    fn resolve_imm_sym(
        &self,
        expr: u8,
        ops: &mut SectionOperands,
    ) -> Result<super::asm::Concrete, alloc::string::String> {
        if let Some(v) = self.folded(expr) {
            return Ok(super::asm::Concrete::Imm(v));
        }
        ops.set_sym_imm(self, self.expr_target(expr), 0)?;
        Ok(super::asm::Concrete::Imm(IMM_PROBE[0].1))
    }

    /// A template operand. A memory-constraint (`m`) operand holds its
    /// address in the assigned register; `%N` is the register-indirect
    /// reference `(%r)`, the same lowering the code stream uses (a `lea %N`
    /// then computes the address); one with no register is a link-time object
    /// named RIP-relative. Any other operand is a register or an `i` constant.
    fn resolve_ref(
        &self,
        idx: u8,
        size: Option<super::super::ir::AsmRegSize>,
        ops: &mut SectionOperands,
    ) -> Result<super::asm::Concrete, alloc::string::String> {
        use super::super::ir::{AsmConstraint, AsmRegSize, AsmSeg};
        let refs = self.refs;
        let op = refs.operands.get(idx as usize);
        let is_mem = matches!(op.map(|o| o.constraint), Some(AsmConstraint::Mem));
        let width = op.map(|o| o.width).unwrap_or(8);
        if is_mem && refs.op_reg.get(idx as usize).copied().flatten().is_none() {
            let (target, off) = (refs.addr_of)(idx).ok_or_else(|| {
                self.err(&alloc::format!(
                    "memory operand `%{idx}` has no address register: the operand is {}",
                    (refs.form)(idx)
                ))
            })?;
            let size = asm_mem_size(size, self.insn, refs.operands, refs.op_reg)
                .unwrap_or(AsmRegSize::from_width(width));
            ops.operand_seg = match op.map(|o| o.seg) {
                Some(AsmSeg::Gs) => Some(0x65),
                Some(AsmSeg::Fs) => Some(0x64),
                _ => ops.operand_seg,
            };
            ops.set_sym_disp(self, Ok(target), off, true)?;
            return Ok(super::asm::Concrete::RipRel { disp: 0, size });
        }
        let mem = is_mem
            .then(|| refs.op_reg.get(idx as usize).copied().flatten())
            .flatten();
        let Some(base) = mem else {
            return self.reg_of(idx, size).ok_or_else(|| {
                self.err(&alloc::format!(
                    "operand `%{idx}` is not a register or constant: the operand is {}",
                    (refs.form)(idx)
                ))
            });
        };
        let size = asm_mem_size(size, self.insn, refs.operands, refs.op_reg)
            .unwrap_or(AsmRegSize::from_width(width));
        ops.operand_seg = match op.map(|o| o.seg) {
            Some(AsmSeg::Gs) => Some(0x65),
            Some(AsmSeg::Fs) => Some(0x64),
            _ => ops.operand_seg,
        };
        Ok(super::asm::Concrete::Mem {
            base,
            index: None,
            scale: 1,
            disp: 0,
            size,
        })
    }

    /// An explicit `disp(%reg)` reference. A `%a[N]` (base-only operand
    /// naming an `i`-class link-time address) resolves to no register and
    /// takes a RIP-relative relocation; a scaled index cannot ride that
    /// form. A constant base addresses absolutely.
    fn resolve_mem(
        &self,
        base: super::asm::AsmMemBase,
        index: Option<super::asm::AsmMemBase>,
        scale: u8,
        disp: i32,
        ops: &mut SectionOperands,
    ) -> Result<super::asm::Concrete, alloc::string::String> {
        use super::asm::{AsmMemBase, Concrete};
        let size = self.mem_size();
        let sym = match base {
            AsmMemBase::Ref(bi) if index.is_none() => (self.refs.addr_of)(bi),
            _ => None,
        };
        match (self.base_reg(base), sym) {
            (Some(b), _) => {
                let index = match index {
                    Some(i) => Some(self.index_reg(i)?),
                    None => None,
                };
                Ok(Concrete::Mem {
                    base: b,
                    index,
                    scale,
                    disp,
                    size,
                })
            }
            (None, Some((target, off))) => {
                ops.set_sym_disp(self, Ok(target), off + disp as i64, true)?;
                Ok(Concrete::RipRel { disp: 0, size })
            }
            (None, None) => {
                let AsmMemBase::Ref(bi) = base else {
                    return Err(self.err("memory base is not a register"));
                };
                let abs = (self.refs.imm_of)(bi)
                    .filter(|_| index.is_none())
                    .and_then(|v| i32::try_from(v.checked_add(disp as i64)?).ok());
                let Some(disp) = abs else {
                    return Err(self.err(&alloc::format!(
                        "memory base `%{bi}` is not a register, a constant or a link-time \
                         address: the operand is {}",
                        (self.refs.form)(bi)
                    )));
                };
                Ok(Concrete::AbsMem { disp, size })
            }
        }
    }

    /// `%cN(%%rip)` / `%PN(%%rip)` (`riprel`) or a bare `%cN` / `%PN`
    /// reference: a constant becomes the displacement literal; a link-time
    /// address takes a RIP-relative relocation. A bare `%PN` naming a memory
    /// operand is that memory reference.
    fn resolve_const_ref_mem(
        &self,
        idx: u8,
        riprel: bool,
        symbolic: bool,
        ops: &mut SectionOperands,
    ) -> Result<super::asm::Concrete, alloc::string::String> {
        use super::asm::Concrete;
        let op = self.refs.operands.get(idx as usize);
        if !riprel
            && matches!(
                op.map(|o| o.constraint),
                Some(super::super::ir::AsmConstraint::Mem)
            )
        {
            if !symbolic {
                return Err(self.err(&mem_const_modifier(idx)));
            }
            return self.resolve_ref(idx, None, ops);
        }
        let size = self.mem_size();
        if let Some(v) = (self.refs.imm_of)(idx) {
            let (what, wide) = if riprel {
                ("RIP-relative", true)
            } else {
                ("absolute", false)
            };
            let disp = i32::try_from(v)
                .map_err(|_| self.err(&alloc::format!("{what} displacement out of range")))?;
            return Ok(if wide {
                Concrete::RipRel { disp, size }
            } else {
                Concrete::AbsMem { disp, size }
            });
        }
        let (target, off) = (self.refs.addr_of)(idx).ok_or_else(|| {
            self.err(&alloc::format!(
                "`%c`/`%P` operand is not a constant or address: the operand is {}",
                (self.refs.form)(idx)
            ))
        })?;
        ops.set_sym_disp(self, Ok(target), off, true)?;
        Ok(Concrete::RipRel { disp: 0, size })
    }

    /// An absolute address with no base register, written as a literal or
    /// as a symbol expression: the absolute disp form, its field relocated
    /// when a symbol names it.
    fn resolve_abs_mem(
        &self,
        disp: i64,
        sym: Option<u8>,
        ops: &mut SectionOperands,
    ) -> Result<super::asm::Concrete, alloc::string::String> {
        let Some(expr) = sym else {
            return super::asm::abs_operand(self.mode, self.insn.mnemonic, disp, self.mem_size());
        };
        ops.set_sym_disp(self, self.expr_target(expr), 0, false)?;
        Ok(self.abs_probe_operand())
    }

    /// The operand a relocated absolute address encodes with before its field
    /// is located: the moffs address of long mode's `movabs`, whose field
    /// takes a 64-bit relocation, and otherwise the ModRM displacement.
    fn abs_probe_operand(&self) -> super::asm::Concrete {
        let size = self.mem_size();
        if self.mode == super::table::Mode::Bits64
            && self.insn.mnemonic == super::asm::Mnemonic::Table("movabs")
        {
            return super::asm::Concrete::Moffs {
                addr: MOFFS_PROBE.0,
                size,
            };
        }
        super::asm::Concrete::AbsMem {
            disp: abs_probe(super::asm::addr_size(self.insn, self.mode)).0,
            size,
        }
    }

    /// `disp(,%index,scale)`: a no-base scaled-index reference. A symbol
    /// displacement takes an absolute reloc; a literal encodes directly.
    fn resolve_index_mem(
        &self,
        index: super::asm::AsmMemBase,
        scale: u8,
        disp: i32,
        sym: Option<u8>,
        ops: &mut SectionOperands,
    ) -> Result<super::asm::Concrete, alloc::string::String> {
        let size = self.mem_size();
        let index = self.index_reg(index)?;
        let disp = match sym {
            Some(expr) => {
                ops.set_sym_disp(self, self.expr_target(expr), 0, false)?;
                0
            }
            None => disp,
        };
        Ok(super::asm::Concrete::IndexMem {
            index,
            scale,
            disp,
            size,
        })
    }

    /// `disp+sym(%base[, %index, scale])`: a based reference whose symbol
    /// displacement takes an absolute reloc. A displacement expression that
    /// is already a constant encodes as the literal, taking the narrowest
    /// based form; otherwise the probe displacement forces the disp32 form,
    /// whose field is zeroed once located.
    fn resolve_sym_mem(
        &self,
        base: super::asm::AsmMemBase,
        index: Option<super::asm::AsmMemBase>,
        scale: u8,
        expr: u8,
        ops: &mut SectionOperands,
    ) -> Result<super::asm::Concrete, alloc::string::String> {
        let size = self.mem_size();
        let base = self
            .base_reg(base)
            .ok_or_else(|| self.err("memory base is not a register"))?;
        let index = match index {
            Some(i) => Some(self.index_reg(i)?),
            None => None,
        };
        if let Some(v) = self.folded(expr).and_then(|v| i32::try_from(v).ok()) {
            return Ok(super::asm::Concrete::Mem {
                base,
                index,
                scale,
                disp: v,
                size,
            });
        }
        ops.set_sym_disp(self, self.expr_target(expr), 0, false)?;
        Ok(super::asm::Concrete::Mem {
            base,
            index,
            scale,
            disp: RIPREL_PROBE_DISP,
            size,
        })
    }

    /// Encode the body behind its prefixes and locate the symbolic fields: a
    /// `$symbol` immediate settles its width and signedness first, the widest
    /// probe that encodes winning; a symbolic displacement is
    /// found by re-encoding with a distinct displacement, exactly those bytes
    /// differing.
    fn encode(
        &self,
        mut ops: SectionOperands,
    ) -> Result<crate::badc_codegen::asm::AsmSectionItem, alloc::string::String> {
        use super::asm::Concrete;
        use crate::badc_codegen::asm::{AsmRelocKind, AsmSectionItem, AsmSectionReloc};
        let insn = self.insn;
        let mode = self.mode;
        let addr = super::asm::addr_size(insn, mode);
        let encode = |ops: &[Concrete]| {
            let mut out = alloc::vec::Vec::new();
            super::asm::encode_in(&mut out, mode, addr, insn.mnemonic, insn.suffix, ops)?;
            if let Some(rex) = insn.rex {
                super::asm::splice_rex(&mut out, 0, rex)?;
            }
            Ok(out)
        };
        let tail = super::asm::imm_field_tail(insn.mnemonic);
        let imm_field = match ops.sym_imm {
            Some((_, _, idx)) => Some(
                locate_sym_imm_field(&ops.concrete, idx, tail, &encode)
                    .ok_or_else(|| self.err("symbol immediate has no encodable field"))?,
            ),
            None => None,
        };
        if let (Some((_, _, idx)), Some(f)) = (&ops.sym_imm, &imm_field) {
            ops.concrete[*idx] = Concrete::Imm(f.probe);
        }
        // `{disp32}` keeps a literal displacement's 32-bit field where the
        // value fits a byte; a symbolic one takes that field anyway.
        let forced = match ops.sym_disp {
            None if insn.disp32 && addr != 2 => {
                (ops.concrete.iter()).position(|o| matches!(o, Concrete::Mem { .. }))
            }
            _ => None,
        };
        let mut literal = 0i32;
        if let Some(i) = forced
            && let Concrete::Mem { disp, .. } = &mut ops.concrete[i]
        {
            literal = core::mem::replace(disp, RIPREL_PROBE_DISP);
        }
        let mut body = encode(&ops.concrete)?;
        if let Some(i) = forced {
            let mut probe = ops.concrete.clone();
            if let Concrete::Mem { disp, .. } = &mut probe[i] {
                *disp = RIPREL_PROBE_DISP2;
            }
            let (field, _) = differing_run(&body, &encode(&probe)?)
                .filter(|&(_, n)| n == 4)
                .ok_or_else(|| self.err("displacement field is not a 4-byte run"))?;
            body[field..field + 4].copy_from_slice(&literal.to_le_bytes());
        }
        let mut bytes = alloc::vec::Vec::new();
        let sizes =
            push_legacy_prefixes(&mut bytes, &body, insn.seg.or(ops.operand_seg), self.prefix);
        // A field of `body` past the size prefixes lands in `bytes` shifted by
        // the segment and repeat / lock bytes only, the size prefixes having
        // moved ahead of them.
        let seg_len = bytes.len() as u32 - sizes as u32;
        let mut relocs = alloc::vec::Vec::new();
        if let Some((target, off, idx, pcrel)) = ops.sym_disp {
            let mut probe = ops.concrete.clone();
            probe[idx] = match ops.concrete[idx] {
                Concrete::RipRel { size, .. } => Concrete::RipRel {
                    disp: RIPREL_PROBE_DISP,
                    size,
                },
                Concrete::IndexMem {
                    index, scale, size, ..
                } => Concrete::IndexMem {
                    index,
                    scale,
                    disp: RIPREL_PROBE_DISP,
                    size,
                },
                // The body already carries the first probe displacement (which
                // forces the disp32 form); vary every field byte again.
                Concrete::Mem {
                    base,
                    index,
                    scale,
                    size,
                    ..
                } => Concrete::Mem {
                    base,
                    index,
                    scale,
                    disp: RIPREL_PROBE_DISP2,
                    size,
                },
                // An absolute address's field is the address size wide, so its
                // probe pair is chosen to differ in every byte of that width.
                Concrete::AbsMem { size, .. } => Concrete::AbsMem {
                    disp: abs_probe(addr).1,
                    size,
                },
                Concrete::Moffs { size, .. } => Concrete::Moffs {
                    addr: MOFFS_PROBE.1,
                    size,
                },
                other => other,
            };
            let probe_bytes = encode(&probe)?;
            let (field, width) = differing_run(&body, &probe_bytes)
                .filter(|&(_, n)| matches!(n, 2 | 4 | 8))
                .ok_or_else(|| self.err("displacement field is not a 2-, 4- or 8-byte run"))?;
            body[field..field + width].fill(0);
            // A PC-relative field's addend is the symbol offset less the
            // field's own end skew and any bytes trailing it (the immediate of
            // `testb $imm, sym(%rip)`). An absolute field is patched with the
            // symbol value plus the offset directly.
            let trailing = body.len() - (field + width);
            let addend = if pcrel {
                off - width as i64 - trailing as i64
            } else {
                off
            };
            relocs.push(AsmSectionReloc {
                offset: seg_len + field as u32,
                width: width as u8,
                kind: AsmRelocKind::Data,
                pcrel,
                branch: false,
                // An absolute disp32 is sign-extended into a 64-bit address,
                // so it takes `R_X86_64_32S`; under a 32- or 16-bit address
                // size the field is the whole address and takes the
                // zero-extended flavor.
                signed: !pcrel && width == 4 && addr == 8,
                target,
                addend,
            });
        }
        if let (Some((target, off, _)), Some(f)) = (ops.sym_imm, imm_field) {
            body[f.start..f.start + f.width as usize].fill(0);
            relocs.push(AsmSectionReloc {
                offset: seg_len + f.start as u32,
                width: f.width,
                kind: AsmRelocKind::Data,
                pcrel: false,
                branch: false,
                signed: f.signed,
                target,
                addend: off,
            });
        }
        bytes.extend_from_slice(&body[sizes..]);
        let relax = got_relax(&bytes);
        for r in &mut relocs {
            if let crate::badc_codegen::asm::AsmSectionTarget::Expr(t) = &r.target
                && let Some(op) = self.expr_op(t)
            {
                r.kind = AsmRelocKind::Op { op, relax };
            }
        }
        Ok(AsmSectionItem::CodeBytes {
            bytes,
            relocs,
            short: None,
        })
    }
}

/// The psABI's relaxable GOT loads: `mov` (8B), `test` (85), the binary
/// operations' loads, and `call` / `jmp` through `FF /2`, `FF /4`.
fn got_relax(bytes: &[u8]) -> crate::badc_codegen::asm::AsmGotRelax {
    use crate::badc_codegen::asm::AsmGotRelax;
    let is_prefix = |b: u8| {
        matches!(
            b,
            0x66 | 0x67 | 0xF0 | 0xF2 | 0xF3 | 0x2E | 0x36 | 0x3E | 0x26 | 0x64 | 0x65
        )
    };
    let mut i = bytes.iter().take_while(|&&b| is_prefix(b)).count();
    let rex = bytes.get(i).is_some_and(|b| (0x40..=0x4F).contains(b));
    i += usize::from(rex);
    let (Some(&op), modrm) = (bytes.get(i), bytes.get(i + 1)) else {
        return AsmGotRelax::No;
    };
    let relaxable = match op {
        0x8B | 0x85 | 0x03 | 0x13 | 0x23 | 0x2B | 0x33 | 0x3B | 0x0B | 0x1B => true,
        0xFF => modrm.is_some_and(|m| matches!((m >> 3) & 7, 2 | 4)),
        _ => false,
    };
    match (relaxable, rex) {
        (false, _) => AsmGotRelax::No,
        (true, false) => AsmGotRelax::Relaxable,
        (true, true) => AsmGotRelax::RelaxableRex,
    }
}

impl SectionOperands {
    /// Record the one symbolic displacement an instruction may carry.
    fn set_sym_disp(
        &mut self,
        si: &SectionInsn,
        target: Result<crate::badc_codegen::asm::AsmSectionTarget, alloc::string::String>,
        off: i64,
        pcrel: bool,
    ) -> Result<(), alloc::string::String> {
        if self.sym_disp.is_some() {
            return Err(si.err("more than one memory operand"));
        }
        self.sym_disp = Some((target?, off, self.concrete.len(), pcrel));
        Ok(())
    }

    /// Record the one `$symbol` immediate an instruction may carry.
    fn set_sym_imm(
        &mut self,
        si: &SectionInsn,
        target: Result<crate::badc_codegen::asm::AsmSectionTarget, alloc::string::String>,
        off: i64,
    ) -> Result<(), alloc::string::String> {
        if self.sym_imm.is_some() {
            return Err(si.err("more than one symbol immediate"));
        }
        self.sym_imm = Some((target?, off, self.concrete.len()));
        Ok(())
    }
}

/// Where a `$symbol` immediate lands in an instruction's encoding.
struct SymImmField {
    /// Probe value that selects this field; the body encodes with it and the
    /// field bytes are zeroed afterwards.
    probe: i64,
    start: usize,
    width: u8,
    /// The form's immediate slot is the sign-extended class, so the field
    /// takes `R_X86_64_32S` rather than `R_X86_64_32`.
    signed: bool,
}

/// Probe pairs for locating a symbol immediate's field, widest first; the
/// members of a pair differ in every byte and stay inside the signed range
/// of their width. The 8-byte pair comes last, so a form with a 4-byte
/// variant takes it and only `movabsq` falls through.
const IMM_PROBE: [(u8, i64, i64); 4] = [
    (4, 0x5B3D_71A7, 0x24C2_8E58),
    (2, 0x5B3D, 0x24C2),
    (1, 0x5B, 0x24),
    (8, 0x5B3D_71A7_2C4E_1936, 0x24C2_8E58_53B1_E6C9),
];

/// A value only an unsigned imm32 slot accepts: a signed imm32 slot rejects
/// it, which is how the sign-extended class is told apart.
const IMM_UNSIGNED_PROBE: i64 = 0x8000_0000;

/// Encode a concrete operand list, or report why it does not encode.
type EncodeFn<'a> =
    dyn Fn(&[super::asm::Concrete]) -> Result<alloc::vec::Vec<u8>, alloc::string::String> + 'a;

/// Settle a symbol immediate's field by re-encoding. Each probe pair encodes
/// the instruction twice; the bytes that differ are the field, which x86
/// places last (`tail` bytes from the end for the form that trails it), so a
/// run reaching that point is the whole field and a shorter one means the
/// probe did not fill it.
fn locate_sym_imm_field(
    concrete: &[super::asm::Concrete],
    idx: usize,
    tail: usize,
    encode: &EncodeFn<'_>,
) -> Option<SymImmField> {
    use super::asm::Concrete;
    let with = |v: i64| {
        let mut ops = concrete.to_vec();
        ops[idx] = Concrete::Imm(v);
        encode(&ops).ok()
    };
    for (width, p1, p2) in IMM_PROBE {
        // A probe the form rejects (a 16-bit field asked for a 32-bit value)
        // rules that width out, not the search.
        let (Some(a), Some(b)) = (with(p1), with(p2)) else {
            continue;
        };
        let Some((start, len)) = differing_run(&a, &b) else {
            continue;
        };
        let end = start + len;
        if len != width as usize || (end != a.len() && end + tail != a.len()) {
            continue;
        }
        // The signed imm32 class rejects a value above `i32::MAX`, so an
        // encoding that changes length or fails there is the sign-extended
        // form. Narrower fields carry no such distinction.
        let signed = width == 4 && with(IMM_UNSIGNED_PROBE).is_none_or(|u| u.len() != a.len());
        return Some(SymImmField {
            probe: p1,
            start,
            width,
            signed,
        });
    }
    None
}

/// The value of a template field's expression at stream offset `at`: a
/// template label takes the offset its definition stands at, a section label
/// the offset the measured layout gives it. `None` when a leaf is unresolved.
fn template_expr_value(
    expr: &str,
    at: usize,
    label_defs: &[(u32, usize)],
    names: &[&str],
    measure: &crate::badc_codegen::asm::SectionLabelOffsets,
) -> Option<i64> {
    let resolve = |name: &str| -> Option<i64> {
        // A bare decimal is an integer literal; a numeric label is
        // referenced only as `Nb` / `Nf`. Leave literals for the evaluator.
        if name.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        measure.offset(name).or_else(|| {
            crate::badc_codegen::asm::template_label_offset(name, at, label_defs, names)
        })
    };
    crate::badc_codegen::asm::eval_asm_expr_with_labels(expr, &resolve)
}

/// A local label's name as the section materializer resolves it: the number
/// plus its search direction.
fn local_label_name(num: u32, forward: bool) -> alloc::string::String {
    alloc::format!("{num}{}", if forward { 'f' } else { 'b' })
}

/// The probe pair for locating an absolute-address displacement, whose field
/// is the address size wide: both members differ in every byte of that field.
fn abs_probe(addr: u8) -> (i32, i32) {
    if addr == 2 {
        (0x5B3D, 0x24C2)
    } else {
        (RIPREL_PROBE_DISP, RIPREL_PROBE_DISP2)
    }
}

/// The probe pair for locating a moffs address field: both members differ in
/// every one of its eight bytes.
const MOFFS_PROBE: (i64, i64) = (0x5B3D_71A7_2C4E_1936, 0x24C2_8E58_53B1_E6C9);

/// A distinctive displacement for locating a RIP-relative disp32 field by
/// re-encoding: every byte differs from a zero field.
const RIPREL_PROBE_DISP: i32 = 0x5B3D_71A7u32 as i32;

/// The byte-wise complement of [`RIPREL_PROBE_DISP`], for locating a field
/// that already carries the first probe: every byte differs again.
const RIPREL_PROBE_DISP2: i32 = 0xA4C2_8E58u32 as i32;

/// The single contiguous run of bytes two equal-length encodings differ in,
/// as (offset, length). `None` when they differ nowhere or in more than one
/// run -- the encoder-invariant check that the probed field is the only
/// variable one.
fn differing_run(a: &[u8], b: &[u8]) -> Option<(usize, usize)> {
    if a.len() != b.len() {
        return None;
    }
    let differ = |i: usize| a.get(i).zip(b.get(i)).is_some_and(|(x, y)| x != y);
    let first = (0..a.len()).find(|&i| differ(i))?;
    let end = (first..a.len()).find(|&i| !differ(i)).unwrap_or(a.len());
    (end..a.len())
        .all(|i| !differ(i))
        .then_some((first, end - first))
}

/// Lower an `Inst::InlineAsm`: assign each register operand a register per
/// its constraint, save the registers the statement overwrites, capture the
/// operand values and addresses to the frame (so an operand in a register
/// the asm overwrites is read first), load the inputs, encode the
/// template, store the outputs back. `goto_ctx` is present for `asm goto`.
///
/// A branch to a label of the template's own stream starts on the rel8
/// form; when the settled layout leaves it out of reach the attempt grows
/// `long_sites` and this driver rolls the outputs back and lays the
/// template out again. Each round either grows the set or is final.
pub(super) fn emit_inline_asm(
    out: &mut Out,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    site: super::super::ir::ValueId,
    fcx: &FnCtx,
    mut goto_ctx: Option<AsmGotoCtx<'_>>,
) -> Emit {
    // The template's branches bypass the branch encoders.
    out.cx.code.note_branch();
    let mut long_sites: alloc::collections::BTreeSet<usize> = alloc::collections::BTreeSet::new();
    let base = out.mark();
    loop {
        let known = long_sites.len();
        let round_ctx = goto_ctx.as_mut().map(|c| AsmGotoCtx {
            row: c.row,
            branch_fixups: &mut *c.branch_fixups,
            branch_short: c.branch_short,
        });
        emit_inline_asm_once(out, asm, args, site, fcx, round_ctx, &mut long_sites)?;
        if long_sites.len() == known {
            return Ok(());
        }
        out.restore(&base);
    }
}

/// One inline-asm statement with the per-function context its lowering
/// reads.
struct AsmStmt<'a> {
    fcx: &'a FnCtx<'a>,
    asm: &'a super::super::ir::AsmBlock,
    /// The compile target, which picks the operand-register pool's
    /// calling convention.
    target: Target,
    /// The statement's instruction index, which keys its allocation
    /// facts (`Allocation::asm_live_regs_at`).
    site: super::super::ir::ValueId,
    args: &'a [u32],
    func: &'a FunctionSsa,
    alloc: &'a Allocation,
    frame: Frame,
    name2entpc: &'a alloc::collections::BTreeMap<alloc::string::String, usize>,
    extern_data_names: &'a alloc::collections::BTreeMap<u32, alloc::string::String>,
    extern_code_names: &'a alloc::collections::BTreeMap<u32, alloc::string::String>,
}

impl AsmStmt<'_> {
    /// The constant value of an `i`-class operand reference, if any.
    fn const_of(&self, idx: u8) -> Option<i64> {
        crate::badc_codegen::asm::asm_operand_const(self.func, *self.args.get(idx as usize)?)
    }

    /// The form of an operand, for a diagnostic.
    fn operand_form(&self, idx: u8) -> alloc::string::String {
        self.args.get(idx as usize).map_or_else(
            || alloc::string::String::from("past the operand list"),
            |&a| crate::badc_codegen::asm::asm_operand_form(self.func, a),
        )
    }

    /// The link-time address an operand names, for a RIP-relative reference.
    fn riprel_target(&self, idx: u8) -> Option<AsmRipSym> {
        asm_riprel_target(
            self.func,
            self.name2entpc,
            self.extern_data_names,
            self.extern_code_names,
            *self.args.get(idx as usize)?,
        )
    }

    /// The link-time data address an `i`-class operand names, resolved like
    /// the operand's own `ImmData` lowering.
    fn operand_sym(&self, idx: u8) -> Option<(crate::badc_codegen::asm::AsmSectionTarget, i64)> {
        crate::badc_codegen::asm::asm_operand_data_target(
            self.func,
            *self.args.get(idx as usize)?,
            &|vid| self.extern_data_names.get(&vid).cloned(),
        )
    }
}

/// The template after the text passes: the operand register assignment,
/// the code stream parsed, and the pushed sections encoded.
struct AsmTemplate {
    op_reg: alloc::vec::Vec<Option<u8>>,
    code: alloc::string::String,
    blocks: alloc::vec::Vec<crate::badc_codegen::asm::AsmSectionBlock>,
    insns: alloc::vec::Vec<super::asm::AsmInsn>,
    /// The warnings the macro directives and the section blocks raised.
    warnings: alloc::vec::Vec<(crate::badc_codegen::diag::Code, alloc::string::String)>,
}

/// Expand `%=` once so the code text and any `.pushsection` content share
/// one instance number, rename multiply defined numeric labels, print the
/// `%zN` size suffixes, assign the operand registers, expand the macro
/// directives, split off the section blocks and encode their
/// replacement instructions, then parse the code text.
fn prepare_template(
    stmt: &AsmStmt,
    asm_sections: &mut crate::badc_codegen::asm::AsmSectionSink,
    goto_row: Option<&[super::super::ir::BlockId]>,
    section_goto_ks: &core::cell::RefCell<alloc::vec::Vec<usize>>,
    bound_regs: Option<&[Option<u8>]>,
) -> Emit<AsmTemplate> {
    let asm = stmt.asm;
    let Ok(raw_text) = core::str::from_utf8(&asm.template) else {
        return fail("inline asm: non-UTF8 template");
    };
    let stripped = crate::badc_codegen::asm::strip_asm_comments(
        raw_text,
        crate::badc_codegen::asm::AsmComments::X86,
    );
    let raw_text = stripped.as_deref().unwrap_or(raw_text);
    let expanded = crate::badc_codegen::asm::expand_template_uniq(raw_text);
    let text = expanded.as_deref().unwrap_or(raw_text);
    let sized = match crate::badc_codegen::asm::expand_size_suffix_refs(text, &|idx| {
        asm.operands
            .get(idx as usize)
            .and_then(|op| super::asm::att_size_suffix(op.width))
    }) {
        Ok(s) => s,
        Err(m) => return fail(m),
    };
    let text = sized.as_deref().unwrap_or(text);
    let glued = crate::badc_codegen::asm::expand_glued_const_refs(text, &|idx| stmt.const_of(idx));
    let text = glued.as_deref().unwrap_or(text);
    // The register assignment serves the code stream and, ahead of it, the
    // macro pass and a replacement instruction referencing a template
    // operand (`popcntl %1, %0`).
    let op_reg = match bound_regs {
        Some(r) => r.to_vec(),
        None => {
            match super::frame::asm_operand_regs(
                stmt.func,
                asm,
                stmt.args,
                stmt.frame.fixed_regs,
                stmt.target,
            ) {
                Ok(r) => r,
                Err(m) => return fail(m),
            }
        }
    };
    let subst = |tok: &str| macro_operand_subst(stmt, &op_reg, tok);
    let subst: Option<crate::badc_codegen::asm::OperandSubst<'_>> = (!asm.basic).then_some(&subst);
    let quoted = subst.and_then(|s| crate::badc_codegen::asm::subst_quoted_operands(text, s));
    let text = quoted.as_deref().unwrap_or(text);
    let expansion = match crate::badc_codegen::asm::expand_asm_macros(text, 4, subst) {
        Ok(e) => e,
        Err(m) => return fail(m),
    };
    let mut warnings: alloc::vec::Vec<_> = (expansion.warnings.into_iter())
        .map(|w| (crate::badc_codegen::diag::Code::ASM_WARNING, w))
        .collect();
    let text = expansion.text.as_deref().unwrap_or(text);
    let multidef = crate::badc_codegen::asm::rewrite_multidef_local_labels(text);
    let text = multidef.as_deref().unwrap_or(text);
    let dialect = crate::badc_codegen::asm::AsmDialect::of(false, stmt.target.binary_format());
    let mut extracted = match crate::badc_codegen::asm::extract_asm_sections(text, dialect) {
        Ok(e) => e,
        Err(m) => return fail(m),
    };
    if let Some(ex) = &extracted {
        if let Err(m) = crate::badc_codegen::asm::reject_unit_symbol_items(&ex.blocks) {
            return fail(m);
        }
        // The template's symbol directives declare names of the unit; the
        // object writer applies them, where every definition is known.
        if let Err(m) = asm_sections.push_sym_decls(&ex.sym_items) {
            return fail(m);
        }
    }
    // A `%lK` goto branch in a replacement instruction resolves through the
    // enclosing `asm goto` row to its target block (index `1 + K`). The
    // index is recorded: the branch sits in a pushed section rather than in
    // the template's own stream, so the exits give it a trampoline too.
    let goto_block = |k: u8| -> Option<u32> {
        let bid = goto_row?.get(1 + k as usize).copied()?;
        section_goto_ks.borrow_mut().push(k as usize);
        Some(bid)
    };
    if let Some(ex) = extracted.as_mut() {
        match encode_x86_asm_section_code(
            &mut ex.blocks,
            stmt.func,
            stmt.args,
            stmt.name2entpc,
            stmt.extern_data_names,
            stmt.extern_code_names,
            &goto_block,
            &op_reg,
            &asm.operands,
            asm.basic,
        ) {
            Ok(w) => warnings.extend(w.into_iter().map(|e| (e.code, e.text))),
            Err(m) => return fail(alloc::string::String::from(m)),
        }
    }
    let (code, blocks) = match extracted {
        Some(ex) => (ex.code, ex.blocks),
        None => (alloc::string::String::from(text), alloc::vec::Vec::new()),
    };
    let parsed = if asm.basic {
        super::asm::parse_file_template(code.as_bytes())
    } else {
        super::asm::parse_template(code.as_bytes())
    };
    let insns = match parsed {
        Ok(i) => i,
        Err(m) => return fail(m),
    };
    if let Err(m) = super::asm::check_operand_refs(&insns, asm.operands.len()) {
        return fail(m);
    }
    Ok(AsmTemplate {
        op_reg,
        code,
        blocks,
        insns,
        warnings,
    })
}

/// The text a template operand reference substitutes to in a macro
/// directive: a register operand's assigned AT&T name, so the macro's
/// register-name comparisons resolve, or an `i`-class constant.
fn macro_operand_subst(
    stmt: &AsmStmt,
    op_reg: &[Option<u8>],
    tok: &str,
) -> Option<alloc::string::String> {
    use super::super::ir::AsmConstraint;
    let body = tok.strip_prefix('%')?;
    let (modifier, digits) = match body.as_bytes().first() {
        Some(m) if m.is_ascii_alphabetic() => (Some(*m), &body[1..]),
        _ => (None, body),
    };
    let idx: u8 = digits.parse().ok()?;
    if matches!(modifier, Some(b'c') | Some(b'P') | Some(b'n')) {
        let v = stmt.const_of(idx)?;
        return Some(alloc::format!(
            "{}",
            if modifier == Some(b'n') { -v } else { v }
        ));
    }
    let op = stmt.asm.operands.get(idx as usize)?;
    if !matches!(
        op.constraint,
        AsmConstraint::Reg
            | AsmConstraint::Fixed(_)
            | AsmConstraint::Bound(_)
            | AsmConstraint::Match(_)
    ) {
        return None;
    }
    let r = op_reg.get(idx as usize).copied().flatten()?;
    if modifier == Some(b'h') {
        return (r < 4).then(|| alloc::format!("%{}", super::asm::GPR_HB[r as usize]));
    }
    let width = match modifier {
        Some(b'b') => 1,
        Some(b'w') => 2,
        Some(b'k') => 4,
        Some(b'q') => 8,
        _ => op.width,
    };
    super::asm::gpr_att_name(r, width).map(|n| alloc::format!("%{n}"))
}

/// The frame's asm scratch region for one statement: xmm saves, then GP
/// saves, never below rsp, which a setjmp-style template may save and a
/// longjmp-style one resume after that memory was reused. Addressed through
/// rbp, or through rsp when the template writes rbp: a static frame keeps
/// rsp at `rbp - frame_bytes`, a dynamic one refuses the statement.
struct AsmScratch {
    anchor: Reg,
    base: i32,
    fp_area: i32,
    save_list: alloc::vec::Vec<u8>,
    fp_save_list: alloc::vec::Vec<u8>,
    /// The bridge register, never an operand's: memory and static sources
    /// load through it, and a cycle of operand moves through a GPR breaks there.
    stage: Reg,
    /// The operands bind to their values' registers: no save, no restore,
    /// the moves of [`bind_operands`] ahead of the template and its output
    /// store behind.
    bound: Option<BoundOperands>,
}

/// A directly bound statement: its operand registers, the moves ahead of
/// the template, and the scratch each value output without a register is
/// stored from.
struct BoundOperands {
    op_reg: alloc::vec::Vec<Option<u8>>,
    moves: alloc::vec::Vec<Transfer>,
    /// `(register, place, xmm width)` of each value output held in a scratch.
    out_stores: alloc::vec::Vec<(u8, Place, Option<u8>)>,
}

/// The moves and store-backs of [`super::frame::plan_bound_operands`]'
/// binding, over the scratch the allocation leaves free: the registers no
/// value live across the statement holds (`Allocation::implicit_live`).
fn bind_operands(stmt: &AsmStmt) -> Emit<BoundOperands> {
    let asm = stmt.asm;
    let fixed = stmt.frame.fixed_regs;
    if super::frame::bound_shape(stmt.func, asm, stmt.args, fixed, stmt.fcx.target).is_none() {
        return fail("inline asm: the operands do not bind directly");
    };
    let outs = stmt.alloc.asm_output_places(stmt.func, stmt.site);
    let live_gp = (0u8..16)
        .filter(|&r| stmt.alloc.holds_live_across(stmt.site, r))
        .fold(0u32, |m, r| m | 1 << r);
    let Some(plan) = super::frame::plan_bound_operands(
        stmt.func,
        asm,
        stmt.args,
        &stmt.alloc.places,
        &outs,
        live_gp,
        fixed,
        stmt.fcx.target,
    ) else {
        return fail("inline asm: no scratch register for a bound operand");
    };
    let vector = |i: usize| matches!(asm.operand_class(i), super::super::ir::AsmConstraint::Fp);
    let operand = |i: usize, r: u8| match vector(i) {
        true => (XMM_UNIFIED + r, TransferKind::Xmm(asm.operands[i].width)),
        false => (r, TransferKind::Value),
    };
    let mut moves: alloc::vec::Vec<Transfer> = alloc::vec::Vec::new();
    for &(i, s) in &plan.loads {
        let (dst, kind) = operand(i, s);
        let src = arg_source(stmt, i)?;
        moves.push(Transfer { dst, src, kind });
    }
    if let Some((i, r, park)) = plan.rw {
        let src = arg_source(stmt, i)?;
        let (dst, kind) = operand(i, r);
        if src.reads() != Some(dst) {
            if let Some(p) = park {
                let from = if vector(i) {
                    ArgSrc::Xmm(r)
                } else {
                    ArgSrc::Gpr(r)
                };
                moves.push(Transfer {
                    dst: operand(i, p).0,
                    src: from,
                    kind,
                });
            }
            moves.push(Transfer { dst, src, kind });
        }
    }
    let out_vals = stmt.func.asm_output_values(stmt.site);
    let out_stores = plan
        .stores
        .iter()
        .filter(|&&(i, _)| {
            !matches!(
                asm.operands[i].constraint,
                super::super::ir::AsmConstraint::Flags(_)
            ) || !out_vals.iter().any(|&(j, v)| {
                j == i
                    && stmt
                        .alloc
                        .selection
                        .branch_fused
                        .get(v as usize)
                        .copied()
                        .unwrap_or(false)
            })
        })
        .map(|&(i, s)| {
            let place = outs
                .iter()
                .find_map(|&(j, place)| (j == i).then_some(place))
                .unwrap_or(Place::None);
            (s, place, vector(i).then_some(asm.operands[i].width))
        })
        .collect();
    Ok(BoundOperands {
        op_reg: plan.op_reg,
        moves,
        out_stores,
    })
}

/// Load an `x` operand of `width` bytes into `xmm`: a scalar into the low lane.
fn emit_xmm_load(code: &mut CodeBuf, xmm: Reg, base: Reg, disp: i32, width: u8) {
    match width {
        4 => super::encode::emit_movss_xmm_mem(code, xmm, base, disp),
        8 => super::encode::emit_movsd_xmm_mem(code, xmm, base, disp),
        _ => super::encode::emit_movups_xmm_mem(code, xmm, base, disp),
    }
}

/// Store the `width` bytes of an `x` operand held in `xmm`.
fn emit_xmm_store(code: &mut CodeBuf, base: Reg, disp: i32, xmm: Reg, width: u8) {
    match width {
        4 => super::encode::emit_movss_mem_xmm(code, base, disp, xmm),
        8 => super::encode::emit_movsd_mem_xmm(code, base, disp, xmm),
        _ => super::encode::emit_movups_mem_xmm(code, base, disp, xmm),
    }
}

/// Where operand `i`'s argument comes from: its place or its static form.
fn arg_source(stmt: &AsmStmt, i: usize) -> Emit<ArgSrc> {
    use crate::badc_codegen::asm::StaticOperand;
    let (Some(op), Some(&a)) = (stmt.asm.operands.get(i), stmt.args.get(i)) else {
        return fail("inline asm: operand past the argument list");
    };
    if op.static_arg {
        return match crate::badc_codegen::asm::asm_operand_static(stmt.func, a) {
            Some(StaticOperand::Const(c)) => Ok(ArgSrc::Const(c)),
            Some(StaticOperand::Addr { base, off }) => Ok(ArgSrc::Addr { base, off }),
            Some(StaticOperand::Frame(off)) => {
                let (base, bytes) =
                    super::mem::local_slot_base_disp(off, stmt.func, stmt.frame, stmt.fcx.abi);
                match i32::try_from(bytes) {
                    Ok(disp) => Ok(ArgSrc::Frame(base, disp)),
                    Err(_) => fail("inline asm: frame offset doesn't fit in disp32"),
                }
            }
            None => fail("inline asm: static operand without a value"),
        };
    }
    match stmt.alloc.places.get(a as usize).copied() {
        Some(Place::IntReg(r)) => Ok(ArgSrc::Gpr(r)),
        Some(Place::FpReg(x)) => Ok(ArgSrc::Xmm(x)),
        Some(Place::Spill(s)) => {
            let (base, disp) = if op.value && op.width == 16 {
                v128_spill_addr(stmt.frame, s)
            } else {
                spill_slot_addr(stmt.frame, s)
            };
            Ok(ArgSrc::Mem(base, disp))
        }
        _ => fail("inline asm: operand place missing"),
    }
}

/// Where an operand argument comes from: its place or its static form. `Mem`
/// is the value at `[base + disp]`, `Frame` that address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArgSrc {
    Gpr(u8),
    Xmm(u8),
    Mem(Reg, i32),
    Const(i64),
    /// A link-time address: the `ImmData` / `ImmCode` base and an offset.
    Addr {
        base: u32,
        off: i64,
    },
    Frame(Reg, i32),
}

/// The first xmm in the transfer order's register numbering.
const XMM_UNIFIED: u8 = 16;

impl ArgSrc {
    fn reads(self) -> Option<u8> {
        match self {
            ArgSrc::Gpr(r) => Some(r),
            ArgSrc::Xmm(x) => Some(XMM_UNIFIED + x),
            _ => None,
        }
    }
}

/// One move into an operand register ahead of the template: the source's
/// value, or the `Load` / `FpLoad` width at the address it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Transfer {
    dst: u8,
    src: ArgSrc,
    kind: TransferKind,
}

/// How a transfer moves its source. `Xmm` and `FpLoad` carry the `x`
/// operand's width: a 16-byte vector moves whole, a scalar into the low lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TransferKind {
    Value,
    Xmm(u8),
    Load(u8),
    FpLoad(u8),
}

/// One step of the moves into the operand registers: a transfer, a GPR
/// parked in the stage, or two xmm registers swapped in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Transfer(Transfer),
    Park(u8),
    Swap(u8, u8),
}

/// Order the transfers reading a register so that none writes a register a
/// pending one reads. A cycle breaks by parking a GPR destination in `stage`;
/// a cycle of xmm registers alone, whose transfers all move 128 bits, by
/// swapping a destination with its source.
fn order_transfers(
    mut pending: alloc::vec::Vec<Transfer>,
    stage: u8,
) -> Emit<alloc::vec::Vec<Step>> {
    let mut steps = alloc::vec::Vec::new();
    while !pending.is_empty() {
        let ready = (0..pending.len()).find(|&k| {
            !pending
                .iter()
                .enumerate()
                .any(|(j, u)| j != k && u.src.reads() == Some(pending[k].dst))
        });
        if let Some(k) = ready {
            steps.push(Step::Transfer(pending.remove(k)));
        } else if let Some(d) = pending.iter().map(|t| t.dst).find(|&d| d < XMM_UNIFIED) {
            steps.push(Step::Park(d));
            for t in pending.iter_mut().filter(|t| t.src.reads() == Some(d)) {
                t.src = ArgSrc::Gpr(stage);
            }
        } else {
            let t = pending.remove(0);
            let (TransferKind::Xmm(_), ArgSrc::Xmm(s)) = (t.kind, t.src) else {
                return fail("inline asm: an operand move cycle has no register to park in");
            };
            let d = t.dst - XMM_UNIFIED;
            steps.push(Step::Swap(d, s));
            for u in pending.iter_mut() {
                if u.src == ArgSrc::Xmm(d) {
                    u.src = ArgSrc::Xmm(s);
                } else if u.src == ArgSrc::Xmm(s) {
                    u.src = ArgSrc::Xmm(d);
                }
            }
            pending.retain(|u| {
                !(matches!(u.kind, TransferKind::Xmm(_)) && u.src.reads() == Some(u.dst))
            });
        }
    }
    Ok(steps)
}

impl AsmScratch {
    fn new(
        stmt: &AsmStmt,
        op_reg: &[Option<u8>],
        bound: Option<BoundOperands>,
    ) -> Emit<AsmScratch> {
        if bound.is_some() {
            let stage = super::frame::bound_gp_scratch(stmt.asm, stmt.frame.fixed_regs, 1)
                .first()
                .copied()
                .unwrap_or(Reg::R10.0);
            return Ok(AsmScratch {
                anchor: if stmt.frame.omit_fp {
                    Reg::RSP
                } else {
                    Reg::RBP
                },
                base: 0,
                fp_area: 0,
                save_list: alloc::vec::Vec::new(),
                fp_save_list: alloc::vec::Vec::new(),
                stage: Reg(stage),
                bound,
            });
        }
        let preserve = stmt.alloc.asm_preserve;
        let (used, fp_used, stage) =
            match asm_save_masks_and_stage(stmt.asm, op_reg, stmt.frame.fixed_regs, preserve) {
                Ok(t) => t,
                Err(m) => return fail(m),
            };
        let save_list: alloc::vec::Vec<u8> = (0u8..16).filter(|r| used & (1 << r) != 0).collect();
        let fp_save_list: alloc::vec::Vec<u8> =
            (0u8..16).filter(|r| fp_used & (1 << r) != 0).collect();
        let fp_area = fp_save_list.len() as i32 * 16;
        let staged_operand = stmt.asm.operands.iter().enumerate().any(|(i, op)| {
            !matches!(op.constraint, super::super::ir::AsmConstraint::Bound(_))
                && (op_reg[i].is_some() || stmt.const_of(i as u8).is_none())
        });
        let staged = fp_area > 0 || !save_list.is_empty() || staged_operand;
        let writes_fp = stmt.asm.clobber_regs & (1 << Reg::RBP.0) != 0;
        if writes_fp && staged && stmt.frame.dynamic_sp {
            return fail("inline asm: rbp cannot be used here: the frame is addressed through it");
        }
        let rbp_base = stmt.frame.asm_scratch_off
            + super::frame::asm_region_offset(
                stmt.func,
                stmt.alloc,
                stmt.frame.fixed_regs,
                stmt.fcx.target,
                stmt.site as usize,
            ) as i32;
        debug_assert!(
            rbp_base != 0 || (fp_area == 0 && save_list.is_empty()),
            "inline asm without a frame scratch region"
        );
        let (anchor, base) = if stmt.frame.omit_fp {
            stmt.frame.fp_addr(rbp_base)
        } else if writes_fp {
            (Reg::RSP, rbp_base + stmt.frame.frame_bytes as i32)
        } else {
            (Reg::RBP, rbp_base)
        };
        Ok(AsmScratch {
            anchor,
            base,
            fp_area,
            save_list,
            fp_save_list,
            stage,
            bound: None,
        })
    }

    fn gp_off(&self, k: usize) -> i32 {
        self.base + self.fp_area + 8 * k as i32
    }

    /// With no store-back and no restore on the way out, a `%lK` branch goes
    /// straight to the label's block, so the template branch and a
    /// `.long %lK - .` section field name one address, as runtime patchers
    /// require. With exit work pending both take the label's trampoline
    /// instead, which is the same address for the same reason.
    fn goto_direct(&self, asm: &super::super::ir::AsmBlock) -> bool {
        use super::super::ir::AsmConstraint;
        if let Some(b) = &self.bound {
            return b.out_stores.is_empty();
        }
        self.save_list.is_empty()
            && self.fp_save_list.is_empty()
            && !asm.operands.iter().any(|op| {
                op.is_output
                    && !matches!(op.constraint, AsmConstraint::Mem | AsmConstraint::Bound(_))
            })
    }

    fn emit_saves(&self, code: &mut CodeBuf) {
        for (k, &r) in self.fp_save_list.iter().enumerate() {
            super::encode::emit_movups_mem_xmm(
                code,
                self.anchor,
                self.base + k as i32 * 16,
                Reg(r),
            );
        }
        for (k, &r) in self.save_list.iter().enumerate() {
            super::encode::emit_mov_mem_r(code, self.anchor, self.gp_off(k), Reg(r));
        }
    }

    fn arg_src(&self, stmt: &AsmStmt, i: usize) -> Emit<ArgSrc> {
        arg_source(stmt, i)
    }

    /// [`Self::arg_src`] for a read after the template started, which may move
    /// rsp or write rbp: a static frame's storage goes through the anchor.
    fn late_src(&self, stmt: &AsmStmt, i: usize) -> Emit<ArgSrc> {
        Ok(match self.arg_src(stmt, i)? {
            ArgSrc::Mem(base, disp) => {
                let (base, disp) = self.late_base(stmt, base, disp);
                ArgSrc::Mem(base, disp)
            }
            ArgSrc::Frame(base, disp) => {
                let (base, disp) = self.late_base(stmt, base, disp);
                ArgSrc::Frame(base, disp)
            }
            other => other,
        })
    }

    fn late_base(&self, stmt: &AsmStmt, base: Reg, disp: i32) -> (Reg, i32) {
        let frame_bytes = stmt.frame.frame_bytes as i32;
        if stmt.frame.dynamic_sp || stmt.frame.omit_fp || base == self.anchor {
            (base, disp)
        } else if base == Reg::RBP {
            (Reg::RSP, disp + frame_bytes)
        } else if base == Reg::RSP {
            (Reg::RBP, disp - frame_bytes)
        } else {
            (base, disp)
        }
    }

    /// `dst = src`; a link-time address lowers as its `ImmData` / `ImmCode` plus offset.
    fn emit_value(&self, out: &mut Out, stmt: &AsmStmt, src: ArgSrc, dst: Reg) -> Emit {
        match src {
            ArgSrc::Gpr(r) => super::encode::emit_mov_rr(out.cx.code, dst, Reg(r)),
            ArgSrc::Xmm(x) => super::encode::emit_movq_r_xmm(out.cx.code, dst, Reg(x)),
            ArgSrc::Mem(base, disp) => super::encode::emit_mov_r_mem(out.cx.code, dst, base, disp),
            ArgSrc::Const(c) => super::encode::emit_mov_r_imm64(out.cx.code, dst, c),
            ArgSrc::Frame(base, disp) => {
                super::encode::emit_lea_r_mem(out.cx.code, dst, base, disp)
            }
            ArgSrc::Addr { base, off } => {
                let Some(inst) = stmt.func.insts.get(base as usize) else {
                    return fail("inline asm: address base past the function");
                };
                let before = out.cx.data_fixups.len();
                super::inst::emit_inst(out, inst, base, Place::IntReg(dst.0), stmt.fcx)?;
                super::inst::name_extern_data_ref(
                    out.cx,
                    base,
                    inst,
                    stmt.fcx.extern_data_names,
                    before,
                );
                if off != 0 {
                    let Ok(disp) = i32::try_from(off) else {
                        return fail("inline asm: address offset doesn't fit in disp32");
                    };
                    super::encode::emit_lea_r_mem(out.cx.code, dst, dst, disp);
                }
            }
        }
        Ok(())
    }

    /// The `(base, disp)` of the object at address `src`: its register, its
    /// frame base, or the stage the address is loaded into.
    fn emit_address(&self, out: &mut Out, stmt: &AsmStmt, src: ArgSrc) -> Emit<(Reg, i32)> {
        Ok(match src {
            ArgSrc::Gpr(r) => (Reg(r), 0),
            ArgSrc::Frame(base, disp) => (base, disp),
            other => {
                self.emit_value(out, stmt, other, self.stage)?;
                (self.stage, 0)
            }
        })
    }

    /// The moves into the operand registers: input values, memory operand
    /// addresses, read-write output values, the bits of an `x` operand.
    fn transfers(&self, stmt: &AsmStmt, op_reg: &[Option<u8>]) -> Emit<alloc::vec::Vec<Transfer>> {
        use super::super::ir::AsmConstraint;
        let mut out = alloc::vec::Vec::new();
        for (i, op) in stmt.asm.operands.iter().enumerate() {
            let Some(r) = op_reg[i] else { continue };
            let class = stmt.asm.operand_class(i);
            let (dst, kind) = match op.constraint {
                _ if class == AsmConstraint::Fp && (!op.is_output || op.is_rw) => {
                    let kind = if op.value {
                        TransferKind::Xmm(op.width)
                    } else {
                        TransferKind::FpLoad(op.width)
                    };
                    (XMM_UNIFIED + r, kind)
                }
                AsmConstraint::Fp | AsmConstraint::Bound(_) | AsmConstraint::Flags(_) => continue,
                AsmConstraint::Mem | AsmConstraint::MemBase => (r, TransferKind::Value),
                _ if !op.is_output || (op.is_rw && op.value) => (r, TransferKind::Value),
                _ if op.is_rw => (r, TransferKind::Load(op.width)),
                _ => continue,
            };
            let src = self.arg_src(stmt, i)?;
            if matches!(kind, TransferKind::Value | TransferKind::Xmm(_))
                && src.reads() == Some(dst)
            {
                continue;
            }
            out.push(Transfer { dst, src, kind });
        }
        Ok(out)
    }

    /// Emit the transfers reading a register in [`order_transfers`]' order, then
    /// those reading memory or forming a constant through the stage.
    fn emit_inputs(&self, out: &mut Out, stmt: &AsmStmt, op_reg: &[Option<u8>]) -> Emit {
        let transfers = match &self.bound {
            Some(b) => b.moves.clone(),
            None => self.transfers(stmt, op_reg)?,
        };
        let (from_regs, later): (alloc::vec::Vec<Transfer>, alloc::vec::Vec<Transfer>) =
            transfers.into_iter().partition(|t| t.src.reads().is_some());
        for step in order_transfers(from_regs, self.stage.0)? {
            match step {
                Step::Transfer(t) => self.emit_transfer(out, stmt, t)?,
                Step::Park(d) => super::encode::emit_mov_rr(out.cx.code, self.stage, Reg(d)),
                Step::Swap(d, s) => {
                    for (a, b) in [(d, s), (s, d), (d, s)] {
                        super::encode::emit_xorpd(out.cx.code, Reg(a), Reg(b));
                    }
                }
            }
        }
        for t in later {
            self.emit_transfer(out, stmt, t)?;
        }
        Ok(())
    }

    fn emit_transfer(&self, out: &mut Out, stmt: &AsmStmt, t: Transfer) -> Emit {
        match t.kind {
            TransferKind::Value => self.emit_value(out, stmt, t.src, Reg(t.dst)),
            TransferKind::Xmm(width) => {
                let (dst, code) = (Reg(t.dst - XMM_UNIFIED), &mut *out.cx.code);
                match t.src {
                    ArgSrc::Xmm(x) => super::encode::emit_movapd_xmm_xmm(code, dst, Reg(x)),
                    ArgSrc::Mem(base, disp) => emit_xmm_load(code, dst, base, disp, width),
                    // A fill's zero; `movq` clears the upper half.
                    ArgSrc::Gpr(r) => super::encode::emit_movq_xmm_r(code, dst, Reg(r)),
                    _ => return fail("inline asm: `x` value operand not a vector place"),
                }
                Ok(())
            }
            TransferKind::Load(width) => {
                let (base, disp) = self.emit_address(out, stmt, t.src)?;
                emit_asm_load_width(out.cx.code, Reg(t.dst), base, disp, width);
                Ok(())
            }
            TransferKind::FpLoad(width) => {
                let (base, disp) = self.emit_address(out, stmt, t.src)?;
                emit_xmm_load(out.cx.code, Reg(t.dst - XMM_UNIFIED), base, disp, width);
                Ok(())
            }
        }
    }

    /// Store the register outputs through their addresses, which no site
    /// register holds (`reg_alloc::late_read_args`); a memory operand needs none.
    fn emit_outputs(&self, out: &mut Out, stmt: &AsmStmt, op_reg: &[Option<u8>]) -> Emit {
        use super::super::ir::AsmConstraint;
        if let Some(b) = &self.bound {
            for &(s, place, xmm) in &b.out_stores {
                if let Place::Spill(slot) = place {
                    self.store_spilled(out.cx.code, stmt, s, slot, xmm);
                }
            }
            return Ok(());
        }
        for (i, op) in stmt.asm.operands.iter().enumerate() {
            if !op.is_output
                || op.value
                || matches!(
                    op.constraint,
                    AsmConstraint::Mem | AsmConstraint::MemBase | AsmConstraint::Bound(_)
                )
            {
                continue;
            }
            let Some(r) = op_reg[i] else { continue };
            let src = self.late_src(stmt, i)?;
            let (mut base, disp) = self.emit_address(out, stmt, src)?;
            // The template may have written the base; its save slot holds it.
            if Some(base.0) == stmt.frame.region_base
                && let Some(k) = self.save_list.iter().position(|&s| s == base.0)
            {
                super::encode::emit_mov_r_mem(out.cx.code, self.stage, self.anchor, self.gp_off(k));
                base = self.stage;
            }
            if matches!(op.constraint, AsmConstraint::Fp) {
                emit_xmm_store(out.cx.code, base, disp, Reg(r), op.width);
            } else {
                emit_asm_store_width(out.cx.code, base, disp, Reg(r), op.width);
            }
        }
        // Last, as the store-backs read operand registers: the spilled
        // outputs store, the rest move as a parallel copy (`xchg` cycles).
        let mut int_moves: alloc::vec::Vec<PlaceMove> = alloc::vec::Vec::new();
        let mut fp_moves: alloc::vec::Vec<(
            Place,
            Place,
            crate::badc_codegen::ssa::reg_alloc::VecWidth,
        )> = alloc::vec::Vec::new();
        let out_vals = stmt.func.asm_output_values(stmt.site);
        for (i, place) in stmt.alloc.asm_output_places(stmt.func, stmt.site) {
            let Some(r) = op_reg[i] else { continue };
            let op = &stmt.asm.operands[i];
            if matches!(op.constraint, AsmConstraint::Flags(_))
                && out_vals.iter().any(|&(j, v)| {
                    j == i
                        && stmt
                            .alloc
                            .selection
                            .branch_fused
                            .get(v as usize)
                            .copied()
                            .unwrap_or(false)
                })
            {
                continue;
            }
            let xmm = matches!(op.constraint, AsmConstraint::Fp).then_some(op.width);
            match place {
                Place::Spill(slot) => self.store_spilled(out.cx.code, stmt, r, slot, xmm),
                place @ Place::FpReg(_) => fp_moves.push((
                    Place::FpReg(r),
                    place,
                    crate::badc_codegen::ssa::reg_alloc::VecWidth::V128,
                )),
                place @ Place::IntReg(_) => {
                    int_moves.push(PlaceMove::copy(Place::IntReg(r), place))
                }
                _ => {}
            }
        }
        let frame = stmt.frame;
        let b = super::ssa::emit_common::X64Backend {
            wide_regs: frame.wide_regs,
        };
        super::ssa::emit_common::schedule_fp_place_moves(
            &b,
            out.cx.code,
            &mut fp_moves,
            frame,
            frame.fp_scratch[1],
            frame.fp_scratch[0],
        );
        super::ssa::emit_common::schedule_place_moves(
            &b,
            out.cx.code,
            &mut int_moves,
            frame,
            Reg::R10.0,
            Reg::R11.0,
        )
    }

    /// Store output register `r` to spill slot `slot` after the template:
    /// an `x` output of `xmm` bytes, a vector's in the 16-byte area.
    fn store_spilled(&self, code: &mut CodeBuf, stmt: &AsmStmt, r: u8, slot: u32, xmm: Option<u8>) {
        let (base, disp) = if xmm == Some(16) {
            v128_spill_addr(stmt.frame, slot)
        } else {
            spill_slot_addr(stmt.frame, slot)
        };
        let (base, disp) = self.late_base(stmt, base, disp);
        match xmm {
            Some(width) => emit_xmm_store(code, base, disp, Reg(r), width),
            None => super::encode::emit_mov_mem_r(code, base, disp, Reg(r)),
        }
    }

    fn emit_restore(&self, code: &mut CodeBuf) {
        for (k, &r) in self.save_list.iter().enumerate() {
            super::encode::emit_mov_r_mem(code, Reg(r), self.anchor, self.gp_off(k));
        }
        for (k, &r) in self.fp_save_list.iter().enumerate() {
            super::encode::emit_movups_xmm_mem(
                code,
                Reg(r),
                self.anchor,
                self.base + k as i32 * 16,
            );
        }
    }
}

/// Records of one layout pass over the template.
#[derive(Default)]
struct AsmLayout {
    /// Local-label definitions: `(label, code offset)`.
    label_defs: alloc::vec::Vec<(u32, usize)>,
    /// Branch and RIP-relative displacement fields over local labels.
    label_fixups: alloc::vec::Vec<LabelFixup>,
    /// `$LABEL` address immediates: `(imm32 field, label, forward)`.
    abs_label_fixups: alloc::vec::Vec<(usize, u32, bool)>,
    /// Fields over template-label expressions a forward reference left
    /// unsettled: `(reference site, field, width, expression)`.
    expr_fixups: alloc::vec::Vec<(usize, usize, u8, alloc::string::String)>,
    /// `asm goto` label branches: `(rel32 site, kind, label index)`.
    goto_sites: alloc::vec::Vec<(usize, LocalBranchKind, usize)>,
    /// Whether the last byte emitted came from an instruction; alignment
    /// padding depends on it.
    after_insn: bool,
    /// Start of the run of prefix statements the next instruction re-places.
    prefix_run: Option<usize>,
}

/// A displacement field over a local label, measured from `end`, the end
/// of its instruction. A relaxable branch's field is one byte wide until
/// `long_sites` holds instruction `ii`.
#[derive(Clone, Copy)]
struct LabelFixup {
    at: usize,
    width: u8,
    end: usize,
    num: u32,
    forward: bool,
    ii: usize,
}

/// The operands of one instruction resolved for encoding, with the fields
/// the layout or the writers settle afterwards.
struct ResolvedOperands {
    concrete: alloc::vec::Vec<super::asm::Concrete>,
    /// A `__seg_gs` / `__seg_fs` memory operand's segment override.
    operand_seg: Option<u8>,
    /// A RIP-relative reference to a link-time symbol and the operand's
    /// template displacement, recorded at the disp32 field once encoded.
    riprel_reloc: Option<(AsmRipSym, i64)>,
    /// The local label of a `LABEL(%rip)` memory operand.
    label_rip: Option<(u32, bool)>,
    /// A `$expr` immediate / memory displacement the stream has not reached:
    /// a placeholder fixes the wide field and the expression settles later.
    imm_expr: Option<alloc::string::String>,
    disp_expr: Option<alloc::string::String>,
}

/// Label references the main stream does not define, deferred to the
/// pushed sections: `(field, label, addend)` per PC-relative displacement
/// and `(field, label)` per `$LABEL` address immediate.
struct DeferredRefs {
    displacements: alloc::vec::Vec<(usize, u32, i64)>,
    addresses: alloc::vec::Vec<(usize, u32)>,
}

/// Read-only context of one layout pass.
struct AsmPass<'a> {
    stmt: &'a AsmStmt<'a>,
    tpl: &'a AsmTemplate,
    /// Code-stream label names, indexed from `NAMED_LABEL_BASE`.
    label_names: &'a [&'a str],
    /// Names the unit binds weak: an in-stream definition of one does not
    /// satisfy a branch in place, since the link may bind another
    /// definition, so the field keeps a relocation against the name.
    weak_names: &'a crate::badc_codegen::asm::AsmBindingNames<'a>,
    /// Label numbers the code stream defines, by instruction index.
    stream_defs: alloc::vec::Vec<(u32, usize)>,
    /// Section-label offsets, so a `.skip` in the main stream can size its
    /// padding against a replacement length before the sections
    /// materialize.
    section_measure: crate::badc_codegen::asm::SectionLabelOffsets,
    scratch: &'a AsmScratch,
    goto_row: Option<&'a [super::super::ir::BlockId]>,
}

impl AsmPass<'_> {
    fn expr_value(&self, expr: &str, at: usize, layout: &AsmLayout) -> Option<i64> {
        template_expr_value(
            expr,
            at,
            &layout.label_defs,
            self.label_names,
            &self.section_measure,
        )
    }

    fn weak_target_name(&self, num: u32) -> Option<alloc::string::String> {
        let idx = num.checked_sub(super::asm::NAMED_LABEL_BASE)?;
        let name = *self.label_names.get(idx as usize)?;
        self.weak_names
            .contains(name)
            .then(|| alloc::string::String::from(name))
    }

    fn mem_size(
        &self,
        modifier: Option<super::super::ir::AsmRegSize>,
        insn: &super::asm::AsmInsn,
    ) -> Option<super::super::ir::AsmRegSize> {
        asm_mem_size(modifier, insn, &self.stmt.asm.operands, &self.tpl.op_reg)
    }

    fn mem_size_or_quad(&self, insn: &super::asm::AsmInsn) -> super::super::ir::AsmRegSize {
        self.mem_size(None, insn)
            .or_else(|| unsized_mem_size(insn, super::table::Mode::Bits64))
            .unwrap_or(super::super::ir::AsmRegSize::Quad)
    }

    /// The jcc condition of a branch mnemonic, `None` for `jmp`; a
    /// non-branch is refused.
    fn branch_cc(insn: &super::asm::AsmInsn) -> Emit<Option<Cc>> {
        let super::asm::Mnemonic::Table(name) = insn.mnemonic else {
            return fail("inline asm: label operand on a non-jump");
        };
        let cc = jcc_cond(name);
        if cc.is_none() && !matches!(name, "jmp" | "jmpq") {
            return fail("inline asm: label operand on a non-jump");
        }
        Ok(cc)
    }

    fn emit_insn(
        &self,
        ii: usize,
        insn: &super::asm::AsmInsn,
        out: &mut Out,
        layout: &mut AsmLayout,
        long_sites: &mut alloc::collections::BTreeSet<usize>,
    ) -> Emit {
        let pending_at = if matches!(insn.mnemonic, super::asm::Mnemonic::Prefix(_)) {
            layout.prefix_run.get_or_insert(out.cx.code.len());
            None
        } else {
            layout.prefix_run.take()
        };
        if let Some(ok) = self.emit_directive(insn, out.cx.code, out.cx.text_align, layout) {
            return ok;
        }
        if let Some(ok) = self.emit_address_operand(insn, out, layout) {
            return ok;
        }
        if let Some(ok) = self.emit_branch(ii, insn, out, layout, long_sites) {
            return ok;
        }
        let resolved = self.resolve_operands(insn, out.cx.code.len(), layout)?;
        self.encode_insn(ii, insn, resolved, pending_at, out, layout)
    }

    /// A label definition or a layout / data directive, which encode no
    /// instruction; `None` when `insn` is an instruction.
    fn emit_directive(
        &self,
        insn: &super::asm::AsmInsn,
        code: &mut CodeBuf,
        text_align: &mut usize,
        layout: &mut AsmLayout,
    ) -> Option<Emit> {
        use super::asm::{AsmOpnd, Mnemonic};
        // A local-label definition marks the current offset.
        if let Some(num) = insn.label_def {
            layout.label_defs.push((num, code.len()));
            return Some(Ok(()));
        }
        // `.align` / `.p2align` / `.balign` pad the unit's text stream to the
        // boundary section-relative, raising the section alignment above the
        // default when needed; the default fill is the multi-byte NOP
        // sequence. A label operand resolves against the definitions already
        // emitted.
        if let Some(crate::badc_codegen::asm::AsmSectionItem::Align {
            spec,
            fill,
            max,
            nops,
        }) = &insn.layout
        {
            let at = code.len();
            let n = match spec.bytes(&|name| {
                crate::badc_codegen::asm::template_label_offset(
                    name,
                    at,
                    &layout.label_defs,
                    self.label_names,
                )
                .filter(|&off| off <= at as i64)
            }) {
                Ok(n) => n,
                Err(e) => return Some(fail(e)),
            };
            *text_align = (*text_align).max(n as usize);
            let gap = crate::badc_codegen::asm::align_gap(at as i64, n as i64, *max) as usize;
            if let Err(e) = crate::badc_codegen::asm::push_align_fill(
                code,
                gap,
                *fill,
                true,
                *nops,
                layout.after_insn,
            ) {
                return Some(fail(e));
            }
            code.describe(at, || alloc::format!(".balign {n}"));
            return Some(Ok(()));
        }
        // A raw-byte piece (a hex-byte run or a `.byte` family directive) is
        // data as far as alignment is concerned.
        if insn.mnemonic == Mnemonic::RawBytes {
            let at = code.len();
            code.extend_from_slice(&insn.bytes);
            code.describe(at, || t::data(1, &insn.bytes));
            layout.after_insn = false;
            return Some(Ok(()));
        }
        // `.skip count, fill`: `count` resolves against the section
        // replacement length and the template labels already emitted (a
        // patch site's original is padded to the longer of the two so the
        // replacement fits over it).
        if insn.mnemonic == Mnemonic::Skip {
            let expr = insn.sym_exprs.first().map_or("0", |e| e.as_str());
            let Some(count) = self.expr_value(expr, code.len(), layout) else {
                return Some(fail("inline asm: `.skip` count is not a constant"));
            };
            if count < 0 {
                return Some(fail("inline asm: `.skip` count is negative"));
            }
            let unit: &[u8] = if insn.bytes.is_empty() {
                &[0]
            } else {
                &insn.bytes
            };
            let at = code.len();
            for _ in 0..count {
                code.extend_from_slice(unit);
            }
            code.describe(at, || {
                alloc::format!(".fill {count}, {}, {:#x}", unit.len(), {
                    let mut v = 0u64;
                    for (i, b) in unit.iter().enumerate() {
                        v |= u64::from(*b) << (8 * i);
                    }
                    v
                })
            });
            layout.after_insn = false;
            return Some(Ok(()));
        }
        // A data directive with operand references (`.long %c0`): each
        // argument is a compile-time constant or a value over template
        // labels, emitted little-endian at the directive width.
        if let Mnemonic::Data(w) = insn.mnemonic {
            for o in &insn.operands {
                let v = match *o {
                    AsmOpnd::Imm(v) => v,
                    AsmOpnd::RefConst { idx, .. } | AsmOpnd::Ref { idx, .. } => {
                        match self.stmt.const_of(idx) {
                            Some(v) => v,
                            None => {
                                return Some(fail("inline asm: non-constant data-directive value"));
                            }
                        }
                    }
                    AsmOpnd::ImmSym { expr } => {
                        let Some(text) = insn.sym_exprs.get(expr as usize) else {
                            return Some(fail("inline asm: data-directive expression is missing"));
                        };
                        match self.expr_value(text, code.len(), layout) {
                            Some(v) => v,
                            None => {
                                layout
                                    .expr_fixups
                                    .push((code.len(), code.len(), w, text.clone()));
                                0
                            }
                        }
                    }
                    _ => return Some(fail("inline asm: unsupported data-directive value")),
                };
                let at = code.len();
                code.extend_from_slice(&(v as u64).to_le_bytes()[..w as usize]);
                code.describe(at, || t::data(w, &(v as u64).to_le_bytes()[..w as usize]));
            }
            layout.after_insn = false;
            return Some(Ok(()));
        }
        None
    }

    /// `%P` / `%c` naming a link-time address (not a compile-time constant):
    /// the operand's captured value is the address. `lea` materializes it
    /// into the destination; `call` / `jmp` branch to the symbol directly,
    /// through the fixup or relocation channel a bare-symbol branch takes.
    /// `None` when the instruction carries no such operand.
    fn emit_address_operand(
        &self,
        insn: &super::asm::AsmInsn,
        out: &mut Out,
        layout: &mut AsmLayout,
    ) -> Option<Emit> {
        use super::asm::{AsmOpnd, Mnemonic};
        let (k, idx) = insn
            .operands
            .iter()
            .enumerate()
            .find_map(|(k, o)| match *o {
                AsmOpnd::RefConst { idx, .. } if self.stmt.const_of(idx).is_none() => {
                    Some((k, idx))
                }
                _ => None,
            })?;
        let name = match insn.mnemonic {
            Mnemonic::Table(n) => n,
            _ => "",
        };
        match name {
            "lea" | "leaq" if k == 0 && insn.operands.len() == 2 => {
                let dst = match insn.operands[1] {
                    AsmOpnd::Reg { reg, .. } if reg < 16 => reg,
                    AsmOpnd::Ref { idx, .. } => match self.tpl.op_reg[idx as usize] {
                        Some(r) => r,
                        None => {
                            return Some(fail("inline asm: `lea` destination must be a register"));
                        }
                    },
                    _ => return Some(fail("inline asm: `lea` destination must be a register")),
                };
                // An operand given a register holds its value -- a memory
                // operand's, its address -- there once the transfers ran;
                // the argument's own place may have been reused by them.
                let src = match self.tpl.op_reg[idx as usize] {
                    Some(r) => Ok(ArgSrc::Gpr(r)),
                    None => self.scratch.late_src(self.stmt, idx as usize),
                };
                let src = match src {
                    Ok(src) => src,
                    Err(e) => return Some(Err(e)),
                };
                if let Err(e) = self.scratch.emit_value(out, self.stmt, src, Reg(dst)) {
                    return Some(Err(e));
                }
            }
            "call" | "callq" | "jmp" | "jmpq" if insn.operands.len() == 1 => {
                // E8 / E9 with a rel32: an in-unit function takes the
                // fixup pass, any other a call relocation against its
                // name. An indirect form would bypass the retpoline the
                // build may require and, under IBT, land on no `endbr64`.
                let is_call = name.starts_with("call");
                let native_offset = out.cx.code.len();
                match self.stmt.riprel_target(idx) {
                    Some(AsmRipSym::Text { ent_pc }) => out.fixups.push(super::encode::Fixup {
                        native_offset,
                        target_ent_pc: ent_pc,
                        kind: super::encode::BranchKind::Call,
                    }),
                    Some(AsmRipSym::Extern { name, offset: 0 }) => out
                        .cx
                        .asm_extern_call_sites
                        .push(super::UserExternCallSite {
                            instr_offset: native_offset,
                            symbol_name: name,
                            is_tail: !is_call,
                        }),
                    _ => {
                        return Some(fail(
                            "inline asm: `%c`/`%P` branch target is not a function address",
                        ));
                    }
                }
                push_rel32(out.cx.code, is_call);
            }
            _ => {
                return Some(fail(
                    "inline asm: `%c`/`%P` address operand outside lea/call/jmp",
                ));
            }
        }
        layout.after_insn = true;
        Some(Ok(()))
    }

    /// `loop` / `loope` / `loopne` / `jrcxz` / `jecxz` to a local label of the
    /// stream. They have only the rel8 form (SDM Vol. 2A, LOOPcc and Jcc), so
    /// a target past the byte's reach, or bound at link time, has no encoding.
    #[allow(clippy::too_many_arguments)]
    fn emit_short_label_branch(
        &self,
        name: &str,
        op: u8,
        num: u32,
        forward: bool,
        ii: usize,
        out: &mut Out,
        layout: &mut AsmLayout,
        long_sites: &alloc::collections::BTreeSet<usize>,
    ) -> Emit {
        if self.weak_target_name(num).is_some() {
            return fail(alloc::format!("inline asm: `{name}` to a weak label"));
        }
        if long_sites.contains(&ii) {
            return fail(alloc::format!(
                "inline asm: `{name}` target out of rel8 reach"
            ));
        }
        let prefix = e3_branch_prefix(name, super::table::Mode::Bits64).or_else(fail)?;
        let code = &mut *out.cx.code;
        let at = code.len();
        code.note_branch();
        code.extend_from_slice(prefix.as_slice());
        code.extend_from_slice(&[op, 0]);
        let field = 1 + prefix.is_some() as u8;
        code.describe(at, || {
            t::Text::with(
                &alloc::format!("{name} "),
                t::Operand::PcRel { field, width: 1 },
                "",
            )
        });
        layout.label_fixups.push(LabelFixup {
            at: code.len() - 1,
            width: 1,
            end: code.len(),
            num,
            forward,
            ii,
        });
        layout.after_insn = true;
        Ok(())
    }

    /// The direct-branch forms: a jmp / jcc to a local label or to an
    /// `asm goto` label, a `call` / `jmp` to a symbol.
    /// `None` when `insn` is none of these.
    fn emit_branch(
        &self,
        ii: usize,
        insn: &super::asm::AsmInsn,
        out: &mut Out,
        layout: &mut AsmLayout,
        long_sites: &mut alloc::collections::BTreeSet<usize>,
    ) -> Option<Emit> {
        use super::asm::{AsmOpnd, Mnemonic};
        let code = &mut *out.cx.code;
        // The direct-branch forms carry no REX byte, so a prefix on one
        // would be dropped rather than encoded.
        if insn.rex.is_some()
            && (matches!(
                insn.operands.first(),
                Some(AsmOpnd::Label { .. } | AsmOpnd::GotoLabel(_))
            ) || (!insn.sym_exprs.is_empty() && insn.operands.is_empty()))
        {
            return Some(fail("inline asm: a `rex` prefix on a direct branch"));
        }
        // A jmp / jcc to a local label. A target the unit binds weak keeps
        // the rel32 form and relocates against the name. A target this
        // stream defines relaxes to the rel8 form unless a round lengthened
        // it; a target outside the stream keeps rel32 for the section pass.
        if let Some(&AsmOpnd::Label { num, forward }) = insn.operands.first() {
            // A `call` to a local label is the rel32 near call, which has no
            // shorter form, and so is `xbegin` naming its abort handler.
            if matches!(insn.mnemonic, Mnemonic::Table("call" | "callq" | "xbegin")) {
                match insn.mnemonic {
                    Mnemonic::Table("xbegin") => {
                        super::encode::emit_rel(code, super::table::Mnem::Xbegin, false, 0)
                    }
                    _ => push_rel32(code, true),
                }
                match self.weak_target_name(num) {
                    Some(n) => out.cx.asm_sym_fixups.push(super::AsmSymFixup {
                        instr_offset: code.len() - 4,
                        kind: crate::badc_codegen::asm::AsmRelocKind::JumpRel,
                        target: crate::badc_codegen::asm::AsmSectionTarget::Symbol(n),
                        addend: -4,
                    }),
                    None => layout.label_fixups.push(LabelFixup {
                        at: code.len() - 4,
                        width: 4,
                        end: code.len(),
                        num,
                        forward,
                        ii,
                    }),
                }
                layout.after_insn = true;
                return Some(Ok(()));
            }
            if let Mnemonic::Table(name) = insn.mnemonic
                && let Some(op) = short_branch_opcode(name)
            {
                return Some(
                    self.emit_short_label_branch(
                        name, op, num, forward, ii, out, layout, long_sites,
                    ),
                );
            }
            let cc = match Self::branch_cc(insn) {
                Ok(cc) => cc,
                Err(e) => return Some(Err(e)),
            };
            if let Some(n) = self.weak_target_name(num) {
                emit_rel32_branch(code, cc);
                out.cx.asm_sym_fixups.push(super::AsmSymFixup {
                    instr_offset: code.len() - 4,
                    kind: crate::badc_codegen::asm::AsmRelocKind::JumpRel,
                    target: crate::badc_codegen::asm::AsmSectionTarget::Symbol(n),
                    addend: -4,
                });
                layout.after_insn = true;
                return Some(Ok(()));
            }
            let in_stream = self.stream_defs.iter().any(|&(n, di)| {
                n == num
                    && (num >= super::asm::NAMED_LABEL_BASE
                        || if forward { di > ii } else { di < ii })
            });
            let width: u8 = if in_stream && !long_sites.contains(&ii) {
                match cc {
                    Some(cc) => super::encode::emit_jcc_rel8(code, cc, 0),
                    None => super::encode::emit_jmp_rel8(code, 0),
                }
                1
            } else {
                emit_rel32_branch(code, cc);
                4
            };
            layout.label_fixups.push(LabelFixup {
                at: code.len() - width as usize,
                width,
                end: code.len(),
                num,
                forward,
                ii,
            });
            layout.after_insn = true;
            return Some(Ok(()));
        }
        // A jmp / jcc to an `asm goto` label (`%lK`): the rel32 form; the
        // site is patched to its exit below.
        if let Some(&AsmOpnd::GotoLabel(k)) = insn.operands.first() {
            let Some(row) = self.goto_row else {
                return Some(fail("inline asm: `%l` label reference outside `asm goto`"));
            };
            if 1 + k as usize >= row.len() {
                return Some(fail("inline asm: `%l` label index out of range"));
            }
            // A block's place is decided after the statement, past any
            // byte's reach guarantee.
            if let Mnemonic::Table(name) = insn.mnemonic
                && short_branch_opcode(name).is_some()
            {
                return Some(fail(alloc::format!(
                    "inline asm: `{name}` has only a rel8 form, which cannot reach an `asm goto` label"
                )));
            }
            let cc = match Self::branch_cc(insn) {
                Ok(cc) => cc,
                Err(e) => return Some(Err(e)),
            };
            let site = code.len();
            emit_rel32_branch(code, cc);
            let kind = match cc {
                Some(cc) => LocalBranchKind::Jcc(cc),
                None => LocalBranchKind::Jmp,
            };
            layout.goto_sites.push((site, kind, k as usize));
            layout.after_insn = true;
            return Some(Ok(()));
        }
        // A direct `call` / `jmp` to a symbol: E8 / E9 with a rel32 the fixup
        // pass patches once every function's address is final. Other
        // instructions with a symbol expression (a `$symbol` immediate, a
        // symbol-displacement memory operand) resolve through their operands.
        if let Some(name) = insn.sym_exprs.first().filter(|_| insn.operands.is_empty())
            && matches!(insn.mnemonic, Mnemonic::Table("call" | "jmp"))
        {
            let is_call = matches!(insn.mnemonic, Mnemonic::Table(n) if n.starts_with("call"));
            // The name may embed operand references (`helper_%c0`).
            let name = match crate::badc_codegen::asm::resolve_asm_symbol_target(
                name,
                &crate::badc_codegen::asm::X64_SYMBOL_SUBST,
                &|i| self.stmt.const_of(i),
            ) {
                Ok(n) => n,
                Err(e) => return Some(fail(e)),
            };
            let name = match crate::badc_codegen::asm::split_reloc_op(&name) {
                Some((bare, crate::badc_codegen::asm::AsmRelocOp::Plt)) => bare,
                _ => name,
            };
            // The code stream's branch channels name a symbol with no addend.
            // TODO carry an addend on the call site and the fixup.
            let Some(name) = crate::badc_codegen::asm::parse_asm_symbol(&name) else {
                return Some(fail(
                    "inline asm: a branch to a symbol expression is only supported in a section",
                ));
            };
            // `native_offset` is the opcode byte; the fixup pass patches the
            // rel32 at +1 against the 5-byte end.
            let native_offset = code.len();
            match self.stmt.name2entpc.get(name.as_str()) {
                Some(&ent_pc) => out.fixups.push(super::encode::Fixup {
                    native_offset,
                    target_ent_pc: ent_pc,
                    kind: super::encode::BranchKind::Call,
                }),
                // Not defined here: a call relocation against the name, as
                // for a compiler-emitted call to an extern function.
                None => out
                    .cx
                    .asm_extern_call_sites
                    .push(super::UserExternCallSite {
                        instr_offset: native_offset,
                        symbol_name: name.clone(),
                        is_tail: !is_call,
                    }),
            }
            push_rel32(code, is_call);
            layout.after_insn = true;
            return Some(Ok(()));
        }
        // A `jcc` to a bare symbol resolves against a section label; only
        // file-scope section code carries that resolution.
        if !insn.sym_exprs.is_empty()
            && insn.operands.is_empty()
            && matches!(insn.mnemonic, Mnemonic::Table(n) if jcc_cond(n).is_some())
        {
            return Some(fail(
                "inline asm: a conditional branch to a symbol is only supported in file-scope asm",
            ));
        }
        None
    }

    /// Resolve the operands to concrete registers, immediates and memory
    /// references.
    fn resolve_operands(
        &self,
        insn: &super::asm::AsmInsn,
        at: usize,
        layout: &AsmLayout,
    ) -> Emit<ResolvedOperands> {
        let mut r = ResolvedOperands {
            concrete: alloc::vec::Vec::new(),
            operand_seg: None,
            riprel_reloc: None,
            label_rip: None,
            imm_expr: None,
            disp_expr: None,
        };
        for o in &insn.operands {
            let c = self.resolve_operand(o, insn, at, layout, &mut r)?;
            r.concrete.push(c);
        }
        Ok(r)
    }

    fn resolve_operand(
        &self,
        o: &super::asm::AsmOpnd,
        insn: &super::asm::AsmInsn,
        at: usize,
        layout: &AsmLayout,
        r: &mut ResolvedOperands,
    ) -> Emit<super::asm::Concrete> {
        use super::asm::{AsmOpnd, Concrete};
        let stmt = self.stmt;
        Ok(match *o {
            AsmOpnd::Imm(val) => Concrete::Imm(val),
            AsmOpnd::HighReg(n) => Concrete::HighReg(n),
            AsmOpnd::HighRef(idx) => {
                match super::asm::resolve_high_ref(idx, &stmt.asm.operands, &self.tpl.op_reg) {
                    Ok(c) => c,
                    Err(m) => return fail(m),
                }
            }
            // `%cN` / `%PN` with a compile-time constant (the address case
            // was handled above): a bare immediate.
            AsmOpnd::RefConst { idx, .. } => match stmt.const_of(idx) {
                Some(v) => Concrete::Imm(v),
                None => {
                    return fail(alloc::format!(
                        "inline asm: non-constant `%c`/`%P` operand `%{idx}`: the operand is {}",
                        stmt.operand_form(idx)
                    ));
                }
            },
            // A bare `%cN` / `%PN` memory reference: a constant addresses
            // absolutely (the percpu form under a `%%gs:` / `%%fs:`
            // override), a link-time address RIP-relative, as for `%a`.
            // TODO: a `%c` symbol operand is an absolute reference, which a
            // non-PIC code model needs.
            AsmOpnd::AbsMemRef { idx, symbolic } => {
                self.resolve_const_ref_mem(idx, insn, false, symbolic, r)?
            }
            AsmOpnd::Reg { reg, size } => Concrete::Reg { reg, size },
            AsmOpnd::Ref { idx, size } => self.resolve_ref(idx, size, insn, r)?,
            AsmOpnd::Mem {
                base,
                index,
                scale,
                disp,
            } => self.resolve_mem(base, index, scale, disp, insn, r)?,
            // An absolute `seg:disp` reference; the segment prefix rides the
            // instruction. A symbol address needs a relocation the
            // function-body stream does not carry.
            AsmOpnd::AbsMem { sym: Some(_), .. } => {
                return fail(
                    "inline asm: an absolute symbol address is only supported in \
                     file-scope asm",
                );
            }
            AsmOpnd::Vsib {
                base,
                index,
                scale,
                disp,
            } => match self.address_reg(base) {
                Some(base) => Concrete::Vsib {
                    base,
                    index,
                    scale,
                    disp,
                },
                None => return fail("inline asm: a VSIB base must be a register"),
            },
            AsmOpnd::AbsMem { disp, sym: None } => {
                match super::asm::abs_operand(
                    super::table::Mode::Bits64,
                    insn.mnemonic,
                    disp,
                    self.mem_size_or_quad(insn),
                ) {
                    Ok(c) => c,
                    Err(e) => return fail(e),
                }
            }
            // A literal-displacement `disp(%rip)`: no relocation, the address
            // is `rip + disp`.
            AsmOpnd::RipRel { disp } => Concrete::RipRel {
                disp,
                size: self.mem_size_or_quad(insn),
            },
            // `%cN(%%rip)` / `%PN(%%rip)`: a compile-time constant becomes
            // the disp32 literal; a link-time address takes a RIP-relative
            // relocation, as for `%a`.
            AsmOpnd::RipRelRef { idx, symbolic } => {
                self.resolve_const_ref_mem(idx, insn, true, symbolic, r)?
            }
            // `disp(,%index,scale)`: a no-base scaled-index reference. A
            // symbol displacement needs an absolute relocation the
            // function-body stream does not carry.
            AsmOpnd::IndexMem {
                index,
                scale,
                disp,
                sym,
            } => {
                if sym.is_some() {
                    return fail(
                        "inline asm: a symbol-displacement memory operand is only supported in file-scope asm",
                    );
                }
                let Some(index) = self.address_reg(index) else {
                    return fail("inline asm: memory index must be a register operand");
                };
                Concrete::IndexMem {
                    index,
                    scale,
                    disp,
                    size: self.mem_size_or_quad(insn),
                }
            }
            // `disp+sym(%base)`: a displacement expression over template
            // labels is a value the stream settles; one naming a symbol
            // needs a relocation only file-scope section code carries.
            AsmOpnd::SymMem {
                base,
                index,
                scale,
                expr,
            } => self.resolve_sym_mem(base, index, scale, expr, insn, at, layout, r)?,
            // `sym(%%rip)`: a PC-relative reference to a named symbol,
            // through the same relocation channel as a `%a` operand.
            AsmOpnd::SymRipRel { expr } => {
                let size = self.mem_size_or_quad(insn);
                // TODO: relocation operators in a function's asm statement.
                if (insn.sym_exprs.get(expr as usize))
                    .is_some_and(|e| crate::badc_codegen::asm::split_reloc_op(e).is_some())
                {
                    return fail(
                        "inline asm: a relocation operator is only supported in file-scope asm",
                    );
                }
                // The in-function channel names a symbol and an offset, so
                // a displacement over a label difference has nowhere to
                // resolve.
                let Some((name, addend)) = insn
                    .sym_exprs
                    .get(expr as usize)
                    .and_then(|e| crate::badc_codegen::asm::asm_expr_sym_addend(e))
                else {
                    return fail(
                        "inline asm: a memory displacement over a label difference is only \
                         supported in file-scope asm",
                    );
                };
                r.riprel_reloc = Some((AsmRipSym::Extern { name, offset: 0 }, addend));
                Concrete::RipRel { disp: 0, size }
            }
            // A `$expr` immediate, under the same rule as a displacement.
            AsmOpnd::ImmSym { expr } => {
                let Some(text) = insn.sym_exprs.get(expr as usize) else {
                    return fail("inline asm: symbol immediate expression is missing");
                };
                match self.expr_value(text, at, layout) {
                    Some(v) => Concrete::Imm(v),
                    None if crate::badc_codegen::asm::is_template_label_expr(
                        text,
                        self.label_names,
                    ) =>
                    {
                        r.imm_expr = Some(text.clone());
                        Concrete::Imm(ABS_LABEL_PLACEHOLDER)
                    }
                    None => {
                        return fail(
                            "inline asm: `$symbol` address immediate is only supported in \
                             file-scope asm",
                        );
                    }
                }
            }
            // A label address immediate: a placeholder wide enough to force
            // the imm32 field; the relocation replaces it.
            AsmOpnd::ImmLabel { .. } => Concrete::Imm(ABS_LABEL_PLACEHOLDER),
            // `LABEL(%rip)`: a zero disp32 the layout patches against the
            // label once the instruction is encoded.
            AsmOpnd::LabelAddr { num, forward } => {
                r.label_rip = Some((num, forward));
                Concrete::RipRel {
                    disp: 0,
                    size: self.mem_size_or_quad(insn),
                }
            }
            // Handled by `emit_branch`; a label reaching operand resolution
            // rode an unsupported form.
            AsmOpnd::Label { .. } | AsmOpnd::GotoLabel(_) => {
                return fail("inline asm: misplaced label reference");
            }
        })
    }

    /// A memory base or index naming a register or a register operand.
    fn address_reg(&self, b: super::asm::AsmMemBase) -> Option<u8> {
        use super::super::ir::AsmConstraint;
        match b {
            super::asm::AsmMemBase::Reg { num, .. } => Some(num),
            super::asm::AsmMemBase::Ref(idx) => self
                .tpl
                .op_reg
                .get(idx as usize)
                .copied()
                .flatten()
                .filter(|_| {
                    !matches!(
                        self.stmt.asm.operands[idx as usize].constraint,
                        AsmConstraint::Fp
                    )
                }),
        }
    }

    /// `%cN` / `%PN` as a memory reference: a compile-time constant is the
    /// displacement literal (RIP-relative under `riprel`, absolute
    /// otherwise), a link-time address a RIP-relative relocation. A bare
    /// `%PN` naming a memory operand is that memory reference.
    fn resolve_const_ref_mem(
        &self,
        idx: u8,
        insn: &super::asm::AsmInsn,
        riprel: bool,
        symbolic: bool,
        r: &mut ResolvedOperands,
    ) -> Emit<super::asm::Concrete> {
        use super::asm::Concrete;
        let stmt = self.stmt;
        let constraint = stmt.asm.operands[idx as usize].constraint;
        if !riprel && matches!(constraint, super::super::ir::AsmConstraint::Mem) {
            if !symbolic {
                return fail(alloc::format!("inline asm: {}", mem_const_modifier(idx)));
            }
            return self.resolve_ref(idx, None, insn, r);
        }
        let size = self.mem_size_or_quad(insn);
        Ok(match stmt.const_of(idx) {
            Some(v) => match (i32::try_from(v), riprel) {
                (Ok(disp), true) => Concrete::RipRel { disp, size },
                (Ok(disp), false) => Concrete::AbsMem { disp, size },
                (Err(_), true) => {
                    return fail("inline asm: RIP-relative displacement out of range");
                }
                (Err(_), false) => return fail("inline asm: absolute displacement out of range"),
            },
            None => match stmt.riprel_target(idx) {
                Some(sym) => {
                    r.riprel_reloc = Some((sym, 0));
                    Concrete::RipRel { disp: 0, size }
                }
                None => {
                    let what = if riprel {
                        "RIP-relative operand"
                    } else {
                        "memory operand"
                    };
                    return fail(alloc::format!(
                        "inline asm: `%c`/`%P` {what} `%{idx}` is not a constant or address: \
                         the operand is {}",
                        stmt.operand_form(idx)
                    ));
                }
            },
        })
    }

    /// A template operand: a memory-constraint operand is the register
    /// holding its address (a file-scope object addresses RIP-relative
    /// instead), an `x` operand its xmm, any other its register or its
    /// constant.
    fn resolve_ref(
        &self,
        idx: u8,
        size: Option<super::super::ir::AsmRegSize>,
        insn: &super::asm::AsmInsn,
        r: &mut ResolvedOperands,
    ) -> Emit<super::asm::Concrete> {
        use super::super::ir::{AsmConstraint, AsmRegSize, AsmSeg};
        use super::asm::Concrete;
        let stmt = self.stmt;
        let op = &stmt.asm.operands[idx as usize];
        let width = op.width;
        Ok(match self.tpl.op_reg[idx as usize] {
            // The address register serves a local, a computed address and the
            // segment forms; a link-time object has none and is RIP-relative.
            Some(reg) if matches!(op.constraint, AsmConstraint::Mem) => {
                // The C operand type is only the default width.
                let size = self
                    .mem_size(size, insn)
                    .unwrap_or(AsmRegSize::from_width(width));
                r.operand_seg = match op.seg {
                    AsmSeg::Gs => Some(0x65),
                    AsmSeg::Fs => Some(0x64),
                    AsmSeg::None => r.operand_seg,
                };
                Concrete::Mem {
                    base: reg,
                    index: None,
                    scale: 1,
                    disp: 0,
                    size,
                }
            }
            None if matches!(op.constraint, AsmConstraint::Mem) => {
                let size = self
                    .mem_size(size, insn)
                    .unwrap_or(AsmRegSize::from_width(width));
                let Some(sym) = stmt.riprel_target(idx) else {
                    return fail("inline asm: memory operand without an address register");
                };
                r.operand_seg = match op.seg {
                    AsmSeg::Gs => Some(0x65),
                    AsmSeg::Fs => Some(0x64),
                    AsmSeg::None => r.operand_seg,
                };
                r.riprel_reloc = Some((sym, 0));
                Concrete::RipRel { disp: 0, size }
            }
            Some(reg) if stmt.asm.operand_class(idx as usize) == AsmConstraint::Fp => {
                Concrete::Reg {
                    reg: super::asm::XMM_BASE + reg,
                    size: size.unwrap_or(AsmRegSize::from_width(width)),
                }
            }
            Some(reg) => Concrete::Reg {
                reg,
                size: size.unwrap_or(AsmRegSize::from_width(width)),
            },
            // A `%N` naming an operand with no register: its constant value.
            None => match stmt.const_of(idx) {
                Some(v) => Concrete::Imm(v),
                None => return fail("inline asm: non-constant immediate operand"),
            },
        })
    }

    /// An explicit `disp(%reg)` memory reference. A `%a` / `disp(%N)` whose
    /// `%N` is an `i`-class symbolic address resolves to no register and
    /// lowers to a RIP-relative reference; a scaled index cannot ride that
    /// form. A constant base addresses absolutely.
    fn resolve_mem(
        &self,
        base: super::asm::AsmMemBase,
        index: Option<super::asm::AsmMemBase>,
        scale: u8,
        disp: i32,
        insn: &super::asm::AsmInsn,
        r: &mut ResolvedOperands,
    ) -> Emit<super::asm::Concrete> {
        use super::asm::{AsmMemBase, Concrete};
        let stmt = self.stmt;
        let size = self.mem_size(None, insn);
        let sym = match base {
            AsmMemBase::Ref(bi) if index.is_none() => stmt.riprel_target(bi),
            _ => None,
        };
        let base = match (self.address_reg(base), sym) {
            (Some(b), _) => b,
            (None, Some(sym)) => {
                r.riprel_reloc = Some((sym, disp as i64));
                return Ok(Concrete::RipRel {
                    disp: 0,
                    size: size.unwrap_or(super::super::ir::AsmRegSize::Quad),
                });
            }
            (None, None) => {
                let AsmMemBase::Ref(bi) = base else {
                    return fail("inline asm: memory base must be a register");
                };
                let abs = stmt
                    .const_of(bi)
                    .filter(|_| index.is_none())
                    .and_then(|v| i32::try_from(v.checked_add(disp as i64)?).ok());
                let Some(disp) = abs else {
                    return fail(alloc::format!(
                        "inline asm: memory base `%{bi}` is not a register, a \
                         constant or a link-time address: the operand is {}",
                        stmt.operand_form(bi)
                    ));
                };
                return Ok(Concrete::AbsMem {
                    disp,
                    size: size.unwrap_or(super::super::ir::AsmRegSize::Quad),
                });
            }
        };
        let index = match index {
            Some(i) => match self.address_reg(i) {
                Some(r) => Some(r),
                None => return fail("inline asm: memory index must be a register operand"),
            },
            None => None,
        };
        Ok(Concrete::Mem {
            base,
            index,
            scale,
            disp,
            size: size.unwrap_or(super::super::ir::AsmRegSize::Quad),
        })
    }

    /// `disp+sym(%base)` with a displacement over template labels.
    #[allow(clippy::too_many_arguments)]
    fn resolve_sym_mem(
        &self,
        base: super::asm::AsmMemBase,
        index: Option<super::asm::AsmMemBase>,
        scale: u8,
        expr: u8,
        insn: &super::asm::AsmInsn,
        at: usize,
        layout: &AsmLayout,
        r: &mut ResolvedOperands,
    ) -> Emit<super::asm::Concrete> {
        use super::asm::{AsmMemBase, Concrete};
        let sym_only = "inline asm: a symbol-displacement memory operand is only \
                        supported in file-scope asm";
        let Some(text) = insn.sym_exprs.get(expr as usize) else {
            return fail(sym_only);
        };
        let text =
            match crate::badc_codegen::asm::substitute_const_refs(text, &|i| self.stmt.const_of(i))
            {
                Ok(t) => t,
                Err(i) => {
                    return fail(alloc::format!("inline asm: operand %{i} is not a constant"));
                }
            };
        if !crate::badc_codegen::asm::is_template_label_expr(&text, self.label_names) {
            return fail(sym_only);
        }
        let disp = match self.expr_value(&text, at, layout) {
            Some(v) => match i32::try_from(v) {
                Ok(d) => d,
                Err(_) => return fail("inline asm: displacement out of range"),
            },
            None => {
                r.disp_expr = Some(text);
                RIPREL_PROBE_DISP
            }
        };
        let reg_of = |b: AsmMemBase| -> Option<u8> {
            match b {
                AsmMemBase::Reg { num, .. } => Some(num),
                AsmMemBase::Ref(i) => self.tpl.op_reg.get(i as usize).copied().flatten(),
            }
        };
        let (Some(base), index) = (reg_of(base), index.map(reg_of)) else {
            return fail("inline asm: memory base is not a register");
        };
        if index == Some(None) {
            return fail("inline asm: memory index is not a register");
        }
        Ok(Concrete::Mem {
            base,
            index: index.flatten(),
            scale,
            disp,
            size: self.mem_size_or_quad(insn),
        })
    }

    /// Encode `insn` over its resolved operands behind the prefix run it
    /// leads, then record the fields the layout or the writers settle: a
    /// label address immediate, an expression displacement or immediate,
    /// and a RIP-relative symbol relocation.
    fn encode_insn(
        &self,
        ii: usize,
        insn: &super::asm::AsmInsn,
        mut resolved: ResolvedOperands,
        pending_at: Option<usize>,
        out: &mut Out,
        layout: &mut AsmLayout,
    ) -> Emit {
        use super::asm::{AsmOpnd, Concrete};
        let abs_label = match insn.operands.first() {
            Some(&AsmOpnd::ImmLabel { num, forward }) => Some((num, forward)),
            _ => None,
        };
        let concrete = &resolved.concrete;
        if abs_label.is_some()
            && concrete
                .iter()
                .filter(|c| matches!(c, Concrete::Imm(_)))
                .count()
                > 1
        {
            return fail("inline asm: a label address immediate with a second immediate");
        }
        let code = &mut *out.cx.code;
        // A segment override comes from a template `%gs:` / `%fs:` or from
        // a `__seg_gs` / `__seg_fs` operand; it joins the prefix statements
        // ahead of the instruction.
        let pending = match pending_at {
            Some(at) => code.split_off(at),
            None => alloc::vec::Vec::new(),
        };
        let insn_at = code.len();
        let addr = super::asm::addr_size(insn, super::table::Mode::Bits64);
        let mut body = alloc::vec::Vec::new();
        if let Err(m) = super::asm::encode(&mut body, addr, insn.mnemonic, insn.suffix, concrete) {
            return fail(m);
        }
        let sized = self.mem_size(None, insn).is_some();
        if let Some(w) = defaulted_width_warning(insn, concrete, sized, super::table::Mode::Bits64)
        {
            (out.cx.asm_warnings).push((
                self.stmt.site,
                crate::badc_codegen::diag::Code::ASM_OPERAND_SIZE,
                w,
            ));
        }
        let sizes = push_legacy_prefixes(code, &body, insn.seg.or(resolved.operand_seg), &pending);
        code.extend_from_slice(&body[sizes..]);
        if let Some(rex) = insn.rex
            && let Err(m) = super::asm::splice_rex(code, insn_at, rex)
        {
            return fail(m);
        }
        // A relocation record anchors a disp32 three bytes past itself, so a
        // field in the first three bytes of the text has none: an empty REX
        // prefix moves it past them, a label ahead stays on the instruction.
        if resolved.riprel_reloc.is_some()
            && let Some((field, _)) = riprel_field(&body, concrete, addr, insn)
            && code.len() - (body.len() - field) < 3
            && let Err(m) = super::asm::splice_rex(code, insn_at, 0x40)
        {
            return fail(m);
        }
        // Each placeholder occupies the last four bytes; it confirms the
        // chosen form put the field there.
        if let Some((num, forward)) = abs_label {
            let Some(at) = take_placeholder(code, &ABS_LABEL_PLACEHOLDER_BYTES) else {
                return fail("inline asm: a label address immediate requires a wider form");
            };
            layout.abs_label_fixups.push((at, num, forward));
        }
        // An immediate would follow the displacement, so a form carrying one
        // is refused rather than patched wrong.
        if let Some(text) = resolved.disp_expr.take() {
            if concrete.iter().any(|c| matches!(c, Concrete::Imm(_))) {
                return fail("inline asm: an expression displacement with an immediate");
            }
            let Some(at) = take_placeholder(code, &RIPREL_PROBE_DISP.to_le_bytes()) else {
                return fail("inline asm: an expression displacement requires a wider form");
            };
            layout.expr_fixups.push((insn_at, at, 4, text));
        }
        if let Some(text) = resolved.imm_expr.take() {
            let Some(at) = take_placeholder(code, &ABS_LABEL_PLACEHOLDER_BYTES) else {
                return fail("inline asm: an expression immediate requires a wider form");
            };
            layout.expr_fixups.push((insn_at, at, 4, text));
        }
        if let Some((num, forward)) = resolved.label_rip.take() {
            let Some((field, _)) = riprel_field(&body, concrete, addr, insn) else {
                return fail("inline asm: RIP-relative displacement field not found");
            };
            layout.label_fixups.push(LabelFixup {
                at: code.len() - (body.len() - field),
                width: 4,
                end: code.len(),
                num,
                forward,
                ii,
            });
        }
        // Both relocation channels place the reloc at `instr_offset + 3`, so
        // the anchor is three bytes before the disp32 field. The addend is
        // the operand's constant offset less the field's 4-byte PC-relative
        // end skew and any immediate trailing the field.
        if let Some((sym, disp)) = resolved.riprel_reloc.take() {
            let Some((field, trailing)) = riprel_field(&body, concrete, addr, insn) else {
                return fail("inline asm: RIP-relative displacement field not found");
            };
            let instr_offset = code.len() - (body.len() - field) - 3;
            let trailing = trailing as i64;
            match sym {
                AsmRipSym::Extern { name, offset } => {
                    out.cx.user_extern_data_refs.push(super::UserExternDataRef {
                        instr_offset,
                        symbol_name: name,
                        direct_pcrel: Some(offset + disp - 4 - trailing),
                        import_slot: false,
                    });
                }
                // The field itself: a template's RIP-relative operand stays
                // RIP-relative under every code model.
                AsmRipSym::Local { data_offset } => {
                    out.cx.data_fixups.push(DataFixup {
                        instr_offset: instr_offset + 3,
                        data_offset: data_offset as u64,
                        addend: disp - trailing,
                        part: AddrPart::Disp32,
                    });
                }
                AsmRipSym::Text { ent_pc } if disp == 0 && trailing == 0 => {
                    out.cx.pending_func_fixups.push((instr_offset, ent_pc));
                }
                AsmRipSym::Text { .. } => {
                    return fail(
                        "inline asm: a displacement on an in-unit function address is not supported",
                    );
                }
            }
        }
        let seg = insn.seg.or(resolved.operand_seg);
        let end = out.cx.code.len();
        out.cx.code.describe(insn_at, || {
            // A catalog instruction reads as the lowering's own do; another
            // as the template spells it.
            let field = riprel_field(&body, concrete, addr, insn)
                .map(|(f, _)| (end - (body.len() - f) - insn_at) as u8);
            let mut text = t::asm_text(&insn.name, insn.mnemonic, insn.suffix, concrete, field);
            if let Some(p) = seg {
                t::segment(&mut text, p);
            }
            // A segment override reads on the memory operand, another
            // prefix ahead of the mnemonic.
            for &b in pending.iter().rev() {
                match b {
                    0x26 | 0x2E | 0x36 | 0x3E | 0x64 | 0x65 => t::segment(&mut text, b),
                    _ => text.insert(0, &alloc::format!("{} ", t::prefix_name(b))),
                }
            }
            text
        });
        layout.after_insn = true;
        Ok(())
    }

    /// Settle each deferred expression field: the layout is final, so a
    /// forward reference now has its definition.
    fn settle_expr_fixups(&self, code: &mut [u8], layout: &AsmLayout) -> Emit {
        for (site, at, width, text) in &layout.expr_fixups {
            let Some(v) = self.expr_value(text, *site, layout) else {
                return fail(alloc::format!(
                    "inline asm: expression `{text}` is not a constant"
                ));
            };
            let w = *width as usize;
            code[*at..*at + w].copy_from_slice(&(v as u64).to_le_bytes()[..w]);
        }
        Ok(())
    }

    /// The main-stream definition a label reference at `at` binds to: a
    /// named label has one definition; a forward `Nf` takes the nearest
    /// after `at`, a backward `Nb` the nearest at or before it.
    fn resolve_label(
        &self,
        layout: &AsmLayout,
        at: usize,
        num: u32,
        forward: bool,
    ) -> Option<usize> {
        crate::badc_codegen::asm::bind_label(&layout.label_defs, num, forward, at)
    }

    /// Lengthen every short branch this layout leaves outside the byte's
    /// reach; `true` when the set grew, so the driver runs another round.
    fn grow_long_sites(
        &self,
        layout: &AsmLayout,
        long_sites: &mut alloc::collections::BTreeSet<usize>,
    ) -> bool {
        let known = long_sites.len();
        for f in &layout.label_fixups {
            if f.width == 1
                && let Some(target) = self.resolve_label(layout, f.at, f.num, f.forward)
                && !(-128..=127).contains(&(target as i64 - f.end as i64))
            {
                long_sites.insert(f.ii);
            }
        }
        long_sites.len() != known
    }

    /// Patch each label reference against the definition it binds to, the
    /// displacement measured from the end of its field. A reference with no
    /// main-stream definition may name a label in a pushed section; it is
    /// returned for the section pass, as is a `$LABEL` immediate, whose field
    /// carries an absolute `.text` relocation.
    fn patch_label_refs(
        &self,
        code: &mut [u8],
        layout: &AsmLayout,
        asm_text_abs_refs: &mut Vec<super::AsmTextAbsRef>,
    ) -> Emit<DeferredRefs> {
        let mut deferred = DeferredRefs {
            displacements: alloc::vec::Vec::new(),
            addresses: alloc::vec::Vec::new(),
        };
        for f in &layout.label_fixups {
            let (at, w) = (f.at, f.width as usize);
            match self.resolve_label(layout, at, f.num, f.forward) {
                Some(target) => {
                    let rel = target as i64 - f.end as i64;
                    code[at..at + w].copy_from_slice(&rel.to_le_bytes()[..w]);
                }
                // Only a target this stream defines takes the short form.
                None if w == 4 => {
                    let addend = at as i64 - f.end as i64;
                    deferred.displacements.push((at, f.num, addend));
                }
                None => return fail("inline asm: undefined local label"),
            }
        }
        for &(at, num, forward) in &layout.abs_label_fixups {
            match self.resolve_label(layout, at, num, forward) {
                Some(target) => asm_text_abs_refs.push(super::AsmTextAbsRef {
                    field_offset: at,
                    target_offset: target,
                }),
                None => deferred.addresses.push((at, num)),
            }
        }
        Ok(deferred)
    }

    /// A named label defined in the main stream is a definition of the unit:
    /// the writers emit a local `.text` symbol and bind a same-name C
    /// reference to it. `.L`-prefixed names are assembler-local
    /// (the renames of multiply defined numeric labels carry that prefix).
    fn record_text_labels(
        &self,
        layout: &AsmLayout,
        asm_text_labels: &mut Vec<super::AsmTextLabel>,
    ) -> Emit {
        for &(num, off) in &layout.label_defs {
            if num < super::asm::NAMED_LABEL_BASE {
                continue;
            }
            let Some(&name) = self
                .label_names
                .get((num - super::asm::NAMED_LABEL_BASE) as usize)
            else {
                continue;
            };
            if crate::badc_codegen::asm::is_local_label(name) {
                continue;
            }
            if asm_text_labels.iter().any(|l| l.name == name) {
                return fail(alloc::format!(
                    "inline asm: symbol `{name}` is already defined"
                ));
            }
            asm_text_labels.push(super::AsmTextLabel {
                name: alloc::string::String::from(name),
                text_offset: off,
            });
        }
        Ok(())
    }

    /// Materialize the `.pushsection` blocks, every label offset now known,
    /// then bind each deferred main-stream reference to its section
    /// definition as a relocation against the target section's symbol. A
    /// number defined more than once was renamed apart, so a label names one
    /// definition, which the reference takes whichever way it points.
    fn materialize_sections(
        &self,
        out: &mut Out,
        layout: &AsmLayout,
        deferred: DeferredRefs,
        section_goto_ks: &core::cell::RefCell<alloc::vec::Vec<usize>>,
    ) -> Emit {
        use crate::badc_codegen::asm::LabelLoc;
        let undefined = "inline asm: undefined local label";
        let no_abs = "inline asm: `$LABEL` address immediate names no local label";
        if self.tpl.blocks.is_empty() {
            if !deferred.displacements.is_empty() {
                return fail(undefined);
            }
            if !deferred.addresses.is_empty() {
                return fail(no_abs);
            }
            return Ok(());
        }
        let names = self.label_names;
        let label_off = |name: &str| -> Option<LabelLoc> {
            let num = if let Some(i) = names.iter().position(|&n| n == name) {
                super::asm::NAMED_LABEL_BASE + i as u32
            } else {
                let digits = name.strip_suffix(['b', 'f']).unwrap_or(name);
                if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                digits.parse().ok()?
            };
            // Sections follow the code textually; a `Nb` (or bare `N`)
            // reference binds to the last definition, `Nf` to the first.
            let forward = name.ends_with('f') && !names.contains(&name);
            let mut defs = layout.label_defs.iter().filter(|&&(n, _)| n == num);
            if forward {
                defs.map(|&(_, off)| off).min()
            } else {
                defs.next_back().map(|&(_, off)| off)
            }
            .map(LabelLoc::Text)
        };
        let stmt = self.stmt;
        let resolver = crate::badc_codegen::asm::AsmOperandResolver {
            const_of: &|idx| stmt.const_of(idx),
            symbol_of: &|idx| stmt.operand_sym(idx),
            form: &|idx| stmt.operand_form(idx),
        };
        // An `asm goto` label operand (`.long %l0 - .`): the goto row's block
        // index; the reloc carries the block and is rewritten after layout.
        let goto_block = |idx: u8| -> Option<u32> {
            let bid = self.goto_row?.get(1 + idx as usize).copied()?;
            section_goto_ks.borrow_mut().push(idx as usize);
            Some(bid)
        };
        let defined = match crate::badc_codegen::asm::materialize_asm_sections(
            &self.tpl.blocks,
            &resolver,
            &label_off,
            &goto_block,
            false,
            out.cx.asm_sections,
        ) {
            Ok(d) => d,
            Err(m) => return fail(alloc::string::String::from(m)),
        };
        let warnings = core::mem::take(&mut out.cx.asm_sections.warnings);
        let site = self.stmt.site;
        (out.cx.asm_warnings).extend(warnings.into_iter().map(|w| (site, w.code, w.text)));
        let label_name = |num: u32| -> Option<alloc::string::String> {
            if num >= super::asm::NAMED_LABEL_BASE {
                self.label_names
                    .get((num - super::asm::NAMED_LABEL_BASE) as usize)
                    .map(|n| alloc::string::String::from(*n))
            } else {
                Some(alloc::format!("{num}"))
            }
        };
        let definition = |num: u32| {
            let name = label_name(num)?;
            defined.iter().find(|d| d.name == name)
        };
        for (at, num, addend) in deferred.displacements {
            let Some(d) = definition(num) else {
                return fail(undefined);
            };
            out.asm_section_text_refs.push(super::AsmSectionTextRef {
                instr_offset: at,
                section_index: d.section_index,
                section_offset: d.offset,
                addend,
                absolute: false,
                kind: crate::badc_codegen::asm::AsmRelocKind::Data,
            });
        }
        // The absolute form of the same binding: no end skew.
        for (at, num) in deferred.addresses {
            let Some(d) = definition(num) else {
                return fail(no_abs);
            };
            out.asm_section_text_refs.push(super::AsmSectionTextRef {
                instr_offset: at,
                section_index: d.section_index,
                section_offset: d.offset,
                addend: 0,
                absolute: true,
                kind: crate::badc_codegen::asm::AsmRelocKind::Data,
            });
        }
        Ok(())
    }

    /// Flag outputs: the template's condition flags are still live here,
    /// so each `=@cc<cond>` materializes with `set<cond>` into its
    /// register's low byte, zero-extended. Runs before the store-backs,
    /// whose `mov`s would otherwise follow the template first.
    fn emit_flag_outputs(&self, code: &mut CodeBuf) -> Emit {
        use super::super::ir::AsmConstraint;
        let out_vals = self.stmt.func.asm_output_values(self.stmt.site);
        for (i, op) in self.stmt.asm.operands.iter().enumerate() {
            let AsmConstraint::Flags(nibble) = op.constraint else {
                continue;
            };
            if op.value
                && out_vals.iter().any(|&(j, v)| {
                    j == i
                        && self
                            .stmt
                            .alloc
                            .selection
                            .branch_fused
                            .get(v as usize)
                            .copied()
                            .unwrap_or(false)
                })
            {
                continue;
            }
            let Some(cc) = super::encode::Cc::from_nibble(nibble) else {
                return fail("inline asm: bad flag-output condition");
            };
            let Some(r) = self.tpl.op_reg[i] else {
                return fail("inline asm: flag output without a register");
            };
            super::encode::emit_setcc_r8(code, cc, Reg(r));
            super::encode::emit_movzx_r_r8(code, Reg(r), Reg(r));
        }
        Ok(())
    }

    /// The store-backs and restores of the fall-through path, then the
    /// `asm goto` exits: a `%lK` reference leaves the statement mid-template,
    /// so it lands on a trampoline repeating the exit sequence and jumping to
    /// the label's block through the enclosing function's branch fixups (a
    /// label targeting the fall-through block reuses the fall-through exit).
    /// Every reference takes that channel, a branch of the template and a
    /// section field publishing the label's address alike, so no path leaves
    /// the statement without the exit sequence. With an empty exit sequence
    /// the template branch itself rides the function's branch fixups, pinned
    /// to its long form, and a section field keeps the block.
    fn emit_exits(
        &self,
        out: &mut Out,
        layout: &AsmLayout,
        goto_direct: bool,
        goto_ctx: Option<&mut AsmGotoCtx<'_>>,
        section_goto_ks: &[usize],
    ) -> Emit<Option<GotoExits>> {
        let op_reg = &self.tpl.op_reg;
        let exit_start = out.cx.code.len();
        self.scratch.emit_outputs(out, self.stmt, op_reg)?;
        self.scratch.emit_restore(out.cx.code);
        let Some(ctx) = goto_ctx else {
            return Ok(None);
        };
        if goto_direct {
            for &(site, kind, k) in &layout.goto_sites {
                ctx.branch_fixups.push(BranchFixup {
                    site: site + kind.opcode_len(),
                    target: ctx.row[1 + k],
                    kind,
                    short: false,
                    pinned_long: true,
                });
            }
            return Ok(None);
        }
        let tramp_ks: alloc::vec::Vec<usize> = layout
            .goto_sites
            .iter()
            .map(|&(_, _, k)| k)
            .chain(section_goto_ks.iter().copied())
            .collect();
        let mut tramp_at: alloc::vec::Vec<Option<usize>> = alloc::vec![None; ctx.row.len() - 1];
        if tramp_ks.iter().any(|&k| ctx.row[1 + k] != ctx.row[0]) {
            let skip_site = out.cx.code.len() + 1;
            super::encode::emit_jmp_rel32(out.cx.code, 0);
            for &k in &tramp_ks {
                if ctx.row[1 + k] == ctx.row[0] || tramp_at[k].is_some() {
                    continue;
                }
                tramp_at[k] = Some(out.cx.code.len());
                self.scratch.emit_outputs(out, self.stmt, op_reg)?;
                self.scratch.emit_restore(out.cx.code);
                emit_local_branch(
                    out.cx.code,
                    ctx.branch_fixups,
                    ctx.branch_short,
                    LocalBranchKind::Jmp,
                    ctx.row[1 + k],
                );
            }
            let code = &mut *out.cx.code;
            let rel = (code.len() - (skip_site + 4)) as i32;
            code[skip_site..skip_site + 4].copy_from_slice(&rel.to_le_bytes());
        }
        let code = &mut *out.cx.code;
        for &(site, kind, k) in &layout.goto_sites {
            let target = tramp_at[k].unwrap_or(exit_start);
            let at = site + kind.opcode_len();
            let rel = target as i64 - (at + 4) as i64;
            code[at..at + 4].copy_from_slice(&(rel as i32).to_le_bytes());
        }
        Ok(Some(GotoExits {
            tramp_at,
            exit_start,
        }))
    }

    /// Retarget this statement's section `%lK` relocations from the label's
    /// block to the label's trampoline, the address a `%lK` branch of the
    /// template reaches. `marks` holds the per-section relocation counts from
    /// before the statement, so only its own relocations move.
    fn retarget_section_gotos(
        &self,
        sections: &mut crate::badc_codegen::asm::AsmSectionSink,
        marks: &[usize],
        exits: &GotoExits,
        section_goto_ks: &[usize],
    ) {
        use crate::badc_codegen::asm::AsmSectionTarget;
        let Some(row) = self.goto_row else { return };
        let target_of = |bid: u32| -> Option<usize> {
            section_goto_ks
                .iter()
                .find(|&&k| row.get(1 + k).copied() == Some(bid))
                .map(|&k| exits.tramp_at[k].unwrap_or(exits.exit_start))
        };
        for (i, s) in sections.relocs_mut().iter_mut().enumerate() {
            let start = marks.get(i).copied().unwrap_or(0);
            for r in s.relocs.iter_mut().skip(start) {
                if let AsmSectionTarget::TextBlock(bid) = r.target
                    && let Some(off) = target_of(bid)
                {
                    r.target = AsmSectionTarget::Text(off);
                }
            }
        }
    }
}

/// Where an `asm goto` statement's exit sequences ended up: the trampoline
/// per label it references, and the fall-through exit the rest share.
struct GotoExits {
    tramp_at: alloc::vec::Vec<Option<usize>>,
    exit_start: usize,
}

/// A template's `call` or `jmp` with a zero rel32 a fixup or a relocation
/// fills; the template's own branches are not the lowering's.
fn push_rel32(code: &mut CodeBuf, is_call: bool) {
    let m = if is_call {
        super::table::Mnem::Call
    } else {
        super::table::Mnem::Jmp
    };
    super::encode::emit_rel(code, m, false, 0);
}

/// A `jmp` / `jcc` in the rel32 form with a zero displacement.
fn emit_rel32_branch(code: &mut CodeBuf, cc: Option<Cc>) {
    match cc {
        Some(cc) => super::encode::emit_jcc_rel32(code, cc, 0),
        None => super::encode::emit_jmp_rel32(code, 0),
    }
}

/// The offset of a four-byte placeholder ending the stream, zeroed for the
/// relocation or the settled value to fill; `None` when the encoding did
/// not put the field there.
fn take_placeholder(code: &mut [u8], placeholder: &[u8; 4]) -> Option<usize> {
    if code.len() < 4 || code[code.len() - 4..] != placeholder[..] {
        return None;
    }
    let at = code.len() - 4;
    code[at..].fill(0);
    Some(at)
}

/// One layout attempt under the branch forms `long_sites` fixes. Returns
/// with the set grown, ahead of any patching or section materialization,
/// when a short branch does not reach; the driver above rolls back what
/// the attempt emitted.
fn emit_inline_asm_once(
    out: &mut Out,
    asm: &super::super::ir::AsmBlock,
    args: &[u32],
    site: super::super::ir::ValueId,
    fcx: &FnCtx,
    mut goto_ctx: Option<AsmGotoCtx<'_>>,
    long_sites: &mut alloc::collections::BTreeSet<usize>,
) -> Emit {
    // A statement that lowers to nothing keeps only its IR-level ordering
    // effect; `asm_scratch_bytes` reserved no region for it.
    if crate::badc_codegen::asm::asm_statement_is_noop(
        asm,
        crate::badc_codegen::asm::AsmComments::X86,
    ) {
        return Ok(());
    }
    let stmt = AsmStmt {
        fcx,
        asm,
        site,
        args,
        target: fcx.target,
        func: fcx.func,
        alloc: fcx.alloc,
        frame: fcx.frame,
        name2entpc: fcx.name2entpc,
        extern_data_names: fcx.extern_data_names,
        extern_code_names: fcx.extern_code_names,
    };
    let goto_row = goto_ctx.as_ref().map(|c| c.row);
    // `%lK` indices the statement's sections reference, and the per-section
    // relocation counts ahead of them, which bound the retarget below to
    // this statement's own relocations.
    let section_goto_ks = core::cell::RefCell::new(alloc::vec::Vec::<usize>::new());
    let reloc_marks: alloc::vec::Vec<usize> = if goto_ctx.is_some() {
        out.cx
            .asm_sections
            .relocs_mut()
            .iter()
            .map(|s| s.relocs.len())
            .collect()
    } else {
        alloc::vec::Vec::new()
    };
    let bound =
        super::frame::asm_binds_directly(fcx.func, asm, args, fcx.frame.fixed_regs, fcx.target)
            .then(|| bind_operands(&stmt))
            .transpose()?;
    let tpl = prepare_template(
        &stmt,
        out.cx.asm_sections,
        goto_row,
        &section_goto_ks,
        bound.as_ref().map(|b| b.op_reg.as_slice()),
    )?;
    (out.cx.asm_warnings).extend(tpl.warnings.iter().map(|(c, w)| (site, *c, w.clone())));
    let label_names = super::asm::scan_label_names(&tpl.code);
    let weak_names =
        crate::badc_codegen::asm::asm_weak_only_names(&tpl.blocks, out.cx.asm_sections);
    let stream_defs: alloc::vec::Vec<(u32, usize)> = tpl
        .insns
        .iter()
        .enumerate()
        .filter_map(|(ii, insn)| insn.label_def.map(|n| (n, ii)))
        .collect();
    let scratch = AsmScratch::new(&stmt, &tpl.op_reg, bound)?;
    let goto_direct = scratch.goto_direct(asm);
    scratch.emit_saves(out.cx.code);
    scratch.emit_inputs(out, &stmt, &tpl.op_reg)?;
    // Measured against the sink the sections merge into, so this and the
    // materialization settle every branch form the same way.
    let section_measure = match crate::badc_codegen::asm::measure_asm_section_offsets(
        &tpl.blocks,
        &|idx| stmt.const_of(idx),
        false,
        out.cx.asm_sections,
    ) {
        Ok(m) => m,
        Err(m) => return fail(alloc::string::String::from(m)),
    };
    let pass = AsmPass {
        stmt: &stmt,
        tpl: &tpl,
        label_names: &label_names,
        weak_names: &weak_names,
        stream_defs,
        section_measure,
        scratch: &scratch,
        goto_row,
    };
    // The template opens right after the function's compiled code, so the
    // last byte came from an instruction.
    let mut layout = AsmLayout {
        after_insn: true,
        ..Default::default()
    };
    for (ii, insn) in tpl.insns.iter().enumerate() {
        pass.emit_insn(ii, insn, out, &mut layout, long_sites)?;
    }
    pass.settle_expr_fixups(out.cx.code, &layout)?;
    if pass.grow_long_sites(&layout, long_sites) {
        return Ok(());
    }
    let deferred = pass.patch_label_refs(out.cx.code, &layout, out.asm_text_abs_refs)?;
    pass.record_text_labels(&layout, out.asm_text_labels)?;
    pass.materialize_sections(out, &layout, deferred, &section_goto_ks)?;
    pass.emit_flag_outputs(out.cx.code)?;
    let section_goto_ks = section_goto_ks.into_inner();
    if let Some(exits) = pass.emit_exits(
        out,
        &layout,
        goto_direct,
        goto_ctx.as_mut(),
        &section_goto_ks,
    )? {
        pass.retarget_section_gotos(out.cx.asm_sections, &reloc_marks, &exits, &section_goto_ks);
    }
    Ok(())
}

/// Map a conditional-jump mnemonic to its condition code, folding the
/// synonym spellings (`jc`==`jb`, `jnae`==`jb`, ...). `None` for `jmp` and
/// for any non-jcc mnemonic.
pub(crate) fn jcc_cond(name: &str) -> Option<super::encode::Cc> {
    use super::encode::Cc;
    Some(match name {
        "je" | "jz" => Cc::E,
        "jne" | "jnz" => Cc::Ne,
        "js" => Cc::S,
        "jns" => Cc::Ns,
        "jl" | "jnge" => Cc::L,
        "jge" | "jnl" => Cc::Ge,
        "jg" | "jnle" => Cc::G,
        "jle" | "jng" => Cc::Le,
        "jb" | "jc" | "jnae" => Cc::B,
        "jae" | "jnb" | "jnc" => Cc::Ae,
        "ja" | "jnbe" => Cc::A,
        "jbe" | "jna" => Cc::Be,
        "jo" => Cc::O,
        "jno" => Cc::No,
        "jp" | "jpe" => Cc::P,
        "jnp" | "jpo" => Cc::Np,
        _ => return None,
    })
}

/// Load the low `width` bytes at `[base]` into `dst` (zero-extended).
fn emit_asm_load_width(code: &mut CodeBuf, dst: Reg, base: Reg, disp: i32, width: u8) {
    match width {
        1 => super::encode::emit_movzx_r_mem8(code, dst, base, disp),
        2 => super::encode::emit_movzx_r_mem16(code, dst, base, disp),
        4 => super::encode::emit_mov_r32_mem(code, dst, base, disp),
        _ => super::encode::emit_mov_r_mem(code, dst, base, disp),
    }
}

/// Store the low `width` bytes of `src` to `[base + disp]`.
fn emit_asm_store_width(code: &mut CodeBuf, base: Reg, disp: i32, src: Reg, width: u8) {
    match width {
        1 => super::encode::emit_mov_mem_r8(code, base, disp, src),
        2 => super::encode::emit_mov_mem_r16(code, base, disp, src),
        4 => super::encode::emit_mov_mem_r32(code, base, disp, src),
        _ => super::encode::emit_mov_mem_r(code, base, disp, src),
    }
}

/// `%c` on a memory operand is refused; `%P` prints its reference.
fn mem_const_modifier(idx: u8) -> alloc::string::String {
    alloc::format!("`%c{idx}` names a memory operand, which only `%P{idx}` or `%{idx}` prints")
}

#[cfg(test)]
mod transfer_order_tests {
    use super::*;

    /// Two xmm cycles and a GPR one: every destination ends up with its source's
    /// original contents, the xmm cycles swapped in place, the GPR one parked.
    #[test]
    fn operand_move_cycles_swap_xmm_registers_and_park_a_gpr() {
        let xmm = |d: u8, s: u8| Transfer {
            dst: XMM_UNIFIED + d,
            src: ArgSrc::Xmm(s),
            kind: TransferKind::Xmm(16),
        };
        let gpr = |d: u8, s: u8| Transfer {
            dst: d,
            src: ArgSrc::Gpr(s),
            kind: TransferKind::Value,
        };
        let stage = 10u8;
        let transfers = alloc::vec![
            xmm(1, 2),
            xmm(2, 1),
            xmm(3, 5),
            xmm(4, 3),
            xmm(5, 4),
            gpr(0, 1),
            gpr(1, 0),
        ];
        let steps = order_transfers(transfers.clone(), stage).expect("an order");
        let mut reg: [u8; 32] = core::array::from_fn(|i| i as u8);
        for step in &steps {
            match *step {
                Step::Transfer(t) => reg[t.dst as usize] = reg[t.src.reads().unwrap() as usize],
                Step::Park(d) => reg[stage as usize] = reg[d as usize],
                Step::Swap(d, s) => {
                    reg.swap((XMM_UNIFIED + d) as usize, (XMM_UNIFIED + s) as usize)
                }
            }
        }
        for t in &transfers {
            assert_eq!(reg[t.dst as usize], t.src.reads().unwrap(), "{steps:?}");
        }
        let swaps = steps.iter().filter(|s| matches!(s, Step::Swap(..))).count();
        let parks = steps.iter().filter(|s| matches!(s, Step::Park(_))).count();
        assert_eq!((swaps, parks), (3, 1), "{steps:?}");
    }
}
