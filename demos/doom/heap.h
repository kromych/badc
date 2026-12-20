/* The game's malloc family, served by heap.c. Included ahead of every unit
 * (-include, cl's /FI) after <stdlib.h>, whose declarations stand: only the
 * calls the units make are renamed. */

#ifndef DOOM_DEMO_HEAP_H
#define DOOM_DEMO_HEAP_H

#include <stddef.h>
#include <stdlib.h>

void *heap_malloc(size_t n);
void *heap_calloc(size_t count, size_t size);
void *heap_realloc(void *p, size_t n);
void heap_free(void *p);

#define malloc heap_malloc
#define calloc heap_calloc
#define realloc heap_realloc
#define free heap_free

#endif
