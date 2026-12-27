module fannkuch;

fn double bench(int n) @export("bench")
{
    int[16] perm, perm1, count;
    for (int i = 0; i < n; i++) perm1[i] = i;
    int checksum = 0;
    int most = 0;
    int r = n;
    for (long index = 0;; index++)
    {
        for (; r != 1; r--) count[r - 1] = r;
        for (int i = 0; i < n; i++) perm[i] = perm1[i];
        int flips = 0;
        for (int k = perm[0]; k != 0; k = perm[0])
        {
            int hi = k;
            for (int lo = 0; lo < hi; lo++, hi--)
            {
                int t = perm[lo];
                perm[lo] = perm[hi];
                perm[hi] = t;
            }
            flips++;
        }
        if (flips > most) most = flips;
        checksum += index % 2 == 0 ? flips : -flips;
        while (true)
        {
            if (r == n) return most == 38 ? (double)checksum : -1.0;
            int first = perm1[0];
            for (int i = 0; i < r; i++) perm1[i] = perm1[i + 1];
            perm1[r] = first;
            if (--count[r] > 0) break;
            r++;
        }
    }
}
