/* Bodies that the compiler puts in place of sibling calls use their objects
 * one after the other, so a frame with room for one of them is enough. Each
 * level of this recursion then takes about 600 bytes. With room for each body
 * it takes 2 KiB, and the thread's stack is too small. */
#include <pthread.h>
#include <stddef.h>

#define LEVELS 150
#define STACK (128 * 1024)

__attribute__((noinline)) static void fill(unsigned char *b, int n, int seed)
{
    for (int i = 0; i < n; i++)
        b[i] = (unsigned char)(seed + i * 7);
}

__attribute__((noinline)) static int sum(const unsigned char *b, int n)
{
    int s = 0;
    for (int i = 0; i < n; i++)
        s += b[i] ^ i;
    return s;
}

static int first(int n)
{
    unsigned char b[512];
    fill(b, 512, n);
    return sum(b, 512);
}

static int second(int n)
{
    unsigned char b[512];
    fill(b, 512, n * 3);
    return sum(b, 512) ^ 1;
}

static int third(int n)
{
    unsigned char b[512];
    fill(b, 512, n * 5);
    return sum(b, 512) ^ 2;
}

static int fourth(int n)
{
    unsigned char b[512];
    fill(b, 512, n * 9);
    return sum(b, 512) ^ 3;
}

static int walk(int level)
{
    unsigned char own[64];
    fill(own, 64, level);
    int r = first(level) - second(level) + third(level) - fourth(level);
    if (level > 0)
        r += walk(level - 1);
    return r + sum(own, 64);
}

static void *on_the_small_stack(void *result)
{
    *(int *)result = walk(LEVELS);
    return NULL;
}

int main(void)
{
    pthread_attr_t attr;
    pthread_t thread;
    int got = 0;
    if (pthread_attr_init(&attr) || pthread_attr_setstacksize(&attr, STACK))
        return 1;
    if (pthread_create(&thread, &attr, on_the_small_stack, &got))
        return 2;
    if (pthread_join(thread, NULL))
        return 3;
    return got != walk(LEVELS) || got == 0 ? 4 : 0;
}
