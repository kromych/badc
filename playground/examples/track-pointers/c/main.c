#include <stdio.h>
#include <stdlib.h>

int main(void) {
    int *buf = (int *)malloc(4 * sizeof(int));
    if (!buf) return 1;
    buf[0] = 42;
    printf("before free: buf[0] = %d\n", buf[0]);
    free(buf);

    /* With --track-pointers, the SSA interpreter stops here: */
    printf("after free:  buf[0] = %d\n", buf[0]);
    return 0;
}
