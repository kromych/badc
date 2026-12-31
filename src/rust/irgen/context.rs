//! What a thread has of the module while it lowers functions, and what the functions need of the
//! module. A thread cannot give a constant its place, so the code of a function has numbers of
//! its own in the place of those. The module replaces them in the order of the functions, so that
//! the program does not depend on the threads.

use alloc::sync::Arc;
use alloc::vec::Vec;
use core::borrow::Borrow;
use core::ops::Deref;

use crate::badc_codegen::ir::{FunctionSsa, Inst, OnFrames};
use crate::badc_codegen::program::VariableInfo;
use crate::badc_codegen::ssa::build::CCallee;
use crate::badc_codegen::ssa::pool;
use crate::hash::HashMap;
use crate::rust::call_kind::Abi;
use crate::rust::hir::{HirFn, HirObject};
use crate::rust::span::{Place, Span};
use crate::rust::types::TypeId;

use super::{AbiSig, CSig, ModuleIrGen, Signatures, c5_type_tag, expr, set_head, wasm_types};

/// Something of which the module has one for all functions.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) enum Need {
    /// Constant bytes.
    Bytes(Vec<u8>),
    Object(Arc<HirObject>),
    /// A function of the C library, with the types of its parameters and its result.
    Function(&'static str, Vec<TypeId>, TypeId),
}

/// The number of the first need of a function in the place of an offset in the data or of the
/// number of a binding. Data has less.
const FIRST: i64 = 1 << 48;
/// The same in the place of the entry of a function.
const FIRST_ENTRY: usize = usize::MAX / 2 + 1;

/// The code of a function with numbers for what it needs.
pub(super) struct Lowered {
    ssa: FunctionSsa,
    needs: Vec<Need>,
    /// The instructions with such numbers.
    uses: Vec<usize>,
    variables: Vec<VariableInfo>,
}

pub(crate) struct FnContext<'a> {
    module: &'a ModuleIrGen<'a>,
    signatures: Signatures,
    /// The needs of the function at hand by their numbers.
    needs: Vec<Need>,
    numbers: HashMap<Need, usize>,
    /// The constants of type `Location` by the position that they describe.
    locations: HashMap<u32, Arc<HirObject>>,
    /// The variables of the function at hand, for the debug information.
    pub(super) variables: Vec<VariableInfo>,
}

impl<'a> Deref for FnContext<'a> {
    type Target = ModuleIrGen<'a>;

    fn deref(&self) -> &ModuleIrGen<'a> {
        self.module
    }
}

impl<'a> FnContext<'a> {
    fn new(module: &'a ModuleIrGen<'a>) -> Self {
        Self {
            module,
            signatures: Signatures::default(),
            needs: Vec::new(),
            numbers: HashMap::default(),
            locations: HashMap::default(),
            variables: Vec::new(),
        }
    }

    fn lower(&mut self, f: &HirFn) -> Lowered {
        let hir = self.module.hir;
        let frames = hir.frames.as_ref();
        let mut ssa = match frames {
            Some(frames) if frames.table == f.id => self.frame_table_fn(f),
            _ => expr::lower_fn(self, f),
        };
        set_head(&mut ssa, &f.head);
        ssa.on_frames = match hir.unwind {
            Some(u) if u.enter == f.id => OnFrames::Leaves,
            _ if frames.is_some_and(|frames| frames.save == f.id) => OnFrames::Finds,
            _ => OnFrames::Nothing,
        };
        let has_need = |inst: &Inst| match inst {
            Inst::ImmData(number) => *number >= FIRST,
            Inst::CallExt { binding_idx, .. } => *binding_idx >= FIRST,
            Inst::Call { target_pc, .. } => *target_pc >= FIRST_ENTRY,
            _ => false,
        };
        let uses = match self.needs.is_empty() {
            true => Vec::new(),
            false => {
                let all = ssa.insts.iter().enumerate();
                let uses = all.filter(|(_, inst)| has_need(inst));
                uses.map(|(i, _)| i).collect()
            }
        };
        self.numbers.clear();
        Lowered {
            ssa,
            needs: core::mem::take(&mut self.needs),
            uses,
            variables: core::mem::take(&mut self.variables),
        }
    }

    fn need(&mut self, need: Need) -> usize {
        if let Some(&number) = self.numbers.get(&need) {
            return number;
        }
        let number = self.needs.len();
        self.needs.push(need.clone());
        self.numbers.insert(need, number);
        number
    }

    /// The place of constant bytes for `SsaBuilder::imm_data`, or their number.
    pub(super) fn intern_bytes(&mut self, bytes: &[u8], nul_terminate: bool) -> i64 {
        let nul: &[u8] = if nul_terminate { &[0] } else { &[] };
        let bytes = [bytes, nul].concat();
        match self.module.string_cache.get(&bytes) {
            Some(&place) => place,
            None => FIRST + self.need(Need::Bytes(bytes)) as i64,
        }
    }

    /// The place of an object for `SsaBuilder::imm_data`, or its number. One place has one of
    /// them in a function, also if it is that of a static.
    pub(super) fn place_of_object(&mut self, object: &Arc<HirObject>) -> i64 {
        match self.module.objects.get(object) {
            Some(&(place, _)) => place,
            None if object.is_literal() => self.intern_bytes(&object.data.bytes, false),
            None => FIRST + self.need(Need::Object(Arc::clone(object))) as i64,
        }
    }

    /// The number of the constant `Location` for the start of `span`.
    pub(super) fn location(&mut self, span: Span) -> i64 {
        let hir = self.module.hir;
        let Some(ty) = hir.location_ty else {
            return 0;
        };
        let object = self.locations.entry(span.start()).or_insert_with(|| {
            let (file, at) = match hir.sources.location(span) {
                Some(Place { file, at }) => (file, (at.line, at.col)),
                None => Default::default(),
            };
            HirObject::location(&hir.types, ty, &file, at.0, at.1)
        });
        let object = Arc::clone(object);
        self.place_of_object(&object)
    }

    /// The function `name` of the C library.
    pub(super) fn c_function(&mut self, name: &'static str, sig: CSig<'_>) -> CCallee {
        let number = self.need(Need::Function(name, sig.params.to_vec(), sig.ret));
        let (target, entry) = (self.target, FIRST_ENTRY + number);
        if target.is_wasm() {
            let abi = self.signature(Abi::C, sig.params.iter().copied(), sig.ret);
            let (params, ret) = wasm_types(&abi);
            return CCallee::prototyped(entry, &params, ret, false, target);
        }
        if target.c_library_binding(name).is_some() {
            return CCallee::Binding(FIRST + number as i64);
        }
        let ret = c5_type_tag(&self.hir.types, sig.ret);
        CCallee::external(entry, None, ret, target)
    }

    /// How the target passes the values of functions with this signature.
    pub(super) fn signature(
        &mut self,
        abi: Abi,
        params: impl Iterator<Item = TypeId>,
        ret: TypeId,
    ) -> Arc<AbiSig> {
        let module = self.module;
        let types = &module.hir.types;
        (self.signatures).of(types, module.target, (abi, params, ret))
    }

    pub(super) fn signature_of(&mut self, f: &HirFn) -> Arc<AbiSig> {
        let params = f.params.iter().map(|&(_, ty)| ty);
        self.signature(f.head.call.abi, params, f.ret)
    }
}

impl ModuleIrGen<'_> {
    /// Lowers the functions, on several threads if there are many.
    pub(super) fn lower_fns<F: Borrow<HirFn> + Send>(&mut self, fns: Vec<F>) {
        // So many functions wait for the places of what they need at most.
        const RUN: usize = 8192;
        let mut fns = fns.into_iter();
        loop {
            let mut run: Vec<Option<F>> = fns.by_ref().take(RUN).map(Some).collect();
            if run.is_empty() {
                return;
            }
            let module = &*self;
            let make = || FnContext::new(module);
            let lowered = pool::map_mut_with(&mut run, make, |cx, f| {
                f.take().map(|f| cx.lower(f.borrow()))
            });
            lowered.into_iter().flatten().for_each(|f| self.add(f));
        }
    }

    /// Adds a function, whose needs get their places.
    fn add(&mut self, f: Lowered) {
        let mut ssa = f.ssa;
        let places: Vec<i64> = f.needs.iter().map(|need| self.place_of(need)).collect();
        for i in f.uses {
            match &mut ssa.insts[i] {
                Inst::ImmData(number)
                | Inst::CallExt {
                    binding_idx: number,
                    ..
                } => {
                    *number = places[(*number - FIRST) as usize];
                }
                Inst::Call { target_pc, .. } => {
                    *target_pc = places[*target_pc - FIRST_ENTRY] as usize;
                }
                _ => {}
            }
        }
        self.variables.extend(f.variables);
        self.ssa_funcs.push(ssa);
    }

    /// The offset of data, the number of the binding, or the entry of a function.
    fn place_of(&mut self, need: &Need) -> i64 {
        match need {
            Need::Bytes(bytes) => self.intern_bytes(bytes),
            Need::Object(object) => self.place_of_object(object),
            &Need::Function(name, ref params, ret) => {
                let (params, is_variadic) = (&params[..], false);
                let sig = CSig {
                    params,
                    ret,
                    is_variadic,
                };
                match self.c_function(name, sig) {
                    CCallee::Binding(number) => number,
                    CCallee::External { pc, .. } => pc as i64,
                }
            }
        }
    }
}
