//! Comptime evaluation of Zig `@builtin(...)` intrinsics and `@typeInfo` synthesis.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::zig::ast::*;
use crate::zig::span::Span;
use crate::zig::types::*;

use super::comptime_val::*;
use super::{BuiltinTypeInfoTypes, ContainerData, DeclBinding, EvalSite, Sema, collect_decl_map};

impl Sema {
    /// Lazily construct and cache the `std.builtin.Type` tagged union and helper structs
    /// so `@typeInfo(T)` returns a real Zig value compatible with `std.builtin.Type`.
    pub fn ensure_type_info_types(&mut self) -> BuiltinTypeInfoTypes {
        if let Some(ref cached) = self.type_info_types {
            return cached.clone();
        }
        let str_ty = self.types.intern_slice(TypeId::U8, true, Some(0));
        let opt_type = self.types.intern_optional(TypeId::TYPE);
        let const_anyopaque_ptr = self.types.intern_one_ptr(TypeId::ANYOPAQUE, true);
        let opt_anyopaque_ptr = self.types.intern_optional(const_anyopaque_ptr);

        let mk_enum = |tt: &mut TypeTable, name: &str, variants: &[&str]| -> TypeId {
            let backing = tt.enum_backing_for_count(variants.len());
            let fields = variants
                .iter()
                .enumerate()
                .map(|(i, &n)| EnumFieldInfo {
                    name: String::from(n),
                    value: i as i128,
                })
                .collect();
            tt.alloc_enum(EnumInfo {
                name: String::from(name),
                backing_ty: backing,
                fields,
                non_exhaustive: false,
                container_id: None,
            })
        };

        let mk_struct = |tt: &mut TypeTable, name: &str, fspecs: &[(&str, TypeId)]| -> TypeId {
            let mut s = StructInfo {
                name: String::from(name),
                layout: ContainerLayout::Auto,
                backing_ty: None,
                is_tuple: false,
                fields: fspecs
                    .iter()
                    .map(|&(fname, fty)| StructFieldInfo {
                        name: String::from(fname),
                        ty: fty,
                        is_comptime: false,
                        offset: 0,
                        bit_offset: 0,
                        bit_width: 0,
                        align: 0,
                        default_expr: None,
                        comptime_val_idx: None,
                    })
                    .collect(),
                size: 0,
                align: 1,
                container_id: None,
            };
            tt.layout_struct(&mut s);
            tt.alloc_struct(s)
        };

        let signedness_enum = mk_enum(
            &mut self.types,
            "std.builtin.Signedness",
            &["signed", "unsigned"],
        );
        let ptr_size_enum = mk_enum(
            &mut self.types,
            "std.builtin.Type.Pointer.Size",
            &["one", "many", "slice", "c"],
        );
        let container_layout_enum = mk_enum(
            &mut self.types,
            "std.builtin.Type.ContainerLayout",
            &["auto", "extern", "packed"],
        );
        let callconv_enum = mk_enum(
            &mut self.types,
            "std.builtin.CallingConvention",
            &["auto", "c", "inline", "naked"],
        );

        let int_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Int",
            &[("signedness", signedness_enum), ("bits", TypeId::U16)],
        );
        let float_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Float",
            &[("bits", TypeId::U16)],
        );
        let ptr_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Pointer",
            &[
                ("size", ptr_size_enum),
                ("is_const", TypeId::BOOL),
                ("is_volatile", TypeId::BOOL),
                ("alignment", TypeId::U16),
                ("is_allowzero", TypeId::BOOL),
                ("child", TypeId::TYPE),
                ("sentinel_ptr", opt_anyopaque_ptr),
            ],
        );
        let array_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Array",
            &[
                ("len", TypeId::USIZE),
                ("child", TypeId::TYPE),
                ("sentinel_ptr", opt_anyopaque_ptr),
            ],
        );
        let vec_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Vector",
            &[("len", TypeId::USIZE), ("child", TypeId::TYPE)],
        );
        let opt_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Optional",
            &[("child", TypeId::TYPE)],
        );
        let err_union_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.ErrorUnion",
            &[("error_set", TypeId::TYPE), ("payload", TypeId::TYPE)],
        );
        let error_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Error",
            &[("name", str_ty)],
        );
        let decl_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Declaration",
            &[("name", str_ty)],
        );
        let struct_field_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.StructField",
            &[
                ("name", str_ty),
                ("type", TypeId::TYPE),
                ("default_value_ptr", opt_anyopaque_ptr),
                ("is_comptime", TypeId::BOOL),
                ("alignment", TypeId::USIZE),
            ],
        );
        let struct_fields_slice = self.types.intern_slice(struct_field_struct, true, None);
        let decls_slice = self.types.intern_slice(decl_struct, true, None);
        let opt_u64 = self.types.intern_optional(TypeId::U64);
        let struct_field_attrs_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Struct.FieldAttributes",
            &[
                ("comptime", TypeId::BOOL),
                ("align", opt_u64),
                ("default_value_ptr", opt_anyopaque_ptr),
            ],
        );
        let str_slice_ty = self.types.intern_slice(str_ty, true, None);
        let type_slice_ty = self.types.intern_slice(TypeId::TYPE, true, None);
        let struct_struct_cid = ContainerId(self.containers.len() as u32);
        let mut struct_info_fields = Vec::new();
        for (fname, fty) in [
            ("layout", container_layout_enum),
            ("backing_integer", opt_type),
            ("fields", struct_fields_slice),
            ("decls", decls_slice),
            ("is_tuple", TypeId::BOOL),
            ("field_names", str_slice_ty),
            ("field_types", type_slice_ty),
        ] {
            struct_info_fields.push(StructFieldInfo {
                name: String::from(fname),
                ty: fty,
                is_comptime: false,
                offset: 0,
                bit_offset: 0,
                bit_width: 0,
                align: 0,
                default_expr: None,
                comptime_val_idx: None,
            });
        }
        let mut ss_info = StructInfo {
            name: String::from("std.builtin.Type.Struct"),
            layout: ContainerLayout::Auto,
            backing_ty: None,
            is_tuple: false,
            fields: struct_info_fields,
            size: 0,
            align: 1,
            container_id: Some(struct_struct_cid),
        };
        self.types.layout_struct(&mut ss_info);
        let struct_struct = self.types.alloc_struct(ss_info);
        let mut ss_resolved = BTreeMap::new();
        ss_resolved.insert(
            String::from("FieldAttributes"),
            DeclBinding::Comptime(TypedComptime::new(
                TypeId::TYPE,
                ComptimeVal::Type(struct_field_attrs_struct),
            )),
        );
        self.containers.push(ContainerData {
            id: struct_struct_cid,
            file: FileId(0),
            ty: struct_struct,
            parent: None,
            captured: BTreeMap::new(),
            members: Vec::new(),
            decls_by_name: BTreeMap::new(),
            resolved: ss_resolved,
            resolving: BTreeSet::new(),
            usingnamespaces: Vec::new(),
            usingnamespaces_resolved: true,
            comptime_blocks_run: true,
            fields_resolved: true,
        });
        let enum_field_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.EnumField",
            &[("name", str_ty), ("value", TypeId::COMPTIME_INT)],
        );
        let enum_fields_slice = self.types.intern_slice(enum_field_struct, true, None);
        let enum_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Enum",
            &[
                ("tag_type", TypeId::TYPE),
                ("fields", enum_fields_slice),
                ("decls", decls_slice),
                ("is_exhaustive", TypeId::BOOL),
            ],
        );
        let union_field_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.UnionField",
            &[
                ("name", str_ty),
                ("type", TypeId::TYPE),
                ("alignment", TypeId::USIZE),
            ],
        );
        let union_fields_slice = self.types.intern_slice(union_field_struct, true, None);
        let union_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Union",
            &[
                ("layout", container_layout_enum),
                ("tag_type", opt_type),
                ("fields", union_fields_slice),
                ("decls", decls_slice),
            ],
        );
        let fn_param_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Fn.Param",
            &[
                ("is_generic", TypeId::BOOL),
                ("is_noalias", TypeId::BOOL),
                ("type", opt_type),
            ],
        );
        let fn_params_slice = self.types.intern_slice(fn_param_struct, true, None);
        let fn_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Fn",
            &[
                ("calling_convention", callconv_enum),
                ("is_generic", TypeId::BOOL),
                ("is_var_args", TypeId::BOOL),
                ("return_type", opt_type),
                ("params", fn_params_slice),
            ],
        );
        let opaque_struct = mk_struct(
            &mut self.types,
            "std.builtin.Type.Opaque",
            &[("decls", decls_slice)],
        );
        let error_slice = self.types.intern_slice(error_struct, true, None);
        let opt_error_slice = self.types.intern_optional(error_slice);

        let union_specs: Vec<(&str, TypeId)> = vec![
            ("type", TypeId::VOID),
            ("void", TypeId::VOID),
            ("bool", TypeId::VOID),
            ("noreturn", TypeId::VOID),
            ("int", int_struct),
            ("float", float_struct),
            ("pointer", ptr_struct),
            ("array", array_struct),
            ("struct", struct_struct),
            ("comptime_float", TypeId::VOID),
            ("comptime_int", TypeId::VOID),
            ("undefined", TypeId::VOID),
            ("null", TypeId::VOID),
            ("optional", opt_struct),
            ("error_union", err_union_struct),
            ("error_set", opt_error_slice),
            ("enum", enum_struct),
            ("union", union_struct),
            ("fn", fn_struct),
            ("opaque", opaque_struct),
            ("frame", TypeId::TYPE),
            ("anyframe", opt_type),
            ("vector", vec_struct),
            ("enum_literal", TypeId::VOID),
        ];
        let tag_names: Vec<&str> = union_specs.iter().map(|&(n, _)| n).collect();
        let type_id_enum = mk_enum(&mut self.types, "std.builtin.TypeId", &tag_names);

        let ufields: Vec<UnionFieldInfo> = union_specs
            .iter()
            .enumerate()
            .map(|(i, &(n, t))| UnionFieldInfo {
                name: String::from(n),
                ty: t,
                align: 0,
                tag_val: i as i128,
            })
            .collect();
        let type_cid = ContainerId(self.containers.len() as u32);
        let mut uinfo = UnionInfo {
            name: String::from("std.builtin.Type"),
            layout: ContainerLayout::Auto,
            tag_ty: Some(type_id_enum),
            fields: ufields,
            tag_offset: 0,
            payload_offset: 0,
            payload_size: 0,
            size: 0,
            align: 1,
            container_id: Some(type_cid),
        };
        self.types.layout_union(&mut uinfo);
        let type_union = self.types.alloc_union(uinfo);

        let mut type_resolved = BTreeMap::new();
        for (dname, dty) in [
            ("Int", int_struct),
            ("Float", float_struct),
            ("Pointer", ptr_struct),
            ("Array", array_struct),
            ("Vector", vec_struct),
            ("Optional", opt_struct),
            ("ErrorUnion", err_union_struct),
            ("Error", error_struct),
            ("Declaration", decl_struct),
            ("StructField", struct_field_struct),
            ("Struct", struct_struct),
            ("EnumField", enum_field_struct),
            ("Enum", enum_struct),
            ("UnionField", union_field_struct),
            ("Union", union_struct),
            ("Fn", fn_struct),
            ("Opaque", opaque_struct),
            ("ContainerLayout", container_layout_enum),
        ] {
            type_resolved.insert(
                String::from(dname),
                DeclBinding::Comptime(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(dty))),
            );
        }
        self.containers.push(ContainerData {
            id: type_cid,
            file: FileId(0),
            ty: type_union,
            parent: None,
            captured: BTreeMap::new(),
            members: Vec::new(),
            decls_by_name: BTreeMap::new(),
            resolved: type_resolved,
            resolving: BTreeSet::new(),
            usingnamespaces: Vec::new(),
            usingnamespaces_resolved: true,
            comptime_blocks_run: true,
            fields_resolved: true,
        });

        let built = BuiltinTypeInfoTypes {
            type_union,
            type_id_enum,
            signedness_enum,
            ptr_size_enum,
            container_layout_enum,
            callconv_enum,
            int_struct,
            float_struct,
            ptr_struct,
            array_struct,
            vec_struct,
            opt_struct,
            err_union_struct,
            error_struct,
            decl_struct,
            struct_field_struct,
            struct_struct,
            enum_field_struct,
            enum_struct,
            union_field_struct,
            union_struct,
            fn_param_struct,
            fn_struct,
            opaque_struct,
        };
        self.type_info_types = Some(built.clone());
        built
    }

    pub fn build_type_info_val(&mut self, ty: TypeId) -> TypedComptime {
        if let Some(cid) = self.types.container_id_of(ty) {
            self.ensure_container_fields(cid);
        }
        let ti = self.ensure_type_info_types();
        let mk_str = |s: &str| ComptimeVal::Slice {
            ptr: ComptimePtr::Bytes {
                bytes: s.as_bytes().to_vec(),
                offset: 0,
                nul_terminated: true,
            },
            len: s.len(),
        };
        let mk_slice = |elems: Vec<ComptimeVal>, elem_ty: TypeId, tt: &mut TypeTable| {
            let len = elems.len();
            let arr_ty = tt.intern_array(len as u64, elem_ty, None);
            ComptimeVal::Slice {
                ptr: ComptimePtr::Const {
                    val: Box::new(ComptimeVal::Array(elems)),
                    ty: arr_ty,
                },
                len,
            }
        };
        let mk_decls = |this: &mut Self, cid: Option<ContainerId>| -> ComptimeVal {
            let mut decls = Vec::new();
            if let Some(c) = cid {
                for (name, &(_, is_pub)) in &this.containers[c.0 as usize].decls_by_name {
                    if is_pub {
                        decls.push(ComptimeVal::Struct(vec![mk_str(name)]));
                    }
                }
            }
            mk_slice(decls, ti.decl_struct, &mut this.types)
        };
        let layout_idx = |l: ContainerLayout| -> i128 {
            match l {
                ContainerLayout::Auto => 0,
                ContainerLayout::Extern => 1,
                ContainerLayout::Packed => 2,
            }
        };

        let (field_idx, payload) = match self.types.get(ty).clone() {
            TypeKind::Type => (0, ComptimeVal::Void),
            TypeKind::Void => (1, ComptimeVal::Void),
            TypeKind::Bool => (2, ComptimeVal::Void),
            TypeKind::NoReturn => (3, ComptimeVal::Void),
            TypeKind::Int { signed, bits } => (
                4,
                ComptimeVal::Struct(vec![
                    ComptimeVal::Int(if signed { 0 } else { 1 }),
                    ComptimeVal::Int(i128::from(bits)),
                ]),
            ),
            TypeKind::Float { bits } => (
                5,
                ComptimeVal::Struct(vec![ComptimeVal::Int(i128::from(bits))]),
            ),
            TypeKind::Pointer(p) => {
                let sz_idx = match p.size {
                    PtrSize::One => 0,
                    PtrSize::Many => 1,
                    PtrSize::Slice => 2,
                    PtrSize::C => 3,
                };
                let al = p
                    .align
                    .map(i128::from)
                    .unwrap_or_else(|| i128::from(self.types.align_of(p.child)));
                let sent_ptr = p.sentinel.map(|sv| {
                    Box::new(ComptimeVal::Ptr(ComptimePtr::Const {
                        val: Box::new(ComptimeVal::Int(sv)),
                        ty: p.child,
                    }))
                });
                (
                    6,
                    ComptimeVal::Struct(vec![
                        ComptimeVal::Int(sz_idx),
                        ComptimeVal::Bool(p.is_const),
                        ComptimeVal::Bool(p.is_volatile),
                        ComptimeVal::Int(al),
                        ComptimeVal::Bool(p.is_allowzero),
                        ComptimeVal::Type(p.child),
                        ComptimeVal::Optional(sent_ptr),
                    ]),
                )
            }
            TypeKind::Array(a) => {
                let sent_ptr = a.sentinel.map(|sv| {
                    Box::new(ComptimeVal::Ptr(ComptimePtr::Const {
                        val: Box::new(ComptimeVal::Int(sv)),
                        ty: a.child,
                    }))
                });
                (
                    7,
                    ComptimeVal::Struct(vec![
                        ComptimeVal::Int(i128::from(a.len)),
                        ComptimeVal::Type(a.child),
                        ComptimeVal::Optional(sent_ptr),
                    ]),
                )
            }
            TypeKind::Struct(s) => {
                let mut fvals = Vec::with_capacity(s.fields.len());
                for f in &s.fields {
                    let def_ptr = f.comptime_val_idx.map(|ci| {
                        let dv = self.comptime_defaults[ci].clone();
                        Box::new(ComptimeVal::Ptr(ComptimePtr::Const {
                            val: Box::new(dv.val),
                            ty: f.ty,
                        }))
                    });
                    fvals.push(ComptimeVal::Struct(vec![
                        mk_str(&f.name),
                        ComptimeVal::Type(f.ty),
                        ComptimeVal::Optional(def_ptr),
                        ComptimeVal::Bool(f.is_comptime),
                        ComptimeVal::Int(i128::from(f.align.max(1))),
                    ]));
                }
                let mut fnames_vals = Vec::with_capacity(s.fields.len());
                let mut ftypes_vals = Vec::with_capacity(s.fields.len());
                for f in &s.fields {
                    fnames_vals.push(mk_str(&f.name));
                    ftypes_vals.push(ComptimeVal::Type(f.ty));
                }
                let fslice = mk_slice(fvals, ti.struct_field_struct, &mut self.types);
                let str_ty = self.types.intern_slice(TypeId::U8, true, Some(0));
                let fnames_slice = mk_slice(fnames_vals, str_ty, &mut self.types);
                let ftypes_slice = mk_slice(ftypes_vals, TypeId::TYPE, &mut self.types);
                let decls = mk_decls(self, s.container_id);
                let b_int = s.backing_ty.map(|t| Box::new(ComptimeVal::Type(t)));
                (
                    8,
                    ComptimeVal::Struct(vec![
                        ComptimeVal::Int(layout_idx(s.layout)),
                        ComptimeVal::Optional(b_int),
                        fslice,
                        decls,
                        ComptimeVal::Bool(s.is_tuple),
                        fnames_slice,
                        ftypes_slice,
                    ]),
                )
            }
            TypeKind::ComptimeFloat => (9, ComptimeVal::Void),
            TypeKind::ComptimeInt => (10, ComptimeVal::Void),
            TypeKind::Undefined => (11, ComptimeVal::Void),
            TypeKind::Null => (12, ComptimeVal::Void),
            TypeKind::Optional(c) => (13, ComptimeVal::Struct(vec![ComptimeVal::Type(c)])),
            TypeKind::ErrorUnion { err, payload } => (
                14,
                ComptimeVal::Struct(vec![ComptimeVal::Type(err), ComptimeVal::Type(payload)]),
            ),
            TypeKind::AnyError => (15, ComptimeVal::Optional(None)),
            TypeKind::ErrorSet(names) => {
                let evals: Vec<ComptimeVal> = names
                    .iter()
                    .map(|n| ComptimeVal::Struct(vec![mk_str(n)]))
                    .collect();
                let eslice = mk_slice(evals, ti.error_struct, &mut self.types);
                (15, ComptimeVal::Optional(Some(Box::new(eslice))))
            }
            TypeKind::Enum(e) => {
                let efvals: Vec<ComptimeVal> = e
                    .fields
                    .iter()
                    .map(|f| ComptimeVal::Struct(vec![mk_str(&f.name), ComptimeVal::Int(f.value)]))
                    .collect();
                let efslice = mk_slice(efvals, ti.enum_field_struct, &mut self.types);
                let decls = mk_decls(self, e.container_id);
                (
                    16,
                    ComptimeVal::Struct(vec![
                        ComptimeVal::Type(e.backing_ty),
                        efslice,
                        decls,
                        ComptimeVal::Bool(!e.non_exhaustive),
                    ]),
                )
            }
            TypeKind::Union(u) => {
                let ufvals: Vec<ComptimeVal> = u
                    .fields
                    .iter()
                    .map(|f| {
                        ComptimeVal::Struct(vec![
                            mk_str(&f.name),
                            ComptimeVal::Type(f.ty),
                            ComptimeVal::Int(i128::from(f.align.max(1))),
                        ])
                    })
                    .collect();
                let ufslice = mk_slice(ufvals, ti.union_field_struct, &mut self.types);
                let decls = mk_decls(self, u.container_id);
                let tag_opt = u.tag_ty.map(|t| Box::new(ComptimeVal::Type(t)));
                (
                    17,
                    ComptimeVal::Struct(vec![
                        ComptimeVal::Int(layout_idx(u.layout)),
                        ComptimeVal::Optional(tag_opt),
                        ufslice,
                        decls,
                    ]),
                )
            }
            TypeKind::Fn(f) => {
                let cc_idx = match f.callconv {
                    CallConvKind::Auto => 0,
                    CallConvKind::C => 1,
                    CallConvKind::Inline => 2,
                    CallConvKind::Naked => 3,
                };
                let pvals: Vec<ComptimeVal> = f
                    .params
                    .iter()
                    .map(|&pt| {
                        ComptimeVal::Struct(vec![
                            ComptimeVal::Bool(false),
                            ComptimeVal::Bool(false),
                            ComptimeVal::Optional(Some(Box::new(ComptimeVal::Type(pt)))),
                        ])
                    })
                    .collect();
                let pslice = mk_slice(pvals, ti.fn_param_struct, &mut self.types);
                (
                    18,
                    ComptimeVal::Struct(vec![
                        ComptimeVal::Int(cc_idx),
                        ComptimeVal::Bool(false),
                        ComptimeVal::Bool(f.is_varargs),
                        ComptimeVal::Optional(Some(Box::new(ComptimeVal::Type(f.ret)))),
                        pslice,
                    ]),
                )
            }
            TypeKind::AnyOpaque => {
                let decls = mk_decls(self, None);
                (19, ComptimeVal::Struct(vec![decls]))
            }
            TypeKind::Opaque { container_id, .. } => {
                let decls = mk_decls(self, container_id);
                (19, ComptimeVal::Struct(vec![decls]))
            }
            TypeKind::Vector(v) => (
                22,
                ComptimeVal::Struct(vec![
                    ComptimeVal::Int(i128::from(v.len)),
                    ComptimeVal::Type(v.child),
                ]),
            ),
            TypeKind::EnumLiteral => (23, ComptimeVal::Void),
        };

        TypedComptime::new(
            ti.type_union,
            ComptimeVal::Union {
                field_idx,
                tag_val: field_idx as i128,
                payload: Box::new(payload),
            },
        )
    }

    /// Evaluate a `@builtin(...)` call at comptime.
    pub(crate) fn eval_comptime_builtin(
        &mut self,
        site: EvalSite,
        env: &BTreeMap<String, TypedComptime>,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        let EvalSite { file, cid, span } = site;
        match name {
            "import" => {
                let path_cv = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let bytes = path_cv.val.as_bytes(&self.heap)?;
                let path_str = core::str::from_utf8(&bytes).ok()?;
                let Some(fid) = self.resolve_import(file, path_str) else {
                    self.err(file, span, format!("cannot find `@import(\"{path_str}\")`"));
                    return None;
                };
                let mod_cid = self.ensure_file_container(fid);
                let mod_ty = self.containers[mod_cid.0 as usize].ty;
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(mod_ty)))
            }
            "This" => {
                let ty = self.containers[cid.0 as usize].ty;
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(ty)))
            }
            "TypeOf" => {
                let mut res_ty = TypeId::NORETURN;
                for &a in args {
                    if let Some(cv) = self.eval_comptime_expr(file, cid, env, a, None) {
                        let ty = if cv.ty == TypeId::TYPE {
                            if let ComptimeVal::FnTemplate(ref key) = cv.val {
                                self.fn_template_value(key.clone()).ty
                            } else {
                                cv.ty
                            }
                        } else {
                            cv.ty
                        };
                        res_ty = if res_ty == TypeId::NORETURN {
                            ty
                        } else {
                            self.peer_type(res_ty, ty)
                        };
                    }
                }
                if res_ty == TypeId::NORETURN {
                    res_ty = TypeId::VOID;
                }
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(res_ty)))
            }
            "typeInfo" => {
                let ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                Some(self.build_type_info_val(ty))
            }
            "typeName" => {
                let ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                let tname = self.types.type_name(ty);
                let bytes = tname.into_bytes();
                let arr_ty = self
                    .types
                    .intern_array(bytes.len() as u64, TypeId::U8, Some(0));
                let ptr_ty = self.types.intern_one_ptr(arr_ty, true);
                Some(TypedComptime::new(
                    ptr_ty,
                    ComptimeVal::Ptr(ComptimePtr::Bytes {
                        bytes,
                        offset: 0,
                        nul_terminated: true,
                    }),
                ))
            }
            "sizeOf" => {
                let ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                if let Some(c) = self.types.container_id_of(ty) {
                    self.ensure_container_fields(c);
                }
                let sz = self.types.size_of(ty);
                Some(TypedComptime::new(
                    TypeId::COMPTIME_INT,
                    ComptimeVal::Int(i128::from(sz)),
                ))
            }
            "bitSizeOf" => {
                let ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                if let Some(c) = self.types.container_id_of(ty) {
                    self.ensure_container_fields(c);
                }
                let bs = self.types.bit_size_of(ty);
                Some(TypedComptime::new(
                    TypeId::COMPTIME_INT,
                    ComptimeVal::Int(i128::from(bs)),
                ))
            }
            "alignOf" => {
                let ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                if let Some(c) = self.types.container_id_of(ty) {
                    self.ensure_container_fields(c);
                }
                let al = self.types.align_of(ty);
                Some(TypedComptime::new(
                    TypeId::COMPTIME_INT,
                    ComptimeVal::Int(i128::from(al)),
                ))
            }
            "offsetOf" | "bitOffsetOf" => {
                let ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                if let Some(c) = self.types.container_id_of(ty) {
                    self.ensure_container_fields(c);
                }
                let name_cv = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                let fname_bytes = name_cv.val.as_bytes(&self.heap)?;
                let fname = core::str::from_utf8(&fname_bytes).ok()?;
                if let TypeKind::Struct(s) = self.types.get(ty)
                    && let Some(f) = s.fields.iter().find(|f| f.name == fname)
                {
                    let v = if name == "bitOffsetOf" {
                        if s.layout == ContainerLayout::Packed {
                            i128::from(f.bit_offset)
                        } else {
                            i128::from(f.offset * 8)
                        }
                    } else {
                        i128::from(f.offset)
                    };
                    return Some(TypedComptime::new(
                        TypeId::COMPTIME_INT,
                        ComptimeVal::Int(v),
                    ));
                }
                Some(TypedComptime::new(
                    TypeId::COMPTIME_INT,
                    ComptimeVal::Int(0),
                ))
            }
            "hasDecl" => {
                let ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                let name_cv = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                let bytes = name_cv.val.as_bytes(&self.heap)?;
                let dname = core::str::from_utf8(&bytes).ok()?;
                let has = self
                    .types
                    .container_id_of(ty)
                    .is_some_and(|c| self.container_has_decl(c, dname));
                Some(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(has)))
            }
            "hasField" => {
                let ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                if let Some(c) = self.types.container_id_of(ty) {
                    self.ensure_container_fields(c);
                }
                let name_cv = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                let bytes = name_cv.val.as_bytes(&self.heap)?;
                let fname = core::str::from_utf8(&bytes).ok()?;
                let has = match self.types.get(ty) {
                    TypeKind::Struct(s) => s.fields.iter().any(|f| f.name == fname),
                    TypeKind::Union(u) => u.fields.iter().any(|f| f.name == fname),
                    TypeKind::Enum(e) => e.fields.iter().any(|f| f.name == fname),
                    _ => false,
                };
                Some(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(has)))
            }
            "FieldType" => {
                let ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                if let Some(c) = self.types.container_id_of(ty) {
                    self.ensure_container_fields(c);
                }
                let name_cv = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                let bytes = name_cv.val.as_bytes(&self.heap)?;
                let fname = core::str::from_utf8(&bytes).ok()?;
                let fty = match self.types.get(ty) {
                    TypeKind::Struct(s) => s.fields.iter().find(|f| f.name == fname).map(|f| f.ty),
                    TypeKind::Union(u) => u.fields.iter().find(|f| f.name == fname).map(|f| f.ty),
                    _ => None,
                }?;
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(fty)))
            }
            "field" => {
                let base = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let name_cv = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                let bytes = name_cv.val.as_bytes(&self.heap)?;
                let fname = core::str::from_utf8(&bytes).ok()?;
                self.eval_comptime_field_access(file, cid, base, fname, span)
            }
            "Vector" => {
                let len = self.eval_comptime_usize(file, cid, env, *args.first()?)? as u32;
                let elem = self.eval_type_expr(file, cid, env, *args.get(1)?)?;
                let vty = self.types.intern_vector(len, elem);
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(vty)))
            }
            "Tuple" => {
                let types_cv = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let elem_types = self.extract_type_list(&types_cv.val)?;
                let mut fields = Vec::with_capacity(elem_types.len());
                for (i, &fty) in elem_types.iter().enumerate() {
                    self.ensure_type_laid_out(fty);
                    fields.push(StructFieldInfo {
                        name: format!("{i}"),
                        ty: fty,
                        is_comptime: false,
                        offset: 0,
                        bit_offset: 0,
                        bit_width: 0,
                        align: 0,
                        default_expr: None,
                        comptime_val_idx: None,
                    });
                }
                let mut sinfo = StructInfo {
                    name: format!("tuple_{}", self.types.size_of(TypeId::U8)),
                    layout: ContainerLayout::Auto,
                    backing_ty: None,
                    is_tuple: true,
                    fields,
                    size: 0,
                    align: 1,
                    container_id: None,
                };
                self.types.layout_struct(&mut sinfo);
                let tid = self.types.alloc_struct(sinfo);
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(tid)))
            }
            "Struct" => {
                // Zig 0.16+: `@Struct(layout, backing_int, field_names, field_types, field_attrs)`
                let layout_cv = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let layout = match &layout_cv.val {
                    ComptimeVal::EnumLiteral(s) => match s.as_str() {
                        "extern" => ContainerLayout::Extern,
                        "packed" => ContainerLayout::Packed,
                        _ => ContainerLayout::Auto,
                    },
                    ComptimeVal::Int(1) => ContainerLayout::Extern,
                    ComptimeVal::Int(2) => ContainerLayout::Packed,
                    _ => ContainerLayout::Auto,
                };
                let backing_cv = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                let backing_ty = match backing_cv.val {
                    ComptimeVal::Type(t) => Some(t),
                    ComptimeVal::Optional(Some(inner)) => inner.as_type(),
                    _ => None,
                };
                let names_cv = self.eval_comptime_expr(file, cid, env, *args.get(2)?, None)?;
                let types_cv = self.eval_comptime_expr(file, cid, env, *args.get(3)?, None)?;
                let attrs_cv = args
                    .get(4)
                    .and_then(|&a| self.eval_comptime_expr(file, cid, env, a, None));

                let fnames = self.extract_string_list(&names_cv.val)?;
                let ftypes = self.extract_type_list(&types_cv.val)?;
                let fattrs = attrs_cv
                    .as_ref()
                    .and_then(|c| self.extract_val_list(&c.val))
                    .unwrap_or_default();

                let mut fields = Vec::with_capacity(fnames.len());
                for (i, (fname, fty)) in fnames.into_iter().zip(ftypes).enumerate() {
                    self.ensure_type_laid_out(fty);
                    let mut is_comptime = false;
                    let mut align = 0u64;
                    let mut comptime_val_idx = None;
                    if let Some(attr) = fattrs.get(i)
                        && let Some((ic, al, def_opt)) = self.extract_struct_field_attrs(attr, fty)
                    {
                        is_comptime = ic;
                        align = al;
                        if let Some(dv) = def_opt {
                            let ci = self.comptime_defaults.len();
                            self.comptime_defaults.push(dv);
                            comptime_val_idx = Some(ci);
                        }
                    }
                    fields.push(StructFieldInfo {
                        name: fname,
                        ty: fty,
                        is_comptime,
                        offset: 0,
                        bit_offset: 0,
                        bit_width: 0,
                        align,
                        default_expr: None,
                        comptime_val_idx,
                    });
                }
                let mut sinfo = StructInfo {
                    name: format!("Struct_{}", self.containers.len()),
                    layout,
                    backing_ty,
                    is_tuple: false,
                    fields,
                    size: 0,
                    align: 1,
                    container_id: None,
                };
                self.types.layout_struct(&mut sinfo);
                let tid = self.types.alloc_struct(sinfo);
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(tid)))
            }
            "Type" => {
                // Reconstruct a type from `std.builtin.Type`.
                let ti_cv = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let tid = self.reify_type_from_info(file, span, &ti_cv.val)?;
                Some(TypedComptime::new(TypeId::TYPE, ComptimeVal::Type(tid)))
            }
            "unionInit" => {
                let uty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                if let Some(c) = self.types.container_id_of(uty) {
                    self.ensure_container_fields(c);
                }
                let fname_cv = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                let bytes = fname_cv.val.as_bytes(&self.heap)?;
                let fname = core::str::from_utf8(&bytes).ok()?;
                let TypeKind::Union(uinfo) = self.types.get(uty).clone() else {
                    return None;
                };
                let (idx, f) = uinfo
                    .fields
                    .iter()
                    .enumerate()
                    .find(|(_, f)| f.name == fname)?;
                let payload = self.eval_comptime_expr(file, cid, env, *args.get(2)?, Some(f.ty))?;
                let coerced = self.coerce_comptime(file, span, payload, f.ty);
                Some(TypedComptime::new(
                    uty,
                    ComptimeVal::Union {
                        field_idx: idx,
                        tag_val: f.tag_val,
                        payload: Box::new(coerced.val),
                    },
                ))
            }
            "inComptime" => Some(TypedComptime::new(TypeId::BOOL, ComptimeVal::Bool(true))),
            "setEvalBranchQuota" => {
                if let Some(q) = args
                    .first()
                    .and_then(|&a| self.eval_comptime_usize(file, cid, env, a))
                {
                    // Cap at 2M steps so buggy comptime loops terminate cleanly.
                    self.eval_quota = self.eval_quota.max((q as usize).min(2_000_000));
                }
                Some(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            "setRuntimeSafety" | "setFloatMode" | "branchHint" | "prefetch" | "compileLog" => {
                Some(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            "compileError" => {
                let msg = args
                    .first()
                    .and_then(|&a| self.eval_comptime_expr(file, cid, env, a, None))
                    .and_then(|cv| cv.val.as_bytes(&self.heap))
                    .and_then(|b| String::from_utf8(b).ok())
                    .unwrap_or_else(|| String::from("compile error"));
                self.err(file, span, msg);
                None
            }
            "embedFile" => {
                let p = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let bytes = p.val.as_bytes(&self.heap)?;
                let key = (file, String::from_utf8(bytes).ok()?);
                let Some(data) = self.config.embedded_files.get(&key).cloned() else {
                    self.err(
                        file,
                        span,
                        format!("cannot embed `{}`: no such file", key.1),
                    );
                    return None;
                };
                let arr_ty = self
                    .types
                    .intern_array(data.len() as u64, TypeId::U8, Some(0));
                let ptr_ty = self.types.intern_one_ptr(arr_ty, true);
                Some(TypedComptime::new(
                    ptr_ty,
                    ComptimeVal::Ptr(ComptimePtr::Bytes {
                        bytes: data,
                        offset: 0,
                        nul_terminated: true,
                    }),
                ))
            }
            "memcpy" => {
                // Comptime `@memcpy(dest, src)`.
                let dst = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let src = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                self.exec_comptime_memcpy(&dst, &src);
                Some(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            "memset" => {
                let dst = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let val = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                self.exec_comptime_memset(&dst, &val);
                Some(TypedComptime::new(TypeId::VOID, ComptimeVal::Void))
            }
            "src" => self.eval_comptime_src(file, span),
            "panic" => {
                let msg = args
                    .first()
                    .and_then(|&a| self.eval_comptime_expr(file, cid, env, a, None))
                    .and_then(|cv| cv.val.as_bytes(&self.heap))
                    .and_then(|b| String::from_utf8(b).ok())
                    .unwrap_or_else(|| String::from("comptime panic"));
                self.err(file, span, format!("comptime panic: {msg}"));
                None
            }
            _ => self.eval_comptime_value_builtin(site, env, name, args, target_ty),
        }
    }

    /// The comptime conversions, casts and arithmetic; the rest go to
    /// [`Self::eval_comptime_vector_builtin`].
    fn eval_comptime_value_builtin(
        &mut self,
        site: EvalSite,
        env: &BTreeMap<String, TypedComptime>,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        let EvalSite { file, cid, span } = site;
        match name {
            "as" => {
                let dst = self.eval_type_expr(file, cid, env, *args.first()?)?;
                let val = self.eval_comptime_expr(file, cid, env, *args.get(1)?, Some(dst))?;
                Some(self.coerce_comptime(file, span, val, dst))
            }
            "intCast" | "truncate" => {
                let dst = target_ty.unwrap_or(TypeId::COMPTIME_INT);
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let iv = val.val.as_int()?;
                if let Some((signed, bits)) = self.types.int_info(dst) {
                    Some(TypedComptime::new(
                        dst,
                        ComptimeVal::Int(wrap_int(iv, signed, bits)),
                    ))
                } else {
                    Some(TypedComptime::new(dst, ComptimeVal::Int(iv)))
                }
            }
            "floatCast" | "floatFromInt" | "intToFloat" => {
                let dst = target_ty.unwrap_or(TypeId::F64);
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let fv = val.val.as_float()?;
                Some(TypedComptime::new(dst, ComptimeVal::Float(fv)))
            }
            "intFromFloat" => {
                let dst = target_ty.unwrap_or(TypeId::I64);
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let fv = val.val.as_float()?;
                Some(TypedComptime::new(dst, ComptimeVal::Int(fv as i128)))
            }
            "intFromBool" => {
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let b = val.val.as_bool().unwrap_or(false);
                Some(TypedComptime::new(
                    TypeId::U1,
                    ComptimeVal::Int(i128::from(b)),
                ))
            }
            "intFromEnum" | "backingInt" => {
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let dst = target_ty
                    .or_else(|| self.types.backing_int_of(val.ty))
                    .unwrap_or(TypeId::COMPTIME_INT);
                let iv = match val.val {
                    ComptimeVal::Int(i) => i,
                    ComptimeVal::Union { tag_val, .. } => tag_val,
                    ComptimeVal::Struct(ref fields) => {
                        // Packed struct backing int.
                        if let TypeKind::Struct(s) = self.types.get(val.ty) {
                            let mut acc: u128 = 0;
                            for (f, fv) in s.fields.iter().zip(fields.iter()) {
                                if f.is_comptime || f.bit_width == 0 {
                                    continue;
                                }
                                let mask = if f.bit_width >= 128 {
                                    u128::MAX
                                } else {
                                    (1u128 << f.bit_width) - 1
                                };
                                acc |= ((fv.as_int().unwrap_or(0) as u128) & mask) << f.bit_offset;
                            }
                            acc as i128
                        } else {
                            0
                        }
                    }
                    _ => 0,
                };
                Some(TypedComptime::new(dst, ComptimeVal::Int(iv)))
            }
            "enumFromInt" | "fromBackingInt" => {
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let dst = target_ty.unwrap_or(val.ty);
                let iv = val.val.as_int().unwrap_or(0);
                Some(TypedComptime::new(dst, ComptimeVal::Int(iv)))
            }
            "intFromError" => {
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let code = match val.val {
                    ComptimeVal::Error(e) => i128::from(e),
                    ComptimeVal::Int(i) => i,
                    _ => 0,
                };
                Some(TypedComptime::new(TypeId::U16, ComptimeVal::Int(code)))
            }
            "errorFromInt" => {
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let code = val.val.as_int().unwrap_or(0) as u16;
                Some(TypedComptime::new(
                    TypeId::ANYERROR,
                    ComptimeVal::Error(code),
                ))
            }
            "errorName" => {
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let ename = match val.val {
                    ComptimeVal::Error(c) if c > 0 => self
                        .errors_list
                        .get((c - 1) as usize)
                        .cloned()
                        .unwrap_or_default(),
                    _ => String::new(),
                };
                let bytes = ename.into_bytes();
                let len = bytes.len();
                let ty = self.types.intern_slice(TypeId::U8, true, Some(0));
                Some(TypedComptime::new(
                    ty,
                    ComptimeVal::Slice {
                        ptr: ComptimePtr::Bytes {
                            bytes,
                            offset: 0,
                            nul_terminated: true,
                        },
                        len,
                    },
                ))
            }
            "tagName" => {
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let tname = match self.types.get(val.ty) {
                    TypeKind::Enum(e) => {
                        let iv = val.val.as_int().unwrap_or(0);
                        e.fields
                            .iter()
                            .find(|f| f.value == iv)
                            .map(|f| f.name.clone())
                            .unwrap_or_default()
                    }
                    TypeKind::Union(u) => match &val.val {
                        ComptimeVal::Union { field_idx, .. } => u
                            .fields
                            .get(*field_idx)
                            .map(|f| f.name.clone())
                            .unwrap_or_default(),
                        _ => String::new(),
                    },
                    _ => match &val.val {
                        ComptimeVal::EnumLiteral(s) => s.clone(),
                        _ => String::new(),
                    },
                };
                let bytes = tname.into_bytes();
                let len = bytes.len();
                let ty = self.types.intern_slice(TypeId::U8, true, Some(0));
                Some(TypedComptime::new(
                    ty,
                    ComptimeVal::Slice {
                        ptr: ComptimePtr::Bytes {
                            bytes,
                            offset: 0,
                            nul_terminated: true,
                        },
                        len,
                    },
                ))
            }
            "ptrCast" | "alignCast" | "constCast" | "volatileCast" | "errorCast" => {
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let dst = target_ty.unwrap_or(val.ty);
                Some(TypedComptime::new(dst, val.val))
            }
            "ptrFromInt" => {
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let dst = target_ty.unwrap_or(TypeId::USIZE);
                Some(TypedComptime::new(dst, val.val))
            }
            "intFromPtr" => {
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let iv = val.val.as_int().unwrap_or(0);
                Some(TypedComptime::new(TypeId::USIZE, ComptimeVal::Int(iv)))
            }
            "bitCast" => {
                let val = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let dst = target_ty.unwrap_or(val.ty);
                Some(self.comptime_bitcast(val, dst))
            }
            "min" => {
                let mut best =
                    self.eval_comptime_expr(file, cid, env, *args.first()?, target_ty)?;
                for &a in &args[1..] {
                    let cur = self.eval_comptime_expr(file, cid, env, a, Some(best.ty))?;
                    let pty = self.peer_type(best.ty, cur.ty);
                    if cmp_comptime(&cur.val, &best.val) == Some(core::cmp::Ordering::Less) {
                        best = TypedComptime::new(pty, cur.val);
                    } else {
                        best.ty = pty;
                    }
                }
                Some(best)
            }
            "max" => {
                let mut best =
                    self.eval_comptime_expr(file, cid, env, *args.first()?, target_ty)?;
                for &a in &args[1..] {
                    let cur = self.eval_comptime_expr(file, cid, env, a, Some(best.ty))?;
                    let pty = self.peer_type(best.ty, cur.ty);
                    if cmp_comptime(&cur.val, &best.val) == Some(core::cmp::Ordering::Greater) {
                        best = TypedComptime::new(pty, cur.val);
                    } else {
                        best.ty = pty;
                    }
                }
                Some(best)
            }
            "abs" => {
                let v = self.eval_comptime_expr(file, cid, env, *args.first()?, target_ty)?;
                match v.val {
                    ComptimeVal::Int(i) => {
                        Some(TypedComptime::new(v.ty, ComptimeVal::Int(i.wrapping_abs())))
                    }
                    ComptimeVal::Float(f) => {
                        Some(TypedComptime::new(v.ty, ComptimeVal::Float(libm::fabs(f))))
                    }
                    _ => None,
                }
            }
            "sqrt" | "sin" | "cos" | "tan" | "exp" | "exp2" | "log" | "log2" | "log10"
            | "floor" | "ceil" | "trunc" | "round" => {
                let v = self.eval_comptime_expr(file, cid, env, *args.first()?, target_ty)?;
                let f = v.val.as_float()?;
                let r = match name {
                    "sqrt" => libm::sqrt(f),
                    "sin" => libm::sin(f),
                    "cos" => libm::cos(f),
                    "tan" => libm::tan(f),
                    "exp" => libm::exp(f),
                    "exp2" => libm::exp2(f),
                    "log" => libm::log(f),
                    "log2" => libm::log2(f),
                    "log10" => libm::log10(f),
                    "floor" => libm::floor(f),
                    "ceil" => libm::ceil(f),
                    "trunc" => libm::trunc(f),
                    "round" => libm::round(f),
                    _ => f,
                };
                let rty = if self.types.is_float(v.ty) {
                    v.ty
                } else {
                    TypeId::COMPTIME_FLOAT
                };
                Some(TypedComptime::new(rty, ComptimeVal::Float(r)))
            }
            "mulAdd" => {
                let ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                let a = self
                    .eval_comptime_expr(file, cid, env, *args.get(1)?, Some(ty))?
                    .val
                    .as_float()?;
                let b = self
                    .eval_comptime_expr(file, cid, env, *args.get(2)?, Some(ty))?
                    .val
                    .as_float()?;
                let c = self
                    .eval_comptime_expr(file, cid, env, *args.get(3)?, Some(ty))?
                    .val
                    .as_float()?;
                Some(TypedComptime::new(
                    ty,
                    ComptimeVal::Float(libm::fma(a, b, c)),
                ))
            }
            "divExact" | "divTrunc" | "divFloor" | "mod" | "rem" => {
                let a = self.eval_comptime_expr(file, cid, env, *args.first()?, target_ty)?;
                let b = self.eval_comptime_expr(file, cid, env, *args.get(1)?, Some(a.ty))?;
                let pty = self.peer_type(a.ty, b.ty);
                if let (Some(x), Some(y)) = (a.val.as_int(), b.val.as_int()) {
                    if y == 0 {
                        self.err(file, span, "division by zero at comptime");
                        return None;
                    }
                    let r = match name {
                        "divExact" | "divTrunc" => x.wrapping_div(y),
                        "divFloor" => x.div_euclid(y),
                        "mod" => x.rem_euclid(y),
                        "rem" => x.wrapping_rem(y),
                        _ => 0,
                    };
                    return Some(TypedComptime::new(pty, ComptimeVal::Int(r)));
                }
                if let (Some(x), Some(y)) = (a.val.as_float(), b.val.as_float()) {
                    let r = match name {
                        "divFloor" => libm::floor(x / y),
                        "divTrunc" | "divExact" => libm::trunc(x / y),
                        "rem" => libm::fmod(x, y),
                        "mod" => {
                            let rem = libm::fmod(x, y);
                            if (rem < 0.0 && y > 0.0) || (rem > 0.0 && y < 0.0) {
                                rem + y
                            } else {
                                rem
                            }
                        }
                        _ => 0.0,
                    };
                    return Some(TypedComptime::new(pty, ComptimeVal::Float(r)));
                }
                None
            }
            "popCount" | "clz" | "ctz" | "bitReverse" | "byteSwap" => {
                let v = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let (_, bits) = self.types.int_info(v.ty).unwrap_or((false, 64));
                let raw = wrap_int(v.val.as_int()?, false, bits) as u128;
                let res = match name {
                    "popCount" => i128::from(raw.count_ones()),
                    "clz" => {
                        let lz = raw.leading_zeros() as i128 - (128 - i128::from(bits));
                        lz.max(0)
                    }
                    "ctz" => i128::from(raw.trailing_zeros().min(u32::from(bits))),
                    "bitReverse" => (raw.reverse_bits() >> (128 - bits)) as i128,
                    "byteSwap" => {
                        let bytes = (bits / 8).max(1);
                        (raw.swap_bytes() >> (128 - bytes * 8)) as i128
                    }
                    _ => 0,
                };
                let rty = if matches!(name, "popCount" | "clz" | "ctz") {
                    let log_bits = (16 - bits.leading_zeros()).max(1) as u16;
                    self.types.intern_int(false, log_bits)
                } else {
                    v.ty
                };
                Some(TypedComptime::new(rty, ComptimeVal::Int(res)))
            }
            "shlExact" | "shrExact" => {
                let a = self.eval_comptime_expr(file, cid, env, *args.first()?, target_ty)?;
                let b = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                let x = a.val.as_int()?;
                let s = b.val.as_int()? as u32;
                let r = if name == "shlExact" {
                    x.wrapping_shl(s)
                } else {
                    x.wrapping_shr(s)
                };
                Some(TypedComptime::new(a.ty, ComptimeVal::Int(r)))
            }
            _ => self.eval_comptime_vector_builtin(site, env, name, args, target_ty),
        }
    }

    /// The comptime vector builtins.
    fn eval_comptime_vector_builtin(
        &mut self,
        site: EvalSite,
        env: &BTreeMap<String, TypedComptime>,
        name: &str,
        args: &[ExprId],
        target_ty: Option<TypeId>,
    ) -> Option<TypedComptime> {
        let EvalSite { file, cid, span } = site;
        match name {
            "splat" => {
                let dst = target_ty?;
                let (len, elem_ty, is_vec) = match self.types.get(dst).clone() {
                    TypeKind::Array(a) => (a.len as usize, a.child, false),
                    TypeKind::Vector(v) => (v.len as usize, v.child, true),
                    _ => return None,
                };
                let elem =
                    self.eval_comptime_expr(file, cid, env, *args.first()?, Some(elem_ty))?;
                let coerced = self.coerce_comptime(file, span, elem, elem_ty);
                let elems = vec![coerced.val; len];
                let v = if is_vec {
                    ComptimeVal::Vector(elems)
                } else {
                    ComptimeVal::Array(elems)
                };
                Some(TypedComptime::new(dst, v))
            }
            "shuffle" => {
                let elem_ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                let a = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                let b = self.eval_comptime_expr(file, cid, env, *args.get(2)?, None)?;
                let mask_cv = self.eval_comptime_expr(file, cid, env, *args.get(3)?, None)?;
                let av = self.extract_val_list(&a.val).unwrap_or_default();
                let bv = self.extract_val_list(&b.val).unwrap_or_default();
                let mask = self.extract_val_list(&mask_cv.val).unwrap_or_default();
                let mut out = Vec::with_capacity(mask.len());
                for m in mask {
                    let idx = m.as_int().unwrap_or(0);
                    if idx >= 0 {
                        out.push(av.get(idx as usize).cloned().unwrap_or(ComptimeVal::Int(0)));
                    } else {
                        let bi = (!idx) as usize;
                        out.push(bv.get(bi).cloned().unwrap_or(ComptimeVal::Int(0)));
                    }
                }
                let rty = self.types.intern_vector(out.len() as u32, elem_ty);
                Some(TypedComptime::new(rty, ComptimeVal::Vector(out)))
            }
            "select" => {
                let elem_ty = self.eval_type_expr(file, cid, env, *args.first()?)?;
                let pred = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                let a = self.eval_comptime_expr(file, cid, env, *args.get(2)?, None)?;
                let b = self.eval_comptime_expr(file, cid, env, *args.get(3)?, None)?;
                let pv = self.extract_val_list(&pred.val).unwrap_or_default();
                let av = self.extract_val_list(&a.val).unwrap_or_default();
                let bv = self.extract_val_list(&b.val).unwrap_or_default();
                let mut out = Vec::with_capacity(pv.len());
                for (i, p) in pv.iter().enumerate() {
                    let take_a = p.as_bool().unwrap_or(false);
                    let chosen = if take_a { av.get(i) } else { bv.get(i) };
                    out.push(chosen.cloned().unwrap_or(ComptimeVal::Int(0)));
                }
                let rty = self.types.intern_vector(out.len() as u32, elem_ty);
                Some(TypedComptime::new(rty, ComptimeVal::Vector(out)))
            }
            "reduce" => {
                let op_cv = self.eval_comptime_expr(file, cid, env, *args.first()?, None)?;
                let vec_cv = self.eval_comptime_expr(file, cid, env, *args.get(1)?, None)?;
                let elems = self.extract_val_list(&vec_cv.val)?;
                let elem_ty = match self.types.get(vec_cv.ty) {
                    TypeKind::Vector(v) => v.child,
                    _ => TypeId::F32,
                };
                let op = match &op_cv.val {
                    ComptimeVal::EnumLiteral(s) => s.as_str(),
                    _ => "Add",
                };
                let mut acc = elems.first()?.clone();
                for e in &elems[1..] {
                    acc = match (op, &acc, e) {
                        ("Add", ComptimeVal::Float(x), ComptimeVal::Float(y)) => {
                            ComptimeVal::Float(x + y)
                        }
                        ("Mul", ComptimeVal::Float(x), ComptimeVal::Float(y)) => {
                            ComptimeVal::Float(x * y)
                        }
                        ("Min", ComptimeVal::Float(x), ComptimeVal::Float(y)) => {
                            ComptimeVal::Float(x.min(*y))
                        }
                        ("Max", ComptimeVal::Float(x), ComptimeVal::Float(y)) => {
                            ComptimeVal::Float(x.max(*y))
                        }
                        ("Add", ComptimeVal::Int(x), ComptimeVal::Int(y)) => {
                            ComptimeVal::Int(x.wrapping_add(*y))
                        }
                        ("Mul", ComptimeVal::Int(x), ComptimeVal::Int(y)) => {
                            ComptimeVal::Int(x.wrapping_mul(*y))
                        }
                        ("Min", ComptimeVal::Int(x), ComptimeVal::Int(y)) => {
                            ComptimeVal::Int((*x).min(*y))
                        }
                        ("Max", ComptimeVal::Int(x), ComptimeVal::Int(y)) => {
                            ComptimeVal::Int((*x).max(*y))
                        }
                        ("And", ComptimeVal::Bool(x), ComptimeVal::Bool(y)) => {
                            ComptimeVal::Bool(*x && *y)
                        }
                        ("Or", ComptimeVal::Bool(x), ComptimeVal::Bool(y)) => {
                            ComptimeVal::Bool(*x || *y)
                        }
                        ("Xor", ComptimeVal::Bool(x), ComptimeVal::Bool(y)) => {
                            ComptimeVal::Bool(*x ^ *y)
                        }
                        ("And", ComptimeVal::Int(x), ComptimeVal::Int(y)) => {
                            ComptimeVal::Int(x & y)
                        }
                        ("Or", ComptimeVal::Int(x), ComptimeVal::Int(y)) => ComptimeVal::Int(x | y),
                        ("Xor", ComptimeVal::Int(x), ComptimeVal::Int(y)) => {
                            ComptimeVal::Int(x ^ y)
                        }
                        _ => acc,
                    };
                }
                Some(TypedComptime::new(elem_ty, acc))
            }
            _ => {
                self.err(
                    file,
                    span,
                    format!("unsupported comptime builtin `@{name}`"),
                );
                None
            }
        }
    }

    /// `@src()`: a `std.builtin.SourceLocation` for the call.
    fn eval_comptime_src(&mut self, file: FileId, span: Span) -> Option<TypedComptime> {
        let fname = self
            .files
            .get(file.0 as usize)
            .map(|f| f.path.clone())
            .unwrap_or_default();
        let lc = self
            .files
            .get(file.0 as usize)
            .map(|f| f.line_map.line_col(span.start))
            .unwrap_or(crate::zig::span::LineCol { line: 1, col: 1 });
        let str_ty = self.types.intern_slice(TypeId::U8, true, Some(0));
        let mut s = StructInfo {
            name: String::from("std.builtin.SourceLocation"),
            layout: ContainerLayout::Auto,
            backing_ty: None,
            is_tuple: false,
            fields: vec![
                StructFieldInfo {
                    name: String::from("module"),
                    ty: str_ty,
                    is_comptime: false,
                    offset: 0,
                    bit_offset: 0,
                    bit_width: 0,
                    align: 0,
                    default_expr: None,
                    comptime_val_idx: None,
                },
                StructFieldInfo {
                    name: String::from("file"),
                    ty: str_ty,
                    is_comptime: false,
                    offset: 0,
                    bit_offset: 0,
                    bit_width: 0,
                    align: 0,
                    default_expr: None,
                    comptime_val_idx: None,
                },
                StructFieldInfo {
                    name: String::from("fn_name"),
                    ty: str_ty,
                    is_comptime: false,
                    offset: 0,
                    bit_offset: 0,
                    bit_width: 0,
                    align: 0,
                    default_expr: None,
                    comptime_val_idx: None,
                },
                StructFieldInfo {
                    name: String::from("line"),
                    ty: TypeId::U32,
                    is_comptime: false,
                    offset: 0,
                    bit_offset: 0,
                    bit_width: 0,
                    align: 0,
                    default_expr: None,
                    comptime_val_idx: None,
                },
                StructFieldInfo {
                    name: String::from("column"),
                    ty: TypeId::U32,
                    is_comptime: false,
                    offset: 0,
                    bit_offset: 0,
                    bit_width: 0,
                    align: 0,
                    default_expr: None,
                    comptime_val_idx: None,
                },
            ],
            size: 0,
            align: 1,
            container_id: None,
        };
        self.types.layout_struct(&mut s);
        let sty = self.types.alloc_struct(s);
        let mk_s = |s: &str| ComptimeVal::Slice {
            ptr: ComptimePtr::Bytes {
                bytes: s.as_bytes().to_vec(),
                offset: 0,
                nul_terminated: true,
            },
            len: s.len(),
        };
        Some(TypedComptime::new(
            sty,
            ComptimeVal::Struct(vec![
                mk_s("root"),
                mk_s(&fname),
                mk_s("fn"),
                ComptimeVal::Int(i128::from(lc.line)),
                ComptimeVal::Int(i128::from(lc.col)),
            ]),
        ))
    }

    pub fn eval_comptime_field_access(
        &mut self,
        file: FileId,
        _cid: ContainerId,
        base: TypedComptime,
        fname: &str,
        span: Span,
    ) -> Option<TypedComptime> {
        // Dereference pointer to struct/array/container if needed.
        let mut cur_ty = base.ty;
        let mut cur_val = base.val;
        if let TypeKind::Pointer(p) = self.types.get(cur_ty).clone() {
            if p.size == PtrSize::Slice {
                match fname {
                    "len" => {
                        if matches!(cur_val, ComptimeVal::RuntimeValue) {
                            return Some(TypedComptime::new(
                                TypeId::USIZE,
                                ComptimeVal::RuntimeValue,
                            ));
                        }
                        let len = match &cur_val {
                            ComptimeVal::Slice { len, .. } => *len,
                            ComptimeVal::Bytes(b) => b.len(),
                            _ => 0,
                        };
                        return Some(TypedComptime::new(
                            TypeId::USIZE,
                            ComptimeVal::Int(len as i128),
                        ));
                    }
                    "ptr" => {
                        let mptr_ty = self.types.intern_many_ptr(p.child, p.is_const, p.sentinel);
                        if matches!(cur_val, ComptimeVal::RuntimeValue) {
                            return Some(TypedComptime::new(mptr_ty, ComptimeVal::RuntimeValue));
                        }
                        let ptr = match cur_val {
                            ComptimeVal::Slice { ptr, .. } => ptr,
                            ComptimeVal::Bytes(b) => ComptimePtr::Bytes {
                                bytes: b,
                                offset: 0,
                                nul_terminated: p.sentinel == Some(0),
                            },
                            _ => ComptimePtr::Null,
                        };
                        return Some(TypedComptime::new(mptr_ty, ComptimeVal::Ptr(ptr)));
                    }
                    _ => {}
                }
            } else if p.size == PtrSize::One {
                // Auto-dereference `ptr.field` or `ptr.len` for `*[N]T`.
                if let TypeKind::Array(a) = self.types.get(p.child).clone()
                    && fname == "len"
                {
                    return Some(TypedComptime::new(
                        TypeId::COMPTIME_INT,
                        ComptimeVal::Int(i128::from(a.len)),
                    ));
                }
                if matches!(cur_val, ComptimeVal::RuntimeValue) {
                    cur_ty = p.child;
                } else if let Some(derefed) = self.read_comptime_ptr(&cur_val, p.child) {
                    cur_ty = p.child;
                    cur_val = derefed;
                }
            }
        }

        // If `base` is a `type` value (`ComptimeVal::Type(t)`), access container declaration or enum/error variant
        if cur_ty == TypeId::TYPE {
            let target_t = cur_val.as_type()?;
            if let Some(tcid) = self.types.container_id_of(target_t) {
                self.ensure_container_fields(tcid);
                if let Some(binding) = self.resolve_container_decl(tcid, fname, span) {
                    return match binding {
                        DeclBinding::Comptime(cv) => Some(cv),
                        DeclBinding::FnTemplate(key) => Some(self.fn_template_value(key)),
                        DeclBinding::ExternFn { id, ty } => {
                            Some(TypedComptime::new(ty, ComptimeVal::ExternFn(id)))
                        }
                        DeclBinding::Global { ty, .. } => {
                            Some(TypedComptime::new(ty, ComptimeVal::RuntimeValue))
                        }
                    };
                }
            }
            match self.types.get(target_t).clone() {
                TypeKind::Enum(e) => {
                    if let Some(f) = e.fields.iter().find(|f| f.name == fname) {
                        return Some(TypedComptime::new(target_t, ComptimeVal::Int(f.value)));
                    }
                }
                TypeKind::Union(u) => {
                    if let Some((idx, f)) =
                        u.fields.iter().enumerate().find(|(_, f)| f.name == fname)
                        && f.ty == TypeId::VOID
                    {
                        return Some(TypedComptime::new(
                            target_t,
                            ComptimeVal::Union {
                                field_idx: idx,
                                tag_val: f.tag_val,
                                payload: Box::new(ComptimeVal::Void),
                            },
                        ));
                    }
                }
                TypeKind::ErrorSet(names) => {
                    if names.iter().any(|n| n == fname) {
                        let code = self.intern_error(fname);
                        return Some(TypedComptime::new(target_t, ComptimeVal::Error(code)));
                    }
                }
                TypeKind::AnyError => {
                    let code = self.intern_error(fname);
                    return Some(TypedComptime::new(
                        TypeId::ANYERROR,
                        ComptimeVal::Error(code),
                    ));
                }
                _ => {}
            }
            self.err(
                file,
                span,
                format!(
                    "type `{}` has no member `{fname}`",
                    self.types.type_name(target_t)
                ),
            );
            return None;
        }

        match self.types.get(cur_ty).clone() {
            TypeKind::Array(a) if fname == "len" => Some(TypedComptime::new(
                TypeId::COMPTIME_INT,
                ComptimeVal::Int(i128::from(a.len)),
            )),
            TypeKind::Struct(s) => {
                if let Some(tcid) = s.container_id {
                    self.ensure_container_fields(tcid);
                }
                let s = match self.types.get(cur_ty).clone() {
                    TypeKind::Struct(si) => si,
                    _ => return None,
                };
                if let Some((idx, f)) = s.fields.iter().enumerate().find(|(_, f)| f.name == fname) {
                    if f.is_comptime
                        && let Some(ci) = f.comptime_val_idx
                    {
                        return Some(self.comptime_defaults[ci].clone());
                    }
                    if matches!(cur_val, ComptimeVal::RuntimeValue) {
                        return Some(TypedComptime::new(f.ty, ComptimeVal::RuntimeValue));
                    }
                    if let ComptimeVal::Struct(ref vals) = cur_val
                        && let Some(v) = vals.get(idx)
                    {
                        return Some(TypedComptime::new(f.ty, v.clone()));
                    }
                }
                None
            }
            TypeKind::Union(u) => {
                if let Some((idx, f)) = u.fields.iter().enumerate().find(|(_, f)| f.name == fname) {
                    if matches!(cur_val, ComptimeVal::RuntimeValue) {
                        return Some(TypedComptime::new(f.ty, ComptimeVal::RuntimeValue));
                    }
                    if let ComptimeVal::Union {
                        field_idx,
                        ref payload,
                        ..
                    } = cur_val
                        && field_idx == idx
                    {
                        return Some(TypedComptime::new(f.ty, (**payload).clone()));
                    }
                }
                None
            }
            _ => None,
        }
    }

    pub fn exec_comptime_memcpy(&mut self, dst: &TypedComptime, src: &TypedComptime) {
        let (slot, path, offset) = match &dst.val {
            ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { slot, path, offset },
                ..
            }
            | ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                (*slot, path.clone(), *offset)
            }
            _ => return,
        };
        if let Some(elems) = self.extract_val_list(&src.val) {
            for (i, elem) in elems.into_iter().enumerate() {
                let mut p = path.clone();
                p.push(ComptimePathStep::Index(offset + i));
                self.heap.write_path(slot, &p, elem);
            }
        }
    }

    pub fn exec_comptime_memset(&mut self, dst: &TypedComptime, val: &TypedComptime) {
        let (slot, path, offset, len) = match &dst.val {
            ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { slot, path, offset },
                len,
            } => (*slot, path.clone(), *offset, *len),
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                let n = self.array_ptr_len(
                    dst.ty,
                    &ComptimePtr::Slot {
                        slot: *slot,
                        path: path.clone(),
                        offset: *offset,
                    },
                );
                (*slot, path.clone(), *offset, n)
            }
            _ => return,
        };
        for i in 0..len {
            let mut p = path.clone();
            p.push(ComptimePathStep::Index(offset + i));
            self.heap.write_path(slot, &p, val.val.clone());
        }
    }

    /// Build a `TypedComptime` for a `FnTemplateKey`, resolving its concrete `TypeKind::Fn`
    /// type when it has no comptime/anytype/type parameters so `@TypeOf(fn_val)` works.
    pub fn fn_template_value(&mut self, key: FnTemplateKey) -> TypedComptime {
        let decl = self.files[key.file.0 as usize].ast.decl(key.decl).clone();
        if let DeclKind::Fn(fdecl) = decl.kind {
            let is_generic = fdecl.proto.params.iter().any(|p| {
                p.is_comptime
                    || match p.ty {
                        ParamType::Anytype => true,
                        ParamType::Expr(te) => matches!(
                            &self.files[key.file.0 as usize].ast.expr(te).kind,
                            ExprKind::Ident(n) if n == "type"
                        ),
                    }
            });
            if !is_generic && !self.fn_types_resolving.insert(key.clone()) {
                self.fn_type_loops.insert(key.clone());
            } else if !is_generic {
                let env = self.containers[key.container.0 as usize].captured.clone();
                let saved_diags = self.diagnostics.len();
                let res = self.resolve_fn_proto_type(key.file, key.container, &env, &fdecl.proto);
                self.fn_types_resolving.remove(&key);
                if self.fn_type_loops.remove(&key) {
                    self.diagnostics.truncate(saved_diags);
                    let name = fdecl.proto.name.as_deref().unwrap_or("fn");
                    let msg = format!("dependency loop: the type of `{name}` names `{name}`");
                    self.err(key.file, fdecl.span, msg);
                } else if self.diagnostics.len() == saved_diags {
                    if let Some(fty) = res {
                        return TypedComptime::new(fty, ComptimeVal::FnTemplate(key));
                    }
                } else {
                    self.diagnostics.truncate(saved_diags);
                }
            }
        }
        TypedComptime::new(TypeId::TYPE, ComptimeVal::FnTemplate(key))
    }

    pub fn read_comptime_ptr(&self, val: &ComptimeVal, expected_ty: TypeId) -> Option<ComptimeVal> {
        match val {
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                if *offset == 0 {
                    self.heap.read_path(*slot, path)
                } else {
                    let mut p = path.clone();
                    p.push(ComptimePathStep::Index(*offset));
                    self.heap.read_path(*slot, &p)
                }
            }
            ComptimeVal::Ptr(ComptimePtr::Const { val: inner, .. }) => Some((**inner).clone()),
            ComptimeVal::Ptr(ComptimePtr::Bytes { bytes, offset, .. }) => {
                if expected_ty == TypeId::U8 {
                    let b = *bytes.get(*offset).unwrap_or(&0);
                    Some(ComptimeVal::Int(i128::from(b)))
                } else {
                    Some(ComptimeVal::Bytes(
                        bytes.get(*offset..).unwrap_or(&[]).to_vec(),
                    ))
                }
            }
            _ => None,
        }
    }

    pub fn extract_val_list(&self, val: &ComptimeVal) -> Option<Vec<ComptimeVal>> {
        match val {
            ComptimeVal::Array(v) | ComptimeVal::Vector(v) | ComptimeVal::Struct(v) => {
                Some(v.clone())
            }
            ComptimeVal::Bytes(b) => {
                Some(b.iter().map(|&x| ComptimeVal::Int(i128::from(x))).collect())
            }
            ComptimeVal::Ptr(ComptimePtr::Const { val: inner, .. }) => self.extract_val_list(inner),
            ComptimeVal::Ptr(ComptimePtr::Bytes { bytes, offset, .. }) => Some(
                bytes
                    .get(*offset..)
                    .unwrap_or(&[])
                    .iter()
                    .map(|&x| ComptimeVal::Int(i128::from(x)))
                    .collect(),
            ),
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                let inner = self.heap.read_path(*slot, path)?;
                let v = self.extract_val_list(&inner)?;
                Some(v.get(*offset..).unwrap_or(&[]).to_vec())
            }
            ComptimeVal::Slice { ptr, len } => match ptr {
                ComptimePtr::Const { val: inner, .. } => {
                    if let Some(mut v) = self.extract_val_list(inner) {
                        v.truncate(*len);
                        Some(v)
                    } else if *len == 1 {
                        Some(vec![(**inner).clone()])
                    } else {
                        None
                    }
                }
                ComptimePtr::Slot { slot, path, offset } => {
                    let inner = self.heap.read_path(*slot, path)?;
                    let v = self.extract_val_list(&inner)?;
                    let end = (*offset + *len).min(v.len());
                    Some(v.get(*offset..end).unwrap_or(&[]).to_vec())
                }
                ComptimePtr::Bytes { bytes, offset, .. } => {
                    let end = (*offset + *len).min(bytes.len());
                    Some(
                        bytes[*offset..end]
                            .iter()
                            .map(|&x| ComptimeVal::Int(i128::from(x)))
                            .collect(),
                    )
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn extract_type_list(&self, val: &ComptimeVal) -> Option<Vec<TypeId>> {
        let vals = self.extract_val_list(val)?;
        let mut out = Vec::with_capacity(vals.len());
        for v in vals {
            out.push(v.as_type()?);
        }
        Some(out)
    }

    fn extract_string_list(&self, val: &ComptimeVal) -> Option<Vec<String>> {
        let vals = self.extract_val_list(val)?;
        let mut out = Vec::with_capacity(vals.len());
        for v in vals {
            let b = v.as_bytes(&self.heap)?;
            out.push(String::from_utf8_lossy(&b).into_owned());
        }
        Some(out)
    }

    fn extract_struct_field_attrs(
        &self,
        val: &ComptimeVal,
        field_ty: TypeId,
    ) -> Option<(bool, u64, Option<TypedComptime>)> {
        // `std.builtin.Type.StructField.Attributes` or anonymous struct with `.@"comptime"`, `.@"align"`, `.default_value_ptr`.
        let ComptimeVal::Struct(fields) = val else {
            return None;
        };
        let mut is_comptime = false;
        let mut align = 0u64;
        let mut def_val = None;
        for fv in fields {
            match fv {
                ComptimeVal::Bool(b) => is_comptime = *b,
                ComptimeVal::Int(i) if *i > 0 => align = *i as u64,
                ComptimeVal::Optional(Some(inner)) => {
                    if let ComptimeVal::Ptr(ComptimePtr::Const { val: dv, .. }) = inner.as_ref() {
                        def_val = Some(TypedComptime::new(field_ty, (**dv).clone()));
                    } else if let ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) =
                        inner.as_ref()
                    {
                        let mut p = path.clone();
                        if *offset > 0 {
                            p.push(ComptimePathStep::Index(*offset));
                        }
                        if let Some(dv) = self.heap.read_path(*slot, &p) {
                            def_val = Some(TypedComptime::new(field_ty, dv));
                        }
                    }
                }
                ComptimeVal::Ptr(ComptimePtr::Const { val: dv, .. }) => {
                    def_val = Some(TypedComptime::new(field_ty, (**dv).clone()));
                }
                ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) => {
                    let mut p = path.clone();
                    if *offset > 0 {
                        p.push(ComptimePathStep::Index(*offset));
                    }
                    if let Some(dv) = self.heap.read_path(*slot, &p) {
                        def_val = Some(TypedComptime::new(field_ty, dv));
                    }
                }
                _ => {}
            }
        }
        Some((is_comptime, align, def_val))
    }

    fn reify_type_from_info(
        &mut self,
        file: FileId,
        span: Span,
        val: &ComptimeVal,
    ) -> Option<TypeId> {
        let ComptimeVal::Union {
            field_idx, payload, ..
        } = val
        else {
            return None;
        };
        match field_idx {
            0 => Some(TypeId::TYPE),
            1 => Some(TypeId::VOID),
            2 => Some(TypeId::BOOL),
            3 => Some(TypeId::NORETURN),
            4 => {
                if let ComptimeVal::Struct(fs) = payload.as_ref() {
                    let signed = fs.first().and_then(|v| v.as_int()).unwrap_or(0) == 0;
                    let bits = fs.get(1).and_then(|v| v.as_int()).unwrap_or(32) as u16;
                    return Some(self.types.intern_int(signed, bits));
                }
                None
            }
            5 => {
                if let ComptimeVal::Struct(fs) = payload.as_ref() {
                    let bits = fs.first().and_then(|v| v.as_int()).unwrap_or(64) as u16;
                    return match bits {
                        16 => Some(TypeId::F16),
                        32 => Some(TypeId::F32),
                        128 => Some(TypeId::F128),
                        _ => Some(TypeId::F64),
                    };
                }
                None
            }
            8 => {
                // Reify struct from `Type.Struct`.
                let ComptimeVal::Struct(fs) = payload.as_ref() else {
                    return None;
                };
                let layout = match fs.first().and_then(|v| v.as_int()).unwrap_or(0) {
                    1 => ContainerLayout::Extern,
                    2 => ContainerLayout::Packed,
                    _ => ContainerLayout::Auto,
                };
                let backing_ty = match fs.get(1) {
                    Some(ComptimeVal::Optional(Some(t))) => t.as_type(),
                    _ => None,
                };
                let field_vals = fs
                    .get(2)
                    .and_then(|v| self.extract_val_list(v))
                    .unwrap_or_default();
                let is_tuple = fs.get(4).and_then(|v| v.as_bool()).unwrap_or(false);
                let mut fields = Vec::new();
                for fv in field_vals {
                    if let ComptimeVal::Struct(sf) = fv {
                        let fname = sf
                            .first()
                            .and_then(|v| v.as_bytes(&self.heap))
                            .map(|b| String::from_utf8_lossy(&b).into_owned())
                            .unwrap_or_default();
                        let fty = sf.get(1).and_then(|v| v.as_type()).unwrap_or(TypeId::VOID);
                        self.ensure_type_laid_out(fty);
                        let comptime_val_idx = match sf.get(2) {
                            Some(ComptimeVal::Optional(Some(p))) => {
                                self.read_comptime_ptr(p, fty).map(|dv| {
                                    let ci = self.comptime_defaults.len();
                                    self.comptime_defaults.push(TypedComptime::new(fty, dv));
                                    ci
                                })
                            }
                            _ => None,
                        };
                        let is_comptime = sf.get(3).and_then(|v| v.as_bool()).unwrap_or(false);
                        let align = sf.get(4).and_then(|v| v.as_int()).unwrap_or(0) as u64;
                        fields.push(StructFieldInfo {
                            name: fname,
                            ty: fty,
                            is_comptime,
                            offset: 0,
                            bit_offset: 0,
                            bit_width: 0,
                            align,
                            default_expr: None,
                            comptime_val_idx,
                        });
                    }
                }
                let mut sinfo = StructInfo {
                    name: format!("ReifiedStruct_{}", self.containers.len()),
                    layout,
                    backing_ty,
                    is_tuple,
                    fields,
                    size: 0,
                    align: 1,
                    container_id: None,
                };
                self.types.layout_struct(&mut sinfo);
                Some(self.types.alloc_struct(sinfo))
            }
            _ => {
                self.err(file, span, "unsupported `@Type` kind");
                None
            }
        }
    }

    pub fn comptime_bitcast(&self, val: TypedComptime, dst: TypeId) -> TypedComptime {
        match (self.types.get(val.ty), self.types.get(dst)) {
            (TypeKind::Float { bits: 32 }, TypeKind::Int { signed, bits: 32 }) => {
                let b = (val.val.as_float().unwrap_or(0.0) as f32).to_bits();
                TypedComptime::new(dst, ComptimeVal::Int(wrap_int(i128::from(b), *signed, 32)))
            }
            (TypeKind::Int { bits: 32, .. }, TypeKind::Float { bits: 32 }) => {
                let b = val.val.as_int().unwrap_or(0) as u32;
                TypedComptime::new(dst, ComptimeVal::Float(f64::from(f32::from_bits(b))))
            }
            (TypeKind::Float { bits: 64 }, TypeKind::Int { signed, bits: 64 }) => {
                let b = val.val.as_float().unwrap_or(0.0).to_bits();
                TypedComptime::new(dst, ComptimeVal::Int(wrap_int(b as i128, *signed, 64)))
            }
            (TypeKind::Int { bits: 64, .. }, TypeKind::Float { bits: 64 }) => {
                let b = val.val.as_int().unwrap_or(0) as u64;
                TypedComptime::new(dst, ComptimeVal::Float(f64::from_bits(b)))
            }
            (TypeKind::Int { .. }, TypeKind::Int { signed, bits }) => {
                let iv = val.val.as_int().unwrap_or(0);
                TypedComptime::new(dst, ComptimeVal::Int(wrap_int(iv, *signed, *bits)))
            }
            (TypeKind::Vector(sv), TypeKind::Vector(dv)) if sv.len == dv.len => {
                if let ComptimeVal::Vector(elems) = &val.val {
                    let out = elems
                        .iter()
                        .map(|e| {
                            self.comptime_bitcast(TypedComptime::new(sv.child, e.clone()), dv.child)
                                .val
                        })
                        .collect();
                    return TypedComptime::new(dst, ComptimeVal::Vector(out));
                }
                TypedComptime::new(dst, val.val)
            }
            _ => TypedComptime::new(dst, val.val),
        }
    }

    /// Instantiate a container expression (`struct`/`enum`/`union`/`opaque`) at comptime,
    /// capturing enclosing comptime bindings and memoizing by `(file, expr_id, captured_env)`.
    pub fn instantiate_container(
        &mut self,
        file: FileId,
        parent_cid: ContainerId,
        env: &BTreeMap<String, TypedComptime>,
        expr_id: ExprId,
    ) -> TypeId {
        let ExprKind::Container {
            kind,
            layout,
            backing_ty: backing_ty_expr,
            union_tag,
            non_exhaustive,
            members,
        } = self.files[file.0 as usize].ast.expr(expr_id).kind.clone()
        else {
            return TypeId::VOID;
        };
        let mut cap_key: Vec<(String, TypeId, ComptimeKey)> = env
            .iter()
            .map(|(k, v)| (k.clone(), v.ty, v.val.to_key()))
            .collect();
        cap_key.sort();
        let memo_key = (file, parent_cid, expr_id, cap_key);
        if let Some(&existing) = self.container_memo.get(&memo_key) {
            return existing;
        }

        // Evaluate backing_ty and explicit union tag_ty before taking `new_cid`,
        // because evaluating those type expressions may instantiate and push other
        // containers onto `self.containers`, shifting its length
        let backing_ty =
            backing_ty_expr.and_then(|e| self.eval_type_expr(file, parent_cid, env, e));
        let explicit_union_tag = match &union_tag {
            UnionTag::None => None,
            UnionTag::AutoEnum => Some(backing_ty.unwrap_or(TypeId::ENUM_LITERAL)),
            UnionTag::Explicit(te) => self.eval_type_expr(file, parent_cid, env, *te),
        };

        let new_cid = ContainerId(self.containers.len() as u32);
        let decls_by_name = collect_decl_map(&self.files[file.0 as usize].ast, &members);
        let cname = format!("{}#{}", self.files[file.0 as usize].name, new_cid.0);

        let ty = match kind {
            ContainerKind::Struct => self.types.alloc_struct(StructInfo {
                name: cname,
                layout,
                backing_ty,
                is_tuple: false,
                fields: Vec::new(),
                size: 0,
                align: 1,
                container_id: Some(new_cid),
            }),
            ContainerKind::Enum => self.types.alloc_enum(EnumInfo {
                name: cname,
                backing_ty: backing_ty.unwrap_or(TypeId::VOID),
                fields: Vec::new(),
                non_exhaustive,
                container_id: Some(new_cid),
            }),
            ContainerKind::Union => self.types.alloc_union(UnionInfo {
                name: cname,
                layout,
                tag_ty: explicit_union_tag,
                fields: Vec::new(),
                tag_offset: 0,
                payload_offset: 0,
                payload_size: 0,
                size: 0,
                align: 1,
                container_id: Some(new_cid),
            }),
            ContainerKind::Opaque => self.types.alloc_opaque(cname, Some(new_cid)),
        };

        self.container_memo.insert(memo_key, ty);
        self.containers.push(ContainerData {
            id: new_cid,
            file,
            ty,
            parent: Some(parent_cid),
            captured: env.clone(),
            members,
            decls_by_name,
            resolved: BTreeMap::new(),
            resolving: BTreeSet::new(),
            usingnamespaces: Vec::new(),
            usingnamespaces_resolved: false,
            comptime_blocks_run: false,
            fields_resolved: false,
        });

        // Keep field resolution lazy so mutually recursive container types
        // (e.g. `const Value = union(enum) { array: *ArrayList(Value) }`) can
        // finish registering their `TypeId` before resolving member types.
        ty
    }
}
