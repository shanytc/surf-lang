#include <stdint.h>
#include <stdio.h>
#include <string.h>

static int xs[5] = {3, 1, 4, 1, 5};

int main(void) {
    int total = 0;
    for (int k = 0; k < 40; k++) {
        for (int i = 0; i < 5; i++) total += xs[i] % (k + 2);
        if (total > 100000) break;
    }
    printf("counter %d\n", total);

    int more = 7;
    int64_t mixed = 0;
    for (int k = 0; k < 25; k++) {
        int a = 0, b = 0;
        for (int i = 0; i < 5; i++) a += xs[i] * k + more;
        mixed = (int64_t)((uint64_t)mixed * 3u + (uint64_t)(int64_t)a);
        more += 1;
        for (int i = 0; i < 5; i++) b += xs[i] % (k + 2) - more;
        mixed = (int64_t)((uint64_t)mixed + (uint64_t)(int64_t)b);
    }
    printf("changed %lld %d\n", (long long)mixed, more);

    double step = 0.5, sum = 0.0;
    int64_t big = 1;
    uint8_t small = 250;
    int i = 0;
    while (i < 30) {
        double part = 0.0;
        for (int n = 0; n < 4; n++) part += n * step + (double)(big % 1000) + (double)small + (double)i;
        sum += part;
        step += 0.25;
        big = (int64_t)((uint64_t)big * 7u + 1u);
        small += 1;
        i += 1;
    }
    printf("types %.4f %.2f %lld %d %d\n", sum, step, (long long)big, small, i);

    char name[64] = "", next[64];
    const char *words[2] = {"a", "bc"};
    int length = 0;
    for (int k = 0; k < 22; k++) {
        next[0] = 0;
        for (int w = 0; w < 2; w++) {
            strcat(next, words[w]);
            strncat(next, name, 2);
        }
        strcpy(name, next);
        length += (int)strlen(name) + k;
    }
    printf("text %s %d\n", name, length);

    int px = 1, seen[21], count = 0;
    double py = 0.5;
    for (int k = 0; k < 21; k++) {
        int a = 0, b = 0;
        for (int j = 0; j < 5; j++) a += xs[j] * px % 11 + k;
        px += a;
        for (int j = 0; j < count; j++) b += seen[j] % (k + 1);
        seen[count++] = b + k;
        double part = 0.0;
        for (int n = 0; n < 2; n++) part += py * 0.25 + n;
        py += part;
    }
    printf("struct %d %.6f %d %d\n", px, py, count, seen[20]);

    int deep = 0;
    for (int a = 0; a < 18; a++) {
        for (int b = 0; b < 19; b++) {
            int part = 0;
            for (int j = 0; j < 5; j++) part += xs[j] * a - b;
            deep += part + a;
            deep %= 1000003;
        }
    }
    printf("deep %d\n", deep);
    return 0;
}
