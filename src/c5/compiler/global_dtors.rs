//! A Mach-O unit's destructors, registered with the exit chain as Apple
//! clang does by default (`-fregister-global-dtors-with-atexit`): per
//! priority, a constructor after the unit's others of that priority
//! registers its destructors of that priority in source order.

use alloc::string::String;
use alloc::vec::Vec;

use super::Compiler;
use crate::badc_codegen::program::InitFunc;
use crate::badc_codegen::symbol::{FnParams, Linkage};
use crate::badc_codegen::target::BinaryFormat;
use crate::badc_codegen::types::void_ty;
use crate::c5::token::Token;

/// The runtime function that registers a destructor.
const REGISTRAR: &str = "__c5_register_destructor";

/// A registration constructor and the destructors it registers.
pub(super) struct Registration {
    ent_pc: usize,
    name: String,
    destructors: Vec<usize>,
}

impl Compiler {
    /// On a Mach-O target, replace the destructors with registration
    /// constructors, whose entries precede the imports'.
    pub(super) fn reserve_destructor_registrations(&mut self) -> Vec<Registration> {
        let mach_o = self.target.binary_format() == BinaryFormat::MachO;
        if !mach_o || !self.init_funcs.iter().any(|f| f.is_destructor) {
            return Vec::new();
        }
        let (destructors, constructors): (Vec<InitFunc>, Vec<InitFunc>) =
            (core::mem::take(&mut self.init_funcs).into_iter()).partition(|f| f.is_destructor);
        self.init_funcs = constructors;
        self.declare_registrar();
        let mut priorities: Vec<Option<u32>> = destructors.iter().map(|f| f.priority).collect();
        priorities.sort_unstable();
        priorities.dedup();
        let mut out = Vec::with_capacity(priorities.len());
        for priority in priorities {
            let name = match priority {
                Some(p) => alloc::format!("{REGISTRAR}s_{p}"),
                None => alloc::format!("{REGISTRAR}s"),
            };
            let ent_pc = self.next_ent_pc;
            self.next_ent_pc += 1;
            let slot = self.resolve_symbol_named(&name);
            let sym = &mut self.symbols[slot];
            sym.class = Token::Fun as i64;
            sym.type_ = void_ty();
            sym.set_fn_params(FnParams {
                prototyped: true,
                ..FnParams::default()
            });
            sym.val = ent_pc as i64;
            sym.linkage = Linkage::Internal;
            sym.defined_here = true;
            self.init_funcs.push(InitFunc {
                name: name.clone(),
                ent_pc,
                priority,
                is_destructor: false,
            });
            let destructors = (destructors.iter())
                .filter(|f| f.priority == priority)
                .map(|f| f.ent_pc)
                .collect();
            out.push(Registration {
                ent_pc,
                name,
                destructors,
            });
        }
        out
    }

    /// The registrar's slot, which no source name reaches.
    fn declare_registrar(&mut self) -> usize {
        let slot = self.resolve_symbol_named(&alloc::format!("{REGISTRAR}.libcall"));
        if self.symbols[slot].class == 0 {
            let (ret, params, _) = self.prototype_types("void (void *)");
            let sym = &mut self.symbols[slot];
            sym.class = Token::Fun as i64;
            sym.type_ = ret;
            sym.set_fn_params(params);
            sym.asm_name = Some(REGISTRAR.into());
            sym.linkage = Linkage::External;
            sym.defined_here = false;
        }
        slot
    }

    /// Emit each registration: the registrar called with each destructor.
    pub(super) fn emit_destructor_registrations(&mut self, registrations: Vec<Registration>) {
        use crate::badc_codegen::ir::FpMask;
        use crate::badc_codegen::ssa::build::SsaBuilder;
        use crate::badc_codegen::target::CallConv;
        if registrations.is_empty() {
            return;
        }
        let slot = self.declare_registrar();
        let registrar = self.symbols[slot].val as usize;
        for r in registrations {
            let mut sb = SsaBuilder::hand_built(r.ent_pc, 0, false);
            sb.set_name(r.name);
            sb.alloca_init(0);
            for pc in r.destructors {
                let args = alloc::vec![sb.imm_code(pc)];
                sb.call(registrar, args, 1, false, FpMask::EMPTY, CallConv::Target);
            }
            sb.return_none();
            let mut func = sb.finish();
            func.end_pc = r.ent_pc + 1;
            self.synthetic_ssa_funcs.push(func);
        }
    }
}
