/* Numbers stepped to from the one a test found (see steps_from_tested.sf) */
#include <stdio.h>

unsigned seed = 11;
static int next(int n) {
    seed = seed * 1103515245u + 12345u;
    return (int)((seed >> 16) % (unsigned)n);
}

static int ack(int m, int n) {
    if (m == 0) return n + 1;
    if (n == 0) { n = 1; m = m - 1; return ack(m, n); }
    return ack(m - 1, ack(m, n - 1));
}

static int up(int n) { if (n == 0) { n = 1; } return n * 3; }
static int down(int n) { if (n == 5) { n = 2; } return n * 3; }
static int same(int n) { if (n == 7) { n = 7; } return n * 3; }
static int far_off(int n) { if (n == 1) { n = 1000; } return n * 3; }
static int below(int n) { if (n == -3) { n = -100; } return n * 3; }
static int unlike(int n) { if (n != 4) { return n; } n = 5; return n * 7; }
static int least(int n) { if (n == 2147483647) { n = -2147483647 - 1; } return n >> 2; }
static int two_ways(int n, int k) { if (n == 0 || k == 0) { n = 1; } return n * 3 + k; }
static int written(int n, int k) { if (n == 0) { n = k; k = 0; n = n + 1; } return n * 3 + k; }
static unsigned plain(unsigned n) { if (n == 0u) { n = 4294967295u; } return n >> 1; }
static long long wide(long long n) { if (n == 4294967296LL) { n = 1; } else if (n == 0) { n = 1; } return n * 3; }

int main(void) {
    printf("%d %d %d\n", ack(2, 5), ack(3, 4), ack(0, 9));
    unsigned sum = 0;
    for (int i = 0; i < 400; i++) {
        int n = next(12) - 4;
        int k = next(3);
        sum = sum * 31u + (unsigned)up(n);
        sum = sum * 31u + (unsigned)down(n);
        sum = sum * 31u + (unsigned)same(n);
        sum = sum * 31u + (unsigned)far_off(n);
        sum = sum * 31u + (unsigned)below(n);
        sum = sum * 31u + (unsigned)unlike(n);
        sum = sum * 31u + (unsigned)two_ways(n, k);
        sum = sum * 31u + (unsigned)written(n, k);
        /* used as an index after: the whole register is */
        int table[12];
        for (int j = 0; j < 12; j++) table[j] = j * j + i;
        int at = n + 4;
        if (at == 3) { at = 4; }
        if (at == 11) { at = 0; }
        sum = sum * 31u + (unsigned)table[at];
        table[at] = 0;
        if (table[at] == 0) { table[at] = at; }
        sum = sum * 31u + (unsigned)table[at];
    }
    printf("%u\n", sum);
    printf("%d %d %d\n", least(2147483647), least(2147483646), least(-9));
    printf("%u %u\n", plain(0u), plain(7u));
    printf("%lld %lld %lld\n", wide(4294967296LL), wide(0), wide(4294967297LL));
    /* a counter started again */
    int left = 5, turns = 0, rounds = 0;
    while (rounds < 1000) {
        left--;
        if (left == 0) { left = 5; turns++; }
        else if (left == 3) { left = 2; }
        rounds++;
    }
    printf("%d %d\n", left, turns);
    return 0;
}
