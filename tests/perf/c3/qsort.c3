module qsort;

extern fn void* malloc(usz size);
extern fn void free(void* ptr);

fn void sort(int* a, int lo, int hi)
{
    if (lo >= hi) return;
    int pivot = a[(lo + hi) / 2];
    int i = lo;
    int j = hi;
    while (i <= j)
    {
        while (a[i] < pivot) i++;
        while (a[j] > pivot) j--;
        if (i <= j)
        {
            int temp = a[i];
            a[i] = a[j];
            a[j] = temp;
            i++;
            j--;
        }
    }
    sort(a, lo, j);
    sort(a, i, hi);
}

fn double bench(int n) @export("bench")
{
    int* a = malloc((usz)n * int::size);
    if (a == null) return -1;
    defer free(a);
    uint seed = 12345;
    for (int i = 0; i < n; i++)
    {
        seed = seed * 1103515245 + 12345;
        a[i] = (int)(seed & 0x7fffffff);
    }
    sort(a, 0, n - 1);
    for (int i = 1; i < n; i++)
    {
        if (a[i] < a[i - 1]) return -1;
    }
    return (double)a[0] + (double)a[n - 1];
}
