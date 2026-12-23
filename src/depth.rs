//! Expression depth limit shared by parsers running on the same worker stacks.

/// The tallest an expression tree may be. An operator or postfix chain is
/// built in a loop, so the parser's nesting limit does not bound it, and a
/// walk of the tree recurses once a level; the driver's stack is sized for
/// this many.
pub(crate) const MAX_EXPR_DEPTH: u32 = 65_536;

/// The stack the walk of one level is allowed: four times what a debug
/// build took on aarch64, for the other targets' frames.
const STACK_A_LEVEL: usize = 16 * 1024;

/// The limit in force: [`MAX_EXPR_DEPTH`], or fewer where the compile runs
/// on a smaller stack than that takes.
static EXPR_DEPTH: core::sync::atomic::AtomicU32 =
    core::sync::atomic::AtomicU32::new(MAX_EXPR_DEPTH);

/// The tallest tree a compile thread of `stack` bytes holds the walk of.
pub(crate) fn expr_depth_for_stack(stack: usize) -> u32 {
    (stack / STACK_A_LEVEL).min(MAX_EXPR_DEPTH as usize) as u32
}

/// Bound expression trees to what a compile thread of `stack` bytes holds.
pub fn fit_expr_depth_to_stack(stack: usize) {
    let levels = expr_depth_for_stack(stack);
    EXPR_DEPTH.store(levels, core::sync::atomic::Ordering::Relaxed);
}

/// The tallest tree accepted on this run.
pub(crate) fn expr_depth_limit() -> u32 {
    EXPR_DEPTH.load(core::sync::atomic::Ordering::Relaxed)
}
