//! Thread-local objects of a program that runs in the host process. The thread pointer leads
//! to the block of the host's own image, so each access calls a function that finds the object
//! in a block of the program's, which the first access of a thread makes.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec::Vec;
use std::alloc::Layout;
use std::cell::RefCell;

use crate::badc_codegen::NativeOptions;
use crate::badc_codegen::ir::{CallOperands, FpMask, FunctionSsa, Inst};
use crate::badc_codegen::program::{CodeReloc, DataReloc, ExternDataReloc, Program};
use crate::badc_codegen::ssa::bodies::{Bodies, BodyOptions, SsaBodies};
use crate::badc_codegen::ssa::build::SsaBuilder;
use crate::badc_codegen::target::{CallConv, Target};

/// What the data of a program says about its thread-local block: this, and then the first bytes
/// of the block. The rest of it is zero.
#[repr(C)]
struct Template {
    init_len: usize,
    len: usize,
    align: usize,
}

struct Block {
    at: *mut u8,
    layout: Layout,
}

impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: `make` allocated the block with this layout.
        unsafe { std::alloc::dealloc(self.at, self.layout) }
    }
}

std::thread_local! {
    /// The blocks of the thread, by the addresses of their templates. A program runs in threads
    /// of its own, so that no other one with the same address leaves a block here.
    static BLOCKS: RefCell<BTreeMap<usize, Block>> = const { RefCell::new(BTreeMap::new()) };
}

/// The object at `offset` in the calling thread's block for `template`.
extern "C" fn address(template: *const Template, offset: usize) -> *mut u8 {
    let find = |blocks: &RefCell<BTreeMap<usize, Block>>| {
        let mut blocks = blocks.borrow_mut();
        let block = blocks.entry(template as usize);
        block.or_insert_with(|| make(template)).at
    };
    // When the thread ends, the last accesses can come after its table is gone.
    let at = BLOCKS
        .try_with(find)
        .unwrap_or_else(|_| core::mem::ManuallyDrop::new(make(template)).at);
    at.wrapping_add(offset)
}

fn make(template: *const Template) -> Block {
    // SAFETY: `route` wrote the template and its bytes into the data of the program.
    unsafe {
        let Template {
            init_len,
            len,
            align,
        } = template.read();
        let Ok(layout) = Layout::from_size_align(len.max(1), align) else {
            std::process::abort();
        };
        let at = std::alloc::alloc_zeroed(layout);
        if at.is_null() {
            std::alloc::handle_alloc_error(layout);
        }
        core::ptr::copy_nonoverlapping(template.add(1).cast::<u8>(), at, init_len);
        Block { at, layout }
    }
}

/// [`route`] for the functions that `program` holds, if it has thread-local objects.
pub(super) fn route_bodies(program: &mut Program, target: Target, options: &NativeOptions) {
    if program.tls_len() == 0 {
        return;
    }
    let options = BodyOptions {
        target,
        optimize: options.optimize,
        jump_tables: options.jump_tables,
        strict_align: options.strict_align,
    };
    let heads = program.bodies.heads(&program.symbols);
    let all = heads.iter().map(|head| head.ent_pc).collect();
    let (mut funcs, errors) = program.bodies.lower(program, options, &all);
    // The lowering of the program reports them.
    if errors.is_empty() {
        route(program, &mut funcs);
        program.bodies = Bodies::new(SsaBodies(funcs));
    }
}

/// Makes the accesses to thread-local objects in `funcs`, the functions of `program`, calls of
/// functions that ask for the address. The data of the program has to be of its full length.
pub(super) fn route(program: &mut Program, funcs: &mut Vec<FunctionSsa>) {
    let is_access = |inst: &Inst| matches!(inst, Inst::TlsAddr(_));
    // An object of another unit has no offset in this program's block.
    let is_open = |f: &FunctionSsa| !f.extern_tls_refs.is_empty();
    if funcs.iter().any(is_open) || !funcs.iter().any(|f| f.insts.iter().any(is_access)) {
        return;
    }
    let template = add_template(program);
    let trampolines = program.sys_trampolines.iter().map(|t| t.0 as usize);
    let last_pc = trampolines.max().unwrap_or(0);
    let last_pc = last_pc.max(crate::badc_codegen::pc_extent_for_lowering(program, funcs));
    let mut getters: BTreeMap<i64, usize> = BTreeMap::new();
    let mut made = Vec::new();
    for f in funcs.iter_mut() {
        if !f.insts.iter().any(is_access) {
            continue;
        }
        for inst in f.insts.iter_mut() {
            let &mut Inst::TlsAddr(offset) = inst else {
                continue;
            };
            let made_so_far = getters.len();
            let target_pc = *getters.entry(offset).or_insert_with(|| {
                let pc = last_pc + 2 * (made_so_far + 1);
                made.push(getter(pc, template, offset));
                pc
            });
            let call = CallOperands::default().into();
            *inst = Inst::Call { target_pc, call };
        }
    }
    funcs.append(&mut made);
}

/// The function that returns the address of the object at `offset`.
fn getter(pc: usize, template: i64, offset: i64) -> FunctionSsa {
    let mut b = SsaBuilder::hand_built(pc, 0, false);
    b.set_name(format!("tls.{offset}"));
    let args = alloc::vec![b.imm_data(template), b.imm(offset)];
    let host: extern "C" fn(*const Template, usize) -> *mut u8 = address;
    let host = b.imm(host as usize as i64);
    let (mask, conv) = (FpMask::default(), CallConv::Target);
    let at = b.call_indirect(host, args, false, 2, false, mask, conv);
    b.return_(at);
    b.place_region_members();
    b.set_end_pc(pc + 1);
    b.finish()
}

/// Adds the template and the first bytes of the block to the data. The result is its offset.
fn add_template(program: &mut Program) -> i64 {
    const HEADER: usize = size_of::<Template>();
    let base = program.data.len().next_multiple_of(16);
    let init = &program.tls_data[..program.tls_init_size.min(program.tls_data.len())];
    let header = [init.len(), program.tls_len(), program.tls_align.max(1)];
    let mut bytes: Vec<u8> = header.iter().flat_map(|n| n.to_ne_bytes()).collect();
    bytes.extend_from_slice(init);
    program.data.resize(base, 0);
    program.data.append(&mut bytes);
    program.data_object_starts.push(base as i64);
    let at = |offset: u64| (base + HEADER) as u64 + offset;
    let data = program.tls_data_relocs.iter().map(|r| DataReloc {
        data_offset: at(r.data_offset),
        ..*r
    });
    program.data_relocs.extend(data);
    let code = program.tls_code_relocs.iter().map(|r| CodeReloc {
        data_offset: at(r.data_offset),
        ..*r
    });
    program.code_relocs.extend(code);
    let named = program.tls_extern_data_relocs.iter();
    let named = named.map(|r| ExternDataReloc {
        data_offset: at(r.data_offset),
        ..r.clone()
    });
    program.extern_data_relocs.extend(named);
    base as i64
}
