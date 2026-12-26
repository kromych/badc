//! External names as c3c 0.8.7's front end forms them
//! (`append_extern_decl_name`), `a_b__f`, `a.b.Type__m`, `g__f$int$`; the
//! symbol is that name as it is.

use alloc::format;
use alloc::string::String;

use super::validate_flow::const_to_i128;
use super::validate_types::decl_attrs_of;
use super::{Analyzer, has_attr};
use crate::c3::ast::{Attribute, TopDecl};
use crate::c3::types::{ConstVal, TypeId, TypeKind};

/// What names a user type in external names.
#[derive(Debug, Clone)]
pub(crate) struct TypeExtern {
    pub module: String,
    pub name: String,
    pub cname: Option<String>,
    pub export: bool,
}

impl Analyzer {
    /// An assembler name already includes any platform prefix. A C name
    /// receives that prefix when the object is written.
    pub(super) fn explicit_link_name(&mut self, attrs: &[Attribute]) -> Option<String> {
        if let Some(raw) = self.eval_attr_string(attrs, "asmname") {
            return Some(
                if self.target.binary_format() == crate::BinaryFormat::MachO {
                    crate::badc_codegen::mach_o_symbol_name(&raw).into_owned()
                } else {
                    raw
                },
            );
        }
        self.eval_attr_string(attrs, "cname")
            .or_else(|| self.eval_attr_string(attrs, "export"))
    }

    /// Whether `attrs` or the section's `sec_attrs` export a declaration.
    pub(crate) fn is_export(&self, attrs: &[Attribute], sec_attrs: &[Attribute]) -> bool {
        [attrs, sec_attrs]
            .iter()
            .any(|a| has_attr(&self.expand_attrs(a), "export"))
    }

    /// Records what names user type `tid` in external names.
    pub(crate) fn record_type_extern(
        &mut self,
        mname: &str,
        name: &str,
        tid: TypeId,
        attrs: &[Attribute],
        sec_attrs: &[Attribute],
    ) {
        let cname = if self.unit_is_stdlib(self.cur_unit_idx) && name == "String" {
            Some(String::from("String"))
        } else {
            self.eval_attr_string(attrs, "cname")
        };
        let te = TypeExtern {
            module: String::from(mname),
            name: String::from(name),
            cname,
            export: self.is_export(attrs, sec_attrs),
        };
        self.type_externs.insert(tid, te);
    }

    /// Refuses `@export` in generic instance `mname`, as c3c does.
    pub(crate) fn check_generic_export(&mut self, mname: &str, decls: &[TopDecl]) {
        if !self.generic_inst_mods.contains(mname) {
            return;
        }
        for d in decls {
            let attrs = self.expand_attrs(decl_attrs_of(d));
            if let Some(a) = attrs.iter().find(|a| a.name == "export") {
                self.err(a.span, "'@export' is not allowed on generic declarations.");
            }
        }
    }

    /// Module `mname`'s `@cname`, or its path with `::` as `_` or `.`.
    fn module_extern(&self, mname: &str, export: bool) -> String {
        match self.module_cnames.get(mname) {
            Some(c) => c.clone(),
            None => mname.replace("::", if export { "_" } else { "." }),
        }
    }

    /// Instance `mname`'s generic module and name suffix, `$int$`.
    fn instance_suffix(&self, mname: &str) -> Option<(&str, String)> {
        let (base, _) = self.generic_inst_origin.get(mname)?;
        let mut s = String::from("$");
        for (i, (ty, v)) in self.generic_inst_args.get(mname)?.iter().enumerate() {
            if i > 0 {
                s.push('$');
            }
            match v {
                ConstVal::Typeid(raw) => {
                    let t = self.find_type_by_stable_id(*raw).unwrap_or(*ty);
                    self.mangle_type(t, &mut s);
                }
                _ => self.mangle_value(*ty, v, &mut s),
            }
        }
        s.push('$');
        Some((base.as_str(), s))
    }

    /// Type `tid` in an instance suffix (c3c `type_mangle_introspect_name_with`).
    fn mangle_type(&self, tid: TypeId, s: &mut String) {
        if let Some(n) = self.type_extern(tid) {
            s.push_str(&n);
            return;
        }
        let (tag, inner) = match &self.types.get(tid).kind {
            TypeKind::Any => (String::from("any$"), None),
            TypeKind::Ptr(t) => (String::from("p$"), Some(*t)),
            TypeKind::Slice(t) => (String::from("sa$"), Some(*t)),
            TypeKind::Optional(t) => (String::from("f$"), Some(*t)),
            TypeKind::Array { elem, len } => (format!("a{len}$"), Some(*elem)),
            TypeKind::Vector { elem, len } => (format!("v{len}$"), Some(*elem)),
            TypeKind::FnPtr { .. } => {
                for c in self.types.type_name(tid).chars() {
                    match c {
                        c if c.is_ascii_alphanumeric() || c == '_' => s.push(c),
                        '$' => s.push_str("$$"),
                        _ => s.push('$'),
                    }
                }
                return;
            }
            _ => (self.types.type_name(tid), None),
        };
        s.push_str(&tag);
        if let Some(t) = inner {
            self.mangle_type(t, s);
        }
    }

    /// Value `v` of type `ty` in an instance suffix.
    fn mangle_value(&self, ty: TypeId, v: &ConstVal, s: &mut String) {
        if matches!(self.types.get(ty).kind, TypeKind::Distinct { .. }) {
            self.mangle_type(ty, s);
            s.push('$');
        }
        let flat = self.types.unwrap_distinct(ty);
        match (&self.types.get(flat).kind, v) {
            (TypeKind::Enum(e), ConstVal::Int(_) | ConstVal::Uint(_)) if !e.is_constset => {
                self.mangle_type(flat, s);
                s.push('_');
                let ord = const_to_i128(v).and_then(|o| usize::try_from(o).ok());
                s.push_str(&e.variants[ord.expect("an enum argument's ordinal")].name);
            }
            (_, ConstVal::Fault(0)) => s.push_str("null"),
            (_, ConstVal::Fault(id)) => {
                s.push_str("fault_");
                s.push_str(&self.faults[*id as usize - 1].name);
            }
            (_, ConstVal::Bool(b)) => s.push(if *b { 't' } else { 'f' }),
            (_, ConstVal::Int(n)) => s.push_str(&format!("{n}").replace('-', "_")),
            (_, ConstVal::Uint(n)) => s.push_str(&format!("{n}")),
            _ => {
                unreachable!("generic value arguments are integer, bool, enum, or fault constants")
            }
        }
    }

    /// c3c's external name of declaration `name` of module `mname`.
    fn decl_extern(&self, mname: &str, name: &str, export: bool) -> String {
        let sep = if export { "__" } else { "." };
        match self.instance_suffix(mname) {
            Some((base, suffix)) => {
                format!("{}{sep}{name}{suffix}", self.module_extern(base, export))
            }
            None => format!("{}{sep}{name}", self.module_extern(mname, export)),
        }
    }

    /// User type `tid`'s external name (c3c declares `String` itself).
    pub(crate) fn type_extern(&self, tid: TypeId) -> Option<String> {
        if tid == TypeId::STRING {
            return Some(String::from("String"));
        }
        let te = self.type_externs.get(&tid)?;
        Some(match &te.cname {
            Some(c) => c.clone(),
            None => self.decl_extern(&te.module, &te.name, te.export),
        })
    }

    /// The external name of exported `name` of `mname`, a method if `receiver`.
    pub(crate) fn export_extern_name(
        &self,
        mname: &str,
        name: &str,
        receiver: Option<TypeId>,
    ) -> String {
        let Some(recv) = receiver else {
            return self.decl_extern(mname, name, true);
        };
        let recv = self.types.unwrap_optional(recv);
        if let Some(owner) = self.type_extern(recv) {
            return format!("{owner}__{name}");
        }
        let module = self.instance_suffix(mname).map_or(mname, |(base, _)| base);
        let tname = self.types.type_name(recv);
        format!("{}__{tname}__{name}", self.module_extern(module, true))
    }

    /// A generic value argument's identity, the value c3c's instance name
    /// shows: `kf{7}` and `kf{(char)7}` are one instance, `kf{(Dn)7}` another.
    pub(crate) fn generic_value_key(&self, ty: TypeId, v: &ConstVal) -> String {
        let flat = self.types.unwrap_distinct(ty);
        let mut key = String::from("C");
        if flat != ty {
            key.push_str(&format!("{:x}_", self.types.stable_typeid(ty)));
        }
        if let TypeKind::Enum(e) = &self.types.get(flat).kind
            && !e.is_constset
        {
            key.push_str(&format!("{:x}_", self.types.stable_typeid(flat)));
        }
        match v {
            ConstVal::Int(n) => key.push_str(&format!("{n}")),
            ConstVal::Uint(n) => key.push_str(&format!("{n}")),
            ConstVal::Bool(b) => key.push(if *b { 't' } else { 'f' }),
            ConstVal::Fault(id) => key.push_str(&format!("F{id}")),
            _ => {
                unreachable!("generic value arguments are integer, bool, enum, or fault constants")
            }
        }
        key
    }

    /// Gives each exported constant an object under its external name.
    pub(crate) fn export_consts(&mut self) {
        for (id, named) in core::mem::take(&mut self.exported_consts) {
            let (module, unit, name) = self.const_table.export_key(id);
            if self.unit_external_only.get(unit).copied().unwrap_or(false) {
                continue;
            }
            let link = named.unwrap_or_else(|| self.export_extern_name(&module, &name, None));
            if let Some(gid) = self.const_addr_storage(id) {
                let g = &mut self.globals[gid.0 as usize];
                g.link_name = link;
                g.is_exported = true;
            }
        }
    }
}
