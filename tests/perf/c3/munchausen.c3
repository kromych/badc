module munchausen;

extern fn double pow(double x, double y);
int[10] cache;

fn bool matches(int number)
{
    int total = 0;
    for (int n = number; n > 0; n /= 10)
    {
        total += cache[n % 10];
        if (total > number) return false;
    }
    return total == number;
}

fn double bench(int limit) @export("bench")
{
    for (int i = 1; i <= 9; i++) cache[i] = (int)pow((double)i, (double)i);
    long sum = 0;
    int found = 0;
    for (int i = 0; i < limit; i++)
    {
        if (matches(i))
        {
            sum += i;
            found++;
        }
    }
    if (found != 3) return -1.0;
    return (double)sum;
}
