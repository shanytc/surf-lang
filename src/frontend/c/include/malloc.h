#pragma once
#define __SURF_MALLOC_H
#include <stdlib.h>
#ifdef _WIN32
size_t _msize(void *p);
void *_expand(void *p, size_t size);
void *_recalloc(void *p, size_t count, size_t size);
#endif
