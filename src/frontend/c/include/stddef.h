#pragma once
typedef __typeof__(sizeof(0)) size_t;
typedef __typeof__((char *)0 - (char *)0) ptrdiff_t;
typedef __typeof__(L'a') wchar_t;
typedef double max_align_t;
#define NULL ((void *)0)
#define offsetof(type, field) __builtin_offsetof(type, field)
