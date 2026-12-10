/* Variables a counting loop's body moves by a number (see body_steps.sf) */
#include <stdio.h>

unsigned seed = 7;
static int next(int n) {
    seed = seed * 1103515245u + 12345u;
    return (int)((seed >> 16) % (unsigned)n);
}

static int sum(const int *a, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s = s * 31 + a[i];
    return s;
}

int main(void) {
    int a[200];
    for (int i = 0; i < 200; i++) a[i] = 0;
    /* up by 3, after its reads */
    int n = 0;
    for (int x = 0; x < 20; x++) {
        a[n] = x;
        a[n + 1] = x * 2;
        a[n + 2] = -x;
        n += 3;
    }
    printf("%d %d\n", n, sum(a, 200));
    /* down by 2 from the top, before its reads */
    int top = 199;
    for (int x = 0; x < 30; x++) {
        top -= 2;
        a[top + 1] = x + 1000;
        a[top] = x - 1000;
    }
    printf("%d %d\n", top, sum(a, 200));
    /* in a branch: some rounds only */
    int k = 10;
    for (int x = 0; x < 50; x++) {
        if (next(3) == 0) {
            a[k + 5] = x;
            k += 2;
        }
        a[k] += 1;
    }
    printf("%d %d\n", k, sum(a, 200));
    /* skipped by continue, and cut short by break */
    int m = 4;
    for (int x = 0; x < 40; x++) {
        if (x % 5 == 0) continue;
        if (x == 37) break;
        a[m + 3] = x * 7;
        m += 4;
    }
    printf("%d %d\n", m, sum(a, 200));
    /* from below 0 */
    int j = -30;
    for (int x = 0; x < 25; x++) {
        a[j + 40] = x;
        a[j + 41] = j;
        j += 5;
    }
    printf("%d %d\n", j, sum(a, 200));
    return 0;
}
