module sieve;

char[30000000] composite;

fn double bench(int n) @export("bench")
{
    for (int i = 2; (long)i * i < n; i++)
    {
        if (composite[i] != 0) continue;
        for (int j = i * i; j < n; j += i) composite[j] = 1;
    }
    long count = 0;
    for (int i = 2; i < n; i++)
    {
        if (composite[i] == 0) count++;
    }
    return (double)count;
}
