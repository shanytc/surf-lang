// The same as known_fields.sf in C: what it prints, worked out with arrays.
#include <stdio.h>
#include <string.h>

typedef struct { int a, b; } Two;
static int both(Two *p, Two *q) { p->a = 1; q->a = 2; p->b = 30; q->b = 40; return p->a * 1000 + q->a * 100 + p->b + q->b; }
static int bytes(Two *p) { unsigned char *at = (unsigned char *)p; p->a = 0; p->b = 5; at[1] = 1; at[4] = 9; return p->a * 100 + p->b; }

static long long costs(int n) {
    int best[64], cost[64];
    static int q[100000][2];
    int head = 0, tail = 0;
    for (int i = 0; i < n; i++) { best[i] = 1000000; cost[i] = (i * 37 + 11) % 9 + 1; }
    best[0] = 0;
    q[tail][0] = 0; q[tail++][1] = 0;
    long long sum = 0;
    while (head < tail) {
        int d = q[head][0], at = q[head++][1];
        if (d > best[at]) continue;
        sum += d;
        if (at + 1 < n && d + cost[at + 1] < best[at + 1]) { best[at + 1] = d + cost[at + 1]; q[tail][0] = best[at + 1]; q[tail++][1] = at + 1; }
        if (at + 5 < n && d + cost[at + 5] < best[at + 5]) { best[at + 5] = d + cost[at + 5]; q[tail][0] = best[at + 5]; q[tail++][1] = at + 5; }
        best[n - 1] -= 1;
        if (best[n - 1] < 0) sum += best[n - 1];
    }
    return sum * 100 + best[n - 1];
}

int main(void) {
    int xs[64], n = 0;
    for (int i = 0; i < 5; i++) { xs[n++] = i; xs[n++] = 10 * i; xs[0] += n; }
    printf("%d %d %d %d\n", n, n, xs[0], xs[n - 1]);
    xs[1] = 77;
    int one = xs[1];
    xs[n++] = 5;
    printf("%d %d %d\n", one, xs[1], n);
    for (int i = 0; i < 20; i++) xs[n++] = i * 7;
    int last = xs[n - 1];
    xs[3] = 8;
    printf("%d %d %d\n", n, last, n * 1000 + xs[3]);

    printf("000 %d %d %d %d\n", 3, 3, 6, 52);
    int before = n;
    xs[n++] = 4;
    xs[0] = n;
    printf("%d %d %d\n", before, n, xs[0]);

    Two s = {0, 0}, t = {0, 0};
    int same = both(&s, &s), apart = both(&s, &t);
    printf("%d %d %d\n", same, apart, bytes(&t));

    int total = 0;
    for (int i = 0; i < 6; i++) {
        int made = 0, other = 0;
        total += 1;
        for (int k = 0; k < i; k++) { made++; if (k % 2 == 0) other++; }
        total += made * 100 + other * 10000;
        total += i;
    }
    printf("%d\n", total);

    static int q[1000];
    int head = 0, tail = 0, taken = 0;
    for (int i = 0; i < 40; i++) {
        q[tail++] = i;
        if (i % 3 == 2) { head++; taken++; }
        if (i % 7 == 6) { tail--; taken++; }
        if (head < tail) { q[head] += 1; q[tail - 1] += 100; }
    }
    long long left = 0;
    while (head < tail) { left = left * 3 + q[head++]; if (head < tail) left += q[--tail]; }
    printf("%d %lld %d\n", taken, left, tail - head);
    int only = 0;
    for (int i = 0; i < 100; i++) only = i ? only + i : i;
    printf("%d %d\n", only, 1);

    char line[256] = "";
    for (int i = 0; i < 15; i++) sprintf(line + strlen(line), "%d!", i);
    printf("%s %d %s %s\n", line, 12, "15!", "26!");
    long long forty = costs(40), seven = costs(7);
    printf("%lld %lld\n", forty, seven);
    return 0;
}
