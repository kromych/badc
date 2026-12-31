fn fib(n: i32) i64 {
    if (n < 2) return n;
    return fib(n - 1) + fib(n - 2);
}

export fn bench(n: c_int) f64 {
    return @floatFromInt(fib(n));
}
