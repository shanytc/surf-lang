#include <stdio.h>
#include <stdint.h>
typedef long long ll;
/* (sums that wrap around, as Surf's do) */
#define MORE(t, k, x) t = (ll)((uint64_t)(t) * (k) + (uint64_t)(ll)(x))

static ll plain(int *xs, int n) {
    ll total = 0;
    for (int r = 0; r < n; r++) MORE(total, 3, xs[r % 10 + 1]);
    return total;
}

static ll given_after(int *xs, int n, int from) {
    ll total = 0;
    int r = from * 3;
    while (r < n) { MORE(total, 3, (ll)(r % 7) + xs[(r % 7 + 7) % 7] + (r >> 1)); r += 1; }
    return total;
}

static ll given_in_a_branch(int *xs, int n, int from) {
    ll total = 0;
    int r = 0;
    if (from < 0) r = from;
    while (r < n) { MORE(total, 3, (ll)(r % 6) + xs[(r % 6 + 6) % 6]); r += 1; }
    return total;
}

static ll copied(int *xs, int n, int from) {
    ll total = 0;
    int start = 0, r = start;
    start = from;
    while (r < n) { MORE(total, 5, (ll)(r % 9) + xs[r % 9] + start); r += 1; }
    r = start;
    while (r < n) { MORE(total, 5, (ll)(r % 9) + xs[(r % 9 + 9) % 9]); r += 1; }
    return total;
}

static ll from_memory(int *xs, int n) {
    ll total = 0;
    int r = 0, first = xs[2], second = xs[3] - 50;
    while (r < n) { MORE(total, 3, (ll)(r % 5) + xs[r % 5] + first + second); r += 1; }
    r = second;
    int third = xs[4];
    while (r < n) { MORE(total, 3, (ll)(r % 5) + third); r += 1; }
    return total;
}

static ll nested(int *xs, int n) {
    ll total = 0;
    for (int r = 0; r < n; r++) {
        xs[11 - (r & 1)] = xs[r % 10 + 1];
        for (int j = 0; j < xs[r & 3]; j++) MORE(total, 3, (ll)(j % 4) + r % 12);
    }
    return total;
}

static ll down(int *xs, int n) {
    ll total = 0;
    int least = xs[0] - 9, r = 11;
    while (r >= least) { MORE(total, 3, (ll)(r % 4) + xs[(r % 4 + 4) % 4]); r -= 1; }
    return total + n;
}

int main(void) {
    int xs[12];
    for (int i = 0; i < 12; i++) xs[i] = i * 7 % 5 + 1;
    for (int n = 0; n < 30; n++) {
        ll a = plain(xs, n), b = given_after(xs, n, n - 9), c = given_in_a_branch(xs, n, 3 - n), d = copied(xs, n, 2 - n);
        printf("%lld %lld %lld %lld\n", a, b, c, d);
        a = from_memory(xs, n); b = nested(xs, n); c = down(xs, n);
        printf("%lld %lld %lld\n", a, b, c);
    }
    return 0;
}
