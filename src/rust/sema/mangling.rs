//! The symbols of the public items of a library: their paths in the v0 format of rustc, which
//! debuggers and binary utilities can read. The crate has no disambiguator: like `rustc` without
//! `-C metadata`, two objects for crates of one name cannot be linked into one program.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::typeck::defs::{Def, Res};
use super::typeck::ty::{Arg, Const, DynTy, FnPtrTy, Principal, Ty, TyKind};
use super::{BlockOwner, HashMap, Sema, TraitId};
use crate::rust::ast::FnKind;
use crate::rust::call_kind::Abi;
use crate::rust::names;
use crate::rust::types::{FloatKind, IntKind};

/// The symbol of the body of an `async fn`, the first closure in the function with the symbol `f`.
pub(super) fn first_closure(f: &str) -> String {
    format!("_RNC{}0", f.strip_prefix("_R").unwrap_or(f))
}

/// The item `name` of what has the path `outer`. The namespace is `t` for modules and types, and
/// `v` for what has a value.
fn nested(namespace: char, outer: &str, name: &str) -> String {
    format!("N{namespace}{outer}{}", identifier(name))
}

fn identifier(name: &str) -> String {
    let name = names::spelled(names::written(name));
    let is_plain = |c: char| !c.is_ascii() || c.is_ascii_alphanumeric() || c == '_';
    let name = name.replace(|c: char| !is_plain(c), "_");
    let (mark, name) = match name.is_ascii() {
        true => ("", name),
        false => ("u", punycode(&name)),
    };
    let is_joined = |c: char| c.is_ascii_digit() || c == '_';
    let gap = if name.starts_with(is_joined) { "_" } else { "" };
    format!("{mark}{}{gap}{name}", name.len())
}

/// The Punycode of `name` (RFC 3492) with `_` as the delimiter.
fn punycode(name: &str) -> String {
    const BASE: u32 = 36;
    let digit = |d: u32| char::from(if d < 26 { b'a' } else { b'0' - 26 } + d as u8);
    let chars: Vec<u32> = name.chars().map(u32::from).collect();
    let mut out: String = name.chars().filter(char::is_ascii).collect();
    let basic = out.len() as u32;
    if basic > 0 {
        out.push('_');
    }
    let (mut code, mut delta, mut bias, mut done) = (128, 0, 72, basic);
    while let Some(&next) = chars.iter().filter(|&&c| c >= code).min() {
        delta += (next - code) * (done + 1);
        code = next;
        for &c in &chars {
            delta += u32::from(c < code);
            if c != code {
                continue;
            }
            let (mut rest, mut k) = (delta, BASE);
            loop {
                let limit = k.saturating_sub(bias).clamp(1, 26);
                if rest < limit {
                    break;
                }
                out.push(digit(limit + (rest - limit) % (BASE - limit)));
                rest = (rest - limit) / (BASE - limit);
                k += BASE;
            }
            out.push(digit(rest));
            done += 1;
            // The adaptation of the bias, section 6.1.
            delta /= if done == basic + 1 { 700 } else { 2 };
            delta += delta / done;
            let mut steps = 0;
            while delta > (BASE - 1) * 26 / 2 {
                delta /= BASE - 1;
                steps += BASE;
            }
            bias = steps + BASE * delta / (delta + 38);
            delta = 0;
        }
        (code, delta) = (code + 1, delta + 1);
    }
    out
}

/// Which of the things with one path it is. The first has nothing.
fn disambiguator(number: usize) -> String {
    let Some(mut rest) = number.checked_sub(2) else {
        return String::from(["", "s_"][number]);
    };
    const DIGITS: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut digits = Vec::new();
    loop {
        digits.push(DIGITS[rest % 62] as char);
        rest /= 62;
        if rest == 0 {
            break;
        }
    }
    format!("s{}_", digits.iter().rev().collect::<String>())
}

fn of_int(kind: IntKind) -> char {
    match kind {
        IntKind::I8 => 'a',
        IntKind::I16 => 's',
        IntKind::I32 => 'l',
        IntKind::I64 => 'x',
        IntKind::I128 => 'n',
        IntKind::Isize => 'i',
        IntKind::U8 => 'h',
        IntKind::U16 => 't',
        IntKind::U32 => 'm',
        IntKind::U64 => 'y',
        IntKind::U128 => 'o',
        IntKind::Usize => 'j',
    }
}

fn value(c: Const) -> String {
    match c {
        Const::Value(n) if n < 0 => format!("n{:x}_", n.unsigned_abs()),
        Const::Value(n) => format!("{n:x}_"),
        _ => String::from("p"),
    }
}

/// The path that is `text` in the source, of something in the namespace.
fn written_path(namespace: char, text: &str) -> String {
    let mut segments = text.split("::").peekable();
    let root = segments.next().unwrap_or_default();
    let mut path = format!("C{}", identifier(root));
    while let Some(name) = segments.next() {
        let of = if segments.peek().is_some() {
            't'
        } else {
            namespace
        };
        path = nested(of, &path, name);
    }
    path
}

/// Gives items their symbols.
pub(super) struct Mangler {
    /// The disambiguators of the impls of the crate: each module has its own numbers.
    inherent: HashMap<usize, String>,
    of_traits: HashMap<usize, String>,
}

impl Mangler {
    pub fn new(sema: &Sema) -> Self {
        let numbered = |modules: &mut dyn Iterator<Item = usize>| {
            let mut counts: HashMap<String, usize> = HashMap::default();
            let own = modules.enumerate();
            let own = own.filter(|&(_, m)| sema.modules[m].crate_root == 0);
            let numbered = own.map(|(i, m)| {
                let count = counts.entry(sema.mangled_scope(m)).or_default();
                *count += 1;
                (i, disambiguator(*count - 1))
            });
            numbered.collect()
        };
        Self {
            inherent: numbered(&mut sema.generic_impls.iter().map(|i| i.mod_id)),
            of_traits: numbered(&mut sema.trait_impls.iter().map(|i| i.mod_id)),
        }
    }

    /// The symbol of the function or static `def`, which has no type parameters.
    pub fn symbol(&self, sema: &mut Sema, def: Def) -> Res<String> {
        let name = sema.item_name(def).0;
        let number = |of: &HashMap<usize, String>, i| of.get(&i).cloned().unwrap_or_default();
        let outer = match def {
            Def::Inherent(i, _) => {
                let info = sema.inherent_impl(i)?;
                let scope = sema.mangled_scope(sema.generic_impls[i].mod_id);
                let ty = sema.concrete(info.self_ty)?;
                let ty = sema.mangled_type(ty)?;
                format!("M{}{scope}{ty}", number(&self.inherent, i))
            }
            Def::ImplItem(i, _) => {
                let info = sema.trait_impl(i)?;
                let scope = sema.mangled_scope(sema.trait_impls[i].mod_id);
                let ty = sema.concrete(info.self_ty)?;
                let ty = sema.mangled_type(ty)?;
                let of = match &info.trait_ref {
                    Some(of) => {
                        let args = sema.concrete_args(&of.args)?;
                        sema.mangled_trait(of.trait_id, &args)?
                    }
                    None => String::new(),
                };
                format!("X{}{scope}{ty}{of}", number(&self.of_traits, i))
            }
            _ => sema.mangled_scope(sema.module_of_item(def).unwrap_or_default()),
        };
        Ok(format!("_R{}", nested('v', &outer, &name)))
    }
}

impl Sema {
    /// The module `mod_id`, or what has the block that is this scope.
    fn mangled_scope(&self, mod_id: usize) -> String {
        let module = &self.modules[mod_id];
        let Some(parent) = module.parent else {
            return format!("C{}", identifier(&self.crate_of(mod_id).name));
        };
        let outer = self.mangled_scope(parent);
        match &module.owner {
            BlockOwner::Item(name) => nested('v', &outer, name),
            BlockOwner::Method { ty, name, .. } => nested('v', &nested('t', &outer, ty), name),
            BlockOwner::Nothing if module.is_transparent_scope => outer,
            BlockOwner::Nothing => {
                let own = module.path_prefix.rsplit("::").next();
                nested('t', &outer, own.unwrap_or_default())
            }
        }
    }

    /// The type or trait `name` of the module `mod_id`.
    fn mangled_path(&self, mod_id: usize, name: &str) -> String {
        match self.is_library(self.crate_of(mod_id)) {
            true => written_path('t', &self.item_path(mod_id, name)),
            false => nested('t', &self.mangled_scope(mod_id), name),
        }
    }

    fn mangled_types(&mut self, types: &[Ty]) -> Res<String> {
        types.iter().map(|&ty| self.mangled_type(ty)).collect()
    }

    /// The path with arguments, each of which has the type in `consts` if it is a constant.
    fn with_args(&mut self, path: String, args: &[Arg], consts: &[Option<Ty>]) -> Res<String> {
        if args.is_empty() {
            return Ok(path);
        }
        let mut all = format!("I{path}");
        for (arg, ty) in args.iter().zip(consts) {
            all += &match (arg, ty) {
                (Arg::Ty(ty), _) => self.mangled_type(*ty)?,
                (Arg::Const(c @ Const::Value(_)), Some(ty)) => {
                    format!("K{}{}", self.mangled_type(*ty)?, value(*c))
                }
                (Arg::Const(_), _) => String::from("Kp"),
            };
        }
        Ok(all + "E")
    }

    /// The trait `id` with arguments, whose first one is `Self`.
    fn mangled_trait(&mut self, id: TraitId, args: &[Arg]) -> Res<String> {
        let info = self.trait_info(id)?;
        let of = &self.traits[id.0 as usize];
        let (path, decl) = (
            self.mangled_path(of.mod_id, &of.decl.name),
            Rc::clone(&of.decl),
        );
        let args = self.shown_args((&decl.generics, &info.scope), args, 1)?;
        let consts = info.generics.params.iter().map(|p| p.const_ty()).skip(1);
        self.with_args(path, args, &consts.collect::<Vec<_>>())
    }

    fn mangled_type(&mut self, ty: Ty) -> Res<String> {
        let one = |c: char| String::from(c);
        Ok(match self.tys.kind(ty).clone() {
            TyKind::Never => one('z'),
            TyKind::Bool => one('b'),
            TyKind::Char => one('c'),
            TyKind::Int(kind) => one(of_int(kind)),
            TyKind::Float(FloatKind::F32) => one('f'),
            TyKind::Float(FloatKind::F64) => one('d'),
            TyKind::Str => one('e'),
            TyKind::Slice(t) => format!("S{}", self.mangled_type(t)?),
            TyKind::Array(t, len) => format!("A{}j{}", self.mangled_type(t)?, value(len)),
            TyKind::Ptr(is_mut, t) => {
                let mark = if is_mut { 'O' } else { 'P' };
                format!("{mark}{}", self.mangled_type(t)?)
            }
            TyKind::Ref(is_mut, t) => {
                let mark = if is_mut { 'Q' } else { 'R' };
                format!("{mark}{}", self.mangled_type(t)?)
            }
            TyKind::Tuple(types) if types.is_empty() => one('u'),
            TyKind::Tuple(types) => format!("T{}E", self.mangled_types(&types)?),
            TyKind::FnPtr(f) => self.mangled_pointer(&f)?,
            TyKind::Adt(id, args) => {
                let decl = self.adt_decl(id)?;
                let path = self.mangled_path(decl.mod_id, &decl.name);
                let scope = self.decl_scope(id, &decl)?;
                let args = self.shown_args((&decl.generics, &scope), &args, 0)?;
                let consts = scope.generics.params.iter().map(|p| p.const_ty());
                self.with_args(path, args, &consts.collect::<Vec<_>>())?
            }
            TyKind::Dyn(d) => self.mangled_object(&d)?,
            // No header of an impl without parameters can name another one.
            _ => one('p'),
        })
    }

    fn mangled_pointer(&mut self, f: &FnPtrTy) -> Res<String> {
        let safety = if f.call.is_unsafe { "U" } else { "" };
        let abi = match f.call.abi {
            Abi::RUST => String::new(),
            Abi::C => String::from("KC"),
            abi => format!("K{}", identifier(abi.name())),
        };
        let params = self.mangled_types(&f.params)?;
        let more = if f.call.is_variadic { "v" } else { "" };
        let ret = self.mangled_type(f.ret)?;
        Ok(format!("F{safety}{abi}{params}{more}E{ret}"))
    }

    /// An object type, whose lifetime is not stated.
    fn mangled_object(&mut self, d: &DynTy) -> Res<String> {
        let mut all = match &d.principal {
            Principal::Trait(id, args) => {
                // `Self` is no argument of the object type.
                let args = core::iter::once(Arg::Ty(self.tys.unit)).chain(args.iter().copied());
                self.mangled_trait(*id, &args.collect::<Vec<_>>())?
            }
            Principal::Fn(kind, params, ret) => {
                let path = match kind {
                    FnKind::Fn => "core::ops::function::Fn",
                    FnKind::FnMut => "core::ops::function::FnMut",
                    FnKind::FnOnce => "core::ops::function::FnOnce",
                };
                let (path, params) = (written_path('t', path), self.mangled_types(params)?);
                format!("I{path}T{params}EEp6Output{}", self.mangled_type(*ret)?)
            }
            Principal::None => String::new(),
        };
        for &(name, ty) in &d.assocs {
            all += &format!("p{}", identifier(self.tys.name(name)));
            all += &self.mangled_type(ty)?;
        }
        for &auto in &d.autos {
            let of = &self.traits[auto.0 as usize];
            all += &self.mangled_path(of.mod_id, &of.decl.name);
        }
        Ok(format!("D{all}EL_"))
    }
}

#[cfg(test)]
mod tests {
    use super::{disambiguator, identifier};

    /// The last two are examples of RFC 3492, section 7.1.
    #[test]
    fn identifiers_are_ascii() {
        let all = [
            ("largest", "7largest"),
            ("_start", "6__start"),
            ("gr\u{f6}\u{df}e", "u9gre_6ka8i"),
            ("\u{df}", "u3zca"),
            (
                "Maji\u{3067}Koi\u{3059}\u{308b}5\u{79d2}\u{524d}",
                "u26MajiKoi5_783gue6qz075azm5e",
            ),
            (
                "\u{43f}\u{43e}\u{447}\u{435}\u{43c}\u{443}\u{436}\u{435}\u{43e}\u{43d}\
                 \u{438}\u{43d}\u{435}\u{433}\u{43e}\u{432}\u{43e}\u{440}\u{44f}\u{442}\u{43f}\u{43e}\u{440}\u{443}\u{441}\u{441}\u{43a}\u{438}",
                "u32b1abfaaepdrnnbgefbadotcwatmq2g4l",
            ),
        ];
        for (name, mangled) in all {
            assert_eq!(identifier(name), mangled);
        }
    }

    #[test]
    fn disambiguators_count_in_base_62() {
        let all = [0, 1, 2, 11, 12, 37, 38, 63, 64].map(disambiguator);
        assert_eq!(
            all,
            ["", "s_", "s0_", "s9_", "sa_", "sz_", "sA_", "sZ_", "s10_"]
        );
    }
}
