module fib;

fn long fib(int n)
{
    if (n < 2) return n;
    return fib(n - 1) + fib(n - 2);
}

fn double bench(int n) @export("bench") => (double)fib(n);
