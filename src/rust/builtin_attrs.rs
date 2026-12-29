//! The built-in attributes: what follows their names, what they can be on, and how often
//! (Reference, `attributes.builtin`).

use alloc::format;
use alloc::string::String;

use super::attr::{Attr, AttrArgs, Meta, MetaItem, MetaValue};
use super::diag::{Phase, RustError};
use super::names;
use super::span::Span;
use super::token::Delim;
use super::unstable::Unstable;
use Form::*;
use Input::*;

/// A form of the language that can have attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Crate,
    Module,
    ExternCrate,
    Use,
    Static,
    Const,
    Fn,
    Closure,
    TypeAlias,
    Struct,
    Enum,
    Union,
    Variant,
    Field,
    Trait,
    TraitImpl,
    InherentImpl,
    ExternBlock,
    ForeignFn,
    ForeignStatic,
    ForeignType,
    GlobalAsm,
    /// A function of an inherent impl.
    Method,
    /// A function of a trait without a body, and one with a body.
    RequiredMethod,
    ProvidedMethod,
    /// A function of an impl of a trait.
    ImplMethod,
    AssocConst,
    AssocType,
    Macro,
    MacroCall,
    Arm,
    Statement,
    Expression,
    Param,
    TypeParam,
    LifetimeParam,
    ConstParam,
    PatternField,
    FieldValue,
}

impl Form {
    /// What messages call several of them.
    fn plural(self) -> &'static str {
        match self {
            Crate => "crates",
            Module => "modules",
            ExternCrate => "extern crates",
            Use => "use statements",
            Static => "statics",
            Const => "constants",
            Fn => "functions",
            Closure => "closures",
            TypeAlias => "type aliases",
            Struct => "structs",
            Enum => "enums",
            Union => "unions",
            Variant => "enum variants",
            Field | FieldValue => "struct fields",
            Trait => "traits",
            TraitImpl => "trait impl blocks",
            InherentImpl => "inherent impl blocks",
            ExternBlock => "foreign modules",
            ForeignFn => "foreign functions",
            ForeignStatic => "foreign statics",
            ForeignType => "foreign types",
            GlobalAsm => "global asms",
            Method => "inherent methods",
            RequiredMethod => "required trait methods",
            ProvidedMethod => "provided trait methods",
            ImplMethod => "trait methods in impl blocks",
            AssocConst => "associated consts",
            AssocType => "associated types",
            Macro => "macro defs",
            MacroCall => "macro calls",
            Arm => "match arms",
            Statement => "statements",
            Expression => "expressions",
            Param => "function params",
            TypeParam => "type parameters",
            LifetimeParam => "lifetime parameters",
            ConstParam => "const parameters",
            PatternField => "pattern fields",
        }
    }
}

/// A set of forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Forms(u64);

impl Forms {
    const NONE: Self = Self(0);
    const ALL: Self = Self(u64::MAX);

    const fn of(forms: &[Form]) -> Self {
        let (mut set, mut i) = (0, 0);
        while i < forms.len() {
            set |= 1 << forms[i] as u64;
            i += 1;
        }
        Self(set)
    }

    const fn and(self, forms: &[Form]) -> Self {
        Self(self.0 | Self::of(forms).0)
    }

    const fn but(self, forms: &[Form]) -> Self {
        Self(self.0 & !Self::of(forms).0)
    }

    fn has(self, form: Form) -> bool {
        self.0 & Self::of(&[form]).0 != 0
    }
}

/// What can follow the name of an attribute.
#[derive(Debug, Clone, Copy)]
enum Input {
    Word,
    /// `= "text"`
    Text,
    /// One of these words in parentheses.
    OneOf(&'static [&'static str]),
    /// Pairs `key = "text"` in parentheses, with these keys, each at most once.
    Keys(&'static [&'static str]),
    /// The same with one key that can be repeated.
    Pairs(&'static str),
    /// A list of paths in parentheses.
    Paths,
    /// The same for lints, with `reason = "text"` at the end.
    Lints,
    /// The name of a derive macro, and then `attributes(...)` with those of its helpers.
    Derived,
    /// Something that is checked where the attribute is used, or has no effect.
    Any,
}

impl Input {
    fn accepts(self, args: &AttrArgs) -> bool {
        let items = || match args {
            AttrArgs::Group(Delim::Paren, _) => args.items().ok(),
            _ => None,
        };
        match self {
            Any => true,
            Word => matches!(args, AttrArgs::Empty),
            Text => matches!(args, AttrArgs::Value(MetaValue::Str(_))),
            OneOf(words) => matches!(items().as_deref(), Some([MetaItem::Path(meta)])
                if matches!(&meta.path[..], [word] if words.contains(&&**word))
                    && matches!(meta.args, AttrArgs::Empty)),
            Keys(keys) => items().is_some_and(|items| {
                let mut left = keys.to_vec();
                items.iter().all(|item| {
                    let key = left.iter().position(|key| is_pair(item, key));
                    key.map(|key| left.swap_remove(key)).is_some()
                })
            }),
            Pairs(key) => items().is_some_and(|items| items.iter().all(|item| is_pair(item, key))),
            Paths => items().is_some_and(|items| items.iter().all(is_path)),
            Lints => items().is_some_and(|items| match items.split_last() {
                Some((last, rest)) => {
                    (is_path(last) || is_pair(last, "reason")) && rest.iter().all(is_path)
                }
                None => true,
            }),
            Derived => items().is_some_and(|items| match &items[..] {
                [name] => is_name(name),
                [name, MetaItem::Path(list)] if list.path == ["attributes"] => {
                    let is_list = matches!(list.args, AttrArgs::Group(Delim::Paren, _));
                    let helpers = list.args.items();
                    is_name(name) && is_list && helpers.is_ok_and(|all| all.iter().all(is_name))
                }
                _ => false,
            }),
        }
    }
}

/// Whether the item is an identifier.
fn is_name(item: &MetaItem) -> bool {
    let is_one = |meta: &Meta| matches!(&meta.path[..], [name] if !names::is_path_root(name));
    is_path(item) && matches!(item, MetaItem::Path(meta) if is_one(meta))
}

fn is_path(item: &MetaItem) -> bool {
    matches!(item, MetaItem::Path(meta) if matches!(meta.args, AttrArgs::Empty))
}

/// Whether the item is `key = "text"`.
fn is_pair(item: &MetaItem, key: &str) -> bool {
    matches!(item, MetaItem::Path(meta) if meta.path == [key] && Text.accepts(&meta.args))
}

/// A built-in attribute.
#[derive(Debug)]
pub struct Builtin {
    pub name: &'static str,
    inputs: &'static [Input],
    /// The forms on which it has an effect.
    on: Forms,
    /// The others that it can be on without one. It is an error on the rest.
    ignored: Forms,
    /// Whether it can be on a form only once.
    is_single: bool,
    /// Whether applying it can lead to undefined behavior (Reference, `attributes.safety`).
    pub needs_unsafe: bool,
    /// The unstable feature that it is a part of.
    feature: Option<&'static str>,
}

const fn attr(name: &'static str, inputs: &'static [Input], on: Forms, ignored: Forms) -> Builtin {
    Builtin {
        name,
        inputs,
        on,
        ignored,
        is_single: false,
        needs_unsafe: false,
        feature: None,
    }
}

impl Builtin {
    const fn single(self) -> Self {
        let is_single = true;
        Self { is_single, ..self }
    }

    const fn needs_unsafe(self) -> Self {
        let needs_unsafe = true;
        Self {
            needs_unsafe,
            ..self
        }
    }
}

const fn unstable(name: &'static str, feature: &'static str) -> Builtin {
    let feature = Some(feature);
    let stable = attr(name, &[Any], Forms::ALL, Forms::NONE);
    Builtin { feature, ..stable }
}

/// Functions with bodies.
const BODIES: Forms = Forms::of(&[Fn, Method, ProvidedMethod, ImplMethod]);
const CRATE: Forms = Forms::of(&[Crate]);
const FUNCTION: Forms = Forms::of(&[Fn]);
/// Where rustc ignores attributes that it once ignored everywhere.
const OLD: Forms = Forms::of(&[Field, Arm, Macro, MacroCall]);
const REST: Forms = Forms::ALL;

/// The attributes, sorted by their names.
const BUILTIN: &[Builtin] = &[
    attr("allow", &[Lints], Forms::ALL, REST),
    unstable("allow_internal_unsafe", "allow_internal_unsafe"),
    unstable("allow_internal_unstable", "allow_internal_unstable"),
    attr(
        "automatically_derived",
        &[Word],
        Forms::of(&[TraitImpl]),
        REST.but(&[Crate]),
    ),
    attr("cfg", &[Any], Forms::ALL, REST),
    attr("cfg_attr", &[Any], Forms::ALL, REST),
    unstable("cfi_encoding", "cfi_encoding"),
    attr("cold", &[Word], BODIES.and(&[ForeignFn, Closure]), REST),
    attr(
        "collapse_debuginfo",
        &[OneOf(&["no", "external", "yes"])],
        Forms::of(&[Macro]),
        Forms::NONE,
    )
    .single(),
    unstable("compiler_builtins", "compiler_builtins"),
    unstable("const_continue", "loop_match"),
    unstable("coroutine", "coroutines"),
    unstable("coverage", "coverage_attribute"),
    attr("crate_name", &[Text], CRATE, REST),
    attr("crate_type", &[Text], CRATE, REST),
    unstable("custom_mir", "custom_mir"),
    attr(
        "debugger_visualizer",
        &[Keys(&["natvis_file", "gdb_script_file"])],
        Forms::of(&[Module, Crate]),
        Forms::NONE,
    ),
    unstable("default_lib_allocator", "allocator_internals"),
    attr("deny", &[Lints], Forms::ALL, REST),
    attr(
        "deprecated",
        &[Word, Text, Keys(&["since", "note", "suggestion"])],
        Forms::ALL,
        REST,
    )
    .single(),
    attr("doc", &[Any], Forms::ALL, REST),
    attr("expect", &[Lints], Forms::ALL, REST),
    attr("export_name", &[Text], BODIES.and(&[Static]), OLD).needs_unsafe(),
    unstable("export_stable", "export_stable"),
    attr("feature", &[Paths], CRATE, REST),
    unstable("ffi_const", "ffi_const"),
    unstable("ffi_pure", "ffi_pure"),
    attr("forbid", &[Lints], Forms::ALL, REST),
    unstable("force_target_feature", "effective_target_features"),
    unstable("fundamental", "fundamental"),
    attr("ignore", &[Word, Text], FUNCTION, REST),
    attr(
        "inline",
        &[Word, OneOf(&["always", "never"])],
        BODIES.and(&[Closure]),
        OLD.and(&[RequiredMethod, ForeignFn, AssocConst]),
    ),
    attr("instruction_set", &[Paths], BODIES.and(&[Closure]), REST).single(),
    unstable("instrument_fn", "instrument_fn"),
    unstable("lang", "lang_items"),
    attr("link", &[Any], Forms::of(&[ExternBlock]), REST),
    attr(
        "link_name",
        &[Text],
        Forms::of(&[ForeignFn, ForeignStatic]),
        REST,
    ),
    attr(
        "link_ordinal",
        &[Any],
        Forms::of(&[ForeignFn, ForeignStatic]),
        Forms::of(&[MacroCall]),
    )
    .single(),
    attr("link_section", &[Text], BODIES.and(&[Static]), REST).needs_unsafe(),
    unstable("linkage", "linkage"),
    unstable("loop_match", "loop_match"),
    attr("macro_escape", &[Any], Forms::of(&[Module]), REST),
    attr(
        "macro_export",
        &[Word, OneOf(&["local_inner_macros"])],
        Forms::of(&[Macro]),
        REST.but(&[Crate]),
    ),
    attr(
        "macro_use",
        &[Word, Paths],
        Forms::of(&[Module, ExternCrate]),
        REST,
    ),
    unstable("marker", "marker_trait_attr"),
    unstable("may_dangle", "dropck_eyepatch"),
    unstable("move_size_limit", "large_assignments"),
    unstable("must_not_suspend", "must_not_suspend"),
    attr("must_use", &[Word, Text], Forms::ALL, REST),
    attr("naked", &[Word], BODIES, Forms::of(&[MacroCall])).needs_unsafe(),
    unstable("needs_allocator", "allocator_internals"),
    unstable("needs_panic_runtime", "needs_panic_runtime"),
    attr("no_builtins", &[Word], CRATE, REST),
    unstable("no_core", "no_core"),
    attr(
        "no_implicit_prelude",
        &[Word],
        Forms::of(&[Module, Crate]),
        REST,
    ),
    attr(
        "no_link",
        &[Word],
        Forms::of(&[ExternCrate]),
        OLD.but(&[MacroCall]),
    ),
    attr("no_main", &[Word], CRATE, REST),
    attr(
        "no_mangle",
        &[Word],
        Forms::of(&[Fn, Static, Method, ImplMethod]),
        REST.but(&[Closure, Const]),
    )
    .needs_unsafe(),
    attr("no_std", &[Word], CRATE, REST),
    attr(
        "non_exhaustive",
        &[Word],
        Forms::of(&[Struct, Enum, Variant]),
        OLD,
    ),
    unstable("optimize", "optimize_attribute"),
    attr("panic_handler", &[Word], FUNCTION, Forms::NONE).single(),
    unstable("panic_runtime", "panic_runtime"),
    unstable("patchable_function_entry", "patchable_function_entry"),
    attr("path", &[Text], Forms::of(&[Module]), REST.but(&[Crate])),
    unstable("pattern_complexity_limit", "rustc_attrs"),
    unstable("pin_v2", "pin_ergonomics"),
    unstable("prelude_import", "prelude_import"),
    attr("proc_macro", &[Word], FUNCTION, Forms::NONE).single(),
    attr("proc_macro_attribute", &[Word], FUNCTION, Forms::NONE).single(),
    attr("proc_macro_derive", &[Derived], FUNCTION, Forms::NONE).single(),
    unstable("profiler_runtime", "profiler_runtime"),
    attr("recursion_limit", &[Text], CRATE, REST),
    unstable("reexport_test_harness_main", "custom_test_frameworks"),
    unstable("register_attribute_tool", "register_tool"),
    unstable("register_lint_tool", "register_tool"),
    unstable("register_tool", "register_tool"),
    attr(
        "repr",
        &[Any],
        Forms::of(&[Struct, Enum, Union]),
        Forms::NONE,
    ),
    unstable("sanitize", "sanitize"),
    attr(
        "should_panic",
        &[Word, Text, Keys(&["expected"])],
        FUNCTION,
        REST,
    ),
    unstable("stable", "staged_api"),
    attr(
        "target_feature",
        &[Pairs("enable")],
        BODIES,
        OLD.and(&[Statement]),
    ),
    unstable("test_runner", "custom_test_frameworks"),
    unstable("thread_local", "thread_local"),
    attr(
        "track_caller",
        &[Word],
        BODIES.and(&[RequiredMethod, ForeignFn, Closure]),
        OLD,
    ),
    attr("type_length_limit", &[Text], CRATE, REST),
    unstable("unstable", "staged_api"),
    unstable("unstable_feature_bound", "staged_api"),
    unstable("unstable_removed", "staged_api"),
    attr(
        "used",
        &[Word, OneOf(&["compiler", "linker"])],
        Forms::of(&[Static]),
        Forms::of(&[MacroCall]),
    ),
    attr("warn", &[Lints], Forms::ALL, REST),
    attr("windows_subsystem", &[Text], CRATE, REST),
];

/// The attribute with this name.
pub fn find(name: &str) -> Option<&'static Builtin> {
    let index = BUILTIN.binary_search_by(|b| b.name.cmp(name)).ok()?;
    Some(&BUILTIN[index])
}

/// The attributes that parameters of functions can have (Reference,
/// `items.fn.param-attributes`).
const OF_PARAMS: &[&str] = &[
    "allow", "cfg", "cfg_attr", "deny", "expect", "forbid", "warn",
];

/// The tools whose attributes are paths that begin with their names (Reference,
/// `attributes.tool`).
pub const TOOLS: &[&str] = &["clippy", "diagnostic", "miri", "rust_analyzer", "rustfmt"];

/// The error for a lint of a tool that there is not.
fn unknown_tool(lint: &[String]) -> Option<String> {
    let [tool, _, ..] = lint else {
        return None;
    };
    let is_known = TOOLS.contains(&&**tool) || matches!(&**tool, "rustc" | "rustdoc");
    let lint = lint.join("::");
    (!is_known).then(|| format!("unknown tool name `{tool}` found in scoped lint: `{lint}`"))
}

impl Builtin {
    fn is_for_lints(&self) -> bool {
        matches!(self.inputs, [Lints])
    }

    /// The first unstable part of the language in the attribute on `form`, and its place.
    fn unstable_part(&self, attr: &Attr, form: Form) -> Option<(Unstable, Span)> {
        let of_word = |word: &str| match (self.name, word) {
            ("repr", "simd") => Some(Unstable::ReprSimd),
            ("repr", "transparent") if form == Union => Some(Unstable::TransparentUnion),
            ("link", "cfg") => Some(Unstable::LinkCfg),
            ("used", _) => Some(Unstable::UsedWithArg),
            ("doc", "cfg" | "auto_cfg" | "cfg_hide") => Some(Unstable::DocCfg),
            ("doc", "masked") => Some(Unstable::DocMasked),
            ("doc", "notable_trait") => Some(Unstable::DocNotableTrait),
            ("doc", "keyword" | "attribute" | "fake_variadic" | "search_unbox" | "rust_logo") => {
                Some(Unstable::DocForLibrary)
            }
            _ => None,
        };
        let is_llvm = |text: &str| self.name == "link_name" && text.starts_with("llvm.");
        if attr.args.text().is_some_and(is_llvm) {
            return Some((Unstable::LlvmIntrinsic, attr.span));
        }
        attr.args.metas().find_map(|meta| match &meta.path[..] {
            [word] => of_word(word).map(|part| (part, meta.span)),
            _ => None,
        })
    }

    /// Reports what is wrong with `attrs[index]`, which is this attribute, on `form`. `has`
    /// tells whether the crate turns on an unstable feature.
    pub fn check(
        &self,
        attrs: &[Attr],
        index: usize,
        form: Form,
        has: impl core::ops::Fn(&str) -> bool,
    ) -> Result<(), RustError> {
        let (attr, name) = (&attrs[index], self.name);
        let error = |message: String| Err(RustError::new(Phase::Parse, attr.span, message));
        if self.feature.is_some_and(|feature| !has(feature)) {
            return error(format!("the `{name}` attribute is an experimental feature"));
        }
        if matches!(attr.args, AttrArgs::Value(MetaValue::Expr)) {
            return error("attribute value must be a literal".into());
        }
        let part = self.unstable_part(attr, form);
        if let Some((part, span)) = part.filter(|(part, _)| !part.is_on(&has)) {
            return Err(RustError::new(Phase::Parse, span, part.message()));
        }
        if form == Param && !OF_PARAMS.contains(&name) {
            let list = OF_PARAMS.join(", ").replace("forbid, ", "forbid, and ");
            return error(format!(
                "{list} are the only allowed built-in attributes in function parameters"
            ));
        }
        if name == "macro_use" && form == Module && !Word.accepts(&attr.args) {
            return error("arguments to `macro_use` are not allowed here".into());
        }
        if matches!(name, "export_name" | "link_name" | "link_section")
            && attr.args.text().is_some_and(|text| text.contains('\0'))
        {
            return error(format!("`{name}` may not contain null characters"));
        }
        if matches!(name, "export_name" | "link_name")
            && attr.args.text().is_some_and(str::is_empty)
        {
            return error(format!("`{name}` may not be empty"));
        }
        if self.is_for_lints()
            && let Some(tool) = attr.args.metas().find_map(|m| unknown_tool(&m.path))
        {
            return error(tool);
        }
        if !self.inputs.iter().any(|input| input.accepts(&attr.args)) {
            return error(format!("malformed `{name}` attribute input"));
        }
        if !self.on.has(form) && !self.ignored.has(form) {
            let forms = form.plural();
            return error(format!("the `{name}` attribute cannot be used on {forms}"));
        }
        let is_same = |other: &Attr| matches!(&other.path[..], [other] if other == name);
        if self.is_single && attrs[..index].iter().any(is_same) {
            return error(format!("multiple `{name}` attributes"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{BUILTIN, Form, find};

    #[test]
    fn the_table_is_sorted() {
        for pair in BUILTIN.windows(2) {
            assert!(pair[0].name < pair[1].name, "{}", pair[1].name);
        }
        assert!(BUILTIN.iter().all(|b| find(b.name).is_some()));
        assert!(find("derive").is_none() && find("rustfmt").is_none());
    }

    #[test]
    fn a_form_has_a_bit_of_its_own() {
        assert!((Form::FieldValue as u32) < u64::BITS);
    }
}
