// The same with a merge sort.
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct { int key, at; } Small;
typedef struct { uint64_t key; int at; } Wide;
typedef int (*Less)(const void *, const void *);
static uint64_t state = 88172645463325252ull;
static uint64_t next(void) { state ^= state << 13; state ^= state >> 7; state ^= state << 17; return state; }
static char room[150000 * 16];
static void sort(char *from, int n, int size, Less less) {
    if (n < 2) return;
    int half = n / 2;
    sort(from, half, size, less);
    sort(from + half * size, n - half, size, less);
    memcpy(room, from, half * size);
    int a = 0, b = half;
    for (int to = 0; a < half; to++) memcpy(from + to * size, b < n && less(from + b * size, room + a * size) ? from + b++ * size : room + a++ * size, size);
}
static int by_key(const void *a, const void *b) { return ((Small *)a)->key < ((Small *)b)->key; }
static int down(const void *a, const void *b) { return ((Wide *)a)->key > ((Wide *)b)->key; }
static int by_end(const void *a, const void *b) { int x = *(int *)a, y = *(int *)b; return x % 1000 != y % 1000 ? x % 1000 < y % 1000 : x < y; }
static int most(const void *a, const void *b) { return *(int *)a > *(int *)b; }
static Small v[150000];
static Wide w[100000];
static int x[100000];
int main(void) {
    uint64_t sum = 0;
    for (int i = 0; i < 150000; i++) { uint64_t r = next() >> 40; v[i] = (Small){r % 10 < 7 ? 77 : (int)(r >> 8) % 500 - 250, i}; }
    sort((char *)v, 150000, sizeof *v, by_key);
    for (int i = 0; i < 150000; i++) sum = sum * 31 + v[i].at;
    printf("0 %d %d %llu\n", v[0].key, v[149999].key, (unsigned long long)sum);
    for (int i = 0; i < 100000; i++) { uint64_t k = next(); w[i] = (Wide){i % 9 == 0 ? k : 5ull << 61 | k >> 40, i}; }
    sort((char *)w, 100000, sizeof *w, down);
    for (int i = 0; i < 100000; i++) sum = sum * 31 + w[i].at;
    printf("0 %llu %llu %llu\n", (unsigned long long)w[0].key, (unsigned long long)w[99999].key, (unsigned long long)sum);
    for (int i = 0; i < 100000; i++) x[i] = (int)(next() >> 33);
    sort((char *)x, 100000, sizeof *x, by_end);
    for (int i = 0; i < 100000; i++) sum = sum * 31 + x[i];
    printf("%d %d %d %llu\n", x[0], x[50000], x[99999], (unsigned long long)sum);
    sort((char *)x, 100000, sizeof *x, most);
    for (int i = 0; i < 100000; i++) sum = sum * 31 + x[i];
    printf("%d %d %d %llu\n", x[0], x[50000], x[99999], (unsigned long long)sum);
    return 0;
}
