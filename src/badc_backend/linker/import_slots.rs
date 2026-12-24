//! `__imp_X` names the import-address slot of `X`, the PE/COFF import
//! convention for a dllimport entity, and so does `X` itself where an import
//! library declares it CONST. A reference to such a name no input defines
//! becomes a reference to `X` through its GOT slot, which keeps the slot the
//! loader fills -- the import's address, not its thunk.
//! A library in `libs` exporting `X` supplies it ahead of a definition in the
//! link, as link.exe and lld-link resolve `__imp_X` from an import library
//! before a local `X`; only when none does is the reference the definition's,
//! with the warning they give (LNK4217).

use super::got_relax::{self, GotUse};
use super::link_err;
use super::object::{NativeMachine, NativeObject, NativeSymSection, NativeSymbol, SharedLibrary};
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::elf_reloc_types::{
    R_AARCH64_ADD_ABS_LO12_NC, R_AARCH64_ADR_GOT_PAGE, R_AARCH64_ADR_PREL_PG_HI21,
    R_AARCH64_LD64_GOT_LO12_NC, R_AARCH64_LDST64_ABS_LO12_NC, R_X86_64_GOTPCREL, R_X86_64_PC32,
    aarch64_reloc_desc, x86_64_reloc_desc,
};
use crate::badc_codegen::error::C5Error;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

pub(crate) const PREFIX: &str = "__imp_";

/// The inputs with each slot reference rewritten, and the `(unit, text
/// offset)` of every rewritten site.
pub(crate) struct SlotReads {
    pub objs: Vec<NativeObject>,
    pub sites: BTreeSet<(usize, u64)>,
    pub warnings: Vec<(Code, String)>,
}

/// The GOT form of a reference to a slot name at `at`: a read of the slot
/// (x86-64 `[rip + __imp_X]` in any instruction, the aarch64 `adrp` + `ldr`
/// pair) or its address (an aarch64 `add`). A GOT load of the name's address
/// takes the slot's, and becomes `lea` or `add`.
fn slot_form(machine: NativeMachine, text: &mut [u8], at: usize, rtype: u32) -> Option<u32> {
    match (machine, rtype) {
        (NativeMachine::X86_64, R_X86_64_PC32) => Some(R_X86_64_GOTPCREL),
        (NativeMachine::X86_64, _) => (got_relax::got_use(text, at, rtype) == GotUse::Load)
            .then(|| got_relax::relax(text, at, GotUse::Load))
            .map(|_| R_X86_64_GOTPCREL),
        (NativeMachine::Aarch64, R_AARCH64_ADR_PREL_PG_HI21 | R_AARCH64_ADR_GOT_PAGE) => {
            Some(R_AARCH64_ADR_GOT_PAGE)
        }
        (NativeMachine::Aarch64, R_AARCH64_LDST64_ABS_LO12_NC) => Some(R_AARCH64_LD64_GOT_LO12_NC),
        (NativeMachine::Aarch64, R_AARCH64_ADD_ABS_LO12_NC) => Some(R_AARCH64_ADD_ABS_LO12_NC),
        (NativeMachine::Aarch64, R_AARCH64_LD64_GOT_LO12_NC) => {
            got_relax::a64_ldr_to_add(text, at).then_some(R_AARCH64_ADD_ABS_LO12_NC)
        }
        _ => None,
    }
}

/// `None` when no input names an undefined import slot; `consts` are the
/// CONST imports' names, and `libs` the libraries that supply a slot's name.
pub(crate) fn bind_slot_reads(
    objs: &[NativeObject],
    consts: &BTreeSet<&str>,
    libs: &[SharedLibrary],
) -> Result<Option<SlotReads>, C5Error> {
    let definer: BTreeMap<&str, &str> = (objs.iter())
        .flat_map(|o| o.symbols.iter().map(move |s| (s, o.source.as_str())))
        .filter(|(s, _)| s.binding != 0 && s.section != NativeSymSection::Undef)
        .map(|(s, src)| (s.name.as_str(), src))
        .collect();
    let slot_of = |s: &NativeSymbol| -> Option<String> {
        let name = s.name.as_str();
        let target = (name.strip_prefix(PREFIX)).or(consts.contains(name).then_some(name))?;
        (s.section == NativeSymSection::Undef
            && s.binding != 0
            && !target.is_empty()
            && !definer.contains_key(s.name.as_str()))
        .then(|| target.into())
    };
    if !objs
        .iter()
        .any(|o| o.symbols.iter().any(|s| slot_of(s).is_some()))
    {
        return Ok(None);
    }
    let mut out = objs.to_vec();
    let mut sites = BTreeSet::new();
    let mut warned = BTreeSet::new();
    let mut warnings = Vec::new();
    for (unit, obj) in out.iter_mut().enumerate() {
        let slots: Vec<(usize, String)> = (obj.symbols.iter().enumerate())
            .filter_map(|(i, s)| Some((i, slot_of(s)?)))
            .collect();
        let mut target_of = BTreeMap::new();
        for (i, mut target) in slots {
            let exporter = (libs.iter()).find(|l| {
                !l.soname.is_empty()
                    && l.machine == obj.machine
                    && (l.exports.contains(&target) || l.data_exports.contains(&target))
            });
            if let Some(lib) = exporter.filter(|_| definer.contains_key(target.as_str())) {
                let spelled = lib.export_symbols.get(&target).unwrap_or(&target);
                let key = super::import_routes::route_key(spelled, &lib.soname);
                let dll = (obj.dylibs.iter().position(|d| *d == lib.soname)).unwrap_or_else(|| {
                    obj.dylibs.push(lib.soname.clone());
                    obj.dylibs.len() - 1
                });
                obj.import_dylib_map.push((key.clone(), dll as u32));
                target = key;
            }
            let existing = (obj.symbols.iter()).position(|s| s.binding != 0 && s.name == target);
            let at = existing.unwrap_or_else(|| {
                obj.symbols.push(NativeSymbol {
                    name: target.clone(),
                    section: NativeSymSection::Undef,
                    value: 0,
                    size: 0,
                    binding: obj.symbols[i].binding,
                    kind: obj.symbols[i].kind,
                    visibility: 0,
                    input_section: None,
                });
                obj.symbols.len() - 1
            });
            target_of.insert(i, at);
            if let Some(src) = definer.get(target.as_str())
                && warned.insert(target.clone())
            {
                let text = format!(
                    "`{PREFIX}{target}` in {} imports `{target}`, which {src} defines; \
                     the reference takes the definition",
                    obj.source
                );
                warnings.push((Code::LOCAL_IMPORT, text));
            }
        }
        for r in obj.text_relocs.iter_mut() {
            let Some(&at) = target_of.get(&r.sym_idx) else {
                continue;
            };
            let field = r.offset as usize;
            let Some(rtype) = slot_form(obj.machine, &mut obj.text, field, r.rtype) else {
                let desc = match obj.machine {
                    NativeMachine::X86_64 => x86_64_reloc_desc(r.rtype),
                    NativeMachine::Aarch64 => aarch64_reloc_desc(r.rtype),
                };
                let text = format!(
                    "`{}` names an import-address slot, which a reference reads or takes the \
                     address of; {} references it through {desc}",
                    obj.symbols[r.sym_idx].name, obj.source
                );
                return Err(link_err(Code::RELOCATION, "", &text));
            };
            (r.rtype, r.sym_idx) = (rtype, at);
            sites.insert((unit, r.offset));
        }
        // A slot name no other relocation references leaves the link's
        // undefined names; one that is stays, and is reported undefined.
        let elsewhere: BTreeSet<usize> = (obj.relro_relocs.iter())
            .chain(&obj.data_relocs)
            .chain(&obj.tls_relocs)
            .map(|r| r.sym_idx)
            .collect();
        for (&i, &at) in &target_of {
            if i != at && !elsewhere.contains(&i) {
                obj.symbols[i].binding = 0;
            }
        }
    }
    Ok(Some(SlotReads {
        objs: out,
        sites,
        warnings,
    }))
}
