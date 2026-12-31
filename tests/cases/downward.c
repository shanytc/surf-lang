/* The C twin of downward.sf */
#include <stdio.h>
#define AT(i) ((i) < 0 ? (i) + 130 : (i))
typedef unsigned int u32;
typedef long long i64;
typedef unsigned char u8;
typedef signed char i8;
typedef unsigned short u16;
typedef short i16;
typedef double f64;
typedef float f32;
static __attribute__((noinline)) void int_along(int *c, int *a, int *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 1] = c[j]; } }
static __attribute__((noinline)) void int_along_list(int *c, int *a, int *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 1)] = c[AT(j)]; } }
static __attribute__((noinline)) void int_turn(int *c, int *a, int *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j] = a[n - 1 - j]; } }
static __attribute__((noinline)) void int_turn_list(int *c, int *a, int *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j)] = a[AT(n - 1 - j)]; } }
static __attribute__((noinline)) void int_back(int *c, int *a, int *b, int n, int w) { for (int j = n; j > 0; j--) { c[n - j] = a[j]; } }
static __attribute__((noinline)) void int_back_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j > 0; j--) { c[AT(n - j)] = a[AT(j)]; } }
static __attribute__((noinline)) void int_knap(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j] > c[j - w] + a[1] ? c[j] : c[j - w] + a[1]; } }
static __attribute__((noinline)) void int_knap_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j)] > c[AT(j - w)] + a[AT(1)] ? c[AT(j)] : c[AT(j - w)] + a[AT(1)]; } }
static __attribute__((noinline)) void int_less(int *c, int *a, int *b, int n, int w) { for (int j = n; j > w; --j) { c[j] = c[j - w] + a[j]; } }
static __attribute__((noinline)) void int_less_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j > w; --j) { c[AT(j)] = c[AT(j - w)] + a[AT(j)]; } }
static __attribute__((noinline)) void int_ahead(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j + w] + a[j]; } }
static __attribute__((noinline)) void int_ahead_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j + w)] + a[AT(j)]; } }
static __attribute__((noinline)) void int_nearby(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j - 1] + c[j + 1]; } }
static __attribute__((noinline)) void int_nearby_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j - 1)] + c[AT(j + 1)]; } }
static __attribute__((noinline)) void int_below(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j - 1] + a[j - 2] + b[j + 3]; } }
static __attribute__((noinline)) void int_below_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j - 1)] + a[AT(j - 2)] + b[AT(j + 3)]; } }
static __attribute__((noinline)) void int_numbers(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (int)(a[j] + j); } }
static __attribute__((noinline)) void int_numbers_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (int)(a[AT(j)] + j); } }
static __attribute__((noinline)) void int_chosen(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[j] > b[j]) { c[j] = b[j]; } } }
static __attribute__((noinline)) void int_chosen_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { c[AT(j)] = b[AT(j)]; } } }
static __attribute__((noinline)) void int_most(int *c, int *a, int *b, int n, int w) { int m = a[0]; for (int j = n; j >= w; j--) { if (a[j] > m) { m = a[j]; } } c[0] = m; }
static __attribute__((noinline)) void int_most_list(int *c, int *a, int *b, int n, int w) { int m = a[AT(0)]; for (int j = n; j >= w; j--) { if (a[AT(j)] > m) { m = a[AT(j)]; } } c[AT(0)] = m; }
static __attribute__((noinline)) void int_least(int *c, int *a, int *b, int n, int w) { int m = a[0]; for (int j = n; j > w; j--) { m = a[j] < m ? a[j] : m; } c[0] = m; }
static __attribute__((noinline)) void int_least_list(int *c, int *a, int *b, int n, int w) { int m = a[AT(0)]; for (int j = n; j > w; j--) { m = a[AT(j)] < m ? a[AT(j)] : m; } c[AT(0)] = m; }
static __attribute__((noinline)) void int_some(int *c, int *a, int *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[j] > b[j]) { s++; } } c[1] = (int)s; }
static __attribute__((noinline)) void int_some_list(int *c, int *a, int *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { s++; } } c[AT(1)] = (int)s; }
static __attribute__((noinline)) void int_stops(int *c, int *a, int *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[j] == b[j]) { break; } c[j] = a[j]; } c[2] = (int)j; }
static __attribute__((noinline)) void int_stops_list(int *c, int *a, int *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[AT(j)] == b[AT(j)]) { break; } c[AT(j)] = a[AT(j)]; } c[AT(2)] = (int)j; }
static __attribute__((noinline)) void int_while(int *c, int *a, int *b, int n, int w) { int j = n; while (j >= w) { c[j] = a[j] + b[j]; j -= 1; } c[3] = (int)j; }
static __attribute__((noinline)) void int_while_list(int *c, int *a, int *b, int n, int w) { int j = n; while (j >= w) { c[AT(j)] = a[AT(j)] + b[AT(j)]; j -= 1; } c[AT(3)] = (int)j; }
static __attribute__((noinline)) void int_every(int *c, int *a, int *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[j] = a[j] + c[j]; } }
static __attribute__((noinline)) void int_every_list(int *c, int *a, int *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[AT(j)] = a[AT(j)] + c[AT(j)]; } }
static __attribute__((noinline)) void int_both(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j]; b[j] = c[j - w]; } }
static __attribute__((noinline)) void int_both_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)]; b[AT(j)] = c[AT(j - w)]; } }
static __attribute__((noinline)) void int_named(int *c, int *a, int *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[j] = a[i]; } }
static __attribute__((noinline)) void int_named_list(int *c, int *a, int *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[AT(j)] = a[AT(i)]; } }
static __attribute__((noinline)) void int_twice(int *c, int *a, int *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[q] = a[p] + b[q]; } }
static __attribute__((noinline)) void int_twice_list(int *c, int *a, int *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[AT(q)] = a[AT(p)] + b[AT(q)]; } }
static __attribute__((noinline)) void int_further(int *c, int *a, int *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[i] = a[q] + b[i]; } }
static __attribute__((noinline)) void int_further_list(int *c, int *a, int *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[AT(i)] = a[AT(q)] + b[AT(i)]; } }
static __attribute__((noinline)) void int_kept(int *c, int *a, int *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[i] = a[q]; } c[4] = (int)q; }
static __attribute__((noinline)) void int_kept_list(int *c, int *a, int *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[AT(i)] = a[AT(q)]; } c[AT(4)] = (int)q; }
static __attribute__((noinline)) void int_knaps(int *c, int *a, int *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[j] = c[j] > c[j - 5] + a[i] ? c[j] : c[j - 5] + a[i]; } }
static __attribute__((noinline)) void int_knaps_list(int *c, int *a, int *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[AT(j)] = c[AT(j)] > c[AT(j - 5)] + a[AT(i)] ? c[AT(j)] : c[AT(j - 5)] + a[AT(i)]; } }
static __attribute__((noinline)) void int_sum(int *c, int *a, int *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { s += a[j]; } c[0] = s; }
static __attribute__((noinline)) void int_sum_list(int *c, int *a, int *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { s += a[AT(j)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void int_mixed(int *c, int *a, int *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { s = s * 3 + a[j]; } c[0] = s; }
static __attribute__((noinline)) void int_mixed_list(int *c, int *a, int *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { s = s * 3 + a[AT(j)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void int_bits(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (int)((a[j] ^ c[j - w]) & 63); } }
static __attribute__((noinline)) void int_bits_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (int)((a[AT(j)] ^ c[AT(j - w)]) & 63); } }
static __attribute__((noinline)) void int_range(int *c, int *a, int *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[j] = a[j] + c[j - w]; } }
static __attribute__((noinline)) void int_range_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[AT(j)] = a[AT(j)] + c[AT(j - w)]; } }
static __attribute__((noinline)) void int_rev(int *c, int *a, int *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[j] = a[j] + b[j]; } }
static __attribute__((noinline)) void int_rev_list(int *c, int *a, int *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[AT(j)] = a[AT(j)] + b[AT(j)]; } }
static __attribute__((noinline)) void int_revs(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j]; c[j + 1] = b[j]; } }
static __attribute__((noinline)) void int_revs_list(int *c, int *a, int *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)]; c[AT(j + 1)] = b[AT(j)]; } }
static __attribute__((noinline)) void int_turned(int *c, int *a, int *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 2] = c[j]; } }
static __attribute__((noinline)) void int_turned_list(int *c, int *a, int *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 2)] = c[AT(j)]; } }
void int_fill(int *c, int *a, int *b) { for (int i = 0; i < 130; i++) { a[i] = (int)((i * 37) % 101 - 40); b[i] = (int)((i * 31) % 59 - 20); c[i] = (int)(i % 7); } }
i64 int_seen(int *c, int *b) { i64 t = 0; for (int i = 0; i < 130; i++) { t = t * 31 + (i64)c[i] * 7 + (i64)b[i]; } return t; }
void int_all(int n, int w) {
    int c[130]; int a[130]; int b[130];
    int_fill(c, a, b); int_along(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_along(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_along(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_along_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_along_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_turn(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_turn(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_turn(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_turn_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_turn_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_back(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_back(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_back(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_back_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_back_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_knap(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_knap(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_knap(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_knap_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_knap_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_less(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_less(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_less(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_less_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_less_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_ahead(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_ahead(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_ahead(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_ahead_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_ahead_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_nearby(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_nearby(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_nearby(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_nearby_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_nearby_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_below(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_below(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_below(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_below_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_below_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_numbers(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_numbers(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_numbers(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_numbers_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_numbers_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_chosen(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_chosen(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_chosen(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_chosen_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_chosen_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_most(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_most(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_most(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_most_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_most_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_least(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_least(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_least(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_least_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_least_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_some(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_some(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_some(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_some_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_some_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_stops(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_stops(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_stops(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_stops_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_stops_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_while(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_while(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_while(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_while_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_while_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_every(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_every(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_every(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_every_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_every_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_both(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_both(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_both(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_both_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_both_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_named(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_named(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_named(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_named_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_named_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_twice(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_twice(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_twice(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_twice_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_twice_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_further(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_further(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_further(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_further_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_further_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_kept(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_kept(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_kept(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_kept_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_kept_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_knaps(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_knaps(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_knaps(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_knaps_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_knaps_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_sum(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_sum(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_sum(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_sum_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_sum_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_mixed(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_mixed(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_mixed(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_mixed_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_mixed_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_bits(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_bits(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_bits(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_bits_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_bits_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_range(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_range(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_range(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_range_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_range_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_rev(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_rev(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_rev(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_rev_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_rev_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_revs(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_revs(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_revs(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_revs_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_revs_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_turned(&c[40], &a[40], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_turned(&c[40], &c[43], &b[40], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_turned(&c[42], &c[40], &c[45], n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_turned_list(c, a, b, n, w); printf("%lld ", int_seen(c, b));
    int_fill(c, a, b); int_turned_list(c, c, b, n, w); printf("%lld ", int_seen(c, b));
    printf("\n");
}
static __attribute__((noinline)) void u32_along(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 1] = c[j]; } }
static __attribute__((noinline)) void u32_along_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 1)] = c[AT(j)]; } }
static __attribute__((noinline)) void u32_turn(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j] = a[n - 1 - j]; } }
static __attribute__((noinline)) void u32_turn_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j)] = a[AT(n - 1 - j)]; } }
static __attribute__((noinline)) void u32_back(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j > 0; j--) { c[n - j] = a[j]; } }
static __attribute__((noinline)) void u32_back_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j > 0; j--) { c[AT(n - j)] = a[AT(j)]; } }
static __attribute__((noinline)) void u32_knap(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j] > c[j - w] + a[1] ? c[j] : c[j - w] + a[1]; } }
static __attribute__((noinline)) void u32_knap_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j)] > c[AT(j - w)] + a[AT(1)] ? c[AT(j)] : c[AT(j - w)] + a[AT(1)]; } }
static __attribute__((noinline)) void u32_less(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j > w; --j) { c[j] = c[j - w] + a[j]; } }
static __attribute__((noinline)) void u32_less_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j > w; --j) { c[AT(j)] = c[AT(j - w)] + a[AT(j)]; } }
static __attribute__((noinline)) void u32_ahead(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j + w] + a[j]; } }
static __attribute__((noinline)) void u32_ahead_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j + w)] + a[AT(j)]; } }
static __attribute__((noinline)) void u32_nearby(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j - 1] + c[j + 1]; } }
static __attribute__((noinline)) void u32_nearby_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j - 1)] + c[AT(j + 1)]; } }
static __attribute__((noinline)) void u32_below(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j - 1] + a[j - 2] + b[j + 3]; } }
static __attribute__((noinline)) void u32_below_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j - 1)] + a[AT(j - 2)] + b[AT(j + 3)]; } }
static __attribute__((noinline)) void u32_numbers(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u32)(a[j] + j); } }
static __attribute__((noinline)) void u32_numbers_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u32)(a[AT(j)] + j); } }
static __attribute__((noinline)) void u32_chosen(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[j] > b[j]) { c[j] = b[j]; } } }
static __attribute__((noinline)) void u32_chosen_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { c[AT(j)] = b[AT(j)]; } } }
static __attribute__((noinline)) void u32_most(u32 *c, u32 *a, u32 *b, int n, int w) { u32 m = a[0]; for (int j = n; j >= w; j--) { if (a[j] > m) { m = a[j]; } } c[0] = m; }
static __attribute__((noinline)) void u32_most_list(u32 *c, u32 *a, u32 *b, int n, int w) { u32 m = a[AT(0)]; for (int j = n; j >= w; j--) { if (a[AT(j)] > m) { m = a[AT(j)]; } } c[AT(0)] = m; }
static __attribute__((noinline)) void u32_least(u32 *c, u32 *a, u32 *b, int n, int w) { u32 m = a[0]; for (int j = n; j > w; j--) { m = a[j] < m ? a[j] : m; } c[0] = m; }
static __attribute__((noinline)) void u32_least_list(u32 *c, u32 *a, u32 *b, int n, int w) { u32 m = a[AT(0)]; for (int j = n; j > w; j--) { m = a[AT(j)] < m ? a[AT(j)] : m; } c[AT(0)] = m; }
static __attribute__((noinline)) void u32_some(u32 *c, u32 *a, u32 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[j] > b[j]) { s++; } } c[1] = (u32)s; }
static __attribute__((noinline)) void u32_some_list(u32 *c, u32 *a, u32 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { s++; } } c[AT(1)] = (u32)s; }
static __attribute__((noinline)) void u32_stops(u32 *c, u32 *a, u32 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[j] == b[j]) { break; } c[j] = a[j]; } c[2] = (u32)j; }
static __attribute__((noinline)) void u32_stops_list(u32 *c, u32 *a, u32 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[AT(j)] == b[AT(j)]) { break; } c[AT(j)] = a[AT(j)]; } c[AT(2)] = (u32)j; }
static __attribute__((noinline)) void u32_while(u32 *c, u32 *a, u32 *b, int n, int w) { int j = n; while (j >= w) { c[j] = a[j] + b[j]; j -= 1; } c[3] = (u32)j; }
static __attribute__((noinline)) void u32_while_list(u32 *c, u32 *a, u32 *b, int n, int w) { int j = n; while (j >= w) { c[AT(j)] = a[AT(j)] + b[AT(j)]; j -= 1; } c[AT(3)] = (u32)j; }
static __attribute__((noinline)) void u32_every(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[j] = a[j] + c[j]; } }
static __attribute__((noinline)) void u32_every_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[AT(j)] = a[AT(j)] + c[AT(j)]; } }
static __attribute__((noinline)) void u32_both(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j]; b[j] = c[j - w]; } }
static __attribute__((noinline)) void u32_both_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)]; b[AT(j)] = c[AT(j - w)]; } }
static __attribute__((noinline)) void u32_named(u32 *c, u32 *a, u32 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[j] = a[i]; } }
static __attribute__((noinline)) void u32_named_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[AT(j)] = a[AT(i)]; } }
static __attribute__((noinline)) void u32_twice(u32 *c, u32 *a, u32 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[q] = a[p] + b[q]; } }
static __attribute__((noinline)) void u32_twice_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[AT(q)] = a[AT(p)] + b[AT(q)]; } }
static __attribute__((noinline)) void u32_further(u32 *c, u32 *a, u32 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[i] = a[q] + b[i]; } }
static __attribute__((noinline)) void u32_further_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[AT(i)] = a[AT(q)] + b[AT(i)]; } }
static __attribute__((noinline)) void u32_kept(u32 *c, u32 *a, u32 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[i] = a[q]; } c[4] = (u32)q; }
static __attribute__((noinline)) void u32_kept_list(u32 *c, u32 *a, u32 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[AT(i)] = a[AT(q)]; } c[AT(4)] = (u32)q; }
static __attribute__((noinline)) void u32_knaps(u32 *c, u32 *a, u32 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[j] = c[j] > c[j - 5] + a[i] ? c[j] : c[j - 5] + a[i]; } }
static __attribute__((noinline)) void u32_knaps_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[AT(j)] = c[AT(j)] > c[AT(j - 5)] + a[AT(i)] ? c[AT(j)] : c[AT(j - 5)] + a[AT(i)]; } }
static __attribute__((noinline)) void u32_sum(u32 *c, u32 *a, u32 *b, int n, int w) { u32 s = 0; for (int j = n; j >= w; j--) { s += a[j]; } c[0] = s; }
static __attribute__((noinline)) void u32_sum_list(u32 *c, u32 *a, u32 *b, int n, int w) { u32 s = 0; for (int j = n; j >= w; j--) { s += a[AT(j)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void u32_mixed(u32 *c, u32 *a, u32 *b, int n, int w) { u32 s = 0; for (int j = n; j >= w; j--) { s = s * 3 + a[j]; } c[0] = s; }
static __attribute__((noinline)) void u32_mixed_list(u32 *c, u32 *a, u32 *b, int n, int w) { u32 s = 0; for (int j = n; j >= w; j--) { s = s * 3 + a[AT(j)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void u32_bits(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u32)((a[j] ^ c[j - w]) & 63); } }
static __attribute__((noinline)) void u32_bits_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u32)((a[AT(j)] ^ c[AT(j - w)]) & 63); } }
static __attribute__((noinline)) void u32_range(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[j] = a[j] + c[j - w]; } }
static __attribute__((noinline)) void u32_range_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[AT(j)] = a[AT(j)] + c[AT(j - w)]; } }
static __attribute__((noinline)) void u32_rev(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[j] = a[j] + b[j]; } }
static __attribute__((noinline)) void u32_rev_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[AT(j)] = a[AT(j)] + b[AT(j)]; } }
static __attribute__((noinline)) void u32_revs(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j]; c[j + 1] = b[j]; } }
static __attribute__((noinline)) void u32_revs_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)]; c[AT(j + 1)] = b[AT(j)]; } }
static __attribute__((noinline)) void u32_turned(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 2] = c[j]; } }
static __attribute__((noinline)) void u32_turned_list(u32 *c, u32 *a, u32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 2)] = c[AT(j)]; } }
void u32_fill(u32 *c, u32 *a, u32 *b) { for (int i = 0; i < 130; i++) { a[i] = (u32)((i * 37) % 101); b[i] = (u32)((i * 31) % 59); c[i] = (u32)(i % 7); } }
i64 u32_seen(u32 *c, u32 *b) { i64 t = 0; for (int i = 0; i < 130; i++) { t = t * 31 + (i64)c[i] * 7 + (i64)b[i]; } return t; }
void u32_all(int n, int w) {
    u32 c[130]; u32 a[130]; u32 b[130];
    u32_fill(c, a, b); u32_along(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_along(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_along(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_along_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_along_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_turn(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_turn(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_turn(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_turn_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_turn_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_back(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_back(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_back(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_back_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_back_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_knap(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_knap(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_knap(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_knap_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_knap_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_less(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_less(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_less(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_less_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_less_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_ahead(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_ahead(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_ahead(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_ahead_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_ahead_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_nearby(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_nearby(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_nearby(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_nearby_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_nearby_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_below(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_below(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_below(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_below_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_below_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_numbers(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_numbers(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_numbers(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_numbers_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_numbers_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_chosen(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_chosen(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_chosen(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_chosen_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_chosen_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_most(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_most(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_most(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_most_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_most_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_least(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_least(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_least(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_least_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_least_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_some(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_some(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_some(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_some_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_some_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_stops(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_stops(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_stops(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_stops_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_stops_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_while(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_while(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_while(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_while_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_while_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_every(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_every(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_every(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_every_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_every_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_both(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_both(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_both(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_both_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_both_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_named(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_named(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_named(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_named_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_named_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_twice(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_twice(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_twice(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_twice_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_twice_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_further(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_further(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_further(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_further_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_further_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_kept(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_kept(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_kept(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_kept_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_kept_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_knaps(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_knaps(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_knaps(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_knaps_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_knaps_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_sum(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_sum(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_sum(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_sum_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_sum_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_mixed(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_mixed(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_mixed(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_mixed_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_mixed_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_bits(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_bits(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_bits(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_bits_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_bits_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_range(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_range(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_range(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_range_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_range_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_rev(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_rev(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_rev(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_rev_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_rev_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_revs(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_revs(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_revs(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_revs_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_revs_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_turned(&c[40], &a[40], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_turned(&c[40], &c[43], &b[40], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_turned(&c[42], &c[40], &c[45], n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_turned_list(c, a, b, n, w); printf("%lld ", u32_seen(c, b));
    u32_fill(c, a, b); u32_turned_list(c, c, b, n, w); printf("%lld ", u32_seen(c, b));
    printf("\n");
}
static __attribute__((noinline)) void i64_along(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 1] = c[j]; } }
static __attribute__((noinline)) void i64_along_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 1)] = c[AT(j)]; } }
static __attribute__((noinline)) void i64_turn(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j] = a[n - 1 - j]; } }
static __attribute__((noinline)) void i64_turn_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j)] = a[AT(n - 1 - j)]; } }
static __attribute__((noinline)) void i64_back(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j > 0; j--) { c[n - j] = a[j]; } }
static __attribute__((noinline)) void i64_back_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j > 0; j--) { c[AT(n - j)] = a[AT(j)]; } }
static __attribute__((noinline)) void i64_knap(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j] > c[j - w] + a[1] ? c[j] : c[j - w] + a[1]; } }
static __attribute__((noinline)) void i64_knap_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j)] > c[AT(j - w)] + a[AT(1)] ? c[AT(j)] : c[AT(j - w)] + a[AT(1)]; } }
static __attribute__((noinline)) void i64_less(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j > w; --j) { c[j] = c[j - w] + a[j]; } }
static __attribute__((noinline)) void i64_less_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j > w; --j) { c[AT(j)] = c[AT(j - w)] + a[AT(j)]; } }
static __attribute__((noinline)) void i64_ahead(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j + w] + a[j]; } }
static __attribute__((noinline)) void i64_ahead_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j + w)] + a[AT(j)]; } }
static __attribute__((noinline)) void i64_nearby(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j - 1] + c[j + 1]; } }
static __attribute__((noinline)) void i64_nearby_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j - 1)] + c[AT(j + 1)]; } }
static __attribute__((noinline)) void i64_below(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j - 1] + a[j - 2] + b[j + 3]; } }
static __attribute__((noinline)) void i64_below_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j - 1)] + a[AT(j - 2)] + b[AT(j + 3)]; } }
static __attribute__((noinline)) void i64_numbers(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i64)(a[j] + j); } }
static __attribute__((noinline)) void i64_numbers_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i64)(a[AT(j)] + j); } }
static __attribute__((noinline)) void i64_chosen(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[j] > b[j]) { c[j] = b[j]; } } }
static __attribute__((noinline)) void i64_chosen_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { c[AT(j)] = b[AT(j)]; } } }
static __attribute__((noinline)) void i64_most(i64 *c, i64 *a, i64 *b, int n, int w) { i64 m = a[0]; for (int j = n; j >= w; j--) { if (a[j] > m) { m = a[j]; } } c[0] = m; }
static __attribute__((noinline)) void i64_most_list(i64 *c, i64 *a, i64 *b, int n, int w) { i64 m = a[AT(0)]; for (int j = n; j >= w; j--) { if (a[AT(j)] > m) { m = a[AT(j)]; } } c[AT(0)] = m; }
static __attribute__((noinline)) void i64_least(i64 *c, i64 *a, i64 *b, int n, int w) { i64 m = a[0]; for (int j = n; j > w; j--) { m = a[j] < m ? a[j] : m; } c[0] = m; }
static __attribute__((noinline)) void i64_least_list(i64 *c, i64 *a, i64 *b, int n, int w) { i64 m = a[AT(0)]; for (int j = n; j > w; j--) { m = a[AT(j)] < m ? a[AT(j)] : m; } c[AT(0)] = m; }
static __attribute__((noinline)) void i64_some(i64 *c, i64 *a, i64 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[j] > b[j]) { s++; } } c[1] = (i64)s; }
static __attribute__((noinline)) void i64_some_list(i64 *c, i64 *a, i64 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { s++; } } c[AT(1)] = (i64)s; }
static __attribute__((noinline)) void i64_stops(i64 *c, i64 *a, i64 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[j] == b[j]) { break; } c[j] = a[j]; } c[2] = (i64)j; }
static __attribute__((noinline)) void i64_stops_list(i64 *c, i64 *a, i64 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[AT(j)] == b[AT(j)]) { break; } c[AT(j)] = a[AT(j)]; } c[AT(2)] = (i64)j; }
static __attribute__((noinline)) void i64_while(i64 *c, i64 *a, i64 *b, int n, int w) { int j = n; while (j >= w) { c[j] = a[j] + b[j]; j -= 1; } c[3] = (i64)j; }
static __attribute__((noinline)) void i64_while_list(i64 *c, i64 *a, i64 *b, int n, int w) { int j = n; while (j >= w) { c[AT(j)] = a[AT(j)] + b[AT(j)]; j -= 1; } c[AT(3)] = (i64)j; }
static __attribute__((noinline)) void i64_every(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[j] = a[j] + c[j]; } }
static __attribute__((noinline)) void i64_every_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[AT(j)] = a[AT(j)] + c[AT(j)]; } }
static __attribute__((noinline)) void i64_both(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j]; b[j] = c[j - w]; } }
static __attribute__((noinline)) void i64_both_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)]; b[AT(j)] = c[AT(j - w)]; } }
static __attribute__((noinline)) void i64_named(i64 *c, i64 *a, i64 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[j] = a[i]; } }
static __attribute__((noinline)) void i64_named_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[AT(j)] = a[AT(i)]; } }
static __attribute__((noinline)) void i64_twice(i64 *c, i64 *a, i64 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[q] = a[p] + b[q]; } }
static __attribute__((noinline)) void i64_twice_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[AT(q)] = a[AT(p)] + b[AT(q)]; } }
static __attribute__((noinline)) void i64_further(i64 *c, i64 *a, i64 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[i] = a[q] + b[i]; } }
static __attribute__((noinline)) void i64_further_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[AT(i)] = a[AT(q)] + b[AT(i)]; } }
static __attribute__((noinline)) void i64_kept(i64 *c, i64 *a, i64 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[i] = a[q]; } c[4] = (i64)q; }
static __attribute__((noinline)) void i64_kept_list(i64 *c, i64 *a, i64 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[AT(i)] = a[AT(q)]; } c[AT(4)] = (i64)q; }
static __attribute__((noinline)) void i64_knaps(i64 *c, i64 *a, i64 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[j] = c[j] > c[j - 5] + a[i] ? c[j] : c[j - 5] + a[i]; } }
static __attribute__((noinline)) void i64_knaps_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[AT(j)] = c[AT(j)] > c[AT(j - 5)] + a[AT(i)] ? c[AT(j)] : c[AT(j - 5)] + a[AT(i)]; } }
static __attribute__((noinline)) void i64_sum(i64 *c, i64 *a, i64 *b, int n, int w) { i64 s = 0; for (int j = n; j >= w; j--) { s += a[j]; } c[0] = s; }
static __attribute__((noinline)) void i64_sum_list(i64 *c, i64 *a, i64 *b, int n, int w) { i64 s = 0; for (int j = n; j >= w; j--) { s += a[AT(j)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void i64_mixed(i64 *c, i64 *a, i64 *b, int n, int w) { i64 s = 0; for (int j = n; j >= w; j--) { s = s * 3 + a[j]; } c[0] = s; }
static __attribute__((noinline)) void i64_mixed_list(i64 *c, i64 *a, i64 *b, int n, int w) { i64 s = 0; for (int j = n; j >= w; j--) { s = s * 3 + a[AT(j)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void i64_bits(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i64)((a[j] ^ c[j - w]) & 63); } }
static __attribute__((noinline)) void i64_bits_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i64)((a[AT(j)] ^ c[AT(j - w)]) & 63); } }
static __attribute__((noinline)) void i64_range(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[j] = a[j] + c[j - w]; } }
static __attribute__((noinline)) void i64_range_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[AT(j)] = a[AT(j)] + c[AT(j - w)]; } }
static __attribute__((noinline)) void i64_rev(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[j] = a[j] + b[j]; } }
static __attribute__((noinline)) void i64_rev_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[AT(j)] = a[AT(j)] + b[AT(j)]; } }
static __attribute__((noinline)) void i64_revs(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j]; c[j + 1] = b[j]; } }
static __attribute__((noinline)) void i64_revs_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)]; c[AT(j + 1)] = b[AT(j)]; } }
static __attribute__((noinline)) void i64_turned(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 2] = c[j]; } }
static __attribute__((noinline)) void i64_turned_list(i64 *c, i64 *a, i64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 2)] = c[AT(j)]; } }
void i64_fill(i64 *c, i64 *a, i64 *b) { for (int i = 0; i < 130; i++) { a[i] = (i64)((i * 37) % 101 - 40); b[i] = (i64)((i * 31) % 59 - 20); c[i] = (i64)(i % 7); } }
i64 i64_seen(i64 *c, i64 *b) { i64 t = 0; for (int i = 0; i < 130; i++) { t = t * 31 + (i64)c[i] * 7 + (i64)b[i]; } return t; }
void i64_all(int n, int w) {
    i64 c[130]; i64 a[130]; i64 b[130];
    i64_fill(c, a, b); i64_along(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_along(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_along(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_along_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_along_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_turn(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_turn(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_turn(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_turn_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_turn_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_back(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_back(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_back(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_back_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_back_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_knap(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_knap(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_knap(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_knap_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_knap_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_less(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_less(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_less(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_less_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_less_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_ahead(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_ahead(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_ahead(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_ahead_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_ahead_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_nearby(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_nearby(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_nearby(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_nearby_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_nearby_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_below(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_below(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_below(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_below_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_below_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_numbers(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_numbers(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_numbers(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_numbers_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_numbers_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_chosen(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_chosen(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_chosen(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_chosen_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_chosen_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_most(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_most(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_most(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_most_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_most_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_least(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_least(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_least(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_least_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_least_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_some(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_some(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_some(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_some_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_some_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_stops(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_stops(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_stops(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_stops_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_stops_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_while(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_while(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_while(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_while_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_while_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_every(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_every(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_every(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_every_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_every_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_both(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_both(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_both(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_both_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_both_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_named(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_named(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_named(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_named_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_named_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_twice(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_twice(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_twice(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_twice_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_twice_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_further(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_further(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_further(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_further_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_further_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_kept(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_kept(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_kept(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_kept_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_kept_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_knaps(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_knaps(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_knaps(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_knaps_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_knaps_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_sum(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_sum(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_sum(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_sum_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_sum_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_mixed(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_mixed(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_mixed(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_mixed_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_mixed_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_bits(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_bits(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_bits(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_bits_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_bits_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_range(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_range(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_range(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_range_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_range_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_rev(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_rev(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_rev(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_rev_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_rev_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_revs(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_revs(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_revs(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_revs_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_revs_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_turned(&c[40], &a[40], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_turned(&c[40], &c[43], &b[40], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_turned(&c[42], &c[40], &c[45], n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_turned_list(c, a, b, n, w); printf("%lld ", i64_seen(c, b));
    i64_fill(c, a, b); i64_turned_list(c, c, b, n, w); printf("%lld ", i64_seen(c, b));
    printf("\n");
}
static __attribute__((noinline)) void u8_along(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 1] = (u8)(c[j]); } }
static __attribute__((noinline)) void u8_along_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 1)] = (u8)(c[AT(j)]); } }
static __attribute__((noinline)) void u8_turn(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j] = (u8)(a[n - 1 - j]); } }
static __attribute__((noinline)) void u8_turn_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j)] = (u8)(a[AT(n - 1 - j)]); } }
static __attribute__((noinline)) void u8_back(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j > 0; j--) { c[n - j] = (u8)(a[j]); } }
static __attribute__((noinline)) void u8_back_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j > 0; j--) { c[AT(n - j)] = (u8)(a[AT(j)]); } }
static __attribute__((noinline)) void u8_knap(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u8)(c[j] > c[j - w] + a[1] ? c[j] : c[j - w] + a[1]); } }
static __attribute__((noinline)) void u8_knap_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u8)(c[AT(j)] > c[AT(j - w)] + a[AT(1)] ? c[AT(j)] : c[AT(j - w)] + a[AT(1)]); } }
static __attribute__((noinline)) void u8_less(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j > w; --j) { c[j] = (u8)(c[j - w] + a[j]); } }
static __attribute__((noinline)) void u8_less_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j > w; --j) { c[AT(j)] = (u8)(c[AT(j - w)] + a[AT(j)]); } }
static __attribute__((noinline)) void u8_ahead(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u8)(c[j + w] + a[j]); } }
static __attribute__((noinline)) void u8_ahead_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u8)(c[AT(j + w)] + a[AT(j)]); } }
static __attribute__((noinline)) void u8_nearby(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u8)(c[j - 1] + c[j + 1]); } }
static __attribute__((noinline)) void u8_nearby_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u8)(c[AT(j - 1)] + c[AT(j + 1)]); } }
static __attribute__((noinline)) void u8_below(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u8)(c[j - 1] + a[j - 2] + b[j + 3]); } }
static __attribute__((noinline)) void u8_below_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u8)(c[AT(j - 1)] + a[AT(j - 2)] + b[AT(j + 3)]); } }
static __attribute__((noinline)) void u8_numbers(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u8)(a[j] + j); } }
static __attribute__((noinline)) void u8_numbers_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u8)(a[AT(j)] + j); } }
static __attribute__((noinline)) void u8_chosen(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[j] > b[j]) { c[j] = (u8)(b[j]); } } }
static __attribute__((noinline)) void u8_chosen_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { c[AT(j)] = (u8)(b[AT(j)]); } } }
static __attribute__((noinline)) void u8_most(u8 *c, u8 *a, u8 *b, int n, int w) { u8 m = (u8)(a[0]); for (int j = n; j >= w; j--) { if (a[j] > m) { m = (u8)(a[j]); } } c[0] = (u8)(m); }
static __attribute__((noinline)) void u8_most_list(u8 *c, u8 *a, u8 *b, int n, int w) { u8 m = (u8)(a[AT(0)]); for (int j = n; j >= w; j--) { if (a[AT(j)] > m) { m = (u8)(a[AT(j)]); } } c[AT(0)] = (u8)(m); }
static __attribute__((noinline)) void u8_least(u8 *c, u8 *a, u8 *b, int n, int w) { u8 m = (u8)(a[0]); for (int j = n; j > w; j--) { m = (u8)(a[j] < m ? a[j] : m); } c[0] = (u8)(m); }
static __attribute__((noinline)) void u8_least_list(u8 *c, u8 *a, u8 *b, int n, int w) { u8 m = (u8)(a[AT(0)]); for (int j = n; j > w; j--) { m = (u8)(a[AT(j)] < m ? a[AT(j)] : m); } c[AT(0)] = (u8)(m); }
static __attribute__((noinline)) void u8_some(u8 *c, u8 *a, u8 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[j] > b[j]) { s++; } } c[1] = (u8)s; }
static __attribute__((noinline)) void u8_some_list(u8 *c, u8 *a, u8 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { s++; } } c[AT(1)] = (u8)s; }
static __attribute__((noinline)) void u8_stops(u8 *c, u8 *a, u8 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[j] == b[j]) { break; } c[j] = (u8)(a[j]); } c[2] = (u8)j; }
static __attribute__((noinline)) void u8_stops_list(u8 *c, u8 *a, u8 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[AT(j)] == b[AT(j)]) { break; } c[AT(j)] = (u8)(a[AT(j)]); } c[AT(2)] = (u8)j; }
static __attribute__((noinline)) void u8_while(u8 *c, u8 *a, u8 *b, int n, int w) { int j = n; while (j >= w) { c[j] = (u8)(a[j] + b[j]); j -= 1; } c[3] = (u8)j; }
static __attribute__((noinline)) void u8_while_list(u8 *c, u8 *a, u8 *b, int n, int w) { int j = n; while (j >= w) { c[AT(j)] = (u8)(a[AT(j)] + b[AT(j)]); j -= 1; } c[AT(3)] = (u8)j; }
static __attribute__((noinline)) void u8_every(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[j] = (u8)(a[j] + c[j]); } }
static __attribute__((noinline)) void u8_every_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[AT(j)] = (u8)(a[AT(j)] + c[AT(j)]); } }
static __attribute__((noinline)) void u8_both(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u8)(a[j]); b[j] = (u8)(c[j - w]); } }
static __attribute__((noinline)) void u8_both_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u8)(a[AT(j)]); b[AT(j)] = (u8)(c[AT(j - w)]); } }
static __attribute__((noinline)) void u8_named(u8 *c, u8 *a, u8 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[j] = (u8)(a[i]); } }
static __attribute__((noinline)) void u8_named_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[AT(j)] = (u8)(a[AT(i)]); } }
static __attribute__((noinline)) void u8_twice(u8 *c, u8 *a, u8 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[q] = (u8)(a[p] + b[q]); } }
static __attribute__((noinline)) void u8_twice_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[AT(q)] = (u8)(a[AT(p)] + b[AT(q)]); } }
static __attribute__((noinline)) void u8_further(u8 *c, u8 *a, u8 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[i] = (u8)(a[q] + b[i]); } }
static __attribute__((noinline)) void u8_further_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[AT(i)] = (u8)(a[AT(q)] + b[AT(i)]); } }
static __attribute__((noinline)) void u8_kept(u8 *c, u8 *a, u8 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[i] = (u8)(a[q]); } c[4] = (u8)q; }
static __attribute__((noinline)) void u8_kept_list(u8 *c, u8 *a, u8 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[AT(i)] = (u8)(a[AT(q)]); } c[AT(4)] = (u8)q; }
static __attribute__((noinline)) void u8_knaps(u8 *c, u8 *a, u8 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[j] = (u8)(c[j] > c[j - 5] + a[i] ? c[j] : c[j - 5] + a[i]); } }
static __attribute__((noinline)) void u8_knaps_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[AT(j)] = (u8)(c[AT(j)] > c[AT(j - 5)] + a[AT(i)] ? c[AT(j)] : c[AT(j - 5)] + a[AT(i)]); } }
static __attribute__((noinline)) void u8_sum(u8 *c, u8 *a, u8 *b, int n, int w) { u8 s = 0; for (int j = n; j >= w; j--) { s = (u8)(s + a[j]); } c[0] = (u8)(s); }
static __attribute__((noinline)) void u8_sum_list(u8 *c, u8 *a, u8 *b, int n, int w) { u8 s = 0; for (int j = n; j >= w; j--) { s = (u8)(s + a[AT(j)]); } c[AT(0)] = (u8)(s); }
static __attribute__((noinline)) void u8_mixed(u8 *c, u8 *a, u8 *b, int n, int w) { u8 s = 0; for (int j = n; j >= w; j--) { s = (u8)(s * 3 + a[j]); } c[0] = (u8)(s); }
static __attribute__((noinline)) void u8_mixed_list(u8 *c, u8 *a, u8 *b, int n, int w) { u8 s = 0; for (int j = n; j >= w; j--) { s = (u8)(s * 3 + a[AT(j)]); } c[AT(0)] = (u8)(s); }
static __attribute__((noinline)) void u8_bits(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u8)((a[j] ^ c[j - w]) & 63); } }
static __attribute__((noinline)) void u8_bits_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u8)((a[AT(j)] ^ c[AT(j - w)]) & 63); } }
static __attribute__((noinline)) void u8_range(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[j] = (u8)(a[j] + c[j - w]); } }
static __attribute__((noinline)) void u8_range_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[AT(j)] = (u8)(a[AT(j)] + c[AT(j - w)]); } }
static __attribute__((noinline)) void u8_rev(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[j] = (u8)(a[j] + b[j]); } }
static __attribute__((noinline)) void u8_rev_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[AT(j)] = (u8)(a[AT(j)] + b[AT(j)]); } }
static __attribute__((noinline)) void u8_revs(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u8)(a[j]); c[j + 1] = (u8)(b[j]); } }
static __attribute__((noinline)) void u8_revs_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u8)(a[AT(j)]); c[AT(j + 1)] = (u8)(b[AT(j)]); } }
static __attribute__((noinline)) void u8_turned(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 2] = (u8)(c[j]); } }
static __attribute__((noinline)) void u8_turned_list(u8 *c, u8 *a, u8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 2)] = (u8)(c[AT(j)]); } }
void u8_fill(u8 *c, u8 *a, u8 *b) { for (int i = 0; i < 130; i++) { a[i] = (u8)((i * 37) % 101); b[i] = (u8)((i * 31) % 59); c[i] = (u8)(i % 7); } }
i64 u8_seen(u8 *c, u8 *b) { i64 t = 0; for (int i = 0; i < 130; i++) { t = t * 31 + (i64)c[i] * 7 + (i64)b[i]; } return t; }
void u8_all(int n, int w) {
    u8 c[130]; u8 a[130]; u8 b[130];
    u8_fill(c, a, b); u8_along(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_along(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_along(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_along_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_along_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_turn(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_turn(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_turn(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_turn_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_turn_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_back(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_back(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_back(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_back_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_back_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_knap(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_knap(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_knap(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_knap_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_knap_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_less(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_less(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_less(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_less_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_less_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_ahead(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_ahead(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_ahead(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_ahead_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_ahead_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_nearby(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_nearby(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_nearby(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_nearby_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_nearby_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_below(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_below(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_below(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_below_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_below_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_numbers(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_numbers(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_numbers(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_numbers_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_numbers_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_chosen(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_chosen(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_chosen(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_chosen_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_chosen_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_most(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_most(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_most(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_most_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_most_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_least(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_least(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_least(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_least_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_least_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_some(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_some(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_some(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_some_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_some_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_stops(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_stops(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_stops(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_stops_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_stops_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_while(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_while(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_while(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_while_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_while_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_every(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_every(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_every(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_every_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_every_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_both(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_both(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_both(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_both_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_both_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_named(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_named(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_named(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_named_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_named_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_twice(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_twice(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_twice(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_twice_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_twice_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_further(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_further(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_further(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_further_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_further_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_kept(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_kept(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_kept(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_kept_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_kept_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_knaps(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_knaps(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_knaps(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_knaps_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_knaps_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_sum(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_sum(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_sum(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_sum_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_sum_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_mixed(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_mixed(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_mixed(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_mixed_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_mixed_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_bits(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_bits(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_bits(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_bits_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_bits_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_range(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_range(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_range(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_range_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_range_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_rev(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_rev(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_rev(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_rev_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_rev_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_revs(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_revs(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_revs(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_revs_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_revs_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_turned(&c[40], &a[40], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_turned(&c[40], &c[43], &b[40], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_turned(&c[42], &c[40], &c[45], n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_turned_list(c, a, b, n, w); printf("%lld ", u8_seen(c, b));
    u8_fill(c, a, b); u8_turned_list(c, c, b, n, w); printf("%lld ", u8_seen(c, b));
    printf("\n");
}
static __attribute__((noinline)) void i8_along(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 1] = (i8)(c[j]); } }
static __attribute__((noinline)) void i8_along_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 1)] = (i8)(c[AT(j)]); } }
static __attribute__((noinline)) void i8_turn(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j] = (i8)(a[n - 1 - j]); } }
static __attribute__((noinline)) void i8_turn_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j)] = (i8)(a[AT(n - 1 - j)]); } }
static __attribute__((noinline)) void i8_back(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j > 0; j--) { c[n - j] = (i8)(a[j]); } }
static __attribute__((noinline)) void i8_back_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j > 0; j--) { c[AT(n - j)] = (i8)(a[AT(j)]); } }
static __attribute__((noinline)) void i8_knap(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i8)(c[j] > c[j - w] + a[1] ? c[j] : c[j - w] + a[1]); } }
static __attribute__((noinline)) void i8_knap_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i8)(c[AT(j)] > c[AT(j - w)] + a[AT(1)] ? c[AT(j)] : c[AT(j - w)] + a[AT(1)]); } }
static __attribute__((noinline)) void i8_less(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j > w; --j) { c[j] = (i8)(c[j - w] + a[j]); } }
static __attribute__((noinline)) void i8_less_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j > w; --j) { c[AT(j)] = (i8)(c[AT(j - w)] + a[AT(j)]); } }
static __attribute__((noinline)) void i8_ahead(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i8)(c[j + w] + a[j]); } }
static __attribute__((noinline)) void i8_ahead_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i8)(c[AT(j + w)] + a[AT(j)]); } }
static __attribute__((noinline)) void i8_nearby(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i8)(c[j - 1] + c[j + 1]); } }
static __attribute__((noinline)) void i8_nearby_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i8)(c[AT(j - 1)] + c[AT(j + 1)]); } }
static __attribute__((noinline)) void i8_below(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i8)(c[j - 1] + a[j - 2] + b[j + 3]); } }
static __attribute__((noinline)) void i8_below_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i8)(c[AT(j - 1)] + a[AT(j - 2)] + b[AT(j + 3)]); } }
static __attribute__((noinline)) void i8_numbers(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i8)(a[j] + j); } }
static __attribute__((noinline)) void i8_numbers_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i8)(a[AT(j)] + j); } }
static __attribute__((noinline)) void i8_chosen(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[j] > b[j]) { c[j] = (i8)(b[j]); } } }
static __attribute__((noinline)) void i8_chosen_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { c[AT(j)] = (i8)(b[AT(j)]); } } }
static __attribute__((noinline)) void i8_most(i8 *c, i8 *a, i8 *b, int n, int w) { i8 m = (i8)(a[0]); for (int j = n; j >= w; j--) { if (a[j] > m) { m = (i8)(a[j]); } } c[0] = (i8)(m); }
static __attribute__((noinline)) void i8_most_list(i8 *c, i8 *a, i8 *b, int n, int w) { i8 m = (i8)(a[AT(0)]); for (int j = n; j >= w; j--) { if (a[AT(j)] > m) { m = (i8)(a[AT(j)]); } } c[AT(0)] = (i8)(m); }
static __attribute__((noinline)) void i8_least(i8 *c, i8 *a, i8 *b, int n, int w) { i8 m = (i8)(a[0]); for (int j = n; j > w; j--) { m = (i8)(a[j] < m ? a[j] : m); } c[0] = (i8)(m); }
static __attribute__((noinline)) void i8_least_list(i8 *c, i8 *a, i8 *b, int n, int w) { i8 m = (i8)(a[AT(0)]); for (int j = n; j > w; j--) { m = (i8)(a[AT(j)] < m ? a[AT(j)] : m); } c[AT(0)] = (i8)(m); }
static __attribute__((noinline)) void i8_some(i8 *c, i8 *a, i8 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[j] > b[j]) { s++; } } c[1] = (i8)s; }
static __attribute__((noinline)) void i8_some_list(i8 *c, i8 *a, i8 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { s++; } } c[AT(1)] = (i8)s; }
static __attribute__((noinline)) void i8_stops(i8 *c, i8 *a, i8 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[j] == b[j]) { break; } c[j] = (i8)(a[j]); } c[2] = (i8)j; }
static __attribute__((noinline)) void i8_stops_list(i8 *c, i8 *a, i8 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[AT(j)] == b[AT(j)]) { break; } c[AT(j)] = (i8)(a[AT(j)]); } c[AT(2)] = (i8)j; }
static __attribute__((noinline)) void i8_while(i8 *c, i8 *a, i8 *b, int n, int w) { int j = n; while (j >= w) { c[j] = (i8)(a[j] + b[j]); j -= 1; } c[3] = (i8)j; }
static __attribute__((noinline)) void i8_while_list(i8 *c, i8 *a, i8 *b, int n, int w) { int j = n; while (j >= w) { c[AT(j)] = (i8)(a[AT(j)] + b[AT(j)]); j -= 1; } c[AT(3)] = (i8)j; }
static __attribute__((noinline)) void i8_every(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[j] = (i8)(a[j] + c[j]); } }
static __attribute__((noinline)) void i8_every_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[AT(j)] = (i8)(a[AT(j)] + c[AT(j)]); } }
static __attribute__((noinline)) void i8_both(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i8)(a[j]); b[j] = (i8)(c[j - w]); } }
static __attribute__((noinline)) void i8_both_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i8)(a[AT(j)]); b[AT(j)] = (i8)(c[AT(j - w)]); } }
static __attribute__((noinline)) void i8_named(i8 *c, i8 *a, i8 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[j] = (i8)(a[i]); } }
static __attribute__((noinline)) void i8_named_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[AT(j)] = (i8)(a[AT(i)]); } }
static __attribute__((noinline)) void i8_twice(i8 *c, i8 *a, i8 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[q] = (i8)(a[p] + b[q]); } }
static __attribute__((noinline)) void i8_twice_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[AT(q)] = (i8)(a[AT(p)] + b[AT(q)]); } }
static __attribute__((noinline)) void i8_further(i8 *c, i8 *a, i8 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[i] = (i8)(a[q] + b[i]); } }
static __attribute__((noinline)) void i8_further_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[AT(i)] = (i8)(a[AT(q)] + b[AT(i)]); } }
static __attribute__((noinline)) void i8_kept(i8 *c, i8 *a, i8 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[i] = (i8)(a[q]); } c[4] = (i8)q; }
static __attribute__((noinline)) void i8_kept_list(i8 *c, i8 *a, i8 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[AT(i)] = (i8)(a[AT(q)]); } c[AT(4)] = (i8)q; }
static __attribute__((noinline)) void i8_knaps(i8 *c, i8 *a, i8 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[j] = (i8)(c[j] > c[j - 5] + a[i] ? c[j] : c[j - 5] + a[i]); } }
static __attribute__((noinline)) void i8_knaps_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[AT(j)] = (i8)(c[AT(j)] > c[AT(j - 5)] + a[AT(i)] ? c[AT(j)] : c[AT(j - 5)] + a[AT(i)]); } }
static __attribute__((noinline)) void i8_sum(i8 *c, i8 *a, i8 *b, int n, int w) { i8 s = 0; for (int j = n; j >= w; j--) { s = (i8)(s + a[j]); } c[0] = (i8)(s); }
static __attribute__((noinline)) void i8_sum_list(i8 *c, i8 *a, i8 *b, int n, int w) { i8 s = 0; for (int j = n; j >= w; j--) { s = (i8)(s + a[AT(j)]); } c[AT(0)] = (i8)(s); }
static __attribute__((noinline)) void i8_mixed(i8 *c, i8 *a, i8 *b, int n, int w) { i8 s = 0; for (int j = n; j >= w; j--) { s = (i8)(s * 3 + a[j]); } c[0] = (i8)(s); }
static __attribute__((noinline)) void i8_mixed_list(i8 *c, i8 *a, i8 *b, int n, int w) { i8 s = 0; for (int j = n; j >= w; j--) { s = (i8)(s * 3 + a[AT(j)]); } c[AT(0)] = (i8)(s); }
static __attribute__((noinline)) void i8_bits(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i8)((a[j] ^ c[j - w]) & 63); } }
static __attribute__((noinline)) void i8_bits_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i8)((a[AT(j)] ^ c[AT(j - w)]) & 63); } }
static __attribute__((noinline)) void i8_range(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[j] = (i8)(a[j] + c[j - w]); } }
static __attribute__((noinline)) void i8_range_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[AT(j)] = (i8)(a[AT(j)] + c[AT(j - w)]); } }
static __attribute__((noinline)) void i8_rev(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[j] = (i8)(a[j] + b[j]); } }
static __attribute__((noinline)) void i8_rev_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[AT(j)] = (i8)(a[AT(j)] + b[AT(j)]); } }
static __attribute__((noinline)) void i8_revs(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i8)(a[j]); c[j + 1] = (i8)(b[j]); } }
static __attribute__((noinline)) void i8_revs_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i8)(a[AT(j)]); c[AT(j + 1)] = (i8)(b[AT(j)]); } }
static __attribute__((noinline)) void i8_turned(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 2] = (i8)(c[j]); } }
static __attribute__((noinline)) void i8_turned_list(i8 *c, i8 *a, i8 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 2)] = (i8)(c[AT(j)]); } }
void i8_fill(i8 *c, i8 *a, i8 *b) { for (int i = 0; i < 130; i++) { a[i] = (i8)((i * 37) % 101 - 40); b[i] = (i8)((i * 31) % 59 - 20); c[i] = (i8)(i % 7); } }
i64 i8_seen(i8 *c, i8 *b) { i64 t = 0; for (int i = 0; i < 130; i++) { t = t * 31 + (i64)c[i] * 7 + (i64)b[i]; } return t; }
void i8_all(int n, int w) {
    i8 c[130]; i8 a[130]; i8 b[130];
    i8_fill(c, a, b); i8_along(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_along(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_along(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_along_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_along_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_turn(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_turn(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_turn(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_turn_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_turn_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_back(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_back(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_back(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_back_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_back_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_knap(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_knap(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_knap(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_knap_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_knap_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_less(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_less(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_less(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_less_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_less_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_ahead(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_ahead(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_ahead(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_ahead_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_ahead_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_nearby(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_nearby(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_nearby(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_nearby_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_nearby_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_below(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_below(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_below(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_below_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_below_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_numbers(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_numbers(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_numbers(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_numbers_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_numbers_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_chosen(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_chosen(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_chosen(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_chosen_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_chosen_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_most(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_most(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_most(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_most_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_most_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_least(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_least(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_least(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_least_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_least_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_some(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_some(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_some(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_some_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_some_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_stops(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_stops(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_stops(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_stops_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_stops_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_while(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_while(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_while(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_while_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_while_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_every(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_every(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_every(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_every_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_every_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_both(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_both(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_both(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_both_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_both_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_named(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_named(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_named(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_named_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_named_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_twice(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_twice(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_twice(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_twice_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_twice_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_further(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_further(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_further(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_further_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_further_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_kept(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_kept(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_kept(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_kept_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_kept_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_knaps(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_knaps(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_knaps(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_knaps_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_knaps_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_sum(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_sum(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_sum(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_sum_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_sum_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_mixed(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_mixed(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_mixed(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_mixed_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_mixed_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_bits(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_bits(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_bits(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_bits_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_bits_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_range(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_range(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_range(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_range_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_range_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_rev(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_rev(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_rev(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_rev_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_rev_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_revs(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_revs(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_revs(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_revs_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_revs_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_turned(&c[40], &a[40], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_turned(&c[40], &c[43], &b[40], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_turned(&c[42], &c[40], &c[45], n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_turned_list(c, a, b, n, w); printf("%lld ", i8_seen(c, b));
    i8_fill(c, a, b); i8_turned_list(c, c, b, n, w); printf("%lld ", i8_seen(c, b));
    printf("\n");
}
static __attribute__((noinline)) void u16_along(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 1] = (u16)(c[j]); } }
static __attribute__((noinline)) void u16_along_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 1)] = (u16)(c[AT(j)]); } }
static __attribute__((noinline)) void u16_turn(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j] = (u16)(a[n - 1 - j]); } }
static __attribute__((noinline)) void u16_turn_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j)] = (u16)(a[AT(n - 1 - j)]); } }
static __attribute__((noinline)) void u16_back(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j > 0; j--) { c[n - j] = (u16)(a[j]); } }
static __attribute__((noinline)) void u16_back_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j > 0; j--) { c[AT(n - j)] = (u16)(a[AT(j)]); } }
static __attribute__((noinline)) void u16_knap(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u16)(c[j] > c[j - w] + a[1] ? c[j] : c[j - w] + a[1]); } }
static __attribute__((noinline)) void u16_knap_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u16)(c[AT(j)] > c[AT(j - w)] + a[AT(1)] ? c[AT(j)] : c[AT(j - w)] + a[AT(1)]); } }
static __attribute__((noinline)) void u16_less(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j > w; --j) { c[j] = (u16)(c[j - w] + a[j]); } }
static __attribute__((noinline)) void u16_less_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j > w; --j) { c[AT(j)] = (u16)(c[AT(j - w)] + a[AT(j)]); } }
static __attribute__((noinline)) void u16_ahead(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u16)(c[j + w] + a[j]); } }
static __attribute__((noinline)) void u16_ahead_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u16)(c[AT(j + w)] + a[AT(j)]); } }
static __attribute__((noinline)) void u16_nearby(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u16)(c[j - 1] + c[j + 1]); } }
static __attribute__((noinline)) void u16_nearby_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u16)(c[AT(j - 1)] + c[AT(j + 1)]); } }
static __attribute__((noinline)) void u16_below(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u16)(c[j - 1] + a[j - 2] + b[j + 3]); } }
static __attribute__((noinline)) void u16_below_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u16)(c[AT(j - 1)] + a[AT(j - 2)] + b[AT(j + 3)]); } }
static __attribute__((noinline)) void u16_numbers(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u16)(a[j] + j); } }
static __attribute__((noinline)) void u16_numbers_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u16)(a[AT(j)] + j); } }
static __attribute__((noinline)) void u16_chosen(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[j] > b[j]) { c[j] = (u16)(b[j]); } } }
static __attribute__((noinline)) void u16_chosen_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { c[AT(j)] = (u16)(b[AT(j)]); } } }
static __attribute__((noinline)) void u16_most(u16 *c, u16 *a, u16 *b, int n, int w) { u16 m = (u16)(a[0]); for (int j = n; j >= w; j--) { if (a[j] > m) { m = (u16)(a[j]); } } c[0] = (u16)(m); }
static __attribute__((noinline)) void u16_most_list(u16 *c, u16 *a, u16 *b, int n, int w) { u16 m = (u16)(a[AT(0)]); for (int j = n; j >= w; j--) { if (a[AT(j)] > m) { m = (u16)(a[AT(j)]); } } c[AT(0)] = (u16)(m); }
static __attribute__((noinline)) void u16_least(u16 *c, u16 *a, u16 *b, int n, int w) { u16 m = (u16)(a[0]); for (int j = n; j > w; j--) { m = (u16)(a[j] < m ? a[j] : m); } c[0] = (u16)(m); }
static __attribute__((noinline)) void u16_least_list(u16 *c, u16 *a, u16 *b, int n, int w) { u16 m = (u16)(a[AT(0)]); for (int j = n; j > w; j--) { m = (u16)(a[AT(j)] < m ? a[AT(j)] : m); } c[AT(0)] = (u16)(m); }
static __attribute__((noinline)) void u16_some(u16 *c, u16 *a, u16 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[j] > b[j]) { s++; } } c[1] = (u16)s; }
static __attribute__((noinline)) void u16_some_list(u16 *c, u16 *a, u16 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { s++; } } c[AT(1)] = (u16)s; }
static __attribute__((noinline)) void u16_stops(u16 *c, u16 *a, u16 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[j] == b[j]) { break; } c[j] = (u16)(a[j]); } c[2] = (u16)j; }
static __attribute__((noinline)) void u16_stops_list(u16 *c, u16 *a, u16 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[AT(j)] == b[AT(j)]) { break; } c[AT(j)] = (u16)(a[AT(j)]); } c[AT(2)] = (u16)j; }
static __attribute__((noinline)) void u16_while(u16 *c, u16 *a, u16 *b, int n, int w) { int j = n; while (j >= w) { c[j] = (u16)(a[j] + b[j]); j -= 1; } c[3] = (u16)j; }
static __attribute__((noinline)) void u16_while_list(u16 *c, u16 *a, u16 *b, int n, int w) { int j = n; while (j >= w) { c[AT(j)] = (u16)(a[AT(j)] + b[AT(j)]); j -= 1; } c[AT(3)] = (u16)j; }
static __attribute__((noinline)) void u16_every(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[j] = (u16)(a[j] + c[j]); } }
static __attribute__((noinline)) void u16_every_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[AT(j)] = (u16)(a[AT(j)] + c[AT(j)]); } }
static __attribute__((noinline)) void u16_both(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u16)(a[j]); b[j] = (u16)(c[j - w]); } }
static __attribute__((noinline)) void u16_both_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u16)(a[AT(j)]); b[AT(j)] = (u16)(c[AT(j - w)]); } }
static __attribute__((noinline)) void u16_named(u16 *c, u16 *a, u16 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[j] = (u16)(a[i]); } }
static __attribute__((noinline)) void u16_named_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[AT(j)] = (u16)(a[AT(i)]); } }
static __attribute__((noinline)) void u16_twice(u16 *c, u16 *a, u16 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[q] = (u16)(a[p] + b[q]); } }
static __attribute__((noinline)) void u16_twice_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[AT(q)] = (u16)(a[AT(p)] + b[AT(q)]); } }
static __attribute__((noinline)) void u16_further(u16 *c, u16 *a, u16 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[i] = (u16)(a[q] + b[i]); } }
static __attribute__((noinline)) void u16_further_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[AT(i)] = (u16)(a[AT(q)] + b[AT(i)]); } }
static __attribute__((noinline)) void u16_kept(u16 *c, u16 *a, u16 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[i] = (u16)(a[q]); } c[4] = (u16)q; }
static __attribute__((noinline)) void u16_kept_list(u16 *c, u16 *a, u16 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[AT(i)] = (u16)(a[AT(q)]); } c[AT(4)] = (u16)q; }
static __attribute__((noinline)) void u16_knaps(u16 *c, u16 *a, u16 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[j] = (u16)(c[j] > c[j - 5] + a[i] ? c[j] : c[j - 5] + a[i]); } }
static __attribute__((noinline)) void u16_knaps_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[AT(j)] = (u16)(c[AT(j)] > c[AT(j - 5)] + a[AT(i)] ? c[AT(j)] : c[AT(j - 5)] + a[AT(i)]); } }
static __attribute__((noinline)) void u16_sum(u16 *c, u16 *a, u16 *b, int n, int w) { u16 s = 0; for (int j = n; j >= w; j--) { s = (u16)(s + a[j]); } c[0] = (u16)(s); }
static __attribute__((noinline)) void u16_sum_list(u16 *c, u16 *a, u16 *b, int n, int w) { u16 s = 0; for (int j = n; j >= w; j--) { s = (u16)(s + a[AT(j)]); } c[AT(0)] = (u16)(s); }
static __attribute__((noinline)) void u16_mixed(u16 *c, u16 *a, u16 *b, int n, int w) { u16 s = 0; for (int j = n; j >= w; j--) { s = (u16)(s * 3 + a[j]); } c[0] = (u16)(s); }
static __attribute__((noinline)) void u16_mixed_list(u16 *c, u16 *a, u16 *b, int n, int w) { u16 s = 0; for (int j = n; j >= w; j--) { s = (u16)(s * 3 + a[AT(j)]); } c[AT(0)] = (u16)(s); }
static __attribute__((noinline)) void u16_bits(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u16)((a[j] ^ c[j - w]) & 63); } }
static __attribute__((noinline)) void u16_bits_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u16)((a[AT(j)] ^ c[AT(j - w)]) & 63); } }
static __attribute__((noinline)) void u16_range(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[j] = (u16)(a[j] + c[j - w]); } }
static __attribute__((noinline)) void u16_range_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[AT(j)] = (u16)(a[AT(j)] + c[AT(j - w)]); } }
static __attribute__((noinline)) void u16_rev(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[j] = (u16)(a[j] + b[j]); } }
static __attribute__((noinline)) void u16_rev_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[AT(j)] = (u16)(a[AT(j)] + b[AT(j)]); } }
static __attribute__((noinline)) void u16_revs(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (u16)(a[j]); c[j + 1] = (u16)(b[j]); } }
static __attribute__((noinline)) void u16_revs_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (u16)(a[AT(j)]); c[AT(j + 1)] = (u16)(b[AT(j)]); } }
static __attribute__((noinline)) void u16_turned(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 2] = (u16)(c[j]); } }
static __attribute__((noinline)) void u16_turned_list(u16 *c, u16 *a, u16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 2)] = (u16)(c[AT(j)]); } }
void u16_fill(u16 *c, u16 *a, u16 *b) { for (int i = 0; i < 130; i++) { a[i] = (u16)((i * 37) % 101); b[i] = (u16)((i * 31) % 59); c[i] = (u16)(i % 7); } }
i64 u16_seen(u16 *c, u16 *b) { i64 t = 0; for (int i = 0; i < 130; i++) { t = t * 31 + (i64)c[i] * 7 + (i64)b[i]; } return t; }
void u16_all(int n, int w) {
    u16 c[130]; u16 a[130]; u16 b[130];
    u16_fill(c, a, b); u16_along(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_along(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_along(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_along_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_along_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_turn(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_turn(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_turn(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_turn_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_turn_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_back(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_back(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_back(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_back_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_back_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_knap(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_knap(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_knap(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_knap_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_knap_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_less(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_less(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_less(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_less_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_less_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_ahead(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_ahead(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_ahead(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_ahead_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_ahead_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_nearby(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_nearby(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_nearby(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_nearby_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_nearby_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_below(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_below(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_below(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_below_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_below_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_numbers(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_numbers(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_numbers(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_numbers_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_numbers_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_chosen(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_chosen(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_chosen(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_chosen_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_chosen_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_most(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_most(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_most(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_most_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_most_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_least(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_least(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_least(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_least_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_least_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_some(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_some(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_some(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_some_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_some_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_stops(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_stops(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_stops(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_stops_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_stops_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_while(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_while(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_while(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_while_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_while_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_every(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_every(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_every(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_every_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_every_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_both(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_both(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_both(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_both_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_both_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_named(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_named(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_named(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_named_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_named_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_twice(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_twice(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_twice(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_twice_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_twice_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_further(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_further(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_further(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_further_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_further_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_kept(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_kept(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_kept(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_kept_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_kept_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_knaps(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_knaps(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_knaps(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_knaps_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_knaps_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_sum(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_sum(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_sum(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_sum_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_sum_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_mixed(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_mixed(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_mixed(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_mixed_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_mixed_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_bits(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_bits(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_bits(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_bits_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_bits_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_range(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_range(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_range(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_range_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_range_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_rev(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_rev(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_rev(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_rev_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_rev_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_revs(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_revs(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_revs(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_revs_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_revs_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_turned(&c[40], &a[40], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_turned(&c[40], &c[43], &b[40], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_turned(&c[42], &c[40], &c[45], n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_turned_list(c, a, b, n, w); printf("%lld ", u16_seen(c, b));
    u16_fill(c, a, b); u16_turned_list(c, c, b, n, w); printf("%lld ", u16_seen(c, b));
    printf("\n");
}
static __attribute__((noinline)) void i16_along(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 1] = (i16)(c[j]); } }
static __attribute__((noinline)) void i16_along_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 1)] = (i16)(c[AT(j)]); } }
static __attribute__((noinline)) void i16_turn(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j] = (i16)(a[n - 1 - j]); } }
static __attribute__((noinline)) void i16_turn_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j)] = (i16)(a[AT(n - 1 - j)]); } }
static __attribute__((noinline)) void i16_back(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j > 0; j--) { c[n - j] = (i16)(a[j]); } }
static __attribute__((noinline)) void i16_back_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j > 0; j--) { c[AT(n - j)] = (i16)(a[AT(j)]); } }
static __attribute__((noinline)) void i16_knap(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i16)(c[j] > c[j - w] + a[1] ? c[j] : c[j - w] + a[1]); } }
static __attribute__((noinline)) void i16_knap_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i16)(c[AT(j)] > c[AT(j - w)] + a[AT(1)] ? c[AT(j)] : c[AT(j - w)] + a[AT(1)]); } }
static __attribute__((noinline)) void i16_less(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j > w; --j) { c[j] = (i16)(c[j - w] + a[j]); } }
static __attribute__((noinline)) void i16_less_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j > w; --j) { c[AT(j)] = (i16)(c[AT(j - w)] + a[AT(j)]); } }
static __attribute__((noinline)) void i16_ahead(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i16)(c[j + w] + a[j]); } }
static __attribute__((noinline)) void i16_ahead_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i16)(c[AT(j + w)] + a[AT(j)]); } }
static __attribute__((noinline)) void i16_nearby(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i16)(c[j - 1] + c[j + 1]); } }
static __attribute__((noinline)) void i16_nearby_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i16)(c[AT(j - 1)] + c[AT(j + 1)]); } }
static __attribute__((noinline)) void i16_below(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i16)(c[j - 1] + a[j - 2] + b[j + 3]); } }
static __attribute__((noinline)) void i16_below_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i16)(c[AT(j - 1)] + a[AT(j - 2)] + b[AT(j + 3)]); } }
static __attribute__((noinline)) void i16_numbers(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i16)(a[j] + j); } }
static __attribute__((noinline)) void i16_numbers_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i16)(a[AT(j)] + j); } }
static __attribute__((noinline)) void i16_chosen(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[j] > b[j]) { c[j] = (i16)(b[j]); } } }
static __attribute__((noinline)) void i16_chosen_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { c[AT(j)] = (i16)(b[AT(j)]); } } }
static __attribute__((noinline)) void i16_most(i16 *c, i16 *a, i16 *b, int n, int w) { i16 m = (i16)(a[0]); for (int j = n; j >= w; j--) { if (a[j] > m) { m = (i16)(a[j]); } } c[0] = (i16)(m); }
static __attribute__((noinline)) void i16_most_list(i16 *c, i16 *a, i16 *b, int n, int w) { i16 m = (i16)(a[AT(0)]); for (int j = n; j >= w; j--) { if (a[AT(j)] > m) { m = (i16)(a[AT(j)]); } } c[AT(0)] = (i16)(m); }
static __attribute__((noinline)) void i16_least(i16 *c, i16 *a, i16 *b, int n, int w) { i16 m = (i16)(a[0]); for (int j = n; j > w; j--) { m = (i16)(a[j] < m ? a[j] : m); } c[0] = (i16)(m); }
static __attribute__((noinline)) void i16_least_list(i16 *c, i16 *a, i16 *b, int n, int w) { i16 m = (i16)(a[AT(0)]); for (int j = n; j > w; j--) { m = (i16)(a[AT(j)] < m ? a[AT(j)] : m); } c[AT(0)] = (i16)(m); }
static __attribute__((noinline)) void i16_some(i16 *c, i16 *a, i16 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[j] > b[j]) { s++; } } c[1] = (i16)s; }
static __attribute__((noinline)) void i16_some_list(i16 *c, i16 *a, i16 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { s++; } } c[AT(1)] = (i16)s; }
static __attribute__((noinline)) void i16_stops(i16 *c, i16 *a, i16 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[j] == b[j]) { break; } c[j] = (i16)(a[j]); } c[2] = (i16)j; }
static __attribute__((noinline)) void i16_stops_list(i16 *c, i16 *a, i16 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[AT(j)] == b[AT(j)]) { break; } c[AT(j)] = (i16)(a[AT(j)]); } c[AT(2)] = (i16)j; }
static __attribute__((noinline)) void i16_while(i16 *c, i16 *a, i16 *b, int n, int w) { int j = n; while (j >= w) { c[j] = (i16)(a[j] + b[j]); j -= 1; } c[3] = (i16)j; }
static __attribute__((noinline)) void i16_while_list(i16 *c, i16 *a, i16 *b, int n, int w) { int j = n; while (j >= w) { c[AT(j)] = (i16)(a[AT(j)] + b[AT(j)]); j -= 1; } c[AT(3)] = (i16)j; }
static __attribute__((noinline)) void i16_every(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[j] = (i16)(a[j] + c[j]); } }
static __attribute__((noinline)) void i16_every_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[AT(j)] = (i16)(a[AT(j)] + c[AT(j)]); } }
static __attribute__((noinline)) void i16_both(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i16)(a[j]); b[j] = (i16)(c[j - w]); } }
static __attribute__((noinline)) void i16_both_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i16)(a[AT(j)]); b[AT(j)] = (i16)(c[AT(j - w)]); } }
static __attribute__((noinline)) void i16_named(i16 *c, i16 *a, i16 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[j] = (i16)(a[i]); } }
static __attribute__((noinline)) void i16_named_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[AT(j)] = (i16)(a[AT(i)]); } }
static __attribute__((noinline)) void i16_twice(i16 *c, i16 *a, i16 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[q] = (i16)(a[p] + b[q]); } }
static __attribute__((noinline)) void i16_twice_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[AT(q)] = (i16)(a[AT(p)] + b[AT(q)]); } }
static __attribute__((noinline)) void i16_further(i16 *c, i16 *a, i16 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[i] = (i16)(a[q] + b[i]); } }
static __attribute__((noinline)) void i16_further_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[AT(i)] = (i16)(a[AT(q)] + b[AT(i)]); } }
static __attribute__((noinline)) void i16_kept(i16 *c, i16 *a, i16 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[i] = (i16)(a[q]); } c[4] = (i16)q; }
static __attribute__((noinline)) void i16_kept_list(i16 *c, i16 *a, i16 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[AT(i)] = (i16)(a[AT(q)]); } c[AT(4)] = (i16)q; }
static __attribute__((noinline)) void i16_knaps(i16 *c, i16 *a, i16 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[j] = (i16)(c[j] > c[j - 5] + a[i] ? c[j] : c[j - 5] + a[i]); } }
static __attribute__((noinline)) void i16_knaps_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[AT(j)] = (i16)(c[AT(j)] > c[AT(j - 5)] + a[AT(i)] ? c[AT(j)] : c[AT(j - 5)] + a[AT(i)]); } }
static __attribute__((noinline)) void i16_sum(i16 *c, i16 *a, i16 *b, int n, int w) { i16 s = 0; for (int j = n; j >= w; j--) { s = (i16)(s + a[j]); } c[0] = (i16)(s); }
static __attribute__((noinline)) void i16_sum_list(i16 *c, i16 *a, i16 *b, int n, int w) { i16 s = 0; for (int j = n; j >= w; j--) { s = (i16)(s + a[AT(j)]); } c[AT(0)] = (i16)(s); }
static __attribute__((noinline)) void i16_mixed(i16 *c, i16 *a, i16 *b, int n, int w) { i16 s = 0; for (int j = n; j >= w; j--) { s = (i16)(s * 3 + a[j]); } c[0] = (i16)(s); }
static __attribute__((noinline)) void i16_mixed_list(i16 *c, i16 *a, i16 *b, int n, int w) { i16 s = 0; for (int j = n; j >= w; j--) { s = (i16)(s * 3 + a[AT(j)]); } c[AT(0)] = (i16)(s); }
static __attribute__((noinline)) void i16_bits(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i16)((a[j] ^ c[j - w]) & 63); } }
static __attribute__((noinline)) void i16_bits_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i16)((a[AT(j)] ^ c[AT(j - w)]) & 63); } }
static __attribute__((noinline)) void i16_range(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[j] = (i16)(a[j] + c[j - w]); } }
static __attribute__((noinline)) void i16_range_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[AT(j)] = (i16)(a[AT(j)] + c[AT(j - w)]); } }
static __attribute__((noinline)) void i16_rev(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[j] = (i16)(a[j] + b[j]); } }
static __attribute__((noinline)) void i16_rev_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[AT(j)] = (i16)(a[AT(j)] + b[AT(j)]); } }
static __attribute__((noinline)) void i16_revs(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (i16)(a[j]); c[j + 1] = (i16)(b[j]); } }
static __attribute__((noinline)) void i16_revs_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (i16)(a[AT(j)]); c[AT(j + 1)] = (i16)(b[AT(j)]); } }
static __attribute__((noinline)) void i16_turned(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 2] = (i16)(c[j]); } }
static __attribute__((noinline)) void i16_turned_list(i16 *c, i16 *a, i16 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 2)] = (i16)(c[AT(j)]); } }
void i16_fill(i16 *c, i16 *a, i16 *b) { for (int i = 0; i < 130; i++) { a[i] = (i16)((i * 37) % 101 - 40); b[i] = (i16)((i * 31) % 59 - 20); c[i] = (i16)(i % 7); } }
i64 i16_seen(i16 *c, i16 *b) { i64 t = 0; for (int i = 0; i < 130; i++) { t = t * 31 + (i64)c[i] * 7 + (i64)b[i]; } return t; }
void i16_all(int n, int w) {
    i16 c[130]; i16 a[130]; i16 b[130];
    i16_fill(c, a, b); i16_along(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_along(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_along(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_along_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_along_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_turn(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_turn(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_turn(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_turn_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_turn_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_back(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_back(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_back(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_back_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_back_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_knap(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_knap(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_knap(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_knap_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_knap_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_less(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_less(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_less(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_less_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_less_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_ahead(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_ahead(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_ahead(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_ahead_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_ahead_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_nearby(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_nearby(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_nearby(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_nearby_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_nearby_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_below(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_below(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_below(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_below_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_below_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_numbers(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_numbers(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_numbers(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_numbers_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_numbers_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_chosen(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_chosen(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_chosen(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_chosen_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_chosen_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_most(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_most(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_most(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_most_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_most_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_least(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_least(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_least(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_least_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_least_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_some(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_some(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_some(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_some_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_some_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_stops(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_stops(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_stops(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_stops_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_stops_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_while(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_while(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_while(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_while_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_while_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_every(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_every(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_every(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_every_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_every_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_both(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_both(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_both(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_both_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_both_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_named(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_named(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_named(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_named_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_named_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_twice(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_twice(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_twice(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_twice_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_twice_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_further(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_further(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_further(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_further_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_further_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_kept(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_kept(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_kept(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_kept_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_kept_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_knaps(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_knaps(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_knaps(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_knaps_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_knaps_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_sum(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_sum(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_sum(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_sum_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_sum_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_mixed(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_mixed(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_mixed(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_mixed_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_mixed_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_bits(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_bits(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_bits(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_bits_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_bits_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_range(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_range(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_range(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_range_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_range_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_rev(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_rev(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_rev(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_rev_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_rev_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_revs(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_revs(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_revs(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_revs_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_revs_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_turned(&c[40], &a[40], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_turned(&c[40], &c[43], &b[40], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_turned(&c[42], &c[40], &c[45], n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_turned_list(c, a, b, n, w); printf("%lld ", i16_seen(c, b));
    i16_fill(c, a, b); i16_turned_list(c, c, b, n, w); printf("%lld ", i16_seen(c, b));
    printf("\n");
}
static __attribute__((noinline)) void f64_along(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 1] = c[j]; } }
static __attribute__((noinline)) void f64_along_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 1)] = c[AT(j)]; } }
static __attribute__((noinline)) void f64_turn(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j] = a[n - 1 - j]; } }
static __attribute__((noinline)) void f64_turn_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j)] = a[AT(n - 1 - j)]; } }
static __attribute__((noinline)) void f64_back(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j > 0; j--) { c[n - j] = a[j]; } }
static __attribute__((noinline)) void f64_back_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j > 0; j--) { c[AT(n - j)] = a[AT(j)]; } }
static __attribute__((noinline)) void f64_knap(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j] > c[j - w] + a[1] ? c[j] : c[j - w] + a[1]; } }
static __attribute__((noinline)) void f64_knap_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j)] > c[AT(j - w)] + a[AT(1)] ? c[AT(j)] : c[AT(j - w)] + a[AT(1)]; } }
static __attribute__((noinline)) void f64_less(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j > w; --j) { c[j] = c[j - w] + a[j]; } }
static __attribute__((noinline)) void f64_less_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j > w; --j) { c[AT(j)] = c[AT(j - w)] + a[AT(j)]; } }
static __attribute__((noinline)) void f64_ahead(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j + w] + a[j]; } }
static __attribute__((noinline)) void f64_ahead_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j + w)] + a[AT(j)]; } }
static __attribute__((noinline)) void f64_nearby(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j - 1] + c[j + 1]; } }
static __attribute__((noinline)) void f64_nearby_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j - 1)] + c[AT(j + 1)]; } }
static __attribute__((noinline)) void f64_below(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j - 1] + a[j - 2] + b[j + 3]; } }
static __attribute__((noinline)) void f64_below_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j - 1)] + a[AT(j - 2)] + b[AT(j + 3)]; } }
static __attribute__((noinline)) void f64_numbers(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (f64)(a[j] + j); } }
static __attribute__((noinline)) void f64_numbers_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (f64)(a[AT(j)] + j); } }
static __attribute__((noinline)) void f64_chosen(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[j] > b[j]) { c[j] = b[j]; } } }
static __attribute__((noinline)) void f64_chosen_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { c[AT(j)] = b[AT(j)]; } } }
static __attribute__((noinline)) void f64_most(f64 *c, f64 *a, f64 *b, int n, int w) { f64 m = a[0]; for (int j = n; j >= w; j--) { if (a[j] > m) { m = a[j]; } } c[0] = m; }
static __attribute__((noinline)) void f64_most_list(f64 *c, f64 *a, f64 *b, int n, int w) { f64 m = a[AT(0)]; for (int j = n; j >= w; j--) { if (a[AT(j)] > m) { m = a[AT(j)]; } } c[AT(0)] = m; }
static __attribute__((noinline)) void f64_least(f64 *c, f64 *a, f64 *b, int n, int w) { f64 m = a[0]; for (int j = n; j > w; j--) { m = a[j] < m ? a[j] : m; } c[0] = m; }
static __attribute__((noinline)) void f64_least_list(f64 *c, f64 *a, f64 *b, int n, int w) { f64 m = a[AT(0)]; for (int j = n; j > w; j--) { m = a[AT(j)] < m ? a[AT(j)] : m; } c[AT(0)] = m; }
static __attribute__((noinline)) void f64_some(f64 *c, f64 *a, f64 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[j] > b[j]) { s++; } } c[1] = (f64)s; }
static __attribute__((noinline)) void f64_some_list(f64 *c, f64 *a, f64 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { s++; } } c[AT(1)] = (f64)s; }
static __attribute__((noinline)) void f64_stops(f64 *c, f64 *a, f64 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[j] == b[j]) { break; } c[j] = a[j]; } c[2] = (f64)j; }
static __attribute__((noinline)) void f64_stops_list(f64 *c, f64 *a, f64 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[AT(j)] == b[AT(j)]) { break; } c[AT(j)] = a[AT(j)]; } c[AT(2)] = (f64)j; }
static __attribute__((noinline)) void f64_while(f64 *c, f64 *a, f64 *b, int n, int w) { int j = n; while (j >= w) { c[j] = a[j] + b[j]; j -= 1; } c[3] = (f64)j; }
static __attribute__((noinline)) void f64_while_list(f64 *c, f64 *a, f64 *b, int n, int w) { int j = n; while (j >= w) { c[AT(j)] = a[AT(j)] + b[AT(j)]; j -= 1; } c[AT(3)] = (f64)j; }
static __attribute__((noinline)) void f64_every(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[j] = a[j] + c[j]; } }
static __attribute__((noinline)) void f64_every_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[AT(j)] = a[AT(j)] + c[AT(j)]; } }
static __attribute__((noinline)) void f64_both(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j]; b[j] = c[j - w]; } }
static __attribute__((noinline)) void f64_both_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)]; b[AT(j)] = c[AT(j - w)]; } }
static __attribute__((noinline)) void f64_named(f64 *c, f64 *a, f64 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[j] = a[i]; } }
static __attribute__((noinline)) void f64_named_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[AT(j)] = a[AT(i)]; } }
static __attribute__((noinline)) void f64_twice(f64 *c, f64 *a, f64 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[q] = a[p] + b[q]; } }
static __attribute__((noinline)) void f64_twice_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[AT(q)] = a[AT(p)] + b[AT(q)]; } }
static __attribute__((noinline)) void f64_further(f64 *c, f64 *a, f64 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[i] = a[q] + b[i]; } }
static __attribute__((noinline)) void f64_further_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[AT(i)] = a[AT(q)] + b[AT(i)]; } }
static __attribute__((noinline)) void f64_kept(f64 *c, f64 *a, f64 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[i] = a[q]; } c[4] = (f64)q; }
static __attribute__((noinline)) void f64_kept_list(f64 *c, f64 *a, f64 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[AT(i)] = a[AT(q)]; } c[AT(4)] = (f64)q; }
static __attribute__((noinline)) void f64_knaps(f64 *c, f64 *a, f64 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[j] = c[j] > c[j - 5] + a[i] ? c[j] : c[j - 5] + a[i]; } }
static __attribute__((noinline)) void f64_knaps_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[AT(j)] = c[AT(j)] > c[AT(j - 5)] + a[AT(i)] ? c[AT(j)] : c[AT(j - 5)] + a[AT(i)]; } }
static __attribute__((noinline)) void f64_dot(f64 *c, f64 *a, f64 *b, int n, int w) { f64 s = 0; for (int j = n; j >= w; j--) { s += a[j] * b[j]; } c[0] = s; }
static __attribute__((noinline)) void f64_dot_list(f64 *c, f64 *a, f64 *b, int n, int w) { f64 s = 0; for (int j = n; j >= w; j--) { s += a[AT(j)] * b[AT(j)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void f64_dots(f64 *c, f64 *a, f64 *b, int n, int w) { f64 s = 0; for (int i = 0; i < n; i++) { s += a[n - 1 - i] * b[n - 1 - i]; } c[0] = s; }
static __attribute__((noinline)) void f64_dots_list(f64 *c, f64 *a, f64 *b, int n, int w) { f64 s = 0; for (int i = 0; i < n; i++) { s += a[AT(n - 1 - i)] * b[AT(n - 1 - i)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void f64_cross(f64 *c, f64 *a, f64 *b, int n, int w) { f64 s = 0; for (int j = n; j >= w; j--) { s += a[j] * b[n - j]; } c[0] = s; }
static __attribute__((noinline)) void f64_cross_list(f64 *c, f64 *a, f64 *b, int n, int w) { f64 s = 0; for (int j = n; j >= w; j--) { s += a[AT(j)] * b[AT(n - j)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void f64_scaled(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j] * b[j] + c[j - w]; } }
static __attribute__((noinline)) void f64_scaled_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)] * b[AT(j)] + c[AT(j - w)]; } }
static __attribute__((noinline)) void f64_range(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[j] = a[j] + c[j - w]; } }
static __attribute__((noinline)) void f64_range_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[AT(j)] = a[AT(j)] + c[AT(j - w)]; } }
static __attribute__((noinline)) void f64_rev(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[j] = a[j] + b[j]; } }
static __attribute__((noinline)) void f64_rev_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[AT(j)] = a[AT(j)] + b[AT(j)]; } }
static __attribute__((noinline)) void f64_revs(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j]; c[j + 1] = b[j]; } }
static __attribute__((noinline)) void f64_revs_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)]; c[AT(j + 1)] = b[AT(j)]; } }
static __attribute__((noinline)) void f64_turned(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 2] = c[j]; } }
static __attribute__((noinline)) void f64_turned_list(f64 *c, f64 *a, f64 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 2)] = c[AT(j)]; } }
void f64_fill(f64 *c, f64 *a, f64 *b) { for (int i = 0; i < 130; i++) { a[i] = (f64)(((i * 37) % 101 - 40) * 0.3); b[i] = (f64)(((i * 31) % 59 - 20) * 0.7); c[i] = (f64)(i % 7); } }
double f64_seen(f64 *c, f64 *b) { double t = 0; for (int i = 0; i < 130; i++) { t = t * 0.75 + c[i] + b[i] * 0.5; } return t; }
void f64_all(int n, int w) {
    f64 c[130]; f64 a[130]; f64 b[130];
    f64_fill(c, a, b); f64_along(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_along(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_along(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_along_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_along_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_turn(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_turn(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_turn(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_turn_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_turn_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_back(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_back(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_back(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_back_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_back_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_knap(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_knap(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_knap(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_knap_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_knap_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_less(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_less(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_less(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_less_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_less_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_ahead(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_ahead(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_ahead(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_ahead_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_ahead_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_nearby(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_nearby(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_nearby(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_nearby_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_nearby_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_below(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_below(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_below(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_below_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_below_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_numbers(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_numbers(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_numbers(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_numbers_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_numbers_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_chosen(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_chosen(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_chosen(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_chosen_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_chosen_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_most(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_most(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_most(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_most_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_most_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_least(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_least(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_least(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_least_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_least_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_some(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_some(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_some(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_some_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_some_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_stops(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_stops(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_stops(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_stops_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_stops_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_while(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_while(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_while(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_while_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_while_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_every(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_every(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_every(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_every_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_every_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_both(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_both(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_both(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_both_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_both_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_named(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_named(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_named(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_named_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_named_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_twice(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_twice(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_twice(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_twice_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_twice_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_further(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_further(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_further(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_further_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_further_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_kept(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_kept(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_kept(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_kept_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_kept_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_knaps(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_knaps(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_knaps(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_knaps_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_knaps_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_dot(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_dot(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_dot(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_dot_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_dot_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_dots(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_dots(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_dots(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_dots_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_dots_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_cross(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_cross(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_cross(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_cross_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_cross_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_scaled(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_scaled(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_scaled(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_scaled_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_scaled_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_range(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_range(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_range(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_range_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_range_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_rev(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_rev(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_rev(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_rev_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_rev_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_revs(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_revs(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_revs(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_revs_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_revs_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_turned(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_turned(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_turned(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_turned_list(c, a, b, n, w); printf("%.17g ", f64_seen(c, b));
    f64_fill(c, a, b); f64_turned_list(c, c, b, n, w); printf("%.17g ", f64_seen(c, b));
    printf("\n");
}
static __attribute__((noinline)) void f32_along(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 1] = c[j]; } }
static __attribute__((noinline)) void f32_along_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 1)] = c[AT(j)]; } }
static __attribute__((noinline)) void f32_turn(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j] = a[n - 1 - j]; } }
static __attribute__((noinline)) void f32_turn_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j)] = a[AT(n - 1 - j)]; } }
static __attribute__((noinline)) void f32_back(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j > 0; j--) { c[n - j] = a[j]; } }
static __attribute__((noinline)) void f32_back_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j > 0; j--) { c[AT(n - j)] = a[AT(j)]; } }
static __attribute__((noinline)) void f32_knap(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j] > c[j - w] + a[1] ? c[j] : c[j - w] + a[1]; } }
static __attribute__((noinline)) void f32_knap_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j)] > c[AT(j - w)] + a[AT(1)] ? c[AT(j)] : c[AT(j - w)] + a[AT(1)]; } }
static __attribute__((noinline)) void f32_less(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j > w; --j) { c[j] = c[j - w] + a[j]; } }
static __attribute__((noinline)) void f32_less_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j > w; --j) { c[AT(j)] = c[AT(j - w)] + a[AT(j)]; } }
static __attribute__((noinline)) void f32_ahead(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j + w] + a[j]; } }
static __attribute__((noinline)) void f32_ahead_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j + w)] + a[AT(j)]; } }
static __attribute__((noinline)) void f32_nearby(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j - 1] + c[j + 1]; } }
static __attribute__((noinline)) void f32_nearby_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j - 1)] + c[AT(j + 1)]; } }
static __attribute__((noinline)) void f32_below(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = c[j - 1] + a[j - 2] + b[j + 3]; } }
static __attribute__((noinline)) void f32_below_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = c[AT(j - 1)] + a[AT(j - 2)] + b[AT(j + 3)]; } }
static __attribute__((noinline)) void f32_numbers(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = (f32)(a[j] + j); } }
static __attribute__((noinline)) void f32_numbers_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = (f32)(a[AT(j)] + j); } }
static __attribute__((noinline)) void f32_chosen(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[j] > b[j]) { c[j] = b[j]; } } }
static __attribute__((noinline)) void f32_chosen_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { c[AT(j)] = b[AT(j)]; } } }
static __attribute__((noinline)) void f32_most(f32 *c, f32 *a, f32 *b, int n, int w) { f32 m = a[0]; for (int j = n; j >= w; j--) { if (a[j] > m) { m = a[j]; } } c[0] = m; }
static __attribute__((noinline)) void f32_most_list(f32 *c, f32 *a, f32 *b, int n, int w) { f32 m = a[AT(0)]; for (int j = n; j >= w; j--) { if (a[AT(j)] > m) { m = a[AT(j)]; } } c[AT(0)] = m; }
static __attribute__((noinline)) void f32_least(f32 *c, f32 *a, f32 *b, int n, int w) { f32 m = a[0]; for (int j = n; j > w; j--) { m = a[j] < m ? a[j] : m; } c[0] = m; }
static __attribute__((noinline)) void f32_least_list(f32 *c, f32 *a, f32 *b, int n, int w) { f32 m = a[AT(0)]; for (int j = n; j > w; j--) { m = a[AT(j)] < m ? a[AT(j)] : m; } c[AT(0)] = m; }
static __attribute__((noinline)) void f32_some(f32 *c, f32 *a, f32 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[j] > b[j]) { s++; } } c[1] = (f32)s; }
static __attribute__((noinline)) void f32_some_list(f32 *c, f32 *a, f32 *b, int n, int w) { int s = 0; for (int j = n; j >= w; j--) { if (a[AT(j)] > b[AT(j)]) { s++; } } c[AT(1)] = (f32)s; }
static __attribute__((noinline)) void f32_stops(f32 *c, f32 *a, f32 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[j] == b[j]) { break; } c[j] = a[j]; } c[2] = (f32)j; }
static __attribute__((noinline)) void f32_stops_list(f32 *c, f32 *a, f32 *b, int n, int w) { int j = n; for (; j >= w; j--) { if (a[AT(j)] == b[AT(j)]) { break; } c[AT(j)] = a[AT(j)]; } c[AT(2)] = (f32)j; }
static __attribute__((noinline)) void f32_while(f32 *c, f32 *a, f32 *b, int n, int w) { int j = n; while (j >= w) { c[j] = a[j] + b[j]; j -= 1; } c[3] = (f32)j; }
static __attribute__((noinline)) void f32_while_list(f32 *c, f32 *a, f32 *b, int n, int w) { int j = n; while (j >= w) { c[AT(j)] = a[AT(j)] + b[AT(j)]; j -= 1; } c[AT(3)] = (f32)j; }
static __attribute__((noinline)) void f32_every(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[j] = a[j] + c[j]; } }
static __attribute__((noinline)) void f32_every_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = 39; j >= 0; j--) { c[AT(j)] = a[AT(j)] + c[AT(j)]; } }
static __attribute__((noinline)) void f32_both(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j]; b[j] = c[j - w]; } }
static __attribute__((noinline)) void f32_both_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)]; b[AT(j)] = c[AT(j - w)]; } }
static __attribute__((noinline)) void f32_named(f32 *c, f32 *a, f32 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[j] = a[i]; } }
static __attribute__((noinline)) void f32_named_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int i = 0; i < n; i++) { int j = n - 1 - i; c[AT(j)] = a[AT(i)]; } }
static __attribute__((noinline)) void f32_twice(f32 *c, f32 *a, f32 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[q] = a[p] + b[q]; } }
static __attribute__((noinline)) void f32_twice_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int i = 0; i < n; i++) { int p = n - i; int q = p - 1; c[AT(q)] = a[AT(p)] + b[AT(q)]; } }
static __attribute__((noinline)) void f32_further(f32 *c, f32 *a, f32 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[i] = a[q] + b[i]; } }
static __attribute__((noinline)) void f32_further_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int i = 0; i < n; i++) { int q = i + w; c[AT(i)] = a[AT(q)] + b[AT(i)]; } }
static __attribute__((noinline)) void f32_kept(f32 *c, f32 *a, f32 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[i] = a[q]; } c[4] = (f32)q; }
static __attribute__((noinline)) void f32_kept_list(f32 *c, f32 *a, f32 *b, int n, int w) { int q = 0; for (int i = 0; i < n; i++) { q = n - i; c[AT(i)] = a[AT(q)]; } c[AT(4)] = (f32)q; }
static __attribute__((noinline)) void f32_knaps(f32 *c, f32 *a, f32 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[j] = c[j] > c[j - 5] + a[i] ? c[j] : c[j - 5] + a[i]; } }
static __attribute__((noinline)) void f32_knaps_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int i = 5; i < n; i++) { int j = n + 4 - i; c[AT(j)] = c[AT(j)] > c[AT(j - 5)] + a[AT(i)] ? c[AT(j)] : c[AT(j - 5)] + a[AT(i)]; } }
static __attribute__((noinline)) void f32_dot(f32 *c, f32 *a, f32 *b, int n, int w) { f32 s = 0; for (int j = n; j >= w; j--) { s += a[j] * b[j]; } c[0] = s; }
static __attribute__((noinline)) void f32_dot_list(f32 *c, f32 *a, f32 *b, int n, int w) { f32 s = 0; for (int j = n; j >= w; j--) { s += a[AT(j)] * b[AT(j)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void f32_dots(f32 *c, f32 *a, f32 *b, int n, int w) { f32 s = 0; for (int i = 0; i < n; i++) { s += a[n - 1 - i] * b[n - 1 - i]; } c[0] = s; }
static __attribute__((noinline)) void f32_dots_list(f32 *c, f32 *a, f32 *b, int n, int w) { f32 s = 0; for (int i = 0; i < n; i++) { s += a[AT(n - 1 - i)] * b[AT(n - 1 - i)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void f32_cross(f32 *c, f32 *a, f32 *b, int n, int w) { f32 s = 0; for (int j = n; j >= w; j--) { s += a[j] * b[n - j]; } c[0] = s; }
static __attribute__((noinline)) void f32_cross_list(f32 *c, f32 *a, f32 *b, int n, int w) { f32 s = 0; for (int j = n; j >= w; j--) { s += a[AT(j)] * b[AT(n - j)]; } c[AT(0)] = s; }
static __attribute__((noinline)) void f32_scaled(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j] * b[j] + c[j - w]; } }
static __attribute__((noinline)) void f32_scaled_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)] * b[AT(j)] + c[AT(j - w)]; } }
static __attribute__((noinline)) void f32_range(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[j] = a[j] + c[j - w]; } }
static __attribute__((noinline)) void f32_range_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j > w - 1; j--) { c[AT(j)] = a[AT(j)] + c[AT(j - w)]; } }
static __attribute__((noinline)) void f32_rev(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[j] = a[j] + b[j]; } }
static __attribute__((noinline)) void f32_rev_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n - 1; j >= w; j--) { c[AT(j)] = a[AT(j)] + b[AT(j)]; } }
static __attribute__((noinline)) void f32_revs(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[j] = a[j]; c[j + 1] = b[j]; } }
static __attribute__((noinline)) void f32_revs_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n; j >= w; j--) { c[AT(j)] = a[AT(j)]; c[AT(j + 1)] = b[AT(j)]; } }
static __attribute__((noinline)) void f32_turned(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[j + 2] = c[j]; } }
static __attribute__((noinline)) void f32_turned_list(f32 *c, f32 *a, f32 *b, int n, int w) { for (int j = n - 1; j >= 0; j--) { c[AT(j + 2)] = c[AT(j)]; } }
void f32_fill(f32 *c, f32 *a, f32 *b) { for (int i = 0; i < 130; i++) { a[i] = (f32)(((i * 37) % 101 - 40) * 0.3); b[i] = (f32)(((i * 31) % 59 - 20) * 0.7); c[i] = (f32)(i % 7); } }
double f32_seen(f32 *c, f32 *b) { double t = 0; for (int i = 0; i < 130; i++) { t = t * 0.75 + c[i] + b[i] * 0.5; } return t; }
void f32_all(int n, int w) {
    f32 c[130]; f32 a[130]; f32 b[130];
    f32_fill(c, a, b); f32_along(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_along(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_along(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_along_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_along_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_turn(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_turn(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_turn(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_turn_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_turn_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_back(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_back(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_back(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_back_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_back_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_knap(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_knap(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_knap(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_knap_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_knap_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_less(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_less(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_less(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_less_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_less_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_ahead(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_ahead(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_ahead(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_ahead_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_ahead_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_nearby(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_nearby(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_nearby(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_nearby_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_nearby_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_below(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_below(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_below(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_below_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_below_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_numbers(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_numbers(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_numbers(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_numbers_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_numbers_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_chosen(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_chosen(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_chosen(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_chosen_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_chosen_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_most(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_most(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_most(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_most_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_most_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_least(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_least(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_least(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_least_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_least_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_some(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_some(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_some(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_some_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_some_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_stops(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_stops(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_stops(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_stops_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_stops_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_while(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_while(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_while(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_while_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_while_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_every(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_every(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_every(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_every_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_every_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_both(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_both(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_both(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_both_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_both_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_named(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_named(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_named(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_named_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_named_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_twice(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_twice(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_twice(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_twice_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_twice_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_further(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_further(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_further(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_further_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_further_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_kept(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_kept(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_kept(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_kept_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_kept_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_knaps(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_knaps(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_knaps(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_knaps_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_knaps_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_dot(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_dot(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_dot(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_dot_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_dot_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_dots(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_dots(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_dots(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_dots_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_dots_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_cross(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_cross(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_cross(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_cross_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_cross_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_scaled(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_scaled(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_scaled(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_scaled_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_scaled_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_range(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_range(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_range(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_range_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_range_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_rev(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_rev(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_rev(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_rev_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_rev_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_revs(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_revs(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_revs(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_revs_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_revs_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_turned(&c[40], &a[40], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_turned(&c[40], &c[43], &b[40], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_turned(&c[42], &c[40], &c[45], n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_turned_list(c, a, b, n, w); printf("%.17g ", f32_seen(c, b));
    f32_fill(c, a, b); f32_turned_list(c, c, b, n, w); printf("%.17g ", f32_seen(c, b));
    printf("\n");
}
int main() {
    int ws[12] = {0, 1, 2, 3, 4, 5, 7, 8, 9, 17, -1, -6};
    for (int m = 0; m < 22; m++) {
        int n = m < 18 ? m : m * 2;
        for (int k = m % 4; k < 12; k += 4) {
            int kind = (m + (k >> 2)) % 3;
            if (kind == 0) {
                int_all(n, ws[k]);
                u32_all(n, ws[k]);
                i64_all(n, ws[k]);
            } else if (kind == 1) {
                u8_all(n, ws[k]);
                i8_all(n, ws[k]);
                u16_all(n, ws[k]);
            } else {
                i16_all(n, ws[k]);
                f64_all(n, ws[k]);
                f32_all(n, ws[k]);
            }
        }
    }
    return 0;
}
