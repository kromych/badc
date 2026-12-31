//! Constants and statics. Their values are computed when something asks for them.

use core::hash::Hash;

use crate::hash::{HashMap, HashSet};

use super::interpret::Objects;
use super::typeck::body::{Body, BodyDecl, BodyTypes};
use super::typeck::defs::{Def, DefId, Res, Scope, Sig};
use super::typeck::instance::{FnSource, Resolved};
use super::typeck::ty::{Arg, Args, Const, Exact, Pred, TraitRef, Ty, TyKind};
use super::value::ConstVal;
use super::*;
use crate::rust::hir::HirFn;

/// How many constants may need one another if the recursion limit of the crate does not allow
/// more. Each takes a part of the compiler's stack.
const LEAST_DEPTH: usize = 1000;

/// A value and its type.
pub(crate) type Constant = (ConstVal, TypeId);

/// A constant item of a module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ConstId(u32);

/// What is computed the first time that something asks for it.
#[derive(Debug, Clone)]
pub(crate) enum Query<T> {
    Running,
    Done(Res<T>),
}

pub(crate) type Queries<K, T> = HashMap<K, Query<T>>;

/// An expression in a type, such as the length of an array.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ExprId(u32);

struct TypeExprConst {
    value: Rc<Expr>,
    ty: TypeId,
    scope: Rc<Scope>,
}

/// The value of a constant for concrete arguments: what the lowering needs.
pub(crate) struct ValueBody {
    pub mod_id: usize,
    pub value: Rc<Expr>,
    pub types: Rc<BodyTypes>,
    pub args: Args,
    pub ty: TypeId,
    /// Where errors about the whole value are.
    pub whole: Span,
}

/// A declaration, and the module that it is in.
type Declared<D> = (usize, Rc<D>);

#[derive(Default)]
pub(crate) struct Constants {
    items: Vec<Declared<ConstDecl>>,
    statics: HashMap<GlobalId, Declared<StaticDecl>>,
    values: Queries<Exact<(Args, DefId)>, Constant>,
    exprs: Vec<Rc<TypeExprConst>>,
    expr_values: Queries<ExprId, Const>,
    /// The statics that are a part of the program, and those of them that need their value.
    used: HashSet<GlobalId>,
    waiting: Vec<GlobalId>,
    /// Statics for the values of constants that depend on a function which was being lowered.
    deferred: Vec<(GlobalId, DefId, Args)>,
    /// The functions that constants call.
    functions: HashMap<FnId, Rc<HirFn>>,
    /// The types in the expressions without a declaration that have closures, by the closures.
    pub bodies: HashMap<u32, Rc<BodyTypes>>,
    /// The statics of values to which references are constants, by size, alignment, and value.
    pub promoted: HashMap<(u64, u64, ExactInit), GlobalId>,
    /// The finished values that evaluations refer to.
    pub objects: Objects,
    /// The number of constants that are being evaluated.
    depth: usize,
    /// What is done at the moment.
    now: Now,
}

/// What functions and values are asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Now {
    #[default]
    Program,
    /// The value of a constant, or of an expression that is one.
    Constant,
    /// The first value of a static.
    Static,
}

/// A value as an argument or a length in a type.
fn in_type(value: &ConstVal, span: Span) -> Res<Const> {
    let not_int = || RustError::new(Phase::Sema, span, "the constant is not an integer");
    value.as_i128().map(Const::Value).ok_or_else(not_int)
}

impl Constants {
    pub fn declare(&mut self, mod_id: usize, decl: ConstDecl) -> ConstId {
        self.items.push((mod_id, Rc::new(decl)));
        ConstId(self.items.len() as u32 - 1)
    }

    pub fn declare_static(&mut self, id: GlobalId, mod_id: usize, decl: StaticDecl) {
        self.statics.insert(id, (mod_id, Rc::new(decl)));
    }

    pub fn item(&self, id: ConstId) -> &Declared<ConstDecl> {
        &self.items[id.0 as usize]
    }

    /// The module of a static, unless the compiler made it.
    pub fn module_of_static(&self, id: GlobalId) -> Option<usize> {
        self.statics.get(&id).map(|(mod_id, _)| *mod_id)
    }

    /// The declaration of a static, unless the compiler made it.
    pub fn static_decl(&self, id: GlobalId) -> Option<&StaticDecl> {
        self.statics.get(&id).map(|(_, decl)| &**decl)
    }

    pub fn static_item(&self, id: GlobalId) -> &Declared<StaticDecl> {
        &self.statics[&id]
    }

    /// The constants and the statics that are declared, with their modules.
    pub fn all(&self) -> impl Iterator<Item = (Def, usize)> {
        let items = self.items.iter().enumerate();
        let items = items.map(|(i, item)| (Def::Const(ConstId(i as u32)), item.0));
        let statics = self.statics.iter();
        items.chain(statics.map(|(&id, item)| (Def::Static(id), item.0)))
    }

    /// Whether the functions that are asked for are for a constant and not for the program.
    pub fn are_evaluated(&self) -> bool {
        self.now != Now::Program
    }

    /// Whether the first value of a static is being computed. It can read other statics that
    /// can change.
    pub fn is_of_static(&self) -> bool {
        self.now == Now::Static
    }

    /// Tells what is done from here on, and gives what was done before.
    pub fn switch(&mut self, now: Now) -> Now {
        core::mem::replace(&mut self.now, now)
    }

    /// Ends the evaluation that [`Sema::begin_evaluation`] has started with this result.
    pub fn leave(&mut self, outer: Now) {
        self.depth -= 1;
        self.switch(outer);
    }
}

impl Sema {
    /// The value for `key` in the table that `table` selects. `compute` runs once. If it needs
    /// the value itself, that is the error `cycle`.
    pub(crate) fn query<K: Clone + Eq + Hash, T: Clone>(
        &mut self,
        table: fn(&mut Self) -> &mut Queries<K, T>,
        key: K,
        cycle: impl FnOnce(&Self) -> RustError,
        compute: impl FnOnce(&mut Self) -> Res<T>,
    ) -> Res<T> {
        match table(self).get(&key) {
            Some(Query::Done(r)) => return r.clone(),
            Some(Query::Running) => return Err(cycle(self)),
            None => {}
        }
        table(self).insert(key.clone(), Query::Running);
        let r = compute(self);
        table(self).insert(key, Query::Done(r.clone()));
        r
    }

    /// The value of the constant or static `def` for concrete arguments.
    pub(crate) fn const_value(&mut self, def: DefId, args: &Args) -> Res<Constant> {
        let (def, args) = match self.resolve_def(def, args)? {
            Resolved::Def(def, args) => (def, args),
            Resolved::Virtual(tr, _) | Resolved::Builtin(tr, _) => {
                return Err(self.type_error("the constant has no value for", tr.self_ty()));
            }
        };
        let cycle = |s: &Self| {
            // The size of a coroutine that uses the constant can have led here.
            s.is_premature.set(true);
            let (what, name, span) = s.constant_name(def);
            let message = format!("cycle detected when evaluating the {what} `{name}`");
            RustError::new(Phase::Sema, span, message)
        };
        let key = Exact((args.clone(), def));
        let evaluate = |s: &mut Self| s.evaluate(def, &args);
        let value = self.query(|s| &mut s.constants.values, key.clone(), cycle, evaluate);
        if value.is_err() && !self.is_final() {
            self.constants.values.remove(&key);
        }
        value
    }

    /// Whether an error stays when it is asked for again. It can depend on what is evaluated or
    /// lowered around it.
    pub(super) fn is_final(&self) -> bool {
        let is_outermost = self.constants.depth == 0 && self.requests.is_idle();
        if is_outermost {
            self.is_premature.set(false);
        }
        !self.is_premature.get()
    }

    fn constant_name(&self, def: DefId) -> (&'static str, String, Span) {
        match self.def(def) {
            Def::Static(id) => {
                let decl = &self.constants.static_item(id).1;
                ("static", decl.name.clone(), decl.span)
            }
            def => {
                let (name, span) = self.item_name(def);
                ("constant", name, span)
            }
        }
    }

    fn evaluate(&mut self, def: DefId, args: &Args) -> Res<Constant> {
        let info = self.def_info(def)?;
        let ty = self.instance_ty(info.sig.ret, args)?;
        let id = self.type_id_of(ty)?;
        let Some((_, Body::Value(e))) = self.body_of(self.def(def))? else {
            return Err(self.type_error("the constant has no value for the type", ty));
        };
        let types = self.body_types(def)?;
        let now = match self.def(def) {
            Def::Static(_) => Now::Static,
            _ => Now::Constant,
        };
        self.compute(
            now,
            ValueBody {
                mod_id: info.scope.mod_id,
                value: e,
                types,
                args: Rc::clone(args),
                ty: id,
                whole: self.constant_name(def).2,
            },
        )
    }

    fn compute(&mut self, now: Now, body: ValueBody) -> Res<Constant> {
        let (span, ty) = (body.value.span, body.ty);
        let value = self.evaluating(now, span, |s| {
            let (locals, value) = s.lower_value(&body)?;
            s.interpret(&locals, &value, body.whole)
        });
        value.map(|v| (v, ty)).map_err(|e| e.or_at(span))
    }

    pub(super) fn begin_evaluation(&mut self, now: Now, span: Span) -> Res<Now> {
        let depth = self.constants.depth;
        if depth >= LEAST_DEPTH && !self.limit().allows(depth + 1) {
            let message = "reached the limit of constants that need one another";
            return Err(RustError::new(Phase::Sema, span, message));
        }
        self.constants.depth += 1;
        Ok(self.constants.switch(now))
    }

    /// Runs `f`, which evaluates a constant or the value of a static.
    fn evaluating<R>(
        &mut self,
        now: Now,
        span: Span,
        f: impl FnOnce(&mut Self) -> Res<R>,
    ) -> Res<R> {
        let outer = self.begin_evaluation(now, span)?;
        let r = f(self);
        self.constants.leave(outer);
        r
    }

    /// The value of an expression that is a constant without a name, such as the length of an
    /// array.
    pub(crate) fn expr_value(&mut self, e: &Expr, ty: TypeId, scope: Rc<Scope>) -> Res<ConstVal> {
        if let Some(v) = self.literal(e, ty) {
            return Ok(v);
        }
        // The value cannot depend on parameters, and a bound can contain the expression.
        let (preds, ty) = (Rc::default(), self.ty_of(ty));
        let of = (scope, preds, Args::default());
        self.value_in(e, ty, of).map(|(value, _)| value)
    }

    /// The constant that the expression `e` is in a type.
    pub(crate) fn type_const(&mut self, e: &Expr, ty: TypeId, scope: &Rc<Scope>) -> Res<Const> {
        if let Some(v) = self.literal(e, ty) {
            return in_type(&v, e.span);
        }
        let exprs = &mut self.constants.exprs;
        exprs.push(Rc::new(TypeExprConst {
            value: Rc::new(e.clone()),
            ty,
            scope: Rc::clone(scope),
        }));
        Ok(Const::Expr(ExprId(exprs.len() as u32 - 1)))
    }

    /// `c`, or its value if it is an expression.
    pub(crate) fn evaluated(&mut self, c: Const) -> Res<Const> {
        let Const::Expr(id) = c else {
            return Ok(c);
        };
        let expr = Rc::clone(&self.constants.exprs[id.0 as usize]);
        let span = expr.value.span;
        let message = "cycle detected when evaluating type-level constant";
        let cycle = |_: &Self| RustError::new(Phase::Sema, span, message);
        self.query(
            |s| &mut s.constants.expr_values,
            id,
            cycle,
            |s| {
                let value = s.expr_value(&expr.value, expr.ty, Rc::clone(&expr.scope))?;
                in_type(&value, span)
            },
        )
    }

    /// The errors of the constants in types that were needed or belong to this crate.
    pub(super) fn check_type_constants(&mut self) -> Vec<RustError> {
        let mut errors = Vec::new();
        let mut next = 0;
        while let Some(expr) = self.constants.exprs.get(next as usize) {
            let id = ExprId(next);
            let is_own = self.modules[expr.scope.mod_id].crate_root == 0;
            if is_own || self.constants.expr_values.contains_key(&id) {
                errors.extend(self.evaluated(Const::Expr(id)).err());
            }
            next += 1;
        }
        errors
    }

    /// The value that the declaration of the type `id` gives the field `field` of a variant.
    pub(crate) fn default_value(
        &mut self,
        id: TypeId,
        variant: usize,
        field: usize,
    ) -> Res<Option<Constant>> {
        let ty = self.ty_of(id);
        let TyKind::Adt(adt, args) = self.tys.kind(ty).clone() else {
            return Ok(None);
        };
        let decl = self.adt_decl(adt)?;
        let variants = decl.variants();
        let declared = variants.get(variant).and_then(|v| v.fields.get(field));
        let Some(value) = declared.and_then(|f| f.default) else {
            return Ok(None);
        };
        let ty = self.adt_info(adt)?.variants[variant].fields[field].ty;
        let of = (self.decl_scope(adt, &decl)?, self.adt_preds(adt)?, args);
        self.value_in(value, ty, of).map(Some)
    }

    /// The value of an expression of the type `ty` with the names, the bounds, and the arguments
    /// of what contains it.
    fn value_in(
        &mut self,
        e: &Expr,
        ty: Ty,
        (scope, preds, args): (Rc<Scope>, Rc<[Pred]>, Args),
    ) -> Res<Constant> {
        let mod_id = scope.mod_id;
        let value = Rc::new(e.clone());
        let types = Rc::new(self.check_body_types(&BodyDecl {
            preds,
            scope,
            def: None,
            params: &[],
            sig: Sig::of_value(ty),
            opaques: Vec::new(),
            body: &Body::Value(Rc::clone(&value)),
        })?);
        for (&id, info) in &types.closures {
            let futures = info.futures.iter().flat_map(|f| [f.lent, f.owned]);
            let ids = futures.chain([id]).map(|id| (id, Rc::clone(&types)));
            self.constants.bodies.extend(ids);
        }
        let ty = self.instance_ty(ty, &args)?;
        let id = self.type_id_of(ty)?;
        self.compute(
            Now::Constant,
            ValueBody {
                mod_id,
                whole: value.span,
                value,
                types,
                args,
                ty: id,
            },
        )
    }

    /// Whether the first value of the static `id` is being computed.
    pub(super) fn is_initializing(&mut self, id: GlobalId) -> bool {
        let key = Exact((Args::default(), self.def_id(Def::Static(id))));
        matches!(self.constants.values.get(&key), Some(Query::Running))
    }

    /// Whether `id` is a static of the program, and not made for a value.
    pub(super) fn is_static(&self, id: GlobalId) -> bool {
        self.constants.statics.contains_key(&id)
    }

    /// The type of a static.
    pub(crate) fn static_ty(&mut self, id: GlobalId) -> Res<Ty> {
        if !self.constants.statics.contains_key(&id) {
            let ty = self.globals[id.0 as usize].ty;
            return Ok(self.ty_of(ty));
        }
        let def = self.def_id(Def::Static(id));
        Ok(self.def_info(def)?.sig.ret)
    }

    /// Makes the static `id` a part of the program.
    pub(crate) fn use_static(&mut self, id: GlobalId) -> Res<()> {
        if !self.constants.statics.contains_key(&id) || !self.constants.used.insert(id) {
            return Ok(());
        }
        let ty = self.static_ty(id)?;
        let ty = self.concrete(ty)?;
        self.globals[id.0 as usize].ty = self.type_id_of(ty)?;
        self.constants.waiting.push(id);
        Ok(())
    }

    /// Computes the first values of the statics that became a part of the program.
    pub(crate) fn initialize_statics(&mut self) {
        loop {
            let done = if let Some(id) = self.constants.waiting.pop() {
                self.initialize(id)
            } else if let Some((id, def, args)) = self.constants.deferred.pop() {
                let span = self.globals[id.0 as usize].span;
                let value = self.const_value(def, &args).map_err(|e| e.or_at(span));
                value.map(|(value, ty)| self.set_initial(id, &value, ty))
            } else {
                return;
            };
            self.errors.extend(done.err());
        }
    }

    /// The static with the value of the constant `def`, which is computed after the functions
    /// that are being lowered.
    pub(super) fn deferred(
        &mut self,
        (def, args): (DefId, Args),
        ty: TypeId,
        span: Span,
    ) -> GlobalId {
        let id = GlobalId(self.globals.len() as u32);
        let init = HirGlobalInit::Missing;
        let global = HirGlobal::constant(id, "constant", ty, init, span);
        self.globals.push(global);
        self.constants.deferred.push((id, def, args));
        id
    }

    fn set_initial(&mut self, id: GlobalId, value: &ConstVal, ty: TypeId) {
        let init = HirGlobalInit::of(value.object(&self.types, ty));
        if let Some(own) = self.globals[id.0 as usize].init_mut() {
            *own = init;
        }
    }

    /// Gives the static `id` its first value, unless it has one.
    pub(crate) fn initialize(&mut self, id: GlobalId) -> Res<()> {
        self.use_static(id)?;
        let has_value = !matches!(
            self.globals[id.0 as usize].init(),
            Some(HirGlobalInit::Missing)
        );
        if has_value {
            return Ok(());
        }
        let def = self.def_id(Def::Static(id));
        let (value, ty) = self.const_value(def, &Args::default())?;
        self.set_initial(id, &value, ty);
        Ok(())
    }

    /// The static with the value of the constant expression `e`, to which references are
    /// constants, unless the value can be changed or dropped. An expression that fails has none:
    /// it does so when the program evaluates it.
    pub(super) fn promoted_static(&mut self, e: &HirExpr) -> Option<GlobalId> {
        let init = HirGlobalInit::of(self.interpret_shareable(e).ok()??);
        let (size, align) = (self.types.size_of(e.ty), self.types.align_of(e.ty));
        let key = (size, align, ExactInit(init));
        if let Some(&id) = self.constants.promoted.get(&key) {
            return Some(id);
        }
        let id = GlobalId(self.globals.len() as u32);
        let global = HirGlobal::constant(id, "promoted", e.ty, key.2.0.clone(), e.span);
        self.globals.push(global);
        self.constants.promoted.insert(key, id);
        Some(id)
    }

    /// What an error calls the function `id` if a constant may not call it. The compiler makes
    /// the functions without a declaration.
    pub(super) fn not_const(&mut self, id: FnId) -> Option<String> {
        let Some(FnSource::Item(def, args)) = self.defs.instances.sources.get(&id).cloned() else {
            return None;
        };
        self.fn_decl(self.def(def)).filter(|f| !f.is_const)?;
        Some(self.describe_fn(def, &args))
    }

    /// What an error calls the function `def` with the arguments `args`.
    pub(crate) fn describe_fn(&mut self, def: DefId, args: &[Arg]) -> String {
        let declared = self.def(def);
        let name = self.item_name(declared).0;
        let (self_ty, tr) = match declared {
            Def::Inherent(i, _) => match self.inherent_impl(i) {
                Ok(info) => (info.self_ty, None),
                Err(_) => return format!("function `{name}`"),
            },
            Def::ImplItem(i, _) => match self.trait_impl(i) {
                Ok(info) => (info.self_ty, info.trait_ref.clone()),
                Err(_) => return format!("function `{name}`"),
            },
            Def::Trait(trait_id, _) => {
                let count = self.traits[trait_id.0 as usize].decl.generics.params.len() + 1;
                let own = args[..count.min(args.len())].into();
                let tr = TraitRef {
                    trait_id,
                    args: own,
                };
                return self.describe_method(def, (tr.self_ty(), Some(tr)), &name);
            }
            _ => return format!("function `{name}`"),
        };
        let ty = self.tys.subst(self_ty, args);
        let tr = tr.map(|tr| TraitRef {
            args: self.tys.subst_args(&tr.args, args),
            ..tr
        });
        self.describe_method(def, (ty, tr), &name)
    }

    fn describe_method(
        &mut self,
        def: DefId,
        (ty, tr): (Ty, Option<TraitRef>),
        name: &str,
    ) -> String {
        let has_self = self.def_info(def).is_ok_and(|d| d.sig.has_self);
        let what = match has_self {
            true => "method",
            false => "associated function",
        };
        let ty = self.show_ty(ty);
        match tr {
            None => format!("{what} `{ty}::{name}`"),
            Some(tr) => format!("{what} `<{ty} as {}>::{name}`", self.show_trait(&tr)),
        }
    }

    /// Whether `def` is a function that a formatting macro calls for one of its arguments.
    pub(crate) fn is_formatting(&self, def: DefId) -> bool {
        let Def::Inherent(i, _) = self.def(def) else {
            return false;
        };
        let own = &self.generic_impls[i];
        let fmt = self.core_mod_id.and_then(|m| self.own_module(m, "fmt"));
        let rt = fmt.and_then(|m| self.own_module(m, "rt"));
        Some(own.mod_id) == rt && own.block.target.as_ident() == Some("Argument")
    }

    /// The body of a function for the interpreter: as it is before destructors are added.
    pub(super) fn constant_function(&mut self, id: FnId) -> Res<Option<Rc<HirFn>>> {
        if let Some(f) = self.constants.functions.get(&id) {
            return Ok(Some(Rc::clone(f)));
        }
        let found = match self.defs.instances.sources.get(&id).cloned() {
            Some(source) => Some(self.lower(id, &source)?),
            None => self.made(id).cloned(),
        };
        let found = found.map(Rc::new);
        if let Some(f) = &found {
            self.constants.functions.insert(id, Rc::clone(f));
        }
        Ok(found)
    }

    /// The value of a literal that has the type `ty`.
    fn literal(&self, e: &Expr, ty: TypeId) -> Option<ConstVal> {
        match (&e.kind, self.types.get(ty)) {
            (ExprKind::IntLit { value, suffix }, TypeKind::Int(kind)) => {
                let n = value.get();
                let is_own = suffix.is_none_or(|s| self.int_suffix_to_type(s) == ty);
                let (_, most) = kind.fixed(self.types.word()).limits();
                (is_own && n <= most as u128).then_some(ConstVal::Int(n as i128))
            }
            (ExprKind::BoolLit(b), TypeKind::Bool) => Some(ConstVal::Bool(*b)),
            (ExprKind::CharLit(c), TypeKind::Char) => Some(ConstVal::Char(u32::from(*c))),
            _ => None,
        }
    }
}
