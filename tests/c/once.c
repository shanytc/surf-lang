// Functions that only read, called in loops: where the same is given in every round, and where it isn't
#include <stdio.h>
#include <stdlib.h>

typedef struct Node { int value; struct Node *next; } Node;
static int shared = 3, table[8] = {1, 2, 3, 4, 5, 6, 7, 8};

static long long sum(const int *a, int n) { long long t = 0; for (int i = 0; i < n; i++) t += a[i]; return t; }
static int length(const char *s) { int n = 0; while (s[n]) n++; return n; }
static int most(const int *a, int n) { int m = a[0]; for (int i = 1; i < n; i++) if (a[i] > m) m = a[i]; return m; }
static int listed(const Node *n) { int t = 0; for (; n; n = n->next) t += n->value; return t; }
static int of_shared(int n) { int t = 0; for (int i = 0; i < n; i++) t += shared * i; return t; }
static double mean(const int *a, int n) { double t = 0; for (int i = 0; i < n; i++) t += a[i]; return t / n; }
static unsigned char low(const int *a, int n) { unsigned t = 0; for (int i = 0; i < n; i++) t = t * 7 + a[i]; return (unsigned char)t; }
static int of_both(const int *a, int n) { int t = 0; for (int i = 0; i < n; i++) t += most(a, n) - a[i]; return t; }

static long long every_round(const int *a, int n, int rounds) { long long t = 0; for (int r = 0; r < rounds; r++) t += sum(a, n) + r; return t; }
static long long twice(const int *a, int n, int rounds) { long long t = 0; for (int r = 0; r < rounds; r++) t += sum(a, n) * r + sum(a, n - 1) + of_both(a, n); return t; }
static int in_test(const char *s) { int t = 0; for (int i = 0; i < length(s); i++) t = t * 3 + s[i]; return t; }
static int guarded(const int *a, int n, int rounds) { int t = 0; for (int r = 0; r < rounds; r++) t += a && most(a, n) > r ? most(a, n) : 1; return t; }
static int after_an_end(const int *a, int n, int rounds) { int t = 0; for (int r = 0; r < rounds; r++) { if (!a) break; t += most(a, n); } return t; }
static int with_it_changing(const int *a, int n) { int t = 0; for (int k = 1; k <= n; k++) t = t * 5 + most(a, k); return t; }
static long long with_a_store(int *a, int n, int rounds) { long long t = 0; for (int r = 0; r < rounds; r++) { t += sum(a, n); a[r % n] += r; } return t; }
static int with_a_global(int rounds) { int t = 0; for (int r = 0; r < rounds; r++) { t += of_shared(5); shared++; } return t; }
static int by_address(int rounds) { int x = 4, t = 0; const int *p = &x; for (int r = 0; r < rounds; r++) { t = t * 3 + most(p, 1); x += r; } return t; }
static long long with_a_call(int *a, int n, int rounds) { long long t = 0; for (int r = 0; r < rounds; r++) { t += sum(a, n); qsort(a + r % 2, 1, sizeof *a, NULL); a[0]++; } return t; }
static int forever(const int *a, int n) { int r = 0; for (;;) { r += most(a, n); if (r > 100) return r; } }
static double reals(const int *a, int n, int rounds) { double t = 0; int r = 0; do { t = t / 2 + mean(a, n); } while (++r < rounds); return t; }
static int nested(const int *a, int n, int m) { int t = 0; for (int r = 0; r < m; r++) for (int c = 0; c < r; c++) t += low(a, n) ^ c ^ most(a, r % n + 1); return t; }
static int of_nodes(const Node *all, int rounds) { int t = 0; while (rounds-- > 0) t = t * 2 + listed(all); return t; }

// 64-bit numbers given and got, some of them changed in the loop, and some through an address kept elsewhere
typedef long long big;
static volatile int shaky = 2;
static big up_to(const int *a, int n, big most) { big t = 0; for (int i = 0; i < n; i++) if (a[i] < most) t += a[i]; return t; }
static big at(const big *p, int n) { big t = 1; for (int i = 0; i < n; i++) t = t * 31 + p[i]; return t; }
static big shakes(int n) { big t = 0; for (int i = 0; i < n; i++) t += shaky; return t; }
static big deep(const int *a, int n) { if (n <= 0) return 0; big t = 0; for (int i = 0; i < n; i++) t ^= a[i] << i; return t + deep(a, n - 3); }
static big big_same(const int *a, int n, big most, int rounds) { big t = 0; for (big r = 0; r < rounds; r++) t += up_to(a, n, most) * r + up_to(a, n, most + 1); return t; }
static big big_moves(const int *a, int n, big most, int rounds) { big t = 0; for (int r = 0; r < rounds; r++) { t += up_to(a, n, most); most--; } return t; }
static big big_its_own(const int *a, int n, int rounds) { big t = 3; for (int r = 0; r < rounds; r++) t += up_to(a, n, t); return t; }
static big kept_address(int rounds) { big x = 5, t = 0; const big *p = &x; for (int r = 0; r < rounds; r++) { t = t * 7 + at(p, 1); x = x * 2 + r; } return t; }
static big kept_in_array(int rounds) { big x[2] = {5, 6}, t = 0; const big *p = x + 1; for (int r = 0; r < rounds; r++) { t = t * 7 + at(p, 1); x[1] += r; } return t; }
static big own_array(int rounds) { big x[3] = {1, 2, 3}, t = 0; for (int r = 0; r < rounds; r++) { t += at(x, 3); x[r % 3] = r; } return t; }
static big same_array(int rounds) { big x[3] = {1, 2, 3}, t = 0; for (int r = 0; r < rounds; r++) t += at(x, 3) >> r; return t; }
static big shaken(int rounds) { big t = 0; for (int r = 0; r < rounds; r++) { t += shakes(4); shaky += r; } return t; }
static big while_big(const int *a, int n) { big i = 0, t = 0; while (i * i < up_to(a, n, 1000)) { t += deep(a, n) + i; i++; } return t; }
static big leaves(const int *a, int n, int rounds) { for (int r = 0; r < rounds; r++) { big s = up_to(a, n, 99); if (s > r * 20) continue; return s + deep(a, n) + r; } return -1; }
static unsigned long long divided(const int *a, int n, int by, int rounds) { unsigned long long t = 0; for (int r = 0; r < rounds; r++) t += (unsigned long long)deep(a, n) / (unsigned)by + up_to(a, n, 50) / by; return t; }

int main(void) {
    Node c = {7, NULL}, b = {5, &c}, a = {300, &b};
    int *none = NULL;
    // (one at a time: some change what the others read)
    for (int rounds = 0; rounds < 4; rounds++) {
        printf("%lld", every_round(rounds ? table : none, 8, rounds));
        printf(" %lld", twice(rounds ? table : none, 8, rounds));
        printf(" %d", guarded(rounds == 2 ? none : table, 8, rounds));
        printf(" %d", after_an_end(none, 8, rounds));
        printf(" %d", after_an_end(table, 8, rounds));
        printf(" %lld", with_a_store(table, 8, rounds));
        printf(" %d", with_a_global(rounds));
        printf(" %d", by_address(rounds));
        printf(" %lld", with_a_call(table, 8, rounds));
        printf(" %g", reals(table, 8, rounds));
        printf(" %d", nested(table, 8, rounds + 3));
        printf(" %d\n", of_nodes(rounds ? &a : NULL, rounds));
        printf("    %lld", big_same(rounds ? table : none, 8, 6, rounds));
        printf(" %lld", big_moves(rounds ? table : none, 8, 8, rounds));
        printf(" %lld", big_its_own(table, 8, rounds));
        printf(" %lld %lld %lld %lld", kept_address(rounds), kept_in_array(rounds), own_array(rounds + 2), same_array(rounds));
        printf(" %lld", shaken(rounds));
        printf(" %lld %lld", while_big(table, 2 + rounds), leaves(table, 8, rounds * 3));
        printf(" %llu\n", divided(rounds ? table : none, 8, rounds, rounds));
    }
    printf("%d %d %d %d\n", in_test("once"), in_test(""), with_it_changing(table, 8), forever(table, 8));
    return 0;
}
