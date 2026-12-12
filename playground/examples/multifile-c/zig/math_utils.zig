pub var calls: i32 = 0;

pub fn gcd(a_in: i64, b_in: i64) i64 {
    calls += 1;
    var a = if (a_in < 0) -a_in else a_in;
    var b = if (b_in < 0) -b_in else b_in;
    while (b != 0) {
        const t = @rem(a, b);
        a = b;
        b = t;
    }
    return a;
}

pub fn ipow(base_in: i64, exp_in: i32) i64 {
    calls += 1;
    var base = base_in;
    var exp = exp_in;
    var res: i64 = 1;
    while (exp > 0) {
        if ((exp & 1) != 0) res *= base;
        base *= base;
        exp >>= 1;
    }
    return res;
}
