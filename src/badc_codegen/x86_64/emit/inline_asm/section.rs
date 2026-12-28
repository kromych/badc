//! Encode assembly sections and locate their branch and relocation fields.

use super::*;
use crate::badc_codegen::ir;
use crate::badc_codegen::x86_64::{asm, encode, table};

/// Encode the replacement instructions of an executable inline-asm section
/// (`.pushsection <name>,"ax"`) to bytes and relocations,
/// each `Code` item becoming `CodeBytes`. Only a direct `call` / `jmp` to a
/// symbol, a `jmp` / `jcc` to an `asm goto` label (via `goto_block`) and
/// self-contained instructions assemble; a replacement referencing a
/// register operand or a memory location is rejected.
pub(super) fn encode_x86_asm_section_code(
    blocks: &mut [crate::badc_codegen::asm::AsmSectionBlock],
    func: &FunctionSsa,
    args: &[u32],
    name2entpc: &alloc::collections::BTreeMap<alloc::string::String, usize>,
    extern_data_names: &alloc::collections::BTreeMap<u32, alloc::string::String>,
    extern_code_names: &alloc::collections::BTreeMap<u32, alloc::string::String>,
    goto_block: &dyn Fn(u8) -> Option<u32>,
    op_reg: &[Option<u8>],
    operands: &[ir::AsmOperand],
    basic: bool,
) -> Result<alloc::vec::Vec<crate::badc_codegen::asm::AsmError>, crate::badc_codegen::asm::AsmErrors>
{
    use crate::badc_codegen::asm::AsmSectionTarget;
    use ir::Inst;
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
    let mut mode = table::Mode::Bits64;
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
        table::Mode::Bits32
    } else {
        table::Mode::Bits64
    };
    // Inside a deferred `.rept` nothing folds: the count, and with it every
    // offset the body's copies take, is settled by the layout.
    fn encode_rept(
        items: &mut [crate::badc_codegen::asm::AsmSectionItem],
        line: u32,
        errors: &mut alloc::vec::Vec<AsmError>,
        mode: &mut table::Mode,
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
fn note_x86_align_mode(item: &mut crate::badc_codegen::asm::AsmSectionItem, mode: table::Mode) {
    if let crate::badc_codegen::asm::AsmSectionItem::Align { nops, .. } = item {
        *nops = if mode == table::Mode::Bits16 {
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
pub(super) fn e3_branch_prefix(
    mnem: &str,
    mode: table::Mode,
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
pub(super) fn push_legacy_prefixes(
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
fn branch_rel_width(mode: table::Mode, suffix: Option<ir::AsmRegSize>) -> (u8, bool) {
    let dflt: u8 = if mode == table::Mode::Bits16 { 2 } else { 4 };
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
    operands: &'a [ir::AsmOperand],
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
    mode: &mut table::Mode,
    operand_target: &dyn Fn(u8) -> Option<crate::badc_codegen::asm::AsmSectionTarget>,
    goto_block: &dyn Fn(u8) -> Option<u32>,
    refs: &SectionOperandRefs<'_>,
) -> Result<crate::badc_codegen::asm::Encoded, alloc::string::String> {
    use crate::badc_codegen::asm::AsmSectionItem;
    use asm::{AsmOpnd, Mnemonic};
    // An encoding-mode directive sets the state the rest of the stream
    // assembles under and deposits no bytes.
    if let Some(m) = match text {
        ".code16" => Some(table::Mode::Bits16),
        ".code32" => Some(table::Mode::Bits32),
        ".code64" => Some(table::Mode::Bits64),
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
        asm::parse_file_template(text.as_bytes())
    } else {
        asm::parse_template(text.as_bytes())
    }?;
    // Each leading `lock` / `rep` / segment prefix parses as its own entry and
    // rides in front of the instruction's bytes. A prefix statement standing
    // alone is the instruction, so the run stops one short of the end.
    let mut prefix = alloc::vec::Vec::new();
    for i in insns.split_last().map_or(&[][..], |(_, head)| head) {
        let Some(b) = i.mnemonic.prefix_byte(mode)? else {
            break;
        };
        prefix.push(b);
    }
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
    if mode != table::Mode::Bits64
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
    mode: table::Mode,
    insn: &'a asm::AsmInsn,
    prefix: &'a [u8],
    /// The catalog mnemonic, empty for the other mnemonic kinds.
    mnem: &'a str,
    refs: &'a SectionOperandRefs<'a>,
}

/// The operands of a replacement instruction resolved for encoding.
struct SectionOperands {
    concrete: alloc::vec::Vec<asm::Concrete>,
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
        let Some(&asm::AsmOpnd::GotoLabel(k)) = self.insn.operands.first() else {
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
                encode::emit_jcc_rel32(&mut bytes, cc, 0);
                2
            }
            None => {
                encode::emit_jmp_rel32(&mut bytes, 0);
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
        let target = if let Some(&asm::AsmOpnd::Label { num, forward }) = self.insn.operands.first()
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
        use crate::badc_codegen::asm::{AsmRelocKind, AsmSectionTarget};
        use asm::AsmOpnd;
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
        use table::Mnem;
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
        m: table::Mnem,
        kind: crate::badc_codegen::asm::AsmRelocKind,
        target: crate::badc_codegen::asm::AsmSectionTarget,
    ) -> crate::badc_codegen::asm::AsmSectionItem {
        use crate::badc_codegen::asm::{AsmSectionItem, AsmSectionReloc};
        let (rel, prefixed) = branch_rel_width(self.mode, self.insn.suffix);
        let mut bytes = alloc::vec::Vec::new();
        if prefixed {
            bytes.push(0x66);
        }
        let opcode = table::rel_opcode(m, false).expect("a direct-branch form");
        bytes.extend_from_slice(opcode.as_slice());
        let offset = bytes.len() as u32;
        bytes.resize(bytes.len() + rel as usize, 0);
        let reloc = AsmSectionReloc {
            offset,
            width: rel,
            kind,
            pcrel: true,
            // Only long mode reaches a call target through a PLT slot.
            branch: self.mode == table::Mode::Bits64,
            signed: false,
            target,
            addend: -(rel as i64),
        };
        let short = table::rel_opcode(m, true)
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
    fn mem_size(&self) -> ir::AsmRegSize {
        use ir::AsmRegSize;
        asm_mem_size(None, self.insn, self.refs.operands, self.refs.op_reg)
            .or_else(|| unsized_mem_size(self.insn, self.mode))
            .unwrap_or(AsmRegSize::from_width(self.mode.stack_opsize()))
    }

    /// A template operand's register, or its `i`-class constant.
    fn reg_of(&self, idx: u8, modifier: Option<ir::AsmRegSize>) -> Option<asm::Concrete> {
        use asm::Concrete;
        use ir::{AsmConstraint, AsmRegSize};
        let refs = self.refs;
        let width = refs.operands.get(idx as usize)?.width;
        let size = modifier.unwrap_or(AsmRegSize::from_width(width));
        match refs.op_reg.get(idx as usize).copied().flatten() {
            Some(r)
                if matches!(
                    ir::asm_operand_class(refs.operands, idx as usize),
                    AsmConstraint::Fp
                ) =>
            {
                Some(Concrete::Reg {
                    reg: asm::XMM_BASE + r,
                    size,
                })
            }
            Some(r) => Some(Concrete::Reg { reg: r, size }),
            None => (refs.imm_of)(idx).map(Concrete::Imm),
        }
    }

    /// A memory base / index that names an operand resolves to its assigned
    /// GP register (an FP operand is not an address register).
    fn base_reg(&self, b: asm::AsmMemBase) -> Option<u8> {
        use asm::AsmMemBase;
        use ir::AsmConstraint;
        match b {
            AsmMemBase::Reg { num, .. } => Some(num),
            AsmMemBase::Ref { operand: i, .. } => self
                .refs
                .op_reg
                .get(i as usize)
                .copied()
                .flatten()
                .filter(|_| {
                    (i as usize) < self.refs.operands.len()
                        && ir::asm_operand_class(self.refs.operands, i as usize)
                            != AsmConstraint::Fp
                }),
            AsmMemBase::VectorRef { .. } => None,
        }
    }

    fn index_reg(&self, i: asm::AsmMemBase) -> Result<u8, alloc::string::String> {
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
        use asm::AsmOpnd;
        let mut ops = SectionOperands {
            concrete: alloc::vec::Vec::new(),
            sym_disp: None,
            sym_imm: None,
            operand_seg: None,
        };
        for o in &self.insn.operands {
            let c = match *o {
                AsmOpnd::Imm(v) => asm::Concrete::Imm(v),
                AsmOpnd::ImmSym { expr } => self.resolve_imm_sym(expr, &mut ops)?,
                AsmOpnd::Reg { reg, size } => asm::Concrete::Reg { reg, size },
                AsmOpnd::HighReg(n) => asm::Concrete::HighReg(n),
                AsmOpnd::HighRef(idx) => {
                    asm::resolve_high_ref(idx, self.refs.operands, self.refs.op_reg)?
                }
                AsmOpnd::Ref { idx, size } => self.resolve_ref(idx, size, &mut ops)?,
                AsmOpnd::VectorRef { idx, bytes } => {
                    let is_vector = ir::asm_operand_class(self.refs.operands, idx as usize)
                        == ir::AsmConstraint::Fp;
                    match self.refs.op_reg.get(idx as usize).copied().flatten() {
                        Some(r) if is_vector => asm::Concrete::Reg {
                            reg: asm::vector_reg(r, bytes),
                            size: ir::AsmRegSize::Quad,
                        },
                        _ => return Err(self.err("the operand is in no vector register")),
                    }
                }
                AsmOpnd::Mem {
                    base,
                    index,
                    scale,
                    disp,
                } => self.resolve_mem(base, index, scale, disp, &mut ops)?,
                // `disp(%%rip)` with a literal displacement: the address is
                // `rip + disp`, computed at run time.
                AsmOpnd::RipRel { disp } => asm::Concrete::RipRel {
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
                } => asm::Concrete::Vsib {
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
                    asm::Concrete::RipRel { disp: 0, size }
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
                    asm::Concrete::RipRel {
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
                    asm::Concrete::Imm(IMM_PROBE[0].1)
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
    ) -> Result<asm::Concrete, alloc::string::String> {
        if let Some(v) = self.folded(expr) {
            return Ok(asm::Concrete::Imm(v));
        }
        ops.set_sym_imm(self, self.expr_target(expr), 0)?;
        Ok(asm::Concrete::Imm(IMM_PROBE[0].1))
    }

    /// A template operand. A memory-constraint (`m`) operand holds its
    /// address in the assigned register; `%N` is the register-indirect
    /// reference `(%r)`, the same lowering the code stream uses (a `lea %N`
    /// then computes the address); one with no register is a link-time object
    /// named RIP-relative. Any other operand is a register or an `i` constant.
    fn resolve_ref(
        &self,
        idx: u8,
        size: Option<ir::AsmRegSize>,
        ops: &mut SectionOperands,
    ) -> Result<asm::Concrete, alloc::string::String> {
        use ir::{AsmConstraint, AsmRegSize, AsmSeg};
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
            return Ok(asm::Concrete::RipRel { disp: 0, size });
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
        Ok(asm::Concrete::Mem {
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
        base: asm::AsmMemBase,
        index: Option<asm::AsmMemBase>,
        scale: u8,
        disp: i32,
        ops: &mut SectionOperands,
    ) -> Result<asm::Concrete, alloc::string::String> {
        use asm::{AsmMemBase, Concrete};
        let size = self.mem_size();
        let sym = match base {
            AsmMemBase::Ref { operand: bi, .. } if index.is_none() => (self.refs.addr_of)(bi),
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
                let AsmMemBase::Ref { operand: bi, .. } = base else {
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
    ) -> Result<asm::Concrete, alloc::string::String> {
        use asm::Concrete;
        let op = self.refs.operands.get(idx as usize);
        if !riprel && matches!(op.map(|o| o.constraint), Some(ir::AsmConstraint::Mem)) {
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
    ) -> Result<asm::Concrete, alloc::string::String> {
        let Some(expr) = sym else {
            return asm::abs_operand(self.mode, self.insn.mnemonic, disp, self.mem_size());
        };
        ops.set_sym_disp(self, self.expr_target(expr), 0, false)?;
        Ok(self.abs_probe_operand())
    }

    /// The operand a relocated absolute address encodes with before its field
    /// is located: the moffs address of long mode's `movabs`, whose field
    /// takes a 64-bit relocation, and otherwise the ModRM displacement.
    fn abs_probe_operand(&self) -> asm::Concrete {
        let size = self.mem_size();
        if self.mode == table::Mode::Bits64 && self.insn.mnemonic == asm::Mnemonic::Table("movabs")
        {
            return asm::Concrete::Moffs {
                addr: MOFFS_PROBE.0,
                size,
            };
        }
        asm::Concrete::AbsMem {
            disp: abs_probe(asm::addr_size(self.insn, self.mode)).0,
            size,
        }
    }

    /// `disp(,%index,scale)`: a no-base scaled-index reference. A symbol
    /// displacement takes an absolute reloc; a literal encodes directly.
    fn resolve_index_mem(
        &self,
        index: asm::AsmMemBase,
        scale: u8,
        disp: i32,
        sym: Option<u8>,
        ops: &mut SectionOperands,
    ) -> Result<asm::Concrete, alloc::string::String> {
        let size = self.mem_size();
        let index = self.index_reg(index)?;
        let disp = match sym {
            Some(expr) => {
                ops.set_sym_disp(self, self.expr_target(expr), 0, false)?;
                0
            }
            None => disp,
        };
        Ok(asm::Concrete::IndexMem {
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
        base: asm::AsmMemBase,
        index: Option<asm::AsmMemBase>,
        scale: u8,
        expr: u8,
        ops: &mut SectionOperands,
    ) -> Result<asm::Concrete, alloc::string::String> {
        let size = self.mem_size();
        let base = self
            .base_reg(base)
            .ok_or_else(|| self.err("memory base is not a register"))?;
        let index = match index {
            Some(i) => Some(self.index_reg(i)?),
            None => None,
        };
        if let Some(v) = self.folded(expr).and_then(|v| i32::try_from(v).ok()) {
            return Ok(asm::Concrete::Mem {
                base,
                index,
                scale,
                disp: v,
                size,
            });
        }
        ops.set_sym_disp(self, self.expr_target(expr), 0, false)?;
        Ok(asm::Concrete::Mem {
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
        use crate::badc_codegen::asm::{AsmRelocKind, AsmSectionItem, AsmSectionReloc};
        use asm::Concrete;
        let insn = self.insn;
        let mode = self.mode;
        let addr = asm::addr_size(insn, mode);
        let encode = |ops: &[Concrete]| {
            let mut out = alloc::vec::Vec::new();
            asm::encode_in(&mut out, mode, addr, insn.mnemonic, insn.suffix, ops)?;
            if let Some(rex) = insn.rex {
                asm::splice_rex(&mut out, 0, rex)?;
            }
            Ok(out)
        };
        let tail = asm::imm_field_tail(insn.mnemonic);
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
    dyn Fn(&[asm::Concrete]) -> Result<alloc::vec::Vec<u8>, alloc::string::String> + 'a;

/// Settle a symbol immediate's field by re-encoding. Each probe pair encodes
/// the instruction twice; the bytes that differ are the field, which x86
/// places last (`tail` bytes from the end for the form that trails it), so a
/// run reaching that point is the whole field and a shorter one means the
/// probe did not fill it.
fn locate_sym_imm_field(
    concrete: &[asm::Concrete],
    idx: usize,
    tail: usize,
    encode: &EncodeFn<'_>,
) -> Option<SymImmField> {
    use asm::Concrete;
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
