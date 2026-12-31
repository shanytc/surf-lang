#pragma once
#define __SURF_STDLIB_H
#include <stddef.h>
#define EXIT_SUCCESS 0
#define EXIT_FAILURE 1
#ifdef _WIN32
#define RAND_MAX 32767
#define _MAX_PATH 260
char *_strdup(const char *text);
char *_fullpath(char *to, const char *path, size_t size);
int _putenv(const char *text);
char *_itoa(int n, char *to, int base);
unsigned short _byteswap_ushort(unsigned short n);
unsigned long _byteswap_ulong(unsigned long n);
unsigned long long _byteswap_uint64(unsigned long long n);
void *_aligned_malloc(size_t size, size_t align);
void _aligned_free(void *p);
#else
#define RAND_MAX 2147483647
#endif
typedef struct { int quot, rem; } div_t;
typedef struct { long quot, rem; } ldiv_t;
typedef struct { long long quot, rem; } lldiv_t;
void *malloc(size_t size);
void *calloc(size_t count, size_t size);
void *realloc(void *p, size_t size);
void free(void *p);
_Noreturn void abort(void);
_Noreturn void exit(int code);
_Noreturn void _Exit(int code);
int atexit(void (*f)(void));
char *getenv(const char *name);
int system(const char *command);
int atoi(const char *text);
long atol(const char *text);
long long atoll(const char *text);
double atof(const char *text);
long strtol(const char *text, char **end, int base);
unsigned long strtoul(const char *text, char **end, int base);
long long strtoll(const char *text, char **end, int base);
unsigned long long strtoull(const char *text, char **end, int base);
double strtod(const char *text, char **end);
float strtof(const char *text, char **end);
int rand(void);
void srand(unsigned seed);
void qsort(void *first, size_t count, size_t size, int (*compare)(const void *, const void *));
void *bsearch(const void *key, const void *first, size_t count, size_t size, int (*compare)(const void *, const void *));
int abs(int n);
long labs(long n);
long long llabs(long long n);
div_t div(int a, int b);
ldiv_t ldiv(long a, long b);
lldiv_t lldiv(long long a, long long b);
int mblen(const char *text, size_t size);
int mbtowc(wchar_t *to, const char *text, size_t size);
int wctomb(char *to, wchar_t c);
size_t mbstowcs(wchar_t *to, const char *text, size_t size);
size_t wcstombs(char *to, const wchar_t *text, size_t size);
#ifdef _WIN32
static inline unsigned short _byteswap_ushort(unsigned short x) { return (unsigned short)(x >> 8 | x << 8); }
static inline unsigned long _byteswap_ulong(unsigned long x) { return x >> 24 | x >> 8 & 0xFF00u | x << 8 & 0xFF0000u | x << 24; }
static inline unsigned long long _byteswap_uint64(unsigned long long x) { return (unsigned long long)_byteswap_ulong((unsigned long)x) << 32 | _byteswap_ulong((unsigned long)(x >> 32)); }
static inline unsigned _rotl(unsigned x, int n) { return x << (n & 31) | x >> (-n & 31); }
static inline unsigned _rotr(unsigned x, int n) { return x >> (n & 31) | x << (-n & 31); }
static inline unsigned long long _rotl64(unsigned long long x, int n) { return x << (n & 63) | x >> (-n & 63); }
static inline unsigned long long _rotr64(unsigned long long x, int n) { return x >> (n & 63) | x << (-n & 63); }
#endif
