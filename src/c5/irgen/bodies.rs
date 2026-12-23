//! The C function bodies as the backend reads them: the functions and
//! data objects each names, and their lowering to SSA.

use crate::c5::ast::{Expr, ExprId, FinishedFunction};
use crate::c5::codegen::ssa::shadow::{Node, ReachGraph};
use crate::c5::irgen::{
    GloAddr, binding_defined_here, bound_later, glo_ident_addr, live_fun_addr_val, live_fun_val,
};
use crate::c5::symbol::Symbol;
use crate::c5::token::Token;
use alloc::vec::Vec;

/// Every node the body of `f` can reference. The arenas are read whole, so no
/// node kind or field hides one; an unevaluated operand's identifiers count.
pub(crate) fn body_edges(
    graph: &ReachGraph,
    symbols: &[Symbol],
    f: &FinishedFunction,
    work: &mut Vec<Node>,
) {
    let ast = &f.ast;
    ast.data_offsets(|off| work.extend(graph.data(off)));
    for (id, e) in ast.exprs.iter().enumerate() {
        let Expr::Ident {
            sym,
            class,
            val,
            is_thread_local,
            ..
        } = *e
        else {
            continue;
        };
        if class == Token::Glo as i64 {
            if !is_thread_local
                && let GloAddr::Resolved(off) = glo_ident_addr(symbols, ast, id as ExprId, sym, val)
            {
                work.extend(graph.data(off));
            }
        } else if (class == Token::Fun as i64 || binding_defined_here(symbols, sym, class))
            && bound_later(symbols, sym, class).is_none()
        {
            // A call names the body, an inline definition's address the import.
            work.push(Node::Func(live_fun_val(symbols, sym, val) as usize));
            work.push(Node::Func(live_fun_addr_val(symbols, sym, val) as usize));
        }
    }
    for block in &ast.asm_blocks {
        graph.asm_names(&block.block.template, work);
    }
}
