/* Fixed-address heap for the game's own allocations.
 *
 * DOOM's column renderer reads one byte past some texture columns into the
 * header of the next zone block, so a frame depends on the addresses the
 * allocator hands out. heap.h renames the game's calls to the malloc family to
 * these functions, which serve them from a zero-filled arena reserved at a
 * fixed address, so every heap address the game sees depends only on the
 * sequence of its own allocations. The C library's allocations, its internal
 * ones and strdup's, stay on the system heap: they differ between C runtimes
 * and would shift the game's blocks. Blocks are never reused, and heap_free
 * ignores blocks the arena did not allocate. */

#include <stdint.h>
#include <string.h>

#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#include <io.h>
#include <windows.h>
#else
#include <unistd.h>
#if defined(__APPLE__)
#include <mach/mach.h>
#include <mach/mach_vm.h>
#include <mach/vm_statistics.h>
#else
#include <sys/mman.h>
#ifndef MAP_FIXED_NOREPLACE
#define MAP_FIXED_NOREPLACE 0x100000
#endif
#endif
#endif

#include "heap.h"

#if defined(__APPLE__)
/* Darwin refuses fixed mappings below 0x7000000000. */
#define ARENA_BASE ((uintptr_t)0x100000000000ull)
#else
/* Inside the 39-bit user address space of the smallest arm64 Linux layout. */
#define ARENA_BASE ((uintptr_t)0x4000000000ull)
#endif
#define ARENA_SIZE ((size_t)64 << 20)
#define HDR 16

static unsigned char *arena;
static size_t arena_used;

static void die(const char *msg, size_t len)
{
#if defined(_WIN32)
    _write(2, msg, (unsigned)len);
    ExitProcess(3);
#else
    write(2, msg, len);
    _exit(3);
#endif
}

#define DIE(msg) die(msg, sizeof msg - 1)

static void arena_init(void)
{
    void *want = (void *)ARENA_BASE;
#if defined(_WIN32)
    void *got = VirtualAlloc(want, ARENA_SIZE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
#elif defined(__APPLE__)
    mach_vm_address_t a = ARENA_BASE;
    void *got = mach_vm_allocate(mach_task_self(), &a, ARENA_SIZE, VM_FLAGS_FIXED) == KERN_SUCCESS
                    ? (void *)a
                    : NULL;
#else
    void *got = mmap(want, ARENA_SIZE, PROT_READ | PROT_WRITE,
                     MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE | MAP_FIXED_NOREPLACE, -1, 0);
#endif
    if (got != want)
        DIE("heap: cannot map the arena at its fixed address\n");
    arena = got;
}

static int in_arena(const void *p)
{
    return arena && (const unsigned char *)p >= arena &&
           (const unsigned char *)p < arena + ARENA_SIZE;
}

/* n bytes at a multiple of 16, the size stored in the HDR bytes before them. */
void *heap_malloc(size_t n)
{
    if (!arena)
        arena_init();
    if (ARENA_SIZE - arena_used < HDR || n > ARENA_SIZE - arena_used - HDR)
        return NULL;
    unsigned char *p = arena + arena_used + HDR;
    arena_used += (HDR + n + 15) & ~(size_t)15;
    *(size_t *)(p - HDR) = n;
    return p;
}

void *heap_calloc(size_t a, size_t b)
{
    if (b && a > SIZE_MAX / b)
        return NULL;
    return heap_malloc(a * b); /* the arena is never reused, so it is still zero */
}

void heap_free(void *p)
{
    (void)p;
}

void *heap_realloc(void *p, size_t n)
{
    if (!p)
        return heap_malloc(n);
    if (!in_arena(p))
        DIE("heap: realloc of a block the arena did not allocate\n");
    size_t old = *(size_t *)((unsigned char *)p - HDR);
    void *q = heap_malloc(n);
    if (q)
        memcpy(q, p, old < n ? old : n);
    return q;
}
