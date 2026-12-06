// Sixteen pseudo-random numbers below 100 in a slice allocated with the
// bundled std::core::mem, sorted by quicksort: Hoare's partition around the
// middle element.
module qsort;
import std::io;

const int N = 16;

fn void sort(int[] a)
{
    if (a.len < 2) return;
    int pivot = a[(a.len - 1) / 2];
    usz i = 0;
    usz j = a.len - 1;
    while (true)
    {
        while (a[i] < pivot) i++;
        while (a[j] > pivot) j--;
        if (i >= j) break;
        @swap(a[i], a[j]);
        i++;
        j--;
    }
    sort(a[:j + 1]);
    sort(a[j + 1..]);
}

fn int main()
{
    int[] a = mem::alloc_array(int, N);
    defer mem::free(a.ptr);
    uint seed = 2026;
    foreach (&x : a)
    {
        seed = seed * 1103515245 + 12345;
        *x = (int)((seed >> 16) % 100);
    }
    sort(a);
    foreach (i, x : a) io::printf("%s%d", i > 0 ? " " : "", x);
    io::printn();
    return 0;
}
