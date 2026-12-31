//! What a program can write to get a value of the type that it needs from one that it has. Errors
//! say it in a note.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::body::{Checker, Wanted};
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

    /// How to make a number of the type `to` of one of the type `from`, which is another one.
    fn number_conversion(&mut self, to: Ty, from: Ty) -> String {
        let shown = self.show(to);
        let trait_id = self.sema.core_trait_id("convert", "From");
        let goal = trait_id.map(|id| self.trait_goal(id, alloc::vec![to, from]));
        if goal.is_some_and(|goal| self.holds(&goal, 0) == Holds::Yes) {
            return format!("`{shown}::from(...)` converts the number");
        }
        match (self.class(to), self.class(from)) {
            (Class::Float, _) => format!("`as {shown}` converts to the nearest number"),
            (_, Class::Float) => format!("`as {shown}` converts the number without its fraction"),
            _ => format!(
                "`try_into()` converts a number that fits, and `as {shown}` drops what does not fit"
            ),
        }
    }

    /// How to get a value of the type `expected` from one of the type `found`.
    pub(super) fn conversion(&mut self, expected: Ty, found: Ty) -> Option<String> {
        let (expected, found) = (self.resolve(expected), self.resolve(found));
        let say = |text: &str| Some(String::from(text));
        let is_string = matches!(self.kind(expected), TyKind::Adt(..));
        if self.wanted == Wanted::Pattern {
            let is_text = self.is_text(expected) && self.is_text(found);
            return say("`as_str()` gives the text of a `String` to match")
                .filter(|_| is_text && is_string);
        }
        if self.cx.is_future(found) {
            return say(OF_FUTURE);
        }
        let is_literal = self.sema.sources.begins_with(self.span, '"');
        match (self.class(expected), self.class(found)) {
            (Class::Float, Class::IntLiteral) => {
                return say("a floating-point number has a point: `1.0`");
            }
            (Class::Int | Class::Float, Class::Int | Class::Float) => {
                return Some(self.number_conversion(expected, found));
            }
            (Class::Int | Class::Float | Class::IntLiteral | Class::FloatLiteral, Class::Text) => {
                return say("`parse()` reads a number from a string").filter(|_| !is_literal);
            }
            (Class::Text, Class::Text | Class::Char | Class::Int | Class::Float) if is_string => {
                return say("`to_string()` makes a `String` of the value");
            }
            (Class::Char, Class::Text) => {
                return say("a `char` has single quotes: `'a'`").filter(|_| is_literal);
            }
            _ => {}
        }
        let is_result = self.results.contains(&self.span);
        if let TyKind::Ref(mutable, inner) = self.kind(expected) {
            if self.wanted == Wanted::Assigned && mutable && self.becomes(found, inner) {
                return say("`*... = ...` changes the value that the reference points to");
            }
            let borrowed = self.sema.tys.mk(TyKind::Ref(mutable, found));
            // A result cannot borrow from what ends with the function.
            if !is_result && self.wanted == Wanted::Value && self.becomes(borrowed, expected) {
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
        let makers = self.makers(expected, found);
        let is_unit = found == self.sema.tys.unit;
        match (&makers[..], is_result && is_unit) {
            ([], _) => None,
            (&[maker], true) => Some(format!("the function can end with `{maker}(())`")),
            (&[maker], false) => Some(format!("consider wrapping the value: `{maker}(...)`")),
            (makers, _) => {
                let makers = makers.iter().map(|m| format!("`{m}(...)`"));
                let makers: Vec<String> = makers.collect();
                Some(format!(
                    "consider wrapping the value: {}",
                    makers.join(" or ")
                ))
            }
        }
    }

    /// The functions that make a value of the type `expected` around one of the type `found`.
    fn makers(&mut self, expected: Ty, found: Ty) -> Vec<&'static str> {
        let Some((name, args)) = self.library_type(expected) else {
            return Vec::new();
        };
        let of: &[&'static str] = match &*name {
            "Option" => &["Some"],
            "Result" => &["Ok", "Err"],
            "Box" => &["Box::new"],
            _ => return Vec::new(),
        };
        if let (["Box::new"], TyKind::Adt(id, _)) = (of, self.kind(expected)) {
            let mut args = args.to_vec();
            args[0] = Arg::Ty(found);
            let boxed = self.sema.tys.mk(TyKind::Adt(id, args.into()));
            return Vec::from(of)
                .into_iter()
                .filter(|_| self.becomes(boxed, expected))
                .collect();
        }
        let of = of.iter().zip(args.iter());
        let fits = of.filter(|(_, arg)| arg.ty().is_some_and(|t| self.becomes(found, t)));
        fits.map(|(maker, _)| *maker).collect()
    }
}
