//! Two successive column updates with the second source loaded early.

#[test]
fn both_products_use_indexed_memory() {
    let insns = super::x64(super::LOOP_REUSE, "pair");
    let products = insns.iter().filter(|i| {
        i.vex
            && i.l256
            && i.op == 0x0f59
            && !i.reg_form()
            && i.sib.is_some_and(|sib| sib >> 3 & 7 != 4)
    });
    assert_eq!(products.count(), 2, "{insns:x?}");
}
