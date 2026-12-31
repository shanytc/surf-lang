#undef assert
#ifdef NDEBUG
#define assert(holds) ((void)0)
#else
#include <stdio.h>
#include <stdlib.h>
#define assert(holds) ((holds) ? (void)0 : (fprintf(stderr, "%s:%d: assertion failed: %s\n", __FILE__, __LINE__, #holds), abort()))
#endif
#ifndef static_assert
#define static_assert _Static_assert
#endif
