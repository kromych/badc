//! The entry of the program that `--test` makes of a crate.

use super::derive::{call_expr, path_expr, ref_expr};
use super::generics::GenericFnId;
use super::resolve::is_test_attr;
use super::scope::{Reach, ValueName};
use super::typeck::defs::{Def, Res};
use super::*;
use crate::rust::names;

/// A function with `#[test]`, as its attributes describe it.
#[derive(Debug, Clone)]
pub(crate) struct TestCase {
    /// The path of the function in the crate.
    name: String,
    ignore: Mark,
    should_panic: Mark,
}

/// Whether a test has an attribute, and the text that the attribute has.
#[derive(Debug, Clone)]
enum Mark {
    No,
    Yes,
    Text(String),
}

impl Mark {
    /// `#[name]`, `#[name = "text"]`, or `#[name(key = "text")]`.
    fn of(attrs: &[Attr], name: &str, key: &str) -> Mark {
        let Some(attr) = attrs.iter().find(|a| a.path == [name]) else {
            return Mark::No;
        };
        let text = match &attr.args {
            AttrArgs::EqStr(text) => Some(text),
            AttrArgs::List(list) => list.iter().find_map(|m| match m {
                AttrMeta::NameValue { key: k, val } if k == key => Some(val),
                _ => None,
            }),
            _ => None,
        };
        text.map_or(Mark::Yes, |text| Mark::Text(text.clone()))
    }

    /// The value of the enum `ty` of the library, which has a variant for each case.
    fn value(&self, ty: &str, with_text: &str) -> Expr {
        let variant = |name: &str| path_expr(&["core", "$testing", ty, name]);
        match self {
            Mark::No => variant("No"),
            Mark::Yes => variant("Yes"),
            Mark::Text(text) => call_expr(variant(with_text), vec![text_expr(text)]),
        }
    }
}

fn text_expr(text: &str) -> Expr {
    Expr {
        kind: ExprKind::StrLit(String::from(text)),
        span: Span::default(),
    }
}

/// `|| body`
fn closure(body: Expr) -> Expr {
    let span = body.span;
    let kind = ExprKind::Closure(Rc::new(ClosureExpr {
        attrs: Default::default(),
        is_move: false,
        params: Default::default(),
        ret: None,
        body,
    }));
    Expr { kind, span }
}

impl Sema {
    /// The test that the function `f` of the module `mod_id` is, if it is one. A block has none.
    pub(super) fn test_case(&self, mod_id: usize, f: &FnDecl, attrs: &[Attr]) -> Option<TestCase> {
        let module = &self.modules[mod_id];
        if !is_test_attr(attrs) || module.is_transparent_scope {
            return None;
        }
        Some(TestCase {
            name: match module.path_prefix.as_str() {
                "" => f.name.clone(),
                prefix => format!("{prefix}::{}", f.name),
            },
            ignore: Mark::of(attrs, "ignore", "reason"),
            should_panic: Mark::of(attrs, "should_panic", "expected"),
        })
    }

    /// Makes the entry, which gives the tests to the library.
    pub(super) fn declare_test_main(&mut self, mut tests: Vec<(GenericFnId, TestCase)>) -> Res<()> {
        tests.sort_by(|(_, a), (_, b)| a.name.cmp(&b.name));
        let mut list = Vec::with_capacity(tests.len());
        for (i, (f, test)) in tests.into_iter().enumerate() {
            let decl = &self.generic_fns[f.0 as usize].decl;
            let span = decl.name_span;
            let error = |message: &str| Err(RustError::new(Phase::Sema, span, message));
            if !decl.params.is_empty() {
                return error("functions used as tests can not have any arguments");
            }
            if !decl.generics.is_empty() {
                let what = "functions used as tests can not have any non-lifetime generic";
                return error(&format!("{what} parameters"));
            }
            if !matches!(test.should_panic, Mark::No) && decl.ret.is_some() {
                return error("functions using `#[should_panic]` must return `()`");
            }
            self.check_termination(f)?;
            // A name for the function that the root of the crate can use.
            let name = format!("$test:{i}");
            self.declare_name(0, &name, ValueName::Fn(Def::Free(f)), Reach::Module(0));
            let mut call = call_expr(path_expr(&["crate", &name]), Vec::new());
            call.span = span;
            let report = path_expr(&["core", "process", "Termination", "report"]);
            let location = self.sources.place(span).unwrap_or_default();
            let fields = [
                ("name", text_expr(&test.name)),
                ("location", text_expr(&location)),
                ("ignore", test.ignore.value("Ignore", "Because")),
                (
                    "should_panic",
                    test.should_panic.value("ShouldPanic", "With"),
                ),
                ("run", closure(call_expr(report, vec![call]))),
            ];
            list.push(Expr {
                kind: ExprKind::StructLit(Box::new(StructLitExpr {
                    path: names::library(&["$testing", "Test"]),
                    ty_args: GenericArgs::EMPTY,
                    fields: fields
                        .map(|(name, value)| (String::from(name), value))
                        .into(),
                    base: None,
                    has_rest: false,
                })),
                span,
            });
        }
        let list = Expr {
            kind: ExprKind::Array(list),
            span: Span::default(),
        };
        let run = call_expr(
            path_expr(&["core", "$testing", "main"]),
            vec![ref_expr(list)],
        );
        self.entry_fn = Some(self.started(0, String::from("$tests"), closure(run))?);
        Ok(())
    }
}
