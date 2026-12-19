// _recalloc, _aligned_msize, _aligned_recalloc and _aligned_offset_recalloc
// on the Windows targets, which msvcrt.dll does not export, as the UCRT
// defines them, over msvcrt.dll's _msize, realloc and
// _aligned_offset_realloc. An aligned block is laid out as the UCRT source
// the Windows SDK ships defines it (align.cpp, _aligned_offset_malloc_base),
// which msvcrt.dll shares: the block malloc returned starts with a header of
// sizeof(void *) + gap + (max(alignment, sizeof(void *)) - 1) bytes, gap
// being (-offset) & (sizeof(void *) - 1), the caller's bytes follow, and the
// word below the caller's pointer rounded down to a pointer boundary holds
// the block's address. Elsewhere the file is empty; the link offers it like
// an archive member.

#ifdef _WIN32

#include <errno.h>
#include <malloc.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

// The bytes from `old` to `bytes` of a block `p` grown to `bytes` are zero.
static void *zero_tail(void *p, size_t old, size_t bytes) {
    if (p && bytes > old)
        memset((char *)p + old, 0, bytes - old);
    return p;
}

static int too_large(size_t count, size_t size) {
    if (count && _HEAP_MAXREQ / count < size) {
        errno = ENOMEM;
        return 1;
    }
    return 0;
}

void *__c5__recalloc(void *block, size_t count, size_t size) {
    size_t old;
    if (too_large(count, size))
        return NULL;
    old = block ? _msize(block) : 0;
    return zero_tail(realloc(block, count * size), old, count * size);
}

size_t __c5__aligned_msize(void *block, size_t alignment, size_t offset) {
    size_t align, gap;
    void *base;
    if (!block || (alignment & (alignment - 1))) {
        errno = EINVAL;
        return (size_t)-1;
    }
    align = (alignment > sizeof(void *) ? alignment : sizeof(void *)) - 1;
    gap = (0 - offset) & (sizeof(void *) - 1);
    base = ((void **)((uintptr_t)block & ~(uintptr_t)(sizeof(void *) - 1)))[-1];
    return _msize(base) - (sizeof(void *) + gap + align);
}

void *__c5__aligned_offset_recalloc(void *block, size_t count, size_t size, size_t alignment,
                               size_t offset) {
    size_t old;
    if (too_large(count, size))
        return NULL;
    old = block ? _aligned_msize(block, alignment, offset) : 0;
    return zero_tail(_aligned_offset_realloc(block, count * size, alignment, offset), old,
                     count * size);
}

void *__c5__aligned_recalloc(void *block, size_t count, size_t size, size_t alignment) {
    return _aligned_offset_recalloc(block, count, size, alignment, 0);
}

// The plain names, which answer a program that declares one itself when no
// library on the line exports it (__badc_crt.h).
__typeof__(__c5__aligned_msize) __c5_weak__aligned_msize __asm__("_aligned_msize")
    __attribute__((weak, alias("__c5__aligned_msize")));
__typeof__(__c5__aligned_offset_recalloc) __c5_weak__aligned_offset_recalloc
    __asm__("_aligned_offset_recalloc")
    __attribute__((weak, alias("__c5__aligned_offset_recalloc")));
__typeof__(__c5__aligned_recalloc) __c5_weak__aligned_recalloc __asm__("_aligned_recalloc")
    __attribute__((weak, alias("__c5__aligned_recalloc")));
__typeof__(__c5__recalloc) __c5_weak__recalloc __asm__("_recalloc")
    __attribute__((weak, alias("__c5__recalloc")));

#endif
