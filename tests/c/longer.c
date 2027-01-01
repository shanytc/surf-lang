// Ints that say where something is, kept as 64 bits: the same numbers, at both ends of what an int holds too.
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int data[4096];
static unsigned char bytes[4096];
static short shorts[4096];

static void sift(int *a, int start, int end) {
    int root = start, value = a[root];
    for (;;) {
        int child = 2 * root + 1;
        if (child >= end) break;
        if (child + 1 < end && a[child] < a[child + 1]) child++;
        if (a[child] <= value) break;
        a[root] = a[child];
        root = child;
    }
    a[root] = value;
}

static int root_of(int *up, int i) {
    while (up[i] != i) { up[i] = up[up[i]]; i = up[i]; }
    return i;
}

// (goes past the greatest int, as unsigned numbers may, and the least comes after: the test sees it)
static long long past_the_top(int from, int back) {
    long long sum = 0;
    int i = from;
    for (int round = 0; round < 40; round++) {
        if (i < 0) { sum = sum * 3 + i; break; }
        sum = sum * 7 + data[i - back] + i;
        i = (int)((unsigned)i + 1u);
    }
    return sum;
}

static long long past_the_bottom(int from, int forth) {
    long long sum = 0;
    int i = from;
    for (int round = 0; round < 40; round++) {
        if (i > 0) { sum = sum * 3 + i; break; }
        sum = sum * 7 + (data + 20)[i + forth] + i;
        i = (int)((unsigned)i - 1u);
    }
    return sum;
}

// (the int itself is the place, a base far before what's read: it may be below 0 and above)
static long long both_sides(const int *middle, int low, int high) {
    long long sum = 0;
    for (int i = low; i < high; i += 3) {
        int j = i;
        if (middle[j] & 1) j = -j;
        if (middle[j] > 1000) j -= 1;
        sum += (long long)middle[j] * j;
        while (j > low && middle[j] % 5) j--;
        sum += j;
    }
    return sum;
}

static int by_bytes(int start, int steps) {
    int at = start, sum = 0;
    for (int k = 0; k < steps; k++) {
        at = bytes[at] * 16 + (shorts[at] & 15);
        if (at >= 4095) at = 7;
        sum = sum * 31 + at;
        if (shorts[at] < 0) at++;
        sum ^= shorts[at];
    }
    return sum;
}

static long long steps_by_two(int n) {
    long long sum = 0;
    int i = 0, j = n;
    while (i < j) {
        if (data[i] < data[j - 1]) i += 2; else j -= 2;
        if (i < 4096 && j > 0) sum += (long long)data[i] * (j - i) + data[j - 1];
    }
    return sum + i - j;
}

static int find(const int *a, int n, int x) {
    int low = 0, high = n - 1;
    while (low <= high) {
        int mid = low + (high - low) / 2;
        if (a[mid] == x) return mid;
        if (a[mid] < x) low = mid + 1; else high = mid - 1;
    }
    return -low - 1;
}

// (an int given to a function as it is, and one that takes more arguments)
static int shown;
static void show(int a, long long b, const char *of) { shown += a; if (shown % 97 == 0) printf("%d %lld %s\n", a, b, of); }

static int passed_on(const int *a, int n) {
    int best = 0;
    for (int i = 1; i < n; i++) {
        if (a[i] > a[best]) { best = i; show(best, best, "best"); }
        if (a[i] == 77) printf("%d %lld %u %x\n", i, (long long)-i, (unsigned)-i, -i);
    }
    return best;
}

static int words(const char *s, int *starts) {
    int i = 0, n = 0;
    while (s[i]) {
        while (s[i] == ' ') i++;
        if (!s[i]) break;
        int from = i;
        while (s[i] && s[i] != ' ') i++;
        starts[n++] = from * 100 + (i - from);
    }
    return n;
}

int main(void) {
    unsigned x = 12345;
    for (int i = 0; i < 4096; i++) {
        x = x * 1103515245u + 12345u;
        data[i] = (int)(x >> 8) % 2000 - 300;
        bytes[i] = (unsigned char)(x >> 16);
        shorts[i] = (short)(x >> 12);
    }
    static int a[4096];
    for (int n = 1; n < 4096; n = n * 3 + 1) {
        memcpy(a, data, sizeof a);
        for (int i = n / 2 - 1; i >= 0; i--) sift(a, i, n);
        for (int end = n - 1; end > 0; end--) { int top = a[0]; a[0] = a[end]; a[end] = top; sift(a, 0, end); }
        long long sum = 0;
        int wrong = 0;
        for (int i = 0; i < n; i++) { sum = sum * 31 + a[i]; if (i && a[i - 1] > a[i]) wrong++; }
        printf("%d: %lld %d, %d %d %d\n", n, sum, wrong, find(a, n, a[n / 3]) >= 0, find(a, n, -5000), find(a, n, 5000));
    }
    int up[512];
    for (int i = 0; i < 512; i++) up[i] = (i * 7 + 3) % (i + 1);
    long long roots = 0;
    for (int i = 511; i >= 0; i--) roots = roots * 3 + root_of(up, i);
    printf("%lld\n", roots);
    printf("%lld %lld\n", past_the_top(INT_MAX - 9, INT_MAX - 20), past_the_top(INT_MAX - 60, INT_MAX - 100));
    printf("%lld %lld\n", past_the_bottom(INT_MIN + 9, INT_MAX), past_the_bottom(-5, 50));
    printf("%lld %lld\n", both_sides(data + 2000, -900, 900), both_sides(data + 2000, -7, 8));
    printf("%d %d\n", by_bytes(3, 5000), by_bytes(4000, 77));
    printf("%lld %lld\n", steps_by_two(4096), steps_by_two(3));
    data[100] = data[2000] = 77;
    printf("%d ", passed_on(data, 4096));
    printf("%d\n", shown);
    int starts[16];
    int n = words("  one two   three f  ", starts);
    for (int i = 0; i < n; i++) printf("%d ", starts[i]);
    puts("");
    return 0;
}
