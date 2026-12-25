//! WebAssembly Tool Conventions `linking` v2 relocatable object reader.
//!
//! Parses relocatable `.o` objects emitted by `badc --target=wasm32 -c` as well
//! as third-party LLVM/Clang `--target=wasm32 -c` objects into a structured
//! [`WasmObject`] consumed by [`super::wasm_link`] and `ar(5)` symbol indexing.

#![cfg(all(feature = "std", feature = "target-wasm"))]

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::link_err;
use crate::badc_codegen::diag::Code;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::wasm::abi::WasmFuncType;
use crate::badc_codegen::wasm::encode::{ValType, desc, section};
use crate::badc_codegen::wasm::reloc::{
    LINKING_VERSION, WasmInitFunc, WasmReloc, WasmSegInfo, WasmSym, reloc_has_addend, reloc_type,
    reloc_type_known, seg_flag, subsec, sym_flag, sym_kind,
};

const MODULE: &str = "linker::wasm_object";

/// WebAssembly binary magic + version 1 header (`\0asm\x01\0\0\0`).
const WASM_MAGIC: [u8; 8] = [0x00, 0x61, 0x73, 0x6D, 0x01, 0x00, 0x00, 0x00];

/// An imported entity declared in a relocatable Wasm object's `Import` section.
#[derive(Debug, Clone)]
pub struct WasmObjImport {
    pub module: String,
    pub field: String,
    pub kind: u8,
    pub type_idx: u32,
}

/// One defined function body parsed from a relocatable Wasm object.
#[derive(Debug, Clone)]
pub struct WasmObjFunc {
    pub type_idx: u32,
    pub(crate) locals: Vec<(u32, ValType)>,
    /// Instruction stream excluding the locals header and trailing `0x0B`.
    pub body: Vec<u8>,
    /// Relocations with `offset` relative to `body[0]`.
    pub(crate) relocs: Vec<WasmReloc>,
    pub name: String,
}

/// One data segment parsed from a relocatable Wasm object.
#[derive(Debug, Clone)]
pub struct WasmObjDataSeg {
    pub name: String,
    pub align_log2: u32,
    pub seg_flags: u32,
    pub is_bss: bool,
    pub is_tls: bool,
    pub bytes: Vec<u8>,
    /// Relocations with `offset` relative to `bytes[0]`.
    pub(crate) relocs: Vec<WasmReloc>,
}

/// One export entry parsed from a relocatable Wasm object's `Export` section.
#[derive(Debug, Clone)]
pub struct WasmObjExport {
    pub name: String,
    pub kind: u8,
    pub index: u32,
}

/// Optional DWARF 4 debug sections and their relocations parsed from a `.o`.
#[derive(Debug, Clone, Default)]
pub(crate) struct WasmObjDebug {
    pub debug_abbrev: Vec<u8>,
    pub debug_str: Vec<u8>,
    pub debug_line: Vec<u8>,
    pub debug_info: Vec<u8>,
    pub info_relocs: Vec<WasmReloc>,
    pub line_relocs: Vec<WasmReloc>,
}

/// Parsed WebAssembly `linking` v2 relocatable object.
#[derive(Debug, Clone)]
pub struct WasmObject {
    pub source: String,
    pub is_wasm64: bool,
    pub shared_memory: bool,
    pub(crate) types: Vec<WasmFuncType>,
    pub func_imports: Vec<WasmObjImport>,
    pub global_imports: Vec<WasmObjImport>,
    pub table_imports: Vec<WasmObjImport>,
    pub tag_imports: Vec<WasmObjImport>,
    pub tags: Vec<u32>,
    pub funcs: Vec<WasmObjFunc>,
    pub data_segments: Vec<WasmObjDataSeg>,
    pub exports: Vec<WasmObjExport>,
    pub(crate) symbols: Vec<WasmSym>,
    pub(crate) init_funcs: Vec<WasmInitFunc>,
    pub(crate) debug: Option<WasmObjDebug>,
}

/// Which of a module's memories and tables, imported ones included, use 64-bit
/// indices: limits flag 0x04 of the memory64 proposal.
// Public for the integration tests, which skip a module the engine cannot run.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WasmIndexTypes {
    pub memory64: bool,
    pub table64: bool,
}

/// The [`WasmIndexTypes`] of the module or object `bytes`.
#[doc(hidden)]
pub fn wasm_index_types(bytes: &[u8]) -> Result<WasmIndexTypes, C5Error> {
    const SOURCE: &str = "<module>";
    if !is_wasm_binary(bytes) {
        return Err(malformed(SOURCE, "no WebAssembly magic"));
    }
    let mut index = WasmIndexTypes::default();
    let mut r = Reader::new(bytes, WASM_MAGIC.len());
    while !r.eof() {
        let sec_id = r.u8().map_err(|m| malformed(SOURCE, m))?;
        let sec_len = r.u32_leb().map_err(|m| malformed(SOURCE, m))?;
        let payload = r
            .slice(sec_len as usize)
            .map_err(|m| malformed(SOURCE, m))?;
        let mut p = Reader::new(payload, 0);
        match sec_id {
            section::IMPORT => {
                parse_import_section(
                    payload,
                    &mut Vec::new(),
                    &mut Vec::new(),
                    &mut Vec::new(),
                    &mut Vec::new(),
                    &mut index,
                    &mut false,
                    SOURCE,
                )?;
            }
            section::TABLE | section::MEMORY => {
                let count = p.u32_leb().map_err(|m| malformed(SOURCE, m))?;
                for _ in 0..count {
                    if sec_id == section::TABLE {
                        p.u8().map_err(|m| malformed(SOURCE, m))?;
                    }
                    let (is_64, _) = parse_limits(&mut p).map_err(|m| malformed(SOURCE, m))?;
                    if sec_id == section::TABLE {
                        index.table64 |= is_64;
                    } else {
                        index.memory64 |= is_64;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(index)
}

/// True when `bytes` begins with the WebAssembly binary magic and version 1.
pub fn is_wasm_binary(bytes: &[u8]) -> bool {
    bytes.len() >= WASM_MAGIC.len() && bytes[..WASM_MAGIC.len()] == WASM_MAGIC
}

/// True when `bytes` is a relocatable WebAssembly `.o` carrying a `linking`
/// custom section (as opposed to a linked standalone `.wasm` module).
pub fn is_wasm_object(bytes: &[u8]) -> bool {
    if !is_wasm_binary(bytes) {
        return false;
    }
    let mut r = Reader::new(bytes, WASM_MAGIC.len());
    while !r.eof() {
        let Ok(sec_id) = r.u8() else {
            return false;
        };
        let Ok(sec_len) = r.u32_leb() else {
            return false;
        };
        let Ok(payload) = r.slice(sec_len as usize) else {
            return false;
        };
        if sec_id == section::CUSTOM {
            let mut cr = Reader::new(payload, 0);
            if let Ok(name) = cr.name()
                && name == "linking"
            {
                return true;
            }
        }
    }
    false
}

/// Defined non-local symbol names in `bytes` for `ar(5)` symbol-table indexing.
pub fn wasm_archive_symbols(bytes: &[u8]) -> Result<Vec<String>, C5Error> {
    let obj = parse_wasm_object(bytes, "<archive>")?;
    Ok(obj
        .symbols
        .into_iter()
        .filter(|s| {
            (s.flags & sym_flag::UNDEFINED) == 0
                && (s.flags & sym_flag::BINDING_LOCAL) == 0
                && !s.name.is_empty()
        })
        .map(|s| s.name)
        .collect())
}

/// Parse a `linking` v2 relocatable WebAssembly object file.
pub fn parse_wasm_object(bytes: &[u8], source: &str) -> Result<WasmObject, C5Error> {
    if !is_wasm_binary(bytes) {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!("`{source}` does not begin with WebAssembly magic"),
        ));
    }

    let mut index = WasmIndexTypes::default();
    let mut shared_memory = false;
    let mut types: Vec<WasmFuncType> = Vec::new();
    let mut func_imports: Vec<WasmObjImport> = Vec::new();
    let mut global_imports: Vec<WasmObjImport> = Vec::new();
    let mut table_imports: Vec<WasmObjImport> = Vec::new();
    let mut tag_imports: Vec<WasmObjImport> = Vec::new();
    let mut tables = 0;
    let mut globals = 0;
    let mut memories = 0;
    let mut tags: Vec<u32> = Vec::new();
    let mut func_type_indices: Vec<u32> = Vec::new();
    let mut exports: Vec<WasmObjExport> = Vec::new();
    let mut funcs: Vec<WasmObjFunc> = Vec::new();
    let mut func_spans: Vec<(u32, u32)> = Vec::new();
    let mut data_segments: Vec<WasmObjDataSeg> = Vec::new();
    let mut seg_spans: Vec<(u32, u32)> = Vec::new();
    let mut seg_infos: Vec<WasmSegInfo> = Vec::new();
    let mut symbols: Vec<WasmSym> = Vec::new();
    let mut init_funcs: Vec<WasmInitFunc> = Vec::new();
    let mut code_relocs: Vec<WasmReloc> = Vec::new();
    let mut data_relocs: Vec<WasmReloc> = Vec::new();
    let mut func_names: BTreeMap<u32, String> = BTreeMap::new();
    let mut custom_sec_names: BTreeMap<u32, String> = BTreeMap::new();
    let mut debug_abbrev: Vec<u8> = Vec::new();
    let mut debug_str: Vec<u8> = Vec::new();
    let mut debug_line: Vec<u8> = Vec::new();
    let mut debug_info: Vec<u8> = Vec::new();
    let mut debug_info_relocs: Vec<WasmReloc> = Vec::new();
    let mut debug_line_relocs: Vec<WasmReloc> = Vec::new();
    let mut has_linking = false;
    let mut code_sec_idx: Option<u32> = None;
    let mut data_sec_idx: Option<u32> = None;

    let mut r = Reader::new(bytes, WASM_MAGIC.len());
    let mut sec_idx = 0u32;
    while !r.eof() {
        let sec_id = r.u8().map_err(|m| malformed(source, m))?;
        let sec_len = r.u32_leb().map_err(|m| malformed(source, m))?;
        let payload = r
            .slice(sec_len as usize)
            .map_err(|m| malformed(source, m))?;

        match sec_id {
            section::TYPE => parse_type_section(payload, &mut types, source)?,
            section::IMPORT => {
                memories += parse_import_section(
                    payload,
                    &mut func_imports,
                    &mut global_imports,
                    &mut table_imports,
                    &mut tag_imports,
                    &mut index,
                    &mut shared_memory,
                    source,
                )?;
            }
            section::TABLE | section::MEMORY | section::GLOBAL => {
                let mut p = Reader::new(payload, 0);
                let count = p.u32_leb().map_err(|m| malformed(source, m))? as usize;
                if count > p.remaining() {
                    return Err(malformed(source, "definition count exceeds section size"));
                }
                match sec_id {
                    section::TABLE => tables += count,
                    section::GLOBAL => globals += count,
                    _ => memories += count,
                }
            }
            section::FUNCTION => parse_function_section(payload, &mut func_type_indices, source)?,
            section::TAG => parse_tag_section(payload, &mut tags, source)?,
            section::EXPORT => parse_export_section(payload, &mut exports, source)?,
            section::CODE => {
                code_sec_idx = Some(sec_idx);
                parse_code_section(
                    payload,
                    &func_type_indices,
                    &mut funcs,
                    &mut func_spans,
                    source,
                )?;
            }
            section::DATA => {
                data_sec_idx = Some(sec_idx);
                parse_data_section(payload, &mut data_segments, &mut seg_spans, source)?;
            }
            section::CUSTOM => {
                let mut cr = Reader::new(payload, 0);
                let cname = cr.name().map_err(|m| malformed(source, m))?;
                let cbody = cr.rest();
                custom_sec_names.insert(sec_idx, cname.to_string());
                if cname == "linking" {
                    has_linking = true;
                    parse_linking_section(
                        cbody,
                        &mut seg_infos,
                        &mut init_funcs,
                        &mut symbols,
                        source,
                    )?;
                } else if cname == "reloc.CODE" {
                    let (target, rels) = parse_reloc_section(cbody, source)?;
                    if let Some(ci) = code_sec_idx
                        && target != ci
                    {
                        return Err(malformed(
                            source,
                            "reloc.CODE target section index does not match Code section",
                        ));
                    }
                    code_relocs = rels;
                } else if cname == "reloc.DATA" {
                    let (target, rels) = parse_reloc_section(cbody, source)?;
                    if let Some(di) = data_sec_idx
                        && target != di
                    {
                        return Err(malformed(
                            source,
                            "reloc.DATA target section index does not match Data section",
                        ));
                    }
                    data_relocs = rels;
                } else if cname == "reloc..debug_info" {
                    let (_, rels) = parse_reloc_section(cbody, source)?;
                    debug_info_relocs = rels;
                } else if cname == "reloc..debug_line" {
                    let (_, rels) = parse_reloc_section(cbody, source)?;
                    debug_line_relocs = rels;
                } else if cname == ".debug_abbrev" {
                    debug_abbrev = cbody.to_vec();
                } else if cname == ".debug_str" {
                    debug_str = cbody.to_vec();
                } else if cname == ".debug_line" {
                    debug_line = cbody.to_vec();
                } else if cname == ".debug_info" {
                    debug_info = cbody.to_vec();
                } else if cname == "name" {
                    parse_name_section(cbody, &mut func_names);
                }
            }
            // Element, DataCount, Start: accepted and skipped.
            _ => {}
        }
        sec_idx += 1;
    }

    if !has_linking {
        return Err(link_err(
            Code::MALFORMED_INPUT,
            MODULE,
            &format!("`{source}` is a WebAssembly module without a `linking` section"),
        ));
    }

    // Backfill unnamed undefined FUNCTION / GLOBAL / TABLE symbols from Import fields
    // and SECTION symbols from their custom section names.
    for sym in &mut symbols {
        if sym.kind == sym_kind::SECTION && sym.name.is_empty() {
            if let Some(name) = custom_sec_names.get(&sym.elem_index) {
                sym.name = name.clone();
            }
            continue;
        }
        let undef = (sym.flags & sym_flag::UNDEFINED) != 0;
        let explicit = (sym.flags & sym_flag::EXPLICIT_NAME) != 0;
        if undef && !explicit && sym.name.is_empty() {
            match sym.kind {
                sym_kind::FUNCTION => {
                    if let Some(imp) = func_imports.get(sym.elem_index as usize) {
                        sym.name = imp.field.clone();
                    }
                }
                sym_kind::GLOBAL => {
                    if let Some(imp) = global_imports.get(sym.elem_index as usize) {
                        sym.name = imp.field.clone();
                    }
                }
                sym_kind::TABLE => {
                    if let Some(imp) = table_imports.get(sym.elem_index as usize) {
                        sym.name = imp.field.clone();
                    }
                }
                sym_kind::TAG => {
                    if let Some(imp) = tag_imports.get(sym.elem_index as usize) {
                        sym.name = imp.field.clone();
                    }
                }
                _ => {}
            }
        }
    }

    // Apply `WASM_SEGMENT_INFO` metadata onto parsed `Data` segments.
    for (i, info) in seg_infos.into_iter().enumerate() {
        if let Some(seg) = data_segments.get_mut(i) {
            seg.is_bss = is_bss_name(&info.name);
            seg.is_tls = (info.flags & seg_flag::TLS) != 0 || is_tls_name(&info.name);
            seg.name = info.name;
            seg.align_log2 = info.align_log2;
            seg.seg_flags = info.flags;
        }
    }

    // Assign human-readable function names from `name` section or `WASM_SYMBOL_TABLE`.
    let import_count = func_imports.len() as u32;
    for (i, f) in funcs.iter_mut().enumerate() {
        let wasm_idx = import_count + i as u32;
        if let Some(n) = func_names.get(&wasm_idx) {
            f.name = n.clone();
        }
    }
    for sym in &symbols {
        if sym.kind == sym_kind::FUNCTION
            && (sym.flags & sym_flag::UNDEFINED) == 0
            && sym.elem_index >= import_count
        {
            let def_i = (sym.elem_index - import_count) as usize;
            if let Some(f) = funcs.get_mut(def_i)
                && f.name.is_empty()
            {
                f.name = sym.name.clone();
            }
        }
    }

    // Map section-relative `reloc.CODE` entries to per-function body offsets.
    for rel in code_relocs {
        let fi = find_span(&func_spans, rel.offset).ok_or_else(|| {
            malformed(
                source,
                "reloc.CODE offset does not fall inside any function body",
            )
        })?;
        let base = func_spans[fi].0;
        funcs[fi].relocs.push(WasmReloc {
            kind: rel.kind,
            offset: rel.offset - base,
            index: rel.index,
            addend: rel.addend,
        });
    }

    // Map section-relative `reloc.DATA` entries to per-segment byte offsets.
    for rel in data_relocs {
        let si = find_span(&seg_spans, rel.offset).ok_or_else(|| {
            malformed(
                source,
                "reloc.DATA offset does not fall inside any data segment",
            )
        })?;
        let base = seg_spans[si].0;
        data_segments[si].relocs.push(WasmReloc {
            kind: rel.kind,
            offset: rel.offset - base,
            index: rel.index,
            addend: rel.addend,
        });
    }

    let has_debug = !debug_info.is_empty()
        || !debug_line.is_empty()
        || !debug_abbrev.is_empty()
        || !debug_str.is_empty();
    let debug = has_debug.then_some(WasmObjDebug {
        debug_abbrev,
        debug_str,
        debug_line,
        debug_info,
        info_relocs: debug_info_relocs,
        line_relocs: debug_line_relocs,
    });

    if funcs.len() != func_type_indices.len() {
        return Err(malformed(
            source,
            "missing Code section for defined functions",
        ));
    }
    let obj = WasmObject {
        source: source.to_string(),
        is_wasm64: index.memory64 || index.table64,
        shared_memory,
        types,
        func_imports,
        global_imports,
        table_imports,
        tag_imports,
        tags,
        funcs,
        data_segments,
        exports,
        symbols,
        init_funcs,
        debug,
    };
    obj.validate_indices(tables, globals, memories, sec_idx)?;
    Ok(obj)
}

impl WasmObject {
    fn validate_indices(
        &self,
        tables: usize,
        globals: usize,
        memories: usize,
        sections: u32,
    ) -> Result<(), C5Error> {
        let bad = |msg: &str| malformed(&self.source, msg);
        let functions = self.func_imports.len() + self.funcs.len();
        let tags = self.tag_imports.len() + self.tags.len();
        let tables = self.table_imports.len() + tables;
        let globals = self.global_imports.len() + globals;
        for sym in &self.symbols {
            let undefined = sym.flags & sym_flag::UNDEFINED != 0;
            let (kind, imports, count) = match sym.kind {
                sym_kind::FUNCTION => ("function", self.func_imports.len(), functions),
                sym_kind::TAG => ("tag", self.tag_imports.len(), tags),
                sym_kind::TABLE => ("table", self.table_imports.len(), tables),
                sym_kind::GLOBAL => ("global", self.global_imports.len(), globals),
                sym_kind::SECTION => ("section", 0, sections as usize),
                sym_kind::DATA => {
                    if !undefined && sym.data_seg as usize >= self.data_segments.len() {
                        return Err(bad(&format!(
                            "data symbol `{}` references missing segment {}",
                            sym.name, sym.data_seg
                        )));
                    }
                    continue;
                }
                _ => unreachable!(),
            };
            let idx = sym.elem_index as usize;
            if idx >= count || (idx < imports) != undefined {
                return Err(bad(&format!(
                    "{kind} symbol `{}` has invalid index {idx}",
                    sym.name
                )));
            }
        }
        for exp in &self.exports {
            let count = match exp.kind {
                desc::FUNC => functions,
                desc::TABLE => tables,
                desc::GLOBAL => globals,
                desc::TAG => tags,
                desc::MEMORY => memories,
                _ => return Err(bad("unknown export descriptor kind")),
            };
            if exp.index as usize >= count {
                return Err(bad(&format!(
                    "export `{}` has invalid index {}",
                    exp.name, exp.index
                )));
            }
        }
        for index in self
            .func_imports
            .iter()
            .chain(&self.tag_imports)
            .map(|i| i.type_idx)
            .chain(self.funcs.iter().map(|f| f.type_idx))
            .chain(self.tags.iter().copied())
        {
            if index as usize >= self.types.len() {
                return Err(bad(&format!("out-of-range type index {index}")));
            }
        }
        for init in &self.init_funcs {
            if self
                .symbols
                .get(init.sym_index as usize)
                .is_none_or(|s| s.kind != sym_kind::FUNCTION)
            {
                return Err(bad(&format!(
                    "invalid initializer symbol index {}",
                    init.sym_index
                )));
            }
        }
        let code = self.funcs.iter().flat_map(|f| &f.relocs);
        let data = self.data_segments.iter().flat_map(|s| &s.relocs);
        let debug = self
            .debug
            .iter()
            .flat_map(|d| d.info_relocs.iter().chain(&d.line_relocs));
        for rel in code.chain(data).chain(debug) {
            let (kind, len) = if rel.kind == reloc_type::TYPE_INDEX_LEB {
                ("type", self.types.len())
            } else {
                ("symbol", self.symbols.len())
            };
            if rel.index as usize >= len {
                return Err(bad(&format!(
                    "relocation references out-of-range {kind} index {}",
                    rel.index
                )));
            }
        }
        Ok(())
    }
}

fn is_bss_name(name: &str) -> bool {
    name == ".bss" || name.starts_with(".bss.") || name == ".tbss" || name.starts_with(".tbss.")
}

fn is_tls_name(name: &str) -> bool {
    name == ".tdata" || name.starts_with(".tdata.") || name == ".tbss" || name.starts_with(".tbss.")
}

fn find_span(spans: &[(u32, u32)], offset: u32) -> Option<usize> {
    let idx = spans.partition_point(|&(start, _)| start <= offset);
    if idx == 0 {
        return None;
    }
    let cand = idx - 1;
    (offset < spans[cand].1).then_some(cand)
}

fn malformed(source: &str, msg: &str) -> C5Error {
    link_err(Code::MALFORMED_INPUT, MODULE, &format!("`{source}`: {msg}"))
}

fn parse_type_section(
    payload: &[u8],
    types: &mut Vec<WasmFuncType>,
    source: &str,
) -> Result<(), C5Error> {
    let mut r = Reader::new(payload, 0);
    let count = r.u32_leb().map_err(|m| malformed(source, m))?;
    if count as usize > payload.len() {
        return Err(malformed(source, "Type section count exceeds section size"));
    }
    types.reserve(count as usize);
    for _ in 0..count {
        let form = r.u8().map_err(|m| malformed(source, m))?;
        if form != 0x60 {
            return Err(malformed(source, "unsupported type form in Type section"));
        }
        let nparams = r.u32_leb().map_err(|m| malformed(source, m))?;
        if nparams as usize > r.remaining() {
            return Err(malformed(
                source,
                "parameter count exceeds Type section size",
            ));
        }
        let mut params = Vec::with_capacity(nparams as usize);
        for _ in 0..nparams {
            let b = r.u8().map_err(|m| malformed(source, m))?;
            let ty = ValType::from_byte(b)
                .ok_or_else(|| malformed(source, "unknown value type in parameter list"))?;
            params.push(ty);
        }
        let nresults = r.u32_leb().map_err(|m| malformed(source, m))?;
        if nresults as usize > r.remaining() {
            return Err(malformed(source, "result count exceeds Type section size"));
        }
        let mut results = Vec::with_capacity(nresults as usize);
        for _ in 0..nresults {
            let b = r.u8().map_err(|m| malformed(source, m))?;
            let ty = ValType::from_byte(b)
                .ok_or_else(|| malformed(source, "unknown value type in result list"))?;
            results.push(ty);
        }
        types.push(WasmFuncType { params, results });
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn parse_import_section(
    payload: &[u8],
    func_imports: &mut Vec<WasmObjImport>,
    global_imports: &mut Vec<WasmObjImport>,
    table_imports: &mut Vec<WasmObjImport>,
    tag_imports: &mut Vec<WasmObjImport>,
    index: &mut WasmIndexTypes,
    shared_memory: &mut bool,
    source: &str,
) -> Result<usize, C5Error> {
    let mut memories = 0;
    let mut r = Reader::new(payload, 0);
    let count = r.u32_leb().map_err(|m| malformed(source, m))?;
    for _ in 0..count {
        let module = r.name().map_err(|m| malformed(source, m))?.to_string();
        let field = r.name().map_err(|m| malformed(source, m))?.to_string();
        let kind = r.u8().map_err(|m| malformed(source, m))?;
        match kind {
            desc::FUNC => {
                let type_idx = r.u32_leb().map_err(|m| malformed(source, m))?;
                func_imports.push(WasmObjImport {
                    module,
                    field,
                    kind,
                    type_idx,
                });
            }
            desc::TABLE => {
                let _reftype = r.u8().map_err(|m| malformed(source, m))?;
                let (is_64, _) = parse_limits(&mut r).map_err(|m| malformed(source, m))?;
                index.table64 |= is_64;
                table_imports.push(WasmObjImport {
                    module,
                    field,
                    kind,
                    type_idx: 0,
                });
            }
            desc::MEMORY => {
                memories += 1;
                let (is_64, is_shared) = parse_limits(&mut r).map_err(|m| malformed(source, m))?;
                index.memory64 |= is_64;
                *shared_memory |= is_shared;
            }
            desc::GLOBAL => {
                let _valtype = r.u8().map_err(|m| malformed(source, m))?;
                let _mutability = r.u8().map_err(|m| malformed(source, m))?;
                global_imports.push(WasmObjImport {
                    module,
                    field,
                    kind,
                    type_idx: 0,
                });
            }
            desc::TAG => {
                let _attr = r.u8().map_err(|m| malformed(source, m))?;
                let type_idx = r.u32_leb().map_err(|m| malformed(source, m))?;
                tag_imports.push(WasmObjImport {
                    module,
                    field,
                    kind,
                    type_idx,
                });
            }
            _ => return Err(malformed(source, "unknown import descriptor kind")),
        }
    }
    Ok(memories)
}

fn parse_tag_section(payload: &[u8], tags: &mut Vec<u32>, source: &str) -> Result<(), C5Error> {
    let mut r = Reader::new(payload, 0);
    let count = r.u32_leb().map_err(|m| malformed(source, m))?;
    if count as usize > r.remaining() {
        return Err(malformed(source, "Tag section count exceeds section size"));
    }
    tags.reserve(count as usize);
    for _ in 0..count {
        let _attr = r.u8().map_err(|m| malformed(source, m))?;
        let type_idx = r.u32_leb().map_err(|m| malformed(source, m))?;
        tags.push(type_idx);
    }
    Ok(())
}

fn parse_limits(r: &mut Reader<'_>) -> Result<(bool, bool), &'static str> {
    let flags = r.u8()?;
    let has_max = (flags & 0x01) != 0;
    let is_shared = (flags & 0x02) != 0;
    let is_64 = (flags & 0x04) != 0;
    if is_64 {
        let _min = r.u64_leb()?;
        if has_max {
            let _max = r.u64_leb()?;
        }
    } else {
        let _min = r.u32_leb()?;
        if has_max {
            let _max = r.u32_leb()?;
        }
    }
    Ok((is_64, is_shared))
}

fn parse_function_section(payload: &[u8], out: &mut Vec<u32>, source: &str) -> Result<(), C5Error> {
    let mut r = Reader::new(payload, 0);
    let count = r.u32_leb().map_err(|m| malformed(source, m))?;
    if count as usize > r.remaining() {
        return Err(malformed(
            source,
            "Function section count exceeds section size",
        ));
    }
    out.reserve(count as usize);
    for _ in 0..count {
        out.push(r.u32_leb().map_err(|m| malformed(source, m))?);
    }
    Ok(())
}

fn parse_export_section(
    payload: &[u8],
    out: &mut Vec<WasmObjExport>,
    source: &str,
) -> Result<(), C5Error> {
    let mut r = Reader::new(payload, 0);
    let count = r.u32_leb().map_err(|m| malformed(source, m))?;
    if count as usize > r.remaining() {
        return Err(malformed(
            source,
            "Export section count exceeds section size",
        ));
    }
    out.reserve(count as usize);
    for _ in 0..count {
        let name = r.name().map_err(|m| malformed(source, m))?.to_string();
        let kind = r.u8().map_err(|m| malformed(source, m))?;
        let index = r.u32_leb().map_err(|m| malformed(source, m))?;
        out.push(WasmObjExport { name, kind, index });
    }
    Ok(())
}

fn parse_code_section(
    payload: &[u8],
    func_types: &[u32],
    funcs: &mut Vec<WasmObjFunc>,
    spans: &mut Vec<(u32, u32)>,
    source: &str,
) -> Result<(), C5Error> {
    let mut r = Reader::new(payload, 0);
    let count = r.u32_leb().map_err(|m| malformed(source, m))?;
    if count as usize != func_types.len() {
        return Err(malformed(
            source,
            "Code section function count differs from Function section count",
        ));
    }
    funcs.reserve(count as usize);
    spans.reserve(count as usize);
    for &type_idx in func_types {
        let body_size = r.u32_leb().map_err(|m| malformed(source, m))? as usize;
        let body_start = r.pos;
        let body_end = body_start
            .checked_add(body_size)
            .filter(|&e| e <= payload.len())
            .ok_or_else(|| malformed(source, "truncated function body in Code section"))?;
        let mut br = Reader::new(payload, body_start);
        let nlocal_groups = br.u32_leb().map_err(|m| malformed(source, m))?;
        if nlocal_groups as usize > body_end.saturating_sub(br.pos) {
            return Err(malformed(
                source,
                "local group count exceeds function body size",
            ));
        }
        let mut locals = Vec::with_capacity(nlocal_groups as usize);
        for _ in 0..nlocal_groups {
            let cnt = br.u32_leb().map_err(|m| malformed(source, m))?;
            let ty_b = br.u8().map_err(|m| malformed(source, m))?;
            let ty = ValType::from_byte(ty_b)
                .ok_or_else(|| malformed(source, "unknown local value type in Code section"))?;
            locals.push((cnt, ty));
        }
        let insts_start = br.pos;
        if insts_start >= body_end || payload[body_end - 1] != 0x0B {
            return Err(malformed(
                source,
                "function body does not terminate with end opcode 0x0B",
            ));
        }
        let body = payload[insts_start..body_end - 1].to_vec();
        spans.push((insts_start as u32, (body_end - 1) as u32));
        funcs.push(WasmObjFunc {
            type_idx,
            locals,
            body,
            relocs: Vec::new(),
            name: String::new(),
        });
        r.pos = body_end;
    }
    Ok(())
}

fn parse_data_section(
    payload: &[u8],
    segs: &mut Vec<WasmObjDataSeg>,
    spans: &mut Vec<(u32, u32)>,
    source: &str,
) -> Result<(), C5Error> {
    let mut r = Reader::new(payload, 0);
    let count = r.u32_leb().map_err(|m| malformed(source, m))?;
    if count as usize > r.remaining() {
        return Err(malformed(source, "Data section count exceeds section size"));
    }
    segs.reserve(count as usize);
    spans.reserve(count as usize);
    for _ in 0..count {
        let mode = r.u32_leb().map_err(|m| malformed(source, m))?;
        match mode {
            0 => skip_const_expr(&mut r).map_err(|m| malformed(source, m))?,
            1 => {}
            2 => {
                let _memidx = r.u32_leb().map_err(|m| malformed(source, m))?;
                skip_const_expr(&mut r).map_err(|m| malformed(source, m))?;
            }
            _ => return Err(malformed(source, "unknown data segment mode")),
        }
        let len = r.u32_leb().map_err(|m| malformed(source, m))? as usize;
        let bytes_start = r.pos;
        let bytes = r.slice(len).map_err(|m| malformed(source, m))?.to_vec();
        spans.push((bytes_start as u32, (bytes_start + len) as u32));
        segs.push(WasmObjDataSeg {
            name: String::new(),
            align_log2: 0,
            seg_flags: 0,
            is_bss: false,
            is_tls: false,
            bytes,
            relocs: Vec::new(),
        });
    }
    Ok(())
}

fn skip_const_expr(r: &mut Reader<'_>) -> Result<(), &'static str> {
    loop {
        let op = r.u8()?;
        match op {
            0x0B => return Ok(()),
            0x41 => {
                let _ = r.i32_leb()?;
            }
            0x42 => {
                let _ = r.i64_leb()?;
            }
            0x23 => {
                let _ = r.u32_leb()?;
            }
            0x6A | 0x6B | 0x7C | 0x7D => {} // extended const i32/i64 add/sub
            _ => return Err("unsupported opcode in data segment offset expression"),
        }
    }
}

fn parse_linking_section(
    payload: &[u8],
    seg_infos: &mut Vec<WasmSegInfo>,
    init_funcs: &mut Vec<WasmInitFunc>,
    symbols: &mut Vec<WasmSym>,
    source: &str,
) -> Result<(), C5Error> {
    let mut r = Reader::new(payload, 0);
    let version = r.u32_leb().map_err(|m| malformed(source, m))?;
    if version != LINKING_VERSION {
        return Err(link_err(
            Code::UNSUPPORTED,
            MODULE,
            &format!("`{source}`: unsupported `linking` section version {version} (expected 2)"),
        ));
    }
    while !r.eof() {
        let sub_id = r.u8().map_err(|m| malformed(source, m))?;
        let sub_len = r.u32_leb().map_err(|m| malformed(source, m))? as usize;
        let sub_bytes = r.slice(sub_len).map_err(|m| malformed(source, m))?;
        let mut sr = Reader::new(sub_bytes, 0);
        match sub_id {
            subsec::SEGMENT_INFO => {
                let count = sr.u32_leb().map_err(|m| malformed(source, m))?;
                if count as usize > sr.remaining() {
                    return Err(malformed(
                        source,
                        "WASM_SEGMENT_INFO count exceeds subsection size",
                    ));
                }
                seg_infos.reserve(count as usize);
                for _ in 0..count {
                    let name = sr.name().map_err(|m| malformed(source, m))?.to_string();
                    let align_log2 = sr.u32_leb().map_err(|m| malformed(source, m))?;
                    let flags = sr.u32_leb().map_err(|m| malformed(source, m))?;
                    seg_infos.push(WasmSegInfo {
                        name,
                        align_log2,
                        flags,
                    });
                }
            }
            subsec::INIT_FUNCS => {
                let count = sr.u32_leb().map_err(|m| malformed(source, m))?;
                if count as usize > sr.remaining() {
                    return Err(malformed(
                        source,
                        "WASM_INIT_FUNCS count exceeds subsection size",
                    ));
                }
                init_funcs.reserve(count as usize);
                for _ in 0..count {
                    let priority = sr.u32_leb().map_err(|m| malformed(source, m))?;
                    let sym_index = sr.u32_leb().map_err(|m| malformed(source, m))?;
                    init_funcs.push(WasmInitFunc {
                        priority,
                        sym_index,
                    });
                }
            }
            subsec::SYMBOL_TABLE => {
                let count = sr.u32_leb().map_err(|m| malformed(source, m))?;
                if count as usize > sr.remaining() {
                    return Err(malformed(
                        source,
                        "WASM_SYMBOL_TABLE count exceeds subsection size",
                    ));
                }
                symbols.reserve(count as usize);
                for _ in 0..count {
                    let kind = sr.u8().map_err(|m| malformed(source, m))?;
                    let flags = sr.u32_leb().map_err(|m| malformed(source, m))?;
                    let undef = (flags & sym_flag::UNDEFINED) != 0;
                    let explicit = (flags & sym_flag::EXPLICIT_NAME) != 0;
                    match kind {
                        sym_kind::FUNCTION | sym_kind::GLOBAL | sym_kind::TAG | sym_kind::TABLE => {
                            let elem_index = sr.u32_leb().map_err(|m| malformed(source, m))?;
                            let name = if !undef || explicit {
                                sr.name().map_err(|m| malformed(source, m))?.to_string()
                            } else {
                                String::new()
                            };
                            symbols.push(WasmSym {
                                kind,
                                flags,
                                name,
                                elem_index,
                                data_seg: 0,
                                data_off: 0,
                                data_size: 0,
                            });
                        }
                        sym_kind::DATA => {
                            let name = sr.name().map_err(|m| malformed(source, m))?.to_string();
                            let (data_seg, data_off, data_size) = if !undef {
                                let seg = sr.u32_leb().map_err(|m| malformed(source, m))?;
                                let off = sr.u32_leb().map_err(|m| malformed(source, m))?;
                                let sz = sr.u32_leb().map_err(|m| malformed(source, m))?;
                                (seg, off, sz)
                            } else {
                                (0, 0, 0)
                            };
                            symbols.push(WasmSym {
                                kind,
                                flags,
                                name,
                                elem_index: 0,
                                data_seg,
                                data_off,
                                data_size,
                            });
                        }
                        sym_kind::SECTION => {
                            let elem_index = sr.u32_leb().map_err(|m| malformed(source, m))?;
                            symbols.push(WasmSym {
                                kind,
                                flags,
                                name: String::new(),
                                elem_index,
                                data_seg: 0,
                                data_off: 0,
                                data_size: 0,
                            });
                        }
                        _ => {
                            return Err(malformed(
                                source,
                                "unknown symbol kind in WASM_SYMBOL_TABLE",
                            ));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn parse_reloc_section(payload: &[u8], source: &str) -> Result<(u32, Vec<WasmReloc>), C5Error> {
    let mut r = Reader::new(payload, 0);
    let target_sec = r.u32_leb().map_err(|m| malformed(source, m))?;
    let count = r.u32_leb().map_err(|m| malformed(source, m))?;
    if count as usize > r.remaining() {
        return Err(malformed(
            source,
            "reloc section count exceeds section size",
        ));
    }
    let mut relocs = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let kind = r.u8().map_err(|m| malformed(source, m))?;
        if !reloc_type_known(kind) {
            return Err(malformed(
                source,
                &format!("unknown relocation type {kind}"),
            ));
        }
        let offset = r.u32_leb().map_err(|m| malformed(source, m))?;
        let index = r.u32_leb().map_err(|m| malformed(source, m))?;
        let addend = if reloc_has_addend(kind) {
            r.i64_leb().map_err(|m| malformed(source, m))? as i32
        } else {
            0
        };
        relocs.push(WasmReloc {
            kind,
            offset,
            index,
            addend,
        });
    }
    Ok((target_sec, relocs))
}

fn parse_name_section(payload: &[u8], func_names: &mut BTreeMap<u32, String>) {
    let mut r = Reader::new(payload, 0);
    while !r.eof() {
        let Ok(sub_id) = r.u8() else { break };
        let Ok(sub_len) = r.u32_leb() else { break };
        let Ok(sub_bytes) = r.slice(sub_len as usize) else {
            break;
        };
        if sub_id == 0x01 {
            let mut sr = Reader::new(sub_bytes, 0);
            let Ok(count) = sr.u32_leb() else { break };
            for _ in 0..count {
                let Ok(idx) = sr.u32_leb() else { break };
                let Ok(name) = sr.name() else { break };
                func_names.insert(idx, name.to_string());
            }
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8], pos: usize) -> Self {
        Self { bytes, pos }
    }

    fn eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn rest(&self) -> &'a [u8] {
        &self.bytes[self.pos..]
    }

    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.pos)
    }

    fn u8(&mut self) -> Result<u8, &'static str> {
        let b = *self
            .bytes
            .get(self.pos)
            .ok_or("unexpected end of Wasm input")?;
        self.pos += 1;
        Ok(b)
    }

    fn slice(&mut self, len: usize) -> Result<&'a [u8], &'static str> {
        let end = self
            .pos
            .checked_add(len)
            .filter(|&e| e <= self.bytes.len())
            .ok_or("truncated Wasm section or payload")?;
        let s = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn u32_leb(&mut self) -> Result<u32, &'static str> {
        let mut result = 0u32;
        let mut shift = 0u32;
        loop {
            let b = self.u8()?;
            if shift == 28 && (b & 0xF0) != 0 {
                return Err("u32 LEB128 overflow");
            }
            if shift >= 35 {
                return Err("malformed u32 LEB128");
            }
            result |= u32::from(b & 0x7F).wrapping_shl(shift);
            if (b & 0x80) == 0 {
                return Ok(result);
            }
            shift += 7;
        }
    }

    fn u64_leb(&mut self) -> Result<u64, &'static str> {
        let mut result = 0u64;
        let mut shift = 0u32;
        loop {
            let b = self.u8()?;
            if shift == 63 && (b & 0xFE) != 0 {
                return Err("u64 LEB128 overflow");
            }
            if shift >= 70 {
                return Err("malformed u64 LEB128");
            }
            result |= u64::from(b & 0x7F).wrapping_shl(shift);
            if (b & 0x80) == 0 {
                return Ok(result);
            }
            shift += 7;
        }
    }

    fn i32_leb(&mut self) -> Result<i32, &'static str> {
        let mut result = 0i32;
        let mut shift = 0u32;
        loop {
            let b = self.u8()?;
            if shift >= 35 {
                return Err("malformed i32 LEB128");
            }
            result |= i32::from(b & 0x7F).wrapping_shl(shift);
            shift += 7;
            if (b & 0x80) == 0 {
                if shift < 32 && (b & 0x40) != 0 {
                    result |= !0i32 << shift;
                }
                return Ok(result);
            }
        }
    }

    fn i64_leb(&mut self) -> Result<i64, &'static str> {
        let mut result = 0i64;
        let mut shift = 0u32;
        loop {
            let b = self.u8()?;
            if shift >= 70 {
                return Err("malformed i64 LEB128");
            }
            result |= i64::from(b & 0x7F).wrapping_shl(shift);
            shift += 7;
            if (b & 0x80) == 0 {
                if shift < 64 && (b & 0x40) != 0 {
                    result |= !0i64 << shift;
                }
                return Ok(result);
            }
        }
    }

    fn name(&mut self) -> Result<&'a str, &'static str> {
        let len = self.u32_leb()? as usize;
        let raw = self.slice(len)?;
        core::str::from_utf8(raw).map_err(|_| "non-UTF-8 name in Wasm object")
    }
}
