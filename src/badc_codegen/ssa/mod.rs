//! SSA construction, the target-neutral analyses and register allocator, and
//! the shared emit substrate. The per-target instruction selection lives in
//! the sibling x86_64/ and aarch64/ modules.

pub(crate) mod alias;
pub(crate) mod asm_outputs;
pub(crate) mod block_plan;
pub(crate) mod bodies;
pub(crate) mod build;
pub(crate) mod cfi;
pub(crate) mod code_buf;
#[cfg(feature = "std")]
pub(crate) mod dump;
pub(crate) mod early_exit;
pub(crate) mod emit_common;
#[cfg(any(feature = "zig", feature = "c3"))]
pub(crate) mod float_bits;
pub(crate) mod frame_table;
pub(crate) mod licm;
pub(crate) mod liveness;
pub(crate) mod loop_saves;
pub(crate) mod mem2reg;
pub(crate) mod native;
pub(crate) mod operands;
pub(crate) mod phi_class;
pub(crate) mod pipeline;
pub(crate) mod pool;
pub(crate) mod pressure;
pub(crate) mod pressure_order;
pub(crate) mod reg_alloc;
pub(crate) mod remat;
pub(crate) mod repair;
pub(crate) mod selection;
pub(crate) mod settled;
pub(crate) mod shadow;
pub(crate) mod slot_coalesce;
pub(crate) mod split_ranges;
pub(crate) mod sve_alloc;
pub(crate) mod sve_objects;
pub(crate) mod tail_call;
pub(crate) mod tape;
pub(crate) mod thread_state;
pub(crate) mod vector_slots;
pub(crate) mod verify;
pub(crate) mod wide_float;

// Resolve the codegen-level paths the moved files reference relative to their
// original location, now that they sit one level deeper.
pub(crate) use super::*;
