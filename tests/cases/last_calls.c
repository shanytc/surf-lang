#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <stdbool.h>
typedef struct Node { struct Node *left, *right; int value; } Node;
static Node *make(int depth, int v) {
    Node *n = malloc(sizeof(Node)); n->value = v; n->left = n->right = NULL;
    if (depth) { n->left = make(depth - 1, v * 2); n->right = make(depth - 1, v * 2 + 1); }
    return n;
}
static int count(Node *n) { return n->left ? 1 + count(n->left) + count(n->right) : 1; }
static int64_t sum(Node *n) { return n ? n->value + sum(n->left) + sum(n->right) : 0; }
static int gcd(int a, int b) { return b == 0 ? a : gcd(b, a % b); }
static int swap(int a, int b, int n) { return n == 0 ? a * 10 + b : swap(b, a, n - 1); }
static int turn(int a, int b, int c, int n) { return n == 0 ? a * 100 + b * 10 + c : turn(b + c, c - a, a, n - 1); }
static int down(int n) { return n == 0 ? 7 : down(n - 1) + 1; }
static int plus(int n, int k) { return n == 0 ? k : n + plus(n - 1, k + 1) + k; }
static int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
static unsigned wrap(int n) { return n == 0 ? 0 : 1000000007u + wrap(n - 1); }
static int power(int n) { return n == 0 ? 1 : 2 * power(n - 1); }
static int less(int n) { return n == 0 ? 0 : less(n - 1) - n; }
static uint64_t far_(int64_t n, uint64_t s) { return n == 0 ? s : 4294967296u + far_(n - 1, s * 3); }
static int said(int n) { printf("at %d\n", n); return n; }
static int order(int n) { if (n == 0) return said(100); int a = said(n); int b = said(n * 10) / 10 - 1; return a + order(b); }
static int from_loop(int n) { return n == 0 ? 5 : 2 + from_loop(n - 1); }
static int pointed(int n, int *before) { int x = n; if (n == 0) return *before; int r = pointed(n - 1, &x); return r + *before; }
static bool bits(int n, bool on) { return n == 0 ? on : bits(n - 1, !on); }
static double halves(double x, int n) { return n == 0 ? x : 1.5 + halves(x / 2, n - 1); }
static int ack(int m, int n) { return m == 0 ? n + 1 : n == 0 ? ack(m - 1, 1) : ack(m - 1, ack(m, n - 1)); }
static int mc91(int n) { return n > 100 ? n - 10 : mc91(mc91(n + 11)); }
static int both(int n, int k) {
    if (n <= 0) return k;
    int a = both(n - 2, k + 1), b = both(n - 3, a % 7);
    for (int i = 0; i < 3; i++) if ((a + b + i) % 5 == 0) { int r = both(n - 4, i); return i + r + a; }
    return a * 3 + b;
}
static int64_t ways(int64_t n, int64_t most) { return n == 0 ? 1 : n < 0 || most == 0 ? 0 : ways(n - most, most) + ways(n, most - 1); }
static void show(int n) { if (n == 0) return; printf("%d\n", n); show(n - 1); }
static void steps(int n) { if (n > 0) { printf("step %d\n", n); steps(n % 2 == 0 ? n / 2 : n - 1); } }
static int mixed(int n) { int a[3] = {n, n * 2, n * 3}; return n == 0 ? a[0] : a[n % 3] + mixed(n - 1); }
int main(void) {
    Node *t = make(10, 1);
    printf("%d %lld\n", count(t), (long long)sum(t));
    printf("%d %d %d %d\n", gcd(1071, 462), swap(1, 2, 5), swap(1, 2, 6), turn(1, 2, 3, 9));
    printf("%d %d %d %d %d %d\n", down(5000), plus(100, 3), fib(24), (int)wrap(9), power(20), less(100));
    unsigned long long f = far_(20, 7); int o = order(3);
    printf("%llu %d %d %d\n", f, o, from_loop(6), 0);
    int z = 40;
    int p = pointed(6, &z);
    printf("%d %s %.12g %d\n", p, bits(7, false) ? "true" : "false", halves(3.0, 4), mixed(10));
    printf("%d %d %d %d %lld\n", ack(2, 9), ack(3, 5), mc91(7), both(23, 2), (long long)ways(60, 20));
    show(4); steps(11);
    return 0;
}
