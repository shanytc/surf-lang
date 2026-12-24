// See sort.sf. C's own sort is qsort.
#include "../common.h"
#define MANY 10000000
static int compare(const void *a, const void *b) {
    uint64_t p = *(const uint64_t *)a, q = *(const uint64_t *)b;
    return (p > q) - (p < q);
}

int main(void) {
    size_t count = 0, room = 0;
    uint64_t *v = NULL;
    for (int i = 0; i < MANY; i++) {
        uint64_t n = next();
        if (count == room) v = realloc(v, (room = room ? room * 2 : 4) * sizeof *v);
        v[count++] = VARIANT ? (n % 100 == 0 ? n >> 40 : (uint64_t)i) : n;
    }
    qsort(v, count, sizeof *v, compare);
    uint64_t check = 0;
    for (int i = 0; i < MANY; i++) check = check * 31 + v[i];
    printf("%llu %llu %llu\n", (unsigned long long)v[0], (unsigned long long)v[MANY / 2], (unsigned long long)check);
    free(v);
}
