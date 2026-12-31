/* The C twin of behind.sf */
#include <stdio.h>
typedef unsigned int u32;
typedef long long i64;
typedef float f32;
typedef short i16;
typedef unsigned char u8;
static __attribute__((noinline)) void int_ways(int *c, int *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (c[i] + c[i - w]); } }
static __attribute__((noinline)) void int_last(int *c, int *a, int n, int w, int k) { for (int i = w; i <= n - 1; i++) { c[i] = (c[i - w] + a[0]); } }
static __attribute__((noinline)) void int_best(int *c, int *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = c[i] > c[i - w] + a[1] ? c[i] : (c[i - w] + a[1]); } }
static __attribute__((noinline)) void int_with(int *c, int *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (c[i - w] + a[i]); } }
static __attribute__((noinline)) void int_both(int *c, int *a, int n, int w, int k) { for (int i = w + 1; i < n; i++) { c[i] = (c[i - w] + c[i - w - 1]); } }
static __attribute__((noinline)) void int_less(int *c, int *a, int n, int w, int k) { for (int i = w + 2; i < n; i++) { c[i] = (c[i - w - 2] - c[i]); } }
static __attribute__((noinline)) void int_more(int *c, int *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i + w] = (c[i + w] + c[i] + a[2]); } }
static __attribute__((noinline)) void int_ahead(int *c, int *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i] = (c[i] + c[i + w]); } }
static __attribute__((noinline)) void int_row(int *c, int *a, int n, int w, int k) { for (int x = 0; x < w; x++) { c[k * w + x] = (c[k * w + x] + c[(k - 1) * w + x]); } }
static __attribute__((noinline)) void int_rows(int *c, int *a, int n, int w, int k) { for (int i = 1; i < n / w; i++) { for (int x = 0; x < w; x++) { c[i * w + x] = (c[(i - 1) * w + x] + c[i * w + x]); } } }
static __attribute__((noinline)) void int_chosen(int *c, int *a, int n, int w, int k) { for (int i = w; i < n; i++) { if (c[i - w] > a[3]) { c[i] = (c[i] - c[i - w]); } } }
static __attribute__((noinline)) void int_sum(int *c, int *a, int n, int w, int k) { int s = 0; for (int i = w; i < n; i++) { c[i] = (c[i - w] + c[i]); s = (s + c[i]); } c[0] = s; }
static __attribute__((noinline)) void int_five(int *c, int *a, int n, int w, int k) { for (int i = 5; i < n; i++) { c[i] = (c[i] + c[i - 5]); } }
static __attribute__((noinline)) void int_seven(int *c, int *a, int n, int w, int k) { for (int i = 7; i < n; i++) { c[i] = (c[i] + c[i - 7]); } }
static __attribute__((noinline)) void int_nine(int *c, int *a, int n, int w, int k) { for (int i = 9; i < n; i++) { c[i] = (c[i - 9] + a[i]); } }
static __attribute__((noinline)) void int_twelve(int *c, int *a, int n, int w, int k) { for (int i = 12; i < n; i++) { c[i] = (c[i] + c[i - 12]); } }
static __attribute__((noinline)) void int_many(int *c, int *a, int n, int w, int k) { for (int i = 21; i < n; i++) { c[i] = (c[i] - c[i - 21]); } }
static __attribute__((noinline)) void int_known(int *c, int *a, int n, int w, int k) { for (int i = 11; i < 200; i++) { c[i] = (c[i] + c[i - 11]); } }
static __attribute__((noinline)) void int_ends(int *c, int *a, int n, int w, int k) { int i = w; for (; i < n; i++) { if (a[i] == a[4]) { break; } c[i] = (c[i] + c[i - w]); } c[1] = (int)i; }
static __attribute__((noinline)) void int_apart(int *c, int *a, int n, int w, int k) { int d = w - 3; for (int i = d < 0 ? 3 : w; i < n; i++) { c[i] = (c[i] + c[i - w + 3 - 3]); } }
void int_all(int n, int w, int k) {
    int c[260]; int a[260]; i64 t = 0;
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_ways(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_ways(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_last(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_last(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_best(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_best(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_with(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_with(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_both(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_both(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_less(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_less(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_more(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_more(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_ahead(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_ahead(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_row(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_row(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_rows(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_rows(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_chosen(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_chosen(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_sum(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_sum(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_five(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_five(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_seven(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_seven(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_nine(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_nine(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_twelve(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_twelve(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_many(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_many(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_known(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_known(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_ends(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_ends(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_apart(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (int)((i * 7919) % 13); c[i] = (int)((i * 31) % 7); } int_apart(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    printf("%lld ", t);
}
static __attribute__((noinline)) void u32_ways(u32 *c, u32 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (c[i] + c[i - w]); } }
static __attribute__((noinline)) void u32_last(u32 *c, u32 *a, int n, int w, int k) { for (int i = w; i <= n - 1; i++) { c[i] = (c[i - w] + a[0]); } }
static __attribute__((noinline)) void u32_best(u32 *c, u32 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = c[i] > c[i - w] + a[1] ? c[i] : (c[i - w] + a[1]); } }
static __attribute__((noinline)) void u32_with(u32 *c, u32 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (c[i - w] + a[i]); } }
static __attribute__((noinline)) void u32_both(u32 *c, u32 *a, int n, int w, int k) { for (int i = w + 1; i < n; i++) { c[i] = (c[i - w] + c[i - w - 1]); } }
static __attribute__((noinline)) void u32_less(u32 *c, u32 *a, int n, int w, int k) { for (int i = w + 2; i < n; i++) { c[i] = (c[i - w - 2] - c[i]); } }
static __attribute__((noinline)) void u32_more(u32 *c, u32 *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i + w] = (c[i + w] + c[i] + a[2]); } }
static __attribute__((noinline)) void u32_ahead(u32 *c, u32 *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i] = (c[i] + c[i + w]); } }
static __attribute__((noinline)) void u32_row(u32 *c, u32 *a, int n, int w, int k) { for (int x = 0; x < w; x++) { c[k * w + x] = (c[k * w + x] + c[(k - 1) * w + x]); } }
static __attribute__((noinline)) void u32_rows(u32 *c, u32 *a, int n, int w, int k) { for (int i = 1; i < n / w; i++) { for (int x = 0; x < w; x++) { c[i * w + x] = (c[(i - 1) * w + x] + c[i * w + x]); } } }
static __attribute__((noinline)) void u32_chosen(u32 *c, u32 *a, int n, int w, int k) { for (int i = w; i < n; i++) { if (c[i - w] > a[3]) { c[i] = (c[i] - c[i - w]); } } }
static __attribute__((noinline)) void u32_sum(u32 *c, u32 *a, int n, int w, int k) { u32 s = 0; for (int i = w; i < n; i++) { c[i] = (c[i - w] + c[i]); s = (s + c[i]); } c[0] = s; }
static __attribute__((noinline)) void u32_five(u32 *c, u32 *a, int n, int w, int k) { for (int i = 5; i < n; i++) { c[i] = (c[i] + c[i - 5]); } }
static __attribute__((noinline)) void u32_seven(u32 *c, u32 *a, int n, int w, int k) { for (int i = 7; i < n; i++) { c[i] = (c[i] + c[i - 7]); } }
static __attribute__((noinline)) void u32_nine(u32 *c, u32 *a, int n, int w, int k) { for (int i = 9; i < n; i++) { c[i] = (c[i - 9] + a[i]); } }
static __attribute__((noinline)) void u32_twelve(u32 *c, u32 *a, int n, int w, int k) { for (int i = 12; i < n; i++) { c[i] = (c[i] + c[i - 12]); } }
static __attribute__((noinline)) void u32_many(u32 *c, u32 *a, int n, int w, int k) { for (int i = 21; i < n; i++) { c[i] = (c[i] - c[i - 21]); } }
static __attribute__((noinline)) void u32_known(u32 *c, u32 *a, int n, int w, int k) { for (int i = 11; i < 200; i++) { c[i] = (c[i] + c[i - 11]); } }
static __attribute__((noinline)) void u32_ends(u32 *c, u32 *a, int n, int w, int k) { int i = w; for (; i < n; i++) { if (a[i] == a[4]) { break; } c[i] = (c[i] + c[i - w]); } c[1] = (u32)i; }
static __attribute__((noinline)) void u32_apart(u32 *c, u32 *a, int n, int w, int k) { int d = w - 3; for (int i = d < 0 ? 3 : w; i < n; i++) { c[i] = (c[i] + c[i - w + 3 - 3]); } }
void u32_all(int n, int w, int k) {
    u32 c[260]; u32 a[260]; i64 t = 0;
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_ways(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_ways(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_last(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_last(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_best(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_best(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_with(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_with(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_both(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_both(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_less(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_less(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_more(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_more(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_ahead(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_ahead(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_row(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_row(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_rows(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_rows(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_chosen(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_chosen(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_sum(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_sum(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_five(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_five(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_seven(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_seven(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_nine(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_nine(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_twelve(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_twelve(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_many(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_many(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_known(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_known(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_ends(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_ends(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_apart(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u32)((i * 7919) % 13); c[i] = (u32)((i * 31) % 7); } u32_apart(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    printf("%lld ", t);
}
static __attribute__((noinline)) void i64_ways(i64 *c, i64 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (c[i] + c[i - w]); } }
static __attribute__((noinline)) void i64_last(i64 *c, i64 *a, int n, int w, int k) { for (int i = w; i <= n - 1; i++) { c[i] = (c[i - w] + a[0]); } }
static __attribute__((noinline)) void i64_best(i64 *c, i64 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = c[i] > c[i - w] + a[1] ? c[i] : (c[i - w] + a[1]); } }
static __attribute__((noinline)) void i64_with(i64 *c, i64 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (c[i - w] + a[i]); } }
static __attribute__((noinline)) void i64_both(i64 *c, i64 *a, int n, int w, int k) { for (int i = w + 1; i < n; i++) { c[i] = (c[i - w] + c[i - w - 1]); } }
static __attribute__((noinline)) void i64_less(i64 *c, i64 *a, int n, int w, int k) { for (int i = w + 2; i < n; i++) { c[i] = (c[i - w - 2] - c[i]); } }
static __attribute__((noinline)) void i64_more(i64 *c, i64 *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i + w] = (c[i + w] + c[i] + a[2]); } }
static __attribute__((noinline)) void i64_ahead(i64 *c, i64 *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i] = (c[i] + c[i + w]); } }
static __attribute__((noinline)) void i64_row(i64 *c, i64 *a, int n, int w, int k) { for (int x = 0; x < w; x++) { c[k * w + x] = (c[k * w + x] + c[(k - 1) * w + x]); } }
static __attribute__((noinline)) void i64_rows(i64 *c, i64 *a, int n, int w, int k) { for (int i = 1; i < n / w; i++) { for (int x = 0; x < w; x++) { c[i * w + x] = (c[(i - 1) * w + x] + c[i * w + x]); } } }
static __attribute__((noinline)) void i64_chosen(i64 *c, i64 *a, int n, int w, int k) { for (int i = w; i < n; i++) { if (c[i - w] > a[3]) { c[i] = (c[i] - c[i - w]); } } }
static __attribute__((noinline)) void i64_sum(i64 *c, i64 *a, int n, int w, int k) { i64 s = 0; for (int i = w; i < n; i++) { c[i] = (c[i - w] + c[i]); s = (s + c[i]); } c[0] = s; }
static __attribute__((noinline)) void i64_five(i64 *c, i64 *a, int n, int w, int k) { for (int i = 5; i < n; i++) { c[i] = (c[i] + c[i - 5]); } }
static __attribute__((noinline)) void i64_seven(i64 *c, i64 *a, int n, int w, int k) { for (int i = 7; i < n; i++) { c[i] = (c[i] + c[i - 7]); } }
static __attribute__((noinline)) void i64_nine(i64 *c, i64 *a, int n, int w, int k) { for (int i = 9; i < n; i++) { c[i] = (c[i - 9] + a[i]); } }
static __attribute__((noinline)) void i64_twelve(i64 *c, i64 *a, int n, int w, int k) { for (int i = 12; i < n; i++) { c[i] = (c[i] + c[i - 12]); } }
static __attribute__((noinline)) void i64_many(i64 *c, i64 *a, int n, int w, int k) { for (int i = 21; i < n; i++) { c[i] = (c[i] - c[i - 21]); } }
static __attribute__((noinline)) void i64_known(i64 *c, i64 *a, int n, int w, int k) { for (int i = 11; i < 200; i++) { c[i] = (c[i] + c[i - 11]); } }
static __attribute__((noinline)) void i64_ends(i64 *c, i64 *a, int n, int w, int k) { int i = w; for (; i < n; i++) { if (a[i] == a[4]) { break; } c[i] = (c[i] + c[i - w]); } c[1] = (i64)i; }
static __attribute__((noinline)) void i64_apart(i64 *c, i64 *a, int n, int w, int k) { int d = w - 3; for (int i = d < 0 ? 3 : w; i < n; i++) { c[i] = (c[i] + c[i - w + 3 - 3]); } }
void i64_all(int n, int w, int k) {
    i64 c[260]; i64 a[260]; i64 t = 0;
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_ways(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_ways(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_last(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_last(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_best(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_best(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_with(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_with(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_both(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_both(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_less(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_less(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_more(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_more(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_ahead(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_ahead(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_row(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_row(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_rows(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_rows(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_chosen(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_chosen(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_sum(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_sum(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_five(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_five(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_seven(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_seven(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_nine(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_nine(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_twelve(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_twelve(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_many(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_many(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_known(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_known(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_ends(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_ends(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_apart(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i64)((i * 7919) % 13); c[i] = (i64)((i * 31) % 7); } i64_apart(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    printf("%lld ", t);
}
static __attribute__((noinline)) void double_ways(double *c, double *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (c[i] + c[i - w]); } }
static __attribute__((noinline)) void double_last(double *c, double *a, int n, int w, int k) { for (int i = w; i <= n - 1; i++) { c[i] = (c[i - w] + a[0]); } }
static __attribute__((noinline)) void double_best(double *c, double *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = c[i] > c[i - w] + a[1] ? c[i] : (c[i - w] + a[1]); } }
static __attribute__((noinline)) void double_with(double *c, double *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (c[i - w] + a[i]); } }
static __attribute__((noinline)) void double_both(double *c, double *a, int n, int w, int k) { for (int i = w + 1; i < n; i++) { c[i] = (c[i - w] + c[i - w - 1]); } }
static __attribute__((noinline)) void double_less(double *c, double *a, int n, int w, int k) { for (int i = w + 2; i < n; i++) { c[i] = (c[i - w - 2] - c[i]); } }
static __attribute__((noinline)) void double_more(double *c, double *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i + w] = (c[i + w] + c[i] + a[2]); } }
static __attribute__((noinline)) void double_ahead(double *c, double *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i] = (c[i] + c[i + w]); } }
static __attribute__((noinline)) void double_row(double *c, double *a, int n, int w, int k) { for (int x = 0; x < w; x++) { c[k * w + x] = (c[k * w + x] + c[(k - 1) * w + x]); } }
static __attribute__((noinline)) void double_rows(double *c, double *a, int n, int w, int k) { for (int i = 1; i < n / w; i++) { for (int x = 0; x < w; x++) { c[i * w + x] = (c[(i - 1) * w + x] + c[i * w + x]); } } }
static __attribute__((noinline)) void double_chosen(double *c, double *a, int n, int w, int k) { for (int i = w; i < n; i++) { if (c[i - w] > a[3]) { c[i] = (c[i] - c[i - w]); } } }
static __attribute__((noinline)) void double_sum(double *c, double *a, int n, int w, int k) { double s = 0; for (int i = w; i < n; i++) { c[i] = (c[i - w] + c[i]); s = (s + c[i]); } c[0] = s; }
static __attribute__((noinline)) void double_five(double *c, double *a, int n, int w, int k) { for (int i = 5; i < n; i++) { c[i] = (c[i] + c[i - 5]); } }
static __attribute__((noinline)) void double_seven(double *c, double *a, int n, int w, int k) { for (int i = 7; i < n; i++) { c[i] = (c[i] + c[i - 7]); } }
static __attribute__((noinline)) void double_nine(double *c, double *a, int n, int w, int k) { for (int i = 9; i < n; i++) { c[i] = (c[i - 9] + a[i]); } }
static __attribute__((noinline)) void double_twelve(double *c, double *a, int n, int w, int k) { for (int i = 12; i < n; i++) { c[i] = (c[i] + c[i - 12]); } }
static __attribute__((noinline)) void double_many(double *c, double *a, int n, int w, int k) { for (int i = 21; i < n; i++) { c[i] = (c[i] - c[i - 21]); } }
static __attribute__((noinline)) void double_known(double *c, double *a, int n, int w, int k) { for (int i = 11; i < 200; i++) { c[i] = (c[i] + c[i - 11]); } }
static __attribute__((noinline)) void double_ends(double *c, double *a, int n, int w, int k) { int i = w; for (; i < n; i++) { if (a[i] == a[4]) { break; } c[i] = (c[i] + c[i - w]); } c[1] = (double)i; }
static __attribute__((noinline)) void double_apart(double *c, double *a, int n, int w, int k) { int d = w - 3; for (int i = d < 0 ? 3 : w; i < n; i++) { c[i] = (c[i] + c[i - w + 3 - 3]); } }
void double_all(int n, int w, int k) {
    double c[260]; double a[260]; double t = 0;
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_ways(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_ways(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_last(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_last(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_best(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_best(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_with(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_with(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_both(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_both(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_less(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_less(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_more(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_more(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_ahead(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_ahead(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_row(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_row(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_rows(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_rows(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_chosen(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_chosen(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_sum(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_sum(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_five(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_five(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_seven(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_seven(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_nine(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_nine(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_twelve(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_twelve(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_many(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_many(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_known(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_known(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_ends(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_ends(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_apart(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (double)((i * 7919) % 13); c[i] = (double)((i * 31) % 7); } double_apart(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    printf("%.17g ", t);
}
static __attribute__((noinline)) void f32_ways(f32 *c, f32 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (f32)(c[i] + c[i - w]); } }
static __attribute__((noinline)) void f32_last(f32 *c, f32 *a, int n, int w, int k) { for (int i = w; i <= n - 1; i++) { c[i] = (f32)(c[i - w] + a[0]); } }
static __attribute__((noinline)) void f32_best(f32 *c, f32 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = c[i] > c[i - w] + a[1] ? c[i] : (f32)(c[i - w] + a[1]); } }
static __attribute__((noinline)) void f32_with(f32 *c, f32 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (f32)(c[i - w] + a[i]); } }
static __attribute__((noinline)) void f32_both(f32 *c, f32 *a, int n, int w, int k) { for (int i = w + 1; i < n; i++) { c[i] = (f32)(c[i - w] + c[i - w - 1]); } }
static __attribute__((noinline)) void f32_less(f32 *c, f32 *a, int n, int w, int k) { for (int i = w + 2; i < n; i++) { c[i] = (f32)(c[i - w - 2] - c[i]); } }
static __attribute__((noinline)) void f32_more(f32 *c, f32 *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i + w] = (f32)(c[i + w] + c[i] + a[2]); } }
static __attribute__((noinline)) void f32_ahead(f32 *c, f32 *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i] = (f32)(c[i] + c[i + w]); } }
static __attribute__((noinline)) void f32_row(f32 *c, f32 *a, int n, int w, int k) { for (int x = 0; x < w; x++) { c[k * w + x] = (f32)(c[k * w + x] + c[(k - 1) * w + x]); } }
static __attribute__((noinline)) void f32_rows(f32 *c, f32 *a, int n, int w, int k) { for (int i = 1; i < n / w; i++) { for (int x = 0; x < w; x++) { c[i * w + x] = (f32)(c[(i - 1) * w + x] + c[i * w + x]); } } }
static __attribute__((noinline)) void f32_chosen(f32 *c, f32 *a, int n, int w, int k) { for (int i = w; i < n; i++) { if (c[i - w] > a[3]) { c[i] = (f32)(c[i] - c[i - w]); } } }
static __attribute__((noinline)) void f32_sum(f32 *c, f32 *a, int n, int w, int k) { f32 s = 0; for (int i = w; i < n; i++) { c[i] = (f32)(c[i - w] + c[i]); s = (f32)(s + c[i]); } c[0] = s; }
static __attribute__((noinline)) void f32_five(f32 *c, f32 *a, int n, int w, int k) { for (int i = 5; i < n; i++) { c[i] = (f32)(c[i] + c[i - 5]); } }
static __attribute__((noinline)) void f32_seven(f32 *c, f32 *a, int n, int w, int k) { for (int i = 7; i < n; i++) { c[i] = (f32)(c[i] + c[i - 7]); } }
static __attribute__((noinline)) void f32_nine(f32 *c, f32 *a, int n, int w, int k) { for (int i = 9; i < n; i++) { c[i] = (f32)(c[i - 9] + a[i]); } }
static __attribute__((noinline)) void f32_twelve(f32 *c, f32 *a, int n, int w, int k) { for (int i = 12; i < n; i++) { c[i] = (f32)(c[i] + c[i - 12]); } }
static __attribute__((noinline)) void f32_many(f32 *c, f32 *a, int n, int w, int k) { for (int i = 21; i < n; i++) { c[i] = (f32)(c[i] - c[i - 21]); } }
static __attribute__((noinline)) void f32_known(f32 *c, f32 *a, int n, int w, int k) { for (int i = 11; i < 200; i++) { c[i] = (f32)(c[i] + c[i - 11]); } }
static __attribute__((noinline)) void f32_ends(f32 *c, f32 *a, int n, int w, int k) { int i = w; for (; i < n; i++) { if (a[i] == a[4]) { break; } c[i] = (f32)(c[i] + c[i - w]); } c[1] = (f32)i; }
static __attribute__((noinline)) void f32_apart(f32 *c, f32 *a, int n, int w, int k) { int d = w - 3; for (int i = d < 0 ? 3 : w; i < n; i++) { c[i] = (f32)(c[i] + c[i - w + 3 - 3]); } }
void f32_all(int n, int w, int k) {
    f32 c[260]; f32 a[260]; double t = 0;
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_ways(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_ways(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_last(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_last(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_best(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_best(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_with(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_with(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_both(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_both(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_less(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_less(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_more(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_more(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_ahead(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_ahead(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_row(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_row(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_rows(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_rows(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_chosen(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_chosen(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_sum(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_sum(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_five(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_five(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_seven(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_seven(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_nine(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_nine(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_twelve(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_twelve(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_many(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_many(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_known(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_known(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_ends(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_ends(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_apart(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (f32)((i * 7919) % 13); c[i] = (f32)((i * 31) % 7); } f32_apart(c, a, n, w, k); for (int i = 0; i < n; i++) { if (c[i] > 1000000.0) { c[i] = 1; } if (c[i] < -1000000.0) { c[i] = 2; } } for (int i = 0; i < 260; i++) { t = t * 0.75 + c[i]; }
    printf("%.17g ", t);
}
static __attribute__((noinline)) void i16_ways(i16 *c, i16 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (i16)(c[i] + c[i - w]); } }
static __attribute__((noinline)) void i16_last(i16 *c, i16 *a, int n, int w, int k) { for (int i = w; i <= n - 1; i++) { c[i] = (i16)(c[i - w] + a[0]); } }
static __attribute__((noinline)) void i16_best(i16 *c, i16 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = c[i] > c[i - w] + a[1] ? c[i] : (i16)(c[i - w] + a[1]); } }
static __attribute__((noinline)) void i16_with(i16 *c, i16 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (i16)(c[i - w] + a[i]); } }
static __attribute__((noinline)) void i16_both(i16 *c, i16 *a, int n, int w, int k) { for (int i = w + 1; i < n; i++) { c[i] = (i16)(c[i - w] + c[i - w - 1]); } }
static __attribute__((noinline)) void i16_less(i16 *c, i16 *a, int n, int w, int k) { for (int i = w + 2; i < n; i++) { c[i] = (i16)(c[i - w - 2] - c[i]); } }
static __attribute__((noinline)) void i16_more(i16 *c, i16 *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i + w] = (i16)(c[i + w] + c[i] + a[2]); } }
static __attribute__((noinline)) void i16_ahead(i16 *c, i16 *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i] = (i16)(c[i] + c[i + w]); } }
static __attribute__((noinline)) void i16_row(i16 *c, i16 *a, int n, int w, int k) { for (int x = 0; x < w; x++) { c[k * w + x] = (i16)(c[k * w + x] + c[(k - 1) * w + x]); } }
static __attribute__((noinline)) void i16_rows(i16 *c, i16 *a, int n, int w, int k) { for (int i = 1; i < n / w; i++) { for (int x = 0; x < w; x++) { c[i * w + x] = (i16)(c[(i - 1) * w + x] + c[i * w + x]); } } }
static __attribute__((noinline)) void i16_chosen(i16 *c, i16 *a, int n, int w, int k) { for (int i = w; i < n; i++) { if (c[i - w] > a[3]) { c[i] = (i16)(c[i] - c[i - w]); } } }
static __attribute__((noinline)) void i16_sum(i16 *c, i16 *a, int n, int w, int k) { i16 s = 0; for (int i = w; i < n; i++) { c[i] = (i16)(c[i - w] + c[i]); s = (i16)(s + c[i]); } c[0] = s; }
static __attribute__((noinline)) void i16_five(i16 *c, i16 *a, int n, int w, int k) { for (int i = 5; i < n; i++) { c[i] = (i16)(c[i] + c[i - 5]); } }
static __attribute__((noinline)) void i16_seven(i16 *c, i16 *a, int n, int w, int k) { for (int i = 7; i < n; i++) { c[i] = (i16)(c[i] + c[i - 7]); } }
static __attribute__((noinline)) void i16_nine(i16 *c, i16 *a, int n, int w, int k) { for (int i = 9; i < n; i++) { c[i] = (i16)(c[i - 9] + a[i]); } }
static __attribute__((noinline)) void i16_twelve(i16 *c, i16 *a, int n, int w, int k) { for (int i = 12; i < n; i++) { c[i] = (i16)(c[i] + c[i - 12]); } }
static __attribute__((noinline)) void i16_many(i16 *c, i16 *a, int n, int w, int k) { for (int i = 21; i < n; i++) { c[i] = (i16)(c[i] - c[i - 21]); } }
static __attribute__((noinline)) void i16_known(i16 *c, i16 *a, int n, int w, int k) { for (int i = 11; i < 200; i++) { c[i] = (i16)(c[i] + c[i - 11]); } }
static __attribute__((noinline)) void i16_ends(i16 *c, i16 *a, int n, int w, int k) { int i = w; for (; i < n; i++) { if (a[i] == a[4]) { break; } c[i] = (i16)(c[i] + c[i - w]); } c[1] = (i16)i; }
static __attribute__((noinline)) void i16_apart(i16 *c, i16 *a, int n, int w, int k) { int d = w - 3; for (int i = d < 0 ? 3 : w; i < n; i++) { c[i] = (i16)(c[i] + c[i - w + 3 - 3]); } }
void i16_all(int n, int w, int k) {
    i16 c[260]; i16 a[260]; i64 t = 0;
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_ways(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_ways(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_last(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_last(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_best(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_best(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_with(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_with(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_both(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_both(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_less(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_less(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_more(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_more(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_ahead(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_ahead(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_row(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_row(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_rows(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_rows(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_chosen(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_chosen(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_sum(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_sum(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_five(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_five(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_seven(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_seven(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_nine(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_nine(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_twelve(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_twelve(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_many(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_many(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_known(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_known(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_ends(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_ends(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_apart(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (i16)((i * 7919) % 13); c[i] = (i16)((i * 31) % 7); } i16_apart(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    printf("%lld ", t);
}
static __attribute__((noinline)) void u8_ways(u8 *c, u8 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (u8)(c[i] + c[i - w]); } }
static __attribute__((noinline)) void u8_last(u8 *c, u8 *a, int n, int w, int k) { for (int i = w; i <= n - 1; i++) { c[i] = (u8)(c[i - w] + a[0]); } }
static __attribute__((noinline)) void u8_best(u8 *c, u8 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = c[i] > c[i - w] + a[1] ? c[i] : (u8)(c[i - w] + a[1]); } }
static __attribute__((noinline)) void u8_with(u8 *c, u8 *a, int n, int w, int k) { for (int i = w; i < n; i++) { c[i] = (u8)(c[i - w] + a[i]); } }
static __attribute__((noinline)) void u8_both(u8 *c, u8 *a, int n, int w, int k) { for (int i = w + 1; i < n; i++) { c[i] = (u8)(c[i - w] + c[i - w - 1]); } }
static __attribute__((noinline)) void u8_less(u8 *c, u8 *a, int n, int w, int k) { for (int i = w + 2; i < n; i++) { c[i] = (u8)(c[i - w - 2] - c[i]); } }
static __attribute__((noinline)) void u8_more(u8 *c, u8 *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i + w] = (u8)(c[i + w] + c[i] + a[2]); } }
static __attribute__((noinline)) void u8_ahead(u8 *c, u8 *a, int n, int w, int k) { for (int i = 0; i < n - w; i++) { c[i] = (u8)(c[i] + c[i + w]); } }
static __attribute__((noinline)) void u8_row(u8 *c, u8 *a, int n, int w, int k) { for (int x = 0; x < w; x++) { c[k * w + x] = (u8)(c[k * w + x] + c[(k - 1) * w + x]); } }
static __attribute__((noinline)) void u8_rows(u8 *c, u8 *a, int n, int w, int k) { for (int i = 1; i < n / w; i++) { for (int x = 0; x < w; x++) { c[i * w + x] = (u8)(c[(i - 1) * w + x] + c[i * w + x]); } } }
static __attribute__((noinline)) void u8_chosen(u8 *c, u8 *a, int n, int w, int k) { for (int i = w; i < n; i++) { if (c[i - w] > a[3]) { c[i] = (u8)(c[i] - c[i - w]); } } }
static __attribute__((noinline)) void u8_sum(u8 *c, u8 *a, int n, int w, int k) { u8 s = 0; for (int i = w; i < n; i++) { c[i] = (u8)(c[i - w] + c[i]); s = (u8)(s + c[i]); } c[0] = s; }
static __attribute__((noinline)) void u8_five(u8 *c, u8 *a, int n, int w, int k) { for (int i = 5; i < n; i++) { c[i] = (u8)(c[i] + c[i - 5]); } }
static __attribute__((noinline)) void u8_seven(u8 *c, u8 *a, int n, int w, int k) { for (int i = 7; i < n; i++) { c[i] = (u8)(c[i] + c[i - 7]); } }
static __attribute__((noinline)) void u8_nine(u8 *c, u8 *a, int n, int w, int k) { for (int i = 9; i < n; i++) { c[i] = (u8)(c[i - 9] + a[i]); } }
static __attribute__((noinline)) void u8_twelve(u8 *c, u8 *a, int n, int w, int k) { for (int i = 12; i < n; i++) { c[i] = (u8)(c[i] + c[i - 12]); } }
static __attribute__((noinline)) void u8_many(u8 *c, u8 *a, int n, int w, int k) { for (int i = 21; i < n; i++) { c[i] = (u8)(c[i] - c[i - 21]); } }
static __attribute__((noinline)) void u8_known(u8 *c, u8 *a, int n, int w, int k) { for (int i = 11; i < 200; i++) { c[i] = (u8)(c[i] + c[i - 11]); } }
static __attribute__((noinline)) void u8_ends(u8 *c, u8 *a, int n, int w, int k) { int i = w; for (; i < n; i++) { if (a[i] == a[4]) { break; } c[i] = (u8)(c[i] + c[i - w]); } c[1] = (u8)i; }
static __attribute__((noinline)) void u8_apart(u8 *c, u8 *a, int n, int w, int k) { int d = w - 3; for (int i = d < 0 ? 3 : w; i < n; i++) { c[i] = (u8)(c[i] + c[i - w + 3 - 3]); } }
void u8_all(int n, int w, int k) {
    u8 c[260]; u8 a[260]; i64 t = 0;
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_ways(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_ways(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_last(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_last(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_best(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_best(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_with(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_with(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_both(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_both(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_less(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_less(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_more(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_more(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_ahead(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_ahead(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_row(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_row(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_rows(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_rows(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_chosen(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_chosen(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_sum(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_sum(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_five(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_five(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_seven(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_seven(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_nine(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_nine(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_twelve(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_twelve(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_many(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_many(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_known(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_known(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_ends(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_ends(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_apart(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    for (int i = 0; i < 260; i++) { a[i] = (u8)((i * 7919) % 13); c[i] = (u8)((i * 31) % 7); } u8_apart(c, a, n, w, k);  for (int i = 0; i < 260; i++) { t = t * 31 + (i64)c[i]; }
    printf("%lld ", t);
}
int main() {
    for (int w = 1; w <= 60; w += w < 18 ? 1 : 7) {
        for (int m = 0; m < 3; m++) {
            int n = m == 0 ? w + 1 : m == 1 ? w * 2 + 5 : 229;
            if (m == w % 3) { int_all(n < 200 ? 200 + m : n, w, m + 1); } if (m < 2) { int_all(n, w, 1); }
            if (m == w % 3) { u32_all(n < 200 ? 200 + m : n, w, m + 1); } if (m < 2) { u32_all(n, w, 1); }
            if (m == w % 3) { i64_all(n < 200 ? 200 + m : n, w, m + 1); } if (m < 2) { i64_all(n, w, 1); }
            if (m == w % 3) { double_all(n < 200 ? 200 + m : n, w, m + 1); } if (m < 2) { double_all(n, w, 1); }
            if (m == w % 3) { f32_all(n < 200 ? 200 + m : n, w, m + 1); } if (m < 2) { f32_all(n, w, 1); }
            if (m == w % 3) { i16_all(n < 200 ? 200 + m : n, w, m + 1); } if (m < 2) { i16_all(n, w, 1); }
            if (m == w % 3) { u8_all(n < 200 ? 200 + m : n, w, m + 1); } if (m < 2) { u8_all(n, w, 1); }
            printf("\n");
        }
    }
    return 0;
}
