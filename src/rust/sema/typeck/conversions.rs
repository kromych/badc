//! What a program can write to get a value of the type that it needs from one that it has. Errors
//! say it in a note.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;

use super::body::Checker;
use super::capture::is_copy;
use super::infer::VarKind;
use super::select::Holds;
use super::ty::*;
use crate::rust::span::Origin;
use crate::rust::types::{FloatKind, IntKind};

/// The note of an error about a future where the program needs its value.
pub(super) const OF_FUTURE: &str = "`.await` gives the value of a future";

/// What a type is for the conversions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Int,
    Float,
    /// The type of an integer literal that nothing tells yet.
    IntLiteral,
    FloatLiteral,
    Char,
    /// `String`, or a reference to `str`.
    Text,
    Other,
}

impl Checker<'_> {
    /// The name and the arguments of a type that the library declares.
    pub(super) fn library_type(&mut self, ty: Ty) -> Option<(String, Args)> {
        let TyKind::Adt(id, args) = self.kind(ty) else {
            return None;
        };
        let decl = self.sema.adt_decl(id).ok()?;
        let is_library = self.sema.sources.origin(decl.span) == Origin::Library;
        is_library.then(|| (decl.name.clone(), Rc::clone(&args)))
    }

    /// The type of the values in an `Option` or a `Result`, and its name.
    pub(super) fn wrapped(&mut self, ty: Ty) -> Option<(String, Ty)> {
        let (name, args) = self.library_type(ty)?;
        let is_it = ["Option", "Result"].contains(&&*name);
        is_it.then_some((name, args.first()?.ty()?))
    }

    fn class(&mut self, ty: Ty) -> Class {
        match self.kind(ty) {
            TyKind::Int(_) => Class::Int,
            TyKind::Float(_) => Class::Float,
            TyKind::Char => Class::Char,
            TyKind::Var(_) => match self.cx.infer.var_kind(&self.cx.sema.tys, ty) {
                Some(VarKind::Int) => Class::IntLiteral,
                Some(VarKind::Float) => Class::FloatLiteral,
                _ => Class::Other,
            },
            TyKind::Ref(_, t) if matches!(self.kind(t), TyKind::Str) => Class::Text,
            _ => match self.library_type(ty) {
                Some((name, _)) if name == "String" => Class::Text,
                _ => Class::Other,
            },
        }
    }

    /// Whether `ty` is `String` or `&str`.
    pub(super) fn is_text(&mut self, ty: Ty) -> bool {
        self.class(ty) == Class::Text
    }

    /// The type that the literal with the open type `ty` has if nothing tells another one.
    pub(super) fn default_of_literal(&mut self, ty: Ty) -> Option<Ty> {
        let ty = self.resolve(ty);
        match self.class(ty) {
            Class::IntLiteral => Some(self.sema.tys.mk(TyKind::Int(IntKind::I32))),
            Class::FloatLiteral => Some(self.sema.tys.mk(TyKind::Float(FloatKind::F64))),
            _ => None,
        }
    }

    /// Whether a value of the type `from` can be used as one of the type `to`.
    fn becomes(&mut self, from: Ty, to: Ty) -> bool {
        self.probe(|s| s.try_coerce(from, to).is_some())
    }

    /// How to get a value of the type `expected` from one of the type `found`.
    pub(super) fn conversion(&mut self, expected: Ty, found: Ty) -> Option<String> {
        let (expected, found) = (self.resolve(expected), self.resolve(found));
        let say = |text: &str| Some(String::from(text));
        if self.cx.is_future(found) {
            return say(OF_FUTURE);
        }
        let is_string = matches!(self.kind(expected), TyKind::Adt(..));
        match (self.class(expected), self.class(found)) {
            (Class::Float, Class::IntLiteral) => {
                return say("a floating-point number has a point: `1.0`");
            }
            (Class::Int | Class::Float, Class::Int | Class::Float | Class::FloatLiteral) => {
                let to = self.show(expected);
                return Some(format!("`as {to}` converts the number"));
            }
            (Class::Int | Class::Float | Class::IntLiteral | Class::FloatLiteral, Class::Text) => {
                return say("`parse()` reads a number from a string");
            }
            (Class::Text, Class::Text | Class::Char | Class::Int | Class::Float) if is_string => {
                return say("`to_string()` makes a `String` of the value");
            }
            (Class::Char, Class::Text) => {
                return say("a `char` has single quotes: `'a'`");
            }
            _ => {}
        }
        if let TyKind::Ref(mutable, _) = self.kind(expected) {
            let borrowed = self.sema.tys.mk(TyKind::Ref(mutable, found));
            if self.becomes(borrowed, expected) {
                let how = if mutable { "&mut " } else { "&" };
                return Some(format!("consider borrowing the value: `{how}...`"));
            }
        }
        if let TyKind::Ref(_, inner) = self.kind(found)
            && self.becomes(inner, expected)
        {
            if is_copy(&mut self.cx, inner) {
                return say("consider dereferencing the value: `*...`");
            }
            let clone = self.sema.core_trait_id("clone", "Clone")?;
            let goal = self.trait_goal(clone, alloc::vec![inner]);
            let can_clone = self.holds(&goal, 0) == Holds::Yes;
            return say("`clone()` makes a value from the reference").filter(|_| can_clone);
        }
        if let Some((name, inner)) = self.wrapped(found)
            && self.becomes(inner, expected)
        {
            return Some(format!(
                "`?`, `unwrap()`, or a pattern gets the value in the `{name}`"
            ));
        }
        let (name, args) = self.library_type(expected)?;
        let inner = args.first()?.ty()?;
        let maker = match &*name {
            "Option" => "Some",
            "Result" => "Ok",
            "Box" => "Box::new",
            _ => return None,
        };
        let fits = match name == "Box" {
            true => {
                let TyKind::Adt(id, _) = self.kind(expected) else {
                    return None;
                };
                let mut args = args.to_vec();
                args[0] = Arg::Ty(found);
                let boxed = self.sema.tys.mk(TyKind::Adt(id, args.into()));
                self.becomes(boxed, expected)
            }
            false => self.becomes(found, inner),
        };
        fits.then(|| format!("consider wrapping the value: `{maker}(...)`"))
    }
}
