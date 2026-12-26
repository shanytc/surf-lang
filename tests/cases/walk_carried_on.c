#include <stdio.h>
#include <string.h>
typedef struct { int x; long long y; int z; long long w; } P;
static int moves = 0;
static void put(int *a, int i, int v) { a[i] = v; moves++; }
static void counting(int *a, int n) {
    int counts[50];
    for (int v = 0; v < 50; v++) counts[v] = 0;
    for (int i = 0; i < n; i++) counts[a[i]]++;
    int at = 0;
    for (int v = 0; v < 50; v++)
        for (int k = 0; k < counts[v]; k++) { put(a, at, v); at++; }
}
static long long spread(P *ps, int n, int by) {
    int at = 0;
    for (int r = 0; r < n / by; r++)
        for (int k = 0; k < by; k++) { ps[at].y = r * 10 + k; ps[at].z = k; at++; }
    long long t = 0;
    for (int i = 0; i < n; i++) { t = t * 3 + ps[i].y + ps[i].z; t = t % 1000003; }
    return t;
}
int main(void) {
    int a[200];
    for (int i = 0; i < 200; i++) a[i] = (i * 37 + i * i) % 50;
    counting(a, 200);
    int sum = 0;
    for (int i = 0; i < 200; i++) sum = (sum * 7 + a[i]) % 1000003;
    printf("%d %d\n", sum, moves);
    P ps[60];
    memset(ps, 0, sizeof ps);
    long long x = spread(ps, 60, 5), y = spread(ps, 60, 7), z = spread(ps, 60, 1);
    printf("%lld %lld %lld\n", x, y, z);
    P l[60];
    memset(l, 0, sizeof l);
    for (int i = 0; i < 60; i++) l[i].x = i;
    int at = 0;
    for (int r = 0; r < 6; r++) for (int k = 0; k < r; k++) { l[at].y = r * 100 + k; at++; }
    long long s = 0;
    for (int i = 0; i < 60; i++) s = (s * 3 + l[i].y + l[i].x) % 1000003;
    printf("%lld %d\n", s, at);
    return 0;
}
