//! Constants and statics. Their values are computed when something asks for them.

use core::hash::Hash;

use crate::hash::{HashMap, HashSet};

use super::lower::Closures;
use super::typeck::body::{Body, BodyDecl, BodyTypes};
use super::typeck::defs::{Def, DefId, Res, Scope, Sig};
use super::typeck::instance::Resolved;
use super::typeck::ty::{Args, Const, Exact, Pred, TraitRef, Ty, TyKind};
use super::value::ConstVal;
use super::*;
use crate::rust::hir::HirFn;

/// How many constants may need one another. Each takes a part of the compiler's stack.
const MAX_DEPTH: usize = 1000;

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
    /// The functions that constants call.
    functions: HashMap<FnId, Rc<HirFn>>,
    /// The closures in values whose bodies are not lowered. A body can need the constant itself,
    /// so it waits until something calls the closure.
    pub closures: HashMap<FnId, Rc<ValueBody>>,
    /// What has values that need the layouts of `async` blocks.
    late: BTreeMap<GlobalId, Late>,
    /// The statics of values to which references are constants, by size, alignment, and value.
    pub promoted: HashMap<(u64, u64, HirGlobalInit), GlobalId>,
    /// The number of constants that are being evaluated.
    depth: usize,
}

/// What has a value that is computed again when the layouts of the `async` blocks are known.
enum Late {
    Constant(DefId, Args),
    /// A promoted value.
    Value(HirExpr),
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
        let statics = self
            .statics
            .iter()
            .filter(|(_, item)| item.1.init.is_some());
        items.chain(statics.map(|(&id, item)| (Def::Static(id), item.0)))
    }

    /// Whether the value of the static `id` is not final.
    pub fn is_late(&self, id: GlobalId) -> bool {
        self.late.contains_key(&id)
    }

    /// Whether the functions that are asked for are for a constant and not for the program.
    pub fn are_evaluated(&self) -> bool {
        self.depth > 0
    }

    /// Starts the evaluation of a constant, which `leave` ends.
    pub fn enter(&mut self, span: Span) -> Res<()> {
        if self.depth >= MAX_DEPTH {
            let message = "reached the limit of constants that need one another";
            return Err(RustError::new(Phase::Sema, span, message));
        }
        self.depth += 1;
        Ok(())
    }

    pub fn leave(&mut self) {
        self.depth -= 1;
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
            let (what, name, span) = s.constant_name(def);
            let message = format!("cycle detected when evaluating the {what} `{name}`");
            RustError::new(Phase::Sema, span, message)
        };
        let key = Exact((args.clone(), def));
        let value = self.query(
            |s| &mut s.constants.values,
            key.clone(),
            cycle,
            |s| s.evaluate(def, &args),
        );
        if self.const_eval_touched_async && !self.async_layouts_finalized {
            // The value is another one when the layouts of the `async` blocks are known.
            self.constants.values.remove(&key);
        }
        value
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
        let Some((_, Body::Value(e))) = self.body_of(self.def(def)) else {
            return Err(self.type_error("the constant has no value for the type", ty));
        };
        let types = self.body_types(def)?;
        self.compute(ValueBody {
            mod_id: info.scope.mod_id,
            value: e,
            types,
            args: Rc::clone(args),
            ty: id,
        })
    }

    fn compute(&mut self, body: ValueBody) -> Res<Constant> {
        let (span, ty) = (body.value.span, body.ty);
        let value = self.in_constant(span, |s| {
            let (locals, value) = s.lower_value(&Rc::new(body), Closures::Later)?;
            s.interpret(&locals, &value)
        });
        value.map(|v| (v, ty)).map_err(|e| e.or_at(span))
    }

    /// Lowers the bodies of the closures in the value that contains the closure `f`, if they
    /// wait for that.
    pub(super) fn lower_waiting_closures(&mut self, f: FnId) -> Res<()> {
        let Some(body) = self.constants.closures.get(&f).cloned() else {
            return Ok(());
        };
        let closures = &mut self.constants.closures;
        closures.retain(|_, b| !Rc::ptr_eq(b, &body));
        self.lower_value(&body, Closures::Now).map(|_| ())
    }

    /// Runs `f`, which evaluates a constant.
    fn in_constant<R>(&mut self, span: Span, f: impl FnOnce(&mut Self) -> Res<R>) -> Res<R> {
        self.constants.enter(span)?;
        let r = f(self);
        self.constants.leave();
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
        let types = self.check_body_types(&BodyDecl {
            preds,
            scope,
            def: None,
            params: &[],
            sig: Sig::of_value(ty),
            opaques: Vec::new(),
            body: &Body::Value(Rc::clone(&value)),
        })?;
        let ty = self.instance_ty(ty, &args)?;
        let id = self.type_id_of(ty)?;
        self.compute(ValueBody {
            mod_id,
            value,
            types: Rc::new(types),
            args,
            ty: id,
        })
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
        while let Some(id) = self.constants.waiting.pop() {
            if let Err(e) = self.initialize(id) {
                self.errors.push(e);
            }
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
        let late = Late::Constant(self.def_id(Def::Static(id)), Args::default());
        self.initialize_with(id, &late)?;
        if self.const_eval_touched_async && !self.async_layouts_finalized {
            self.constants.late.insert(id, late);
        }
        Ok(())
    }

    fn initialize_with(&mut self, id: GlobalId, late: &Late) -> Res<()> {
        let init = match late {
            Late::Constant(def, args) => {
                let (value, ty) = self.const_value(*def, args)?;
                self.initializer(&value, ty)
            }
            Late::Value(e) => match self.interpret_shareable(e)? {
                Some(data) => data.into(),
                None => return Ok(()),
            },
        };
        if let Some(own) = self.globals[id.0 as usize].init_mut() {
            *own = init;
        }
        Ok(())
    }

    /// The static with the value of the constant expression `e`, to which references are
    /// constants, unless the value can be changed or dropped. An expression that fails has none:
    /// it does so when the program evaluates it.
    pub(super) fn promoted_static(&mut self, e: &HirExpr) -> Option<GlobalId> {
        let outer = core::mem::take(&mut self.const_eval_touched_async);
        let value = self.interpret_shareable(e);
        let is_late = self.const_eval_touched_async && !self.async_layouts_finalized;
        self.const_eval_touched_async |= outer;
        let init: HirGlobalInit = value.ok()??.into();
        let (size, align) = (self.types.size_of(e.ty), self.types.align_of(e.ty));
        let key = (size, align, init.clone());
        if !is_late && let Some(&id) = self.constants.promoted.get(&key) {
            return Some(id);
        }
        let id = GlobalId(self.globals.len() as u32);
        let global = HirGlobal::constant(id, "promoted", e.ty, init, e.span);
        self.globals.push(global);
        if is_late {
            self.constants.late.insert(id, Late::Value(e.clone()));
        } else {
            self.constants.promoted.insert(key, id);
        }
        Some(id)
    }

    /// A static for the value of a constant that is not final. `value` is the one so far.
    pub(crate) fn defer_constant(
        &mut self,
        key: (DefId, Args),
        value: &ConstVal,
        ty: TypeId,
        span: Span,
    ) -> GlobalId {
        let init = self.initializer(value, ty);
        let id = GlobalId(self.globals.len() as u32);
        let global = HirGlobal::constant(id, "async_const", ty, init, span);
        self.globals.push(global);
        self.constants.late.insert(id, Late::Constant(key.0, key.1));
        id
    }

    pub(crate) fn has_late_constants(&self) -> bool {
        !self.constants.late.is_empty()
    }

    /// Computes the values again that needed the layouts of `async` blocks. One that uses
    /// another was made after it.
    pub(crate) fn evaluate_late_constants(&mut self) -> Res<()> {
        let late = core::mem::take(&mut self.constants.late);
        late.iter()
            .try_for_each(|(id, late)| self.initialize_with(*id, late))
    }

    pub(super) fn initializer(&self, value: &ConstVal, ty: TypeId) -> HirGlobalInit {
        value.data(&self.types, ty).into()
    }

    /// What an error calls the function `id` if a constant may not call it. The compiler makes
    /// the functions without a declaration.
    pub(super) fn not_const(&mut self, id: FnId) -> Option<String> {
        let (def, args) = self.defs.instances.keys.get(&id).cloned()?;
        let declared = self.def(def);
        let decl = self.fn_decl(declared).filter(|f| !f.is_const)?;
        let name = decl.name.clone();
        let of_impl = match declared {
            Def::Inherent(i, _) => self.inherent_impl(i).ok(),
            Def::ImplItem(i, _) => self.trait_impl(i).ok(),
            _ => None,
        };
        let Some(info) = of_impl else {
            return Some(format!("function `{name}`"));
        };
        let has_self = self.def_info(def).is_ok_and(|d| d.sig.has_self);
        let what = match has_self {
            true => "method",
            false => "associated function",
        };
        let ty = self.tys.subst(info.self_ty, &args);
        let ty = self.show_ty(ty);
        Some(match &info.trait_ref {
            None => format!("{what} `{ty}::{name}`"),
            Some(tr) => {
                let args = self.tys.subst_args(&tr.args, &args);
                let trait_id = tr.trait_id;
                let of = self.show_trait(&TraitRef { trait_id, args });
                format!("{what} `<{ty} as {of}>::{name}`")
            }
        })
    }

    /// The body of a function for the interpreter: as it is before destructors are added.
    pub(super) fn constant_function(&mut self, id: FnId) -> Res<Option<Rc<HirFn>>> {
        if let Some(f) = self.constants.functions.get(&id) {
            return Ok(Some(Rc::clone(f)));
        }
        let found = match self.defs.instances.keys.get(&id).cloned() {
            Some(key) => Some(self.lower_fn(id, &key)?),
            // A closure, or a function that the compiler makes.
            None => {
                self.lower_waiting_closures(id)?;
                let mut made = self.completed_hir_fns.iter().rev();
                made.find(|f| f.id == id).cloned()
            }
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
                (is_own && n <= kind.max_val_u128()).then_some(ConstVal::Int(n as i128))
            }
            (ExprKind::BoolLit(b), TypeKind::Bool) => Some(ConstVal::Bool(*b)),
            (ExprKind::CharLit(c), TypeKind::Char) => Some(ConstVal::Char(u32::from(*c))),
            _ => None,
        }
    }
}
