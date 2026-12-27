//! A C header as the Zig source `zig translate-c` writes: each file-scope
//! declaration and macro becomes a Zig declaration, one with no Zig
//! equivalent an `opaque {}` or a `@compileError`.

mod bodies;
mod decls;
mod expr;
mod macros;
mod names;
mod types;

use crate::hash::{HashMap, HashSet};
use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::Compiler;
use super::zig_record::{SrcAt, ZigItem, ZigRecord};

/// The head of a translation, the support namespaces from `std`.
const STD_IMPORTS: &str = "const __root = @This();\n\
    pub const __builtin = @import(\"std\").zig.c_translation.builtins;\n\
    pub const __helpers = @import(\"std\").zig.c_translation.helpers;\n";

/// The head naming the modules a build binds instead.
const MODULE_IMPORTS: &str = "const __root = @This();\n\
    pub const __builtin = @import(\"c_builtins\");\n\
    pub const __helpers = @import(\"helpers\");\n";

/// The typedef names Zig spells as its own integer types.
const BUILTIN_TYPEDEFS: [(&str, &str); 16] = [
    ("uint8_t", "u8"),
    ("int8_t", "i8"),
    ("uint16_t", "u16"),
    ("int16_t", "i16"),
    ("uint24_t", "u24"),
    ("int24_t", "i24"),
    ("uint32_t", "u32"),
    ("int32_t", "i32"),
    ("uint48_t", "u48"),
    ("int48_t", "i48"),
    ("uint64_t", "u64"),
    ("int64_t", "i64"),
    ("intptr_t", "isize"),
    ("uintptr_t", "usize"),
    ("ssize_t", "isize"),
    ("size_t", "usize"),
];

fn builtin_typedef(name: &str) -> Option<&'static str> {
    BUILTIN_TYPEDEFS
        .iter()
        .find(|(c, _)| *c == name)
        .map(|&(_, z)| z)
}

/// A top-level piece of the output.
enum Node {
    Text(String),
    Container(Box<Container>),
}

/// A struct, union or opaque declaration.
struct Container {
    name: String,
    is_pub: bool,
    kind: &'static str,
    fields: Vec<String>,
    field_names: Vec<String>,
    /// Rendered member declarations, each indented.
    decls: Vec<String>,
}

struct Tr<'c> {
    c: &'c Compiler,
    z: &'c ZigRecord,
    nodes: Vec<Node>,
    /// The names declared so far, as `addTopLevelDecl` keeps them.
    sym_table: HashSet<String>,
    /// Typedef, function, object and macro names of the unit.
    global_names: HashSet<String>,
    /// Tag names, bare and prefixed, a tag's declaration may take unmangled.
    weak_names: HashSet<String>,
    /// An untagged tag's first typedef.
    unnamed_typedefs: HashMap<usize, String>,
    typedef_decls: HashMap<usize, String>,
    /// Every typedef name translated, for the casts a macro spells.
    typedefs: HashSet<String>,
    containers: HashMap<usize, String>,
    container_nodes: HashMap<usize, usize>,
    member_fns: Vec<(usize, Vec<String>)>,
    /// Tags translated as `opaque {}`.
    opaque_demotes: HashSet<usize>,
    mangle: u32,
    aliases: Vec<(String, String)>,
    blank_macros: HashSet<String>,
    /// Objects whose translation is not `const`, read by a macro at run time.
    mutable_vars: HashSet<String>,
    /// Which parameters of each function are `bool`.
    bool_params: HashMap<String, Vec<bool>>,
    /// The object-like macros a constant they give is written as.
    literal_macros: HashSet<String>,
}

impl Compiler {
    /// The Zig translation of the unit, empty unless it was recorded.
    pub(super) fn zig_translation(&self) -> String {
        match self.zig.as_deref() {
            Some(z) => translate(self, z),
            None => String::new(),
        }
    }
}

fn translate(c: &Compiler, z: &ZigRecord) -> String {
    let mut t = Tr {
        c,
        z,
        nodes: Vec::new(),
        sym_table: HashSet::default(),
        global_names: HashSet::default(),
        weak_names: HashSet::default(),
        unnamed_typedefs: HashMap::default(),
        typedef_decls: HashMap::default(),
        typedefs: HashSet::default(),
        containers: HashMap::default(),
        container_nodes: HashMap::default(),
        member_fns: Vec::new(),
        opaque_demotes: HashSet::default(),
        mangle: 0,
        aliases: Vec::new(),
        blank_macros: HashSet::default(),
        mutable_vars: HashSet::default(),
        bool_params: HashMap::default(),
        literal_macros: HashSet::default(),
    };
    t.prepopulate();
    for item in &z.items {
        t.trans_item(item);
    }
    t.nodes.push(Node::Text("\n".to_string()));
    t.trans_macros();
    for (alias, name) in core::mem::take(&mut t.aliases) {
        if !t.sym_table.contains(&alias) {
            let text = format!("pub const {} = {};\n", names::id(&alias), names::id(&name));
            t.add_decl(&alias, text);
        }
    }
    t.add_member_fns();
    let mut body = String::new();
    for node in &t.nodes {
        match node {
            Node::Text(s) => body.push_str(s),
            Node::Container(k) => render_container(&mut body, k),
        }
    }
    // `zig fmt` drops the blank lines that start a file, so a unit
    // without declarations has none before its macros.
    String::from(STD_IMPORTS) + body.trim_start_matches('\n')
}

fn render_container(out: &mut String, k: &Container) {
    let vis = if k.is_pub { "pub " } else { "" };
    let name = names::id(&k.name);
    if k.fields.is_empty() && k.decls.is_empty() {
        out.push_str(&format!("{vis}const {name} = {} {{}};\n", k.kind));
        return;
    }
    out.push_str(&format!("{vis}const {name} = {} {{\n", k.kind));
    for f in &k.fields {
        out.push_str(&format!("    {f}\n"));
    }
    for d in &k.decls {
        out.push_str(d);
    }
    out.push_str("};\n");
}

impl Tr<'_> {
    /// The names the declarations and macros claim, and the typedef names
    /// of untagged structs, unions and enums.
    fn prepopulate(&mut self) {
        for item in &self.z.items {
            match item {
                ZigItem::Typedef(sym, _) => {
                    let s = &self.c.symbols[*sym];
                    self.global_names.insert(s.name.clone());
                    if let Some(id) = self.unnamed_tag_of(*sym)
                        && !self.unnamed_typedefs.contains_key(&id)
                    {
                        self.unnamed_typedefs.insert(id, s.name.clone());
                        self.typedef_decls.insert(*sym, s.name.clone());
                        self.typedefs.insert(s.name.clone());
                    }
                }
                ZigItem::Tag(id) => {
                    let s = &self.c.structs[*id];
                    if !s.is_anonymous && !s.name.is_empty() {
                        let kind = self.tag_keyword(*id);
                        self.weak_names.insert(s.name.clone());
                        self.weak_names.insert(format!("{kind}_{}", s.name));
                    }
                }
                ZigItem::Function { sym, .. } | ZigItem::Object { sym, .. } => {
                    self.global_names.insert(self.c.symbols[*sym].name.clone());
                }
            }
        }
        for m in &self.z.macros {
            if !macros::self_defined(m) {
                self.global_names.insert(m.name.clone());
            }
        }
        self.literal_macros = self.single_token_macros();
    }

    /// The untagged struct, union or enum typedef `sym` names directly.
    fn unnamed_tag_of(&self, sym: usize) -> Option<usize> {
        let s = &self.c.symbols[sym];
        if s.array_size != 0 || s.fn_ptr_indirection != 0 || s.is_function_type {
            return None;
        }
        let ty = s.type_;
        let id = match crate::badc_codegen::types::enum_id_of(ty) {
            Some(id) => id,
            None if crate::badc_codegen::types::is_struct_ty(ty)
                && crate::badc_codegen::types::struct_ptr_depth(ty) == 0 =>
            {
                crate::badc_codegen::types::struct_id_of(ty)
            }
            None => return None,
        };
        let def = self.c.structs.get(id)?;
        (def.is_anonymous || def.name.is_empty()).then_some(id)
    }

    /// `struct`, `union` or `enum`, as the tag `id` was declared.
    fn tag_keyword(&self, id: usize) -> &'static str {
        let s = &self.c.structs[id];
        if s.is_enum || s.enum_underlying.is_some() {
            "enum"
        } else if s.is_union {
            "union"
        } else {
            "struct"
        }
    }

    fn next_mangle(&mut self) -> u32 {
        self.mangle += 1;
        self.mangle
    }

    /// A top-level declaration named `name`; a repeat is dropped.
    fn add_decl(&mut self, name: &str, text: String) -> bool {
        if !self.sym_table.insert(name.to_string()) {
            return false;
        }
        self.nodes.push(Node::Text(text));
        true
    }

    /// A `// file:line:col: warning: msg` line.
    fn warn(&mut self, at: &SrcAt, msg: &str) {
        let line = format!("// {}:{}:{}: warning: {msg}\n", at.0, at.1, at.2);
        self.nodes.push(Node::Text(line));
    }

    /// `name` as a `@compileError` carrying `msg`, then its location.
    fn fail_decl(&mut self, at: &SrcAt, name: &str, msg: &str) {
        let text = format!(
            "pub const {} = @compileError(\"{}\");\n",
            names::id(name),
            expr::escape_str(msg)
        );
        if self.add_decl(name, text) {
            let loc = format!("// {}:{}:{}\n", at.0, at.1, at.2);
            self.nodes.push(Node::Text(loc));
        }
    }

    fn contains_global(&self, name: &str) -> bool {
        self.sym_table.contains(name)
            || self.global_names.contains(name)
            || self.weak_names.contains(name)
    }

    fn trans_item(&mut self, item: &ZigItem) {
        match item {
            ZigItem::Tag(id) => {
                let _ = self.tag_name(*id);
            }
            ZigItem::Typedef(sym, at) => self.trans_typedef(*sym, at),
            ZigItem::Function {
                sym,
                params,
                definition,
                at,
            } => {
                let defined_later = !definition
                    && self.z.items.iter().any(|i| {
                        matches!(i, ZigItem::Function { sym: s, definition: true, .. } if s == sym)
                    });
                if !defined_later {
                    self.trans_fn(*sym, params, *definition, at);
                }
            }
            ZigItem::Object {
                sym,
                definition,
                at,
            } => {
                let defined_elsewhere = !definition
                    && self.z.items.iter().any(|i| {
                        matches!(i, ZigItem::Object { sym: s, definition: true, .. } if s == sym)
                    });
                if !defined_elsewhere {
                    self.trans_var(*sym, at);
                }
            }
        }
    }

    /// Add each function whose first parameter is a record or a pointer to
    /// one to that record as a `pub const` alias, under its own name and
    /// under the name less the record's prefix.
    fn add_member_fns(&mut self) {
        for (id, fns) in core::mem::take(&mut self.member_fns) {
            let Some(&at) = self.container_nodes.get(&id) else {
                continue;
            };
            let container_name = match self.unnamed_typedefs.get(&id) {
                Some(n) => n.clone(),
                None => self.c.structs[id].name.clone(),
            };
            let mut taken: HashSet<String> = HashSet::default();
            let mut decls = Vec::new();
            if let Node::Container(k) = &self.nodes[at] {
                taken.extend(k.field_names.iter().cloned());
            }
            for f in &fns {
                if taken.insert(f.clone()) {
                    decls.push((f.clone(), f.clone()));
                }
            }
            for f in &fns {
                let Some(alias) = member_alias(&container_name, f) else {
                    continue;
                };
                if self.contains_global(alias) || !taken.insert(alias.to_string()) {
                    continue;
                }
                decls.push((alias.to_string(), f.clone()));
            }
            if let Node::Container(k) = &mut self.nodes[at] {
                for (alias, f) in decls {
                    k.decls.push(format!(
                        "    pub const {} = __root.{};\n",
                        names::id(&alias),
                        names::id(&f)
                    ));
                }
            }
        }
    }
}

/// The member name of function `f` in a record named `container`: `f` less
/// the record's name and an underscore, else its last `_`-separated part.
fn member_alias<'f>(container: &str, f: &'f str) -> Option<&'f str> {
    let trimmed = container.trim_start_matches('_');
    if let Some(rest) = f.strip_prefix(trimmed)
        && rest.starts_with('_')
    {
        let rest = rest.trim_start_matches('_');
        if !rest.is_empty() {
            return Some(rest);
        }
    }
    let end = f.trim_end_matches('_');
    let last = end.rfind('_')?;
    Some(&f[last + 1..])
}

impl Compiler {
    /// Preserve weak definitions for a Zig dependency. Standalone translation
    /// keeps the text and warning produced by `zig translate-c`.
    pub fn with_zig_dependency(mut self, dependency: bool) -> Self {
        if let Some(z) = self.zig.as_mut() {
            z.dependency = dependency;
        }
        self
    }

    /// `translation` importing the build's modules `c_builtins` and `helpers`.
    pub fn zig_module_imports(translation: &str) -> String {
        match translation.strip_prefix(STD_IMPORTS) {
            Some(rest) => format!("{MODULE_IMPORTS}{rest}"),
            None => String::from(translation),
        }
    }

    /// The relative path a build names the translation `text` of header
    /// `header` by, as Zig's build names its translate-c output: the
    /// header's stem with `.zig`, in a directory named by the digest of
    /// the text.
    pub fn zig_translation_path(header: &str, text: &str) -> String {
        let digest = crate::badc_backend::object::sha256::sha256(text.as_bytes());
        let hex: String = digest[..16].iter().map(|b| format!("{b:02x}")).collect();
        let file = header.rsplit(['/', '\\']).next().unwrap_or(header);
        let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        format!("badc-translate/{hex}/{stem}.zig")
    }
}
