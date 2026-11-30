//! Architecture-independent SSA-to-SSA transforms. Each pass rewrites a
//! `FunctionSsa` in place and is target-neutral; the per-target lowering
//! drivers run a selection of them before instruction selection.

pub(crate) mod agg_parts;
pub(crate) mod bit_field;
pub(crate) mod bswap;
pub(crate) mod byteload;
pub(crate) mod const_global_fold;
pub(crate) mod constfold;
pub(crate) mod constfold_branch;
pub(crate) mod copy_elide;
pub(crate) mod cse;
pub(crate) mod dead_slot_stores;
pub(crate) mod divmod_const;
pub(crate) mod divmod_pair;
pub(crate) mod drop_redundant_extend;
pub(crate) mod factor_gotos;
pub(crate) mod fma;
pub(crate) mod general_regs;
pub(crate) mod if_convert;
pub(crate) mod index_ext;
pub(crate) mod index_fold;
pub(crate) mod inline;
pub(crate) mod ipa_const_param;
pub(crate) mod ipsccp;
pub(crate) mod layout;
pub(crate) mod merge_blocks;
pub(crate) mod merge_stores;
pub(crate) mod mul_add;
pub(crate) mod narrow;
pub(crate) mod noreturn;
pub(crate) mod owned_params;
pub(crate) mod prune_unreachable;
pub(crate) mod remap_blocks;
pub(crate) mod return_call;
pub(crate) mod rotate;
pub(crate) mod shifted_operand;
pub(crate) mod simd_values;
pub(crate) mod simplify_branches;
pub(crate) mod split_crit_edges;
pub(crate) mod sroa;
pub(crate) mod store_forward;
pub(crate) mod struct_return_reg;
pub(crate) mod tailrec;
pub(crate) mod thread_phi_branches;
pub(crate) mod unroll;
pub(crate) mod value_range;
