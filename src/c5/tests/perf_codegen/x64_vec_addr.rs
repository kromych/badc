//! Two successive column updates with the second source loaded early.

const PAIR: &str = "
    #pragma STDC FP_CONTRACT OFF
    void pair(double *dst, const double *a, const double *b, double x, double y, int n) {
        for (int i = 0; i < n; ++i) {
            double r = b[i];
            double t = x * a[i];
            dst[i] = (dst[i] + t) + y * r;
        }
    }";

#[test]
fn both_products_use_indexed_memory() {
    let insns = super::x64(PAIR, "pair");
    let products = insns.iter().filter(|i| {
        i.vex
            && i.l256
            && i.op == 0x0f59
            && !i.reg_form()
            && i.sib.is_some_and(|sib| sib >> 3 & 7 != 4)
    });
    assert_eq!(products.count(), 2, "{insns:x?}");
}
