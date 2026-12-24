// The two loops of the C version, which badc vectorizes at -O from C3
// too: compare the Asm output with C's, or with -fno-vectorize.
module vecsum;

fn int sum_i32(int[] a) @export("sum_i32")
{
    int s = 0;
    foreach (x : a) s += x;
    return s;
}

fn void add_f32(float[] out, float[] a, float[] b) @export("add_f32")
{
    foreach (i, &o : out) *o = a[i] + b[i];
}
