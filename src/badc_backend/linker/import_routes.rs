//! A PE image imports through one descriptor per DLL, so two units may take
//! one name from two DLLs. The first unit to route a name keeps it; a later
//! unit routing it to another DLL refers to it under a key naming that DLL,
//! which the import table spells as the name. A definition in the link
//! outranks every route, so a name some unit defines keeps its spelling.

use super::object::{NativeObject, NativeSymSection};
use crate::badc_codegen::diag::Code;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// Joins a routed name to its DLL in a key; no symbol name or DLL path holds
/// it ([`crate::badc_codegen::mach_o_name::RAW`] leads a name).
const SEP: char = '\u{1f}';

/// The name a key this pass made imports.
pub(crate) fn routed_name(key: &str) -> Option<&str> {
    key.split_once(SEP).map(|(name, _)| name)
}

/// The key a reference imports `name` from `dll` under, whatever defines it.
pub(crate) fn route_key(name: &str, dll: &str) -> String {
    format!("{name}{SEP}{dll}")
}

/// B6006 for each function a unit binds under another name to a library's
/// export that a unit of the link defines: the reference takes the
/// definition. A binding under the export's own name is interposed silently,
/// as GNU ld and link.exe resolve it.
pub(crate) fn bound_definitions(objs: &[NativeObject]) -> Vec<(Code, String)> {
    let definer: BTreeMap<&str, &str> = (objs.iter())
        .flat_map(|o| o.symbols.iter().map(move |s| (s, o.source.as_str())))
        .filter(|(s, _)| s.binding != 0 && s.section != NativeSymSection::Undef)
        .map(|(s, src)| (s.name.as_str(), src))
        .collect();
    let mut warned = BTreeSet::new();
    let mut out = Vec::new();
    for o in objs {
        for (name, local) in &o.import_locals {
            let route = (o.import_dylib_map.iter()).find(|(n, _)| n == name);
            let lib = route.and_then(|(_, idx)| o.dylibs.get(*idx as usize));
            let (Some(def), Some(lib)) = (definer.get(name.as_str()), lib) else {
                continue;
            };
            if warned.insert((o.source.as_str(), name.as_str(), local.as_str())) {
                let text = format!(
                    "`{local}` in {} binds `{name}` of {lib}, which {def} defines; \
                     the reference takes the definition",
                    o.source
                );
                out.push((Code::LOCAL_IMPORT, text));
            }
        }
    }
    out
}

/// The inputs with each second route keyed by its DLL; `None` when every
/// name routes to one DLL.
pub(crate) fn split_routes(objs: &[NativeObject]) -> Option<Vec<NativeObject>> {
    let defined: BTreeSet<&str> = (objs.iter())
        .flat_map(|o| &o.symbols)
        .filter(|s| s.binding != 0 && s.section != NativeSymSection::Undef)
        .map(|s| s.name.as_str())
        .collect();
    let dll_of = |o: &NativeObject, idx: u32| o.dylibs.get(idx as usize).cloned();
    let mut first: BTreeMap<String, String> = BTreeMap::new();
    let mut split = false;
    for o in objs {
        for (name, idx) in &o.import_dylib_map {
            let Some(dll) = dll_of(o, *idx) else { continue };
            if defined.contains(name.as_str()) {
                continue;
            }
            let kept = first.entry(name.clone()).or_insert_with(|| dll.clone());
            split |= !kept.eq_ignore_ascii_case(&dll);
        }
    }
    if !split {
        return None;
    }
    let mut out = objs.to_vec();
    for o in &mut out {
        let keys: Vec<(String, String)> = (o.import_dylib_map.iter())
            .filter_map(|(name, idx)| {
                let dll = dll_of(o, *idx)?;
                let kept = first.get(name)?;
                (!kept.eq_ignore_ascii_case(&dll)).then(|| (name.clone(), route_key(name, &dll)))
            })
            .collect();
        for (name, key) in keys {
            for (n, _) in o.import_dylib_map.iter_mut().filter(|(n, _)| *n == name) {
                n.clone_from(&key);
            }
            let undefined = |s: &&mut super::object::NativeSymbol| {
                s.name == name && s.section == NativeSymSection::Undef
            };
            for s in o.symbols.iter_mut().filter(undefined) {
                s.name.clone_from(&key);
            }
        }
    }
    Some(out)
}
