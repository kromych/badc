//! The names of a run that joins units in memory, under the interpreter and
//! the JIT alike. [`settle`] applies the rule for the program's own units
//! before any is lowered; [`replaces`] is the rule for the members a run
//! pulls from the libraries.

#[cfg(feature = "linker")]
use {
    crate::badc_codegen::diag::Code,
    crate::badc_codegen::error::C5Error,
    crate::badc_codegen::program::{ExternDataReloc, InitFunc, Program},
    crate::badc_codegen::symbol::{Linkage, Symbol, SymbolClass},
    alloc::collections::BTreeMap,
    alloc::format,
    alloc::string::{String, ToString},
    alloc::vec::Vec,
};

/// Whether a member's definition takes a name from the one held: a strong
/// one from another member's weak one. The program's definition stays, as an
/// archive member is not pulled for a name the program defines.
pub(crate) fn replaces(held_is_program: bool, held_is_weak: bool, is_weak: bool) -> bool {
    !held_is_program && held_is_weak && !is_weak
}

/// The place in the link's order of unit `i` of a run, whose own program is
/// the first unit and is linked after the `ahead` units that follow it.
pub(crate) fn link_position(i: usize, ahead: usize) -> usize {
    match i {
        0 => ahead,
        i if i <= ahead => i - 1,
        i => i,
    }
}

/// Leave each external name of the program's units one definition, as a link
/// of their objects does (System V gABI, Symbol Table): the strong one, else
/// the first weak one. Every other unit refers to it by name. Two strong
/// ones are an error unless both are members of the same COMDAT group.
#[cfg(feature = "linker")]
pub(crate) fn settle(units: &mut [Program]) -> Result<(), C5Error> {
    let member = |unit: &Program, name: &str| {
        unit.symbols
            .iter()
            .position(|s| s.link_once && defines(s, name))
    };
    let mut objects: BTreeMap<usize, BTreeMap<i64, u32>> = BTreeMap::new();
    let mut retained = Vec::new();
    let mut kept: BTreeMap<String, (usize, bool)> = BTreeMap::new();
    let mut ceded: Vec<(usize, String)> = Vec::new();
    for (i, unit) in units.iter().enumerate() {
        let (strong, weak) = unit.external_definitions();
        let names =
            (strong.into_iter().map(|n| (n, false))).chain(weak.into_iter().map(|n| (n, true)));
        for (name, is_weak) in names {
            match kept.get_mut(&name) {
                None => {
                    kept.insert(name, (i, is_weak));
                }
                Some(held) if held.1 && !is_weak => {
                    ceded.push((held.0, name));
                    *held = (i, false);
                }
                Some(_) if is_weak => ceded.push((i, name)),
                Some(held) => {
                    if let Some(copy) = member(unit, &name)
                        && let Some(first) = member(&units[held.0], &name)
                    {
                        // A caller in this unit may be the kept copy's only user.
                        retained.push((held.0, first));
                        let sym = &unit.symbols[copy];
                        if sym.class == SymbolClass::Glo as i64 {
                            objects.entry(i).or_default().insert(sym.val, copy as u32);
                        }
                        ceded.push((i, name));
                        continue;
                    }
                    let shown = crate::badc_codegen::mach_o_name::shown(&name);
                    let (first, also) = (&units[held.0].source_path, &unit.source_path);
                    return Err(C5Error::hard(
                        Code::DUPLICATE_SYMBOL,
                        format!("multiple definition of `{shown}` (in `{first}` and `{also}`)"),
                    ));
                }
            }
        }
    }
    for (i, symbol) in retained {
        units[i].symbols[symbol].discardable = false;
    }
    for (i, symbols) in objects {
        units[i].bodies.redirect_data(&symbols);
    }
    for (i, name) in ceded {
        let taker = kept[&name].0;
        // An `.init_array` entry names its function.
        let entries = cede(&mut units[i], &name);
        let function = |s: &&Symbol| defines(s, &name) && s.is_fun_entity();
        if let Some(ent_pc) = (units[taker].symbols.iter().find(function)).map(|s| s.val as usize) {
            let entries = entries.into_iter().map(|e| InitFunc { ent_pc, ..e });
            units[taker].init_funcs.extend(entries);
        }
    }
    Ok(())
}

#[cfg(feature = "linker")]
fn defines(s: &Symbol, name: &str) -> bool {
    s.defined_here && s.linkage == Linkage::External && s.link_name() == name
}

/// Turn `unit`'s ceded definition of `name` into a reference to another
/// unit's. The definition stays under a private name for the aliases that
/// denote it; an alias has none of its own, and those of it denote its target.
/// Returns the constructor and destructor entries that name it.
#[cfg(feature = "linker")]
fn cede(unit: &mut Program, name: &str) -> Vec<InitFunc> {
    let aliases = &mut unit.function_aliases;
    if let Some(i) = aliases.iter().position(|a| a.name == name) {
        let ceded = aliases.remove(i);
        for a in aliases.iter_mut().filter(|a| a.target == name) {
            a.target = ceded.target.clone();
            a.addend += ceded.addend;
        }
    }
    let private = format!("{name}.ceded");
    let mut entries = Vec::new();
    for i in 0..unit.symbols.len() {
        if !defines(&unit.symbols[i], name) {
            continue;
        }
        let mut body = unit.symbols[i].clone();
        let reference = &mut unit.symbols[i];
        reference.defined_here = false;
        reference.is_extern_decl = true;
        reference.has_initializer = false;
        reference.is_weak = false;
        reference.is_alias = false;
        if body.link_once {
            body.link_once = false;
            body.section_name = None;
            reference.link_once = false;
            reference.section_name = None;
        }
        if reference.class == SymbolClass::Glo as i64 {
            reference.val = 0;
            name_slots(unit, i, name);
        } else if !body.is_alias {
            // The entry pc becomes the reference's, so what names the function
            // by it is bound by name; the body moves to one of its own.
            let (from, to) = (body.val as usize, unit.free_pc());
            unit.extern_function_imports.push((from, name.to_string()));
            unit.bodies.rename(from, to, &private);
            let own = Some(from as u64);
            for s in unit.symbols.iter_mut().filter(|s| s.owner_ent_pc == own) {
                s.owner_ent_pc = Some(to as u64);
            }
            for v in unit
                .variables
                .iter_mut()
                .filter(|v| v.function_bc_pc == from as u64)
            {
                v.function_bc_pc = to as u64;
            }
            for a in unit
                .function_aliases
                .iter_mut()
                .filter(|a| a.target == name)
            {
                a.target = private.clone();
            }
            let (named, kept) =
                (core::mem::take(&mut unit.init_funcs).into_iter()).partition(|f| f.ent_pc == from);
            unit.init_funcs = kept;
            entries = named;
            body.val = to as i64;
        }
        if body.is_alias {
            continue;
        }
        body.name = private.clone();
        body.asm_name = None;
        body.linkage = Linkage::Internal;
        body.is_weak = false;
        body.artificial = true;
        unit.symbols.push(body);
    }
    entries
}

/// Have the data slots that hold the address of symbol `sym` name it.
#[cfg(feature = "linker")]
fn name_slots(unit: &mut Program, sym: usize, name: &str) {
    let relocs = core::mem::take(&mut unit.data_relocs);
    for r in relocs {
        if r.target_sym != Some(sym as u32) {
            unit.data_relocs.push(r);
            continue;
        }
        unit.extern_data_relocs.push(ExternDataReloc {
            data_offset: r.data_offset,
            symbol_name: name.to_string(),
            addend: r.target_offset.wrapping_sub(r.target_anchor) as i64,
        });
    }
}
