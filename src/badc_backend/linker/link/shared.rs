//! Merge dynamic dependencies, exports and copy relocations.

use super::{
    BTreeMap, C5Error, Code, Cow, Link, MODULE, MergedDylibs, String, Supplier, ToString, Vec,
    format, link_err, supplier,
};
use crate::badc_codegen::DylibLoad;

impl<'a> Link<'a> {
    /// The `DT_NEEDED` list and the import->dylib map. Declared paths
    /// are deduplicated across units in declaration order, since the
    /// order controls the dynamic loader's search precedence; each `-l`
    /// shared library joins by SONAME. Each unit's per-import
    /// dylib_index is local to that unit's list and translates to the
    /// merged order; two units routing one import to different dylibs
    /// is a conflict, since the loser's calls would bind against the
    /// wrong library.
    ///
    /// Every path an object declares is recorded: the unit stated a
    /// load-time dependency, which is the only way a program names a
    /// library it reaches by runtime lookup rather than by an import.
    /// The compiler has already dropped what its own headers named and
    /// nothing bound through, so a bare `#include <math.h>` does not
    /// reach here. A `-l` shared library the objects did not declare
    /// joins only when its exports satisfy a reference, which is what
    /// `ld --as-needed`, the default on most distributions, records. ld64
    /// records each one, unless `-dead_strip_dylibs` is given.
    pub(super) fn merge_dylibs(&self) -> Result<MergedDylibs, C5Error> {
        let mut declared: Vec<&str> = Vec::new();
        let mut seen_dylibs: crate::hash::HashSet<&str> = crate::hash::HashSet::default();
        for obj in self.objs {
            for d in &obj.dylibs {
                if seen_dylibs.insert(d.as_str()) {
                    declared.push(d.as_str());
                }
            }
        }
        // Past this point the list grows only by `-l` SONAMEs, which
        // an object's own declaration outranks.
        let declared_by_objs = declared.len();
        // Each shared library's place in the declared order, which a
        // `#pragma dylib` of the same SONAME may already hold.
        let mut shlib_declared: Vec<Option<usize>> = Vec::with_capacity(self.shared_libs.len());
        for lib in self.shared_libs {
            if lib.soname.is_empty() {
                shlib_declared.push(None);
                continue;
            }
            let at = declared
                .iter()
                .position(|d| *d == lib.soname.as_str())
                .unwrap_or_else(|| {
                    declared.push(lib.soname.as_str());
                    declared.len() - 1
                });
            shlib_declared.push(Some(at));
        }
        let mut routing: BTreeMap<&str, u32> = BTreeMap::new();
        for (i, obj) in self.objs.iter().enumerate() {
            let mut local_to_merged: Vec<u32> = Vec::with_capacity(obj.dylibs.len());
            for d in &obj.dylibs {
                // The declared list was built from these same entries, so
                // the position lookup cannot miss.
                let merged_idx = declared
                    .iter()
                    .position(|m| *m == d.as_str())
                    .expect("declared dylib list contains every per-unit path")
                    as u32;
                local_to_merged.push(merged_idx);
            }
            for (name, idx) in &obj.import_dylib_map {
                let merged_idx = local_to_merged.get(*idx as usize).copied().ok_or_else(|| {
                    link_err(
                        Code::LINK,
                        MODULE,
                        &format!(
                            "object {i}: import `{name}` routes to dylib index {idx} \
                         out of range ({} dylibs declared)",
                            obj.dylibs.len(),
                        ),
                    )
                })?;
                match routing.get(name.as_str()) {
                    None => {
                        routing.insert(name.as_str(), merged_idx);
                    }
                    Some(&prev) if prev == merged_idx => {}
                    Some(&prev) => {
                        return Err(link_err(
                            Code::LINK,
                            MODULE,
                            &format!(
                                "import `{name}` routed to `{}` by one object and `{}` by another",
                                declared[prev as usize], declared[merged_idx as usize],
                            ),
                        ));
                    }
                }
            }
        }
        let mut bound = alloc::vec![false; declared.len()];
        bound[..declared_by_objs].fill(true);
        // No binding map or library routes a preemptible definition.
        routing.retain(|name, _| !self.preemptible.contains(name));
        let mut import_symbols: BTreeMap<String, String> = BTreeMap::new();
        let mut import_ordinals: BTreeMap<String, u16> = BTreeMap::new();
        let mut import_hints: BTreeMap<String, u16> = BTreeMap::new();
        for name in (self.imports.iter()).filter(|n| !self.preemptible.contains(n.as_str())) {
            let routed = routing.get(name.as_str()).copied();
            let declared = |i: usize| shlib_declared[i].is_some();
            // On Mach-O a binding names its import by the host symbol.
            let c_name = match self.mach_o && routed.is_some() {
                true => crate::badc_codegen::mach_o_name::name(name),
                false => Cow::Borrowed(name.as_str()),
            };
            match supplier(&c_name, routed.is_some(), self.shared_libs, declared) {
                Some(Supplier::Routing) => bound[routed.unwrap_or_default() as usize] = true,
                // The library becomes the import's routing -- a PE import
                // names its DLL and nothing else states which -- and its
                // spelling of the name is recorded where the two differ.
                Some(Supplier::Library(i)) => {
                    let (lib, at) = (&self.shared_libs[i], shlib_declared[i].unwrap_or_default());
                    bound[at] = true;
                    routing.insert(name.as_str(), at as u32);
                    if let Some(symbol) = lib.export_symbols.get(&*c_name) {
                        import_symbols.insert(name.clone(), symbol.clone());
                    }
                    if let Some(&ordinal) = lib.export_ordinals.get(&*c_name) {
                        import_ordinals.insert(name.clone(), ordinal);
                    }
                    if let Some(&hint) = lib.export_hints.get(&*c_name) {
                        import_hints.insert(name.clone(), hint);
                    }
                }
                None => {}
            }
        }
        // A name routed to a second DLL imports under its own spelling.
        for key in routing.keys() {
            if let Some(name) = super::super::import_routes::routed_name(key) {
                import_symbols.insert(String::from(*key), String::from(name));
            }
        }
        // A copy is bound to the library whose object it copies.
        let mut copied: Vec<(&str, usize, Option<Option<String>>)> = Vec::new();
        let copies = (self.objs.iter().flat_map(|o| &o.copy_relocs)).chain(&self.copies);
        for (name, host) in copies {
            let lib = self.shared_libs.iter().zip(&shlib_declared);
            if let Some((lib, at)) = lib
                .filter(|(l, _)| l.data_exports.contains(name))
                .find_map(|(l, at)| Some((l, (*at)?)))
            {
                bound[at] = true;
                let version = (lib.from_image).then(|| lib.export_versions.get(host).cloned());
                copied.push((name, at, version));
            }
        }
        // The program may look by name for what a library has.
        if self.loads_named {
            let named = self.shared_libs.iter().zip(&shlib_declared);
            let named =
                named.filter(|(l, _)| matches!(l.load, DylibLoad::Always | DylibLoad::Weak));
            named.for_each(|(_, at)| at.iter().for_each(|&i| bound[i] = true));
        }
        // A bundle's loader goes last: it takes no load command, so the
        // libraries ahead of it keep their ordinals.
        let main = (self.shared_libs.iter().zip(&shlib_declared))
            .find_map(|(l, at)| at.filter(|_| l.load == DylibLoad::MainExecutable));
        // The loader searches the list in order (gABI, "Shared Object
        // Dependencies"): the link's libraries keep link order ahead of
        // those only objects declare, as GNU ld lists a command line's
        // libraries before the C library the driver appends.
        let mut listed = alloc::vec![false; declared.len()];
        let order = (shlib_declared.iter().flatten().copied()).chain(0..declared.len());
        let order: Vec<usize> = order
            .filter(|&i| !core::mem::replace(&mut listed[i], true))
            .collect();
        let mut merged_idx = alloc::vec![0u32; declared.len()];
        let mut dylibs: Vec<String> = Vec::new();
        for i in order.into_iter().filter(|&i| Some(i) != main).chain(main) {
            if bound[i] {
                merged_idx[i] = dylibs.len() as u32;
                dylibs.push(declared[i].to_string());
            }
        }
        // One option that names a library weakly counts for all, as with ld64.
        let weak = (self.shared_libs.iter().zip(&shlib_declared))
            .filter(|(l, _)| l.load == DylibLoad::Weak)
            .filter_map(|(_, at)| at.filter(|&i| bound[i]));
        let weak_dylibs = weak.map(|i| merged_idx[i]).collect();
        let main_executable = main.filter(|&i| bound[i]).map(|i| merged_idx[i]);
        let import_dylib_map: BTreeMap<String, u32> = routing
            .into_iter()
            .filter(|&(_, idx)| bound[idx as usize])
            .map(|(name, idx)| (name.to_string(), merged_idx[idx as usize]))
            .collect();
        // The version each import binds, from the library the link read
        // under that SONAME -- including that it versions nothing, which
        // is not the same as no library having been read. A `#pragma
        // dylib` naming a library no input supplied leaves the entry out;
        // the writer then takes the target's manifest.
        let mut import_versions: BTreeMap<String, Option<String>> = BTreeMap::new();
        for (name, &idx) in &import_dylib_map {
            let soname = &dylibs[idx as usize];
            let symbol = import_symbols.get(name).unwrap_or(name);
            if let Some(lib) = self
                .shared_libs
                .iter()
                .find(|l| l.from_image && l.soname == *soname)
            {
                import_versions.insert(name.clone(), lib.export_versions.get(symbol).cloned());
            }
        }
        let copy_libraries = (copied.into_iter())
            .map(|(name, at, version)| (name.to_string(), (merged_idx[at], version)))
            .collect();
        Ok(MergedDylibs {
            dylibs,
            main_executable,
            weak_dylibs,
            import_dylib_map,
            import_symbols,
            import_ordinals,
            import_hints,
            import_versions,
            copy_libraries,
        })
    }

    /// The `#pragma export` names across units, first-seen order.
    pub(super) fn merge_exports(&self) -> Vec<String> {
        let mut exports: Vec<String> = Vec::new();
        let mut seen: crate::hash::HashSet<&str> = crate::hash::HashSet::default();
        for obj in self.objs {
            for name in &obj.exports {
                if seen.insert(name.as_str()) {
                    exports.push(name.clone());
                }
            }
        }
        exports
    }

    /// Each export's ordinal, `NONAME` and `PRIVATE` across the inputs; two
    /// that give a name different forms, or one ordinal two names, stop the
    /// link, as link.exe's LNK4197 and LNK1223 do.
    pub(super) fn merge_export_forms(
        &self,
    ) -> Result<Vec<super::super::object::ExportForm>, C5Error> {
        let mut out: Vec<super::super::object::ExportForm> = Vec::new();
        for f in self.objs.iter().flat_map(|o| &o.export_forms) {
            let clash = (out.iter()).find(|g| {
                (g.name == f.name && g != &f)
                    || (g.name != f.name && f.ordinal.is_some() && g.ordinal == f.ordinal)
            });
            if let Some(g) = clash {
                return Err(link_err(
                    Code::LINK,
                    MODULE,
                    &format!(
                        "exports `{}` and `{}` take conflicting ordinals or options",
                        g.name, f.name
                    ),
                ));
            }
            if !out.contains(f) {
                out.push(f.clone());
            }
        }
        Ok(out)
    }

    /// Data-import copy relocations, deduplicated across units: the
    /// binding is declared in a header, so the same `(local, host)`
    /// pair recurs in every unit that included it.
    pub(super) fn merge_copy_relocs(&self) -> Vec<(String, String)> {
        let mut copy_relocs: Vec<(String, String)> = Vec::new();
        let mut seen: crate::hash::HashSet<(&str, &str)> = crate::hash::HashSet::default();
        let pairs = self.objs.iter().flat_map(|o| &o.copy_relocs);
        for pair in pairs.chain(&self.copies) {
            if seen.insert((pair.0.as_str(), pair.1.as_str())) {
                copy_relocs.push(pair.clone());
            }
        }
        copy_relocs
    }
}
