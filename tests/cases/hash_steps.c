// Sums kept as `h * (a power of two, less or more one) + x` in loops (see lir/sums.rs), and numbers of
// every length written.
#include <stdio.h>
typedef unsigned long long u64;
u64 less(unsigned char *a, int n) { u64 h = 7; for (int i = 0; i < n; i++) h = h * 31 + a[i]; return h; }
u64 more(unsigned char *a, int n) {
    u64 h = 5381; int lines = 0;
    for (int i = 0; i < n; i++) { h = h * 33 + a[i]; if (a[i] == 10) lines++; }
    return h + lines;
}
int whole(int *a, int n) { unsigned h = 17; for (int i = 0; i < n; i++) h = h * 127 + a[i]; return h; }
int itself(int *a, int n) {
    unsigned h = 3, all = 0;
    for (int i = 0; i < n; i++) { h = h * 15 + (h ^ (unsigned)a[i]); all ^= h; }
    return all + h;
}
int twice(int n) { unsigned h = 1; for (int i = 0; i < n; i++) { h = h * 7 + h; h = h * 9 + i; } return h; }

int main(void) {
    static unsigned char bytes[300];
    static int ints[300];
    for (int i = 0; i < 300; i++) { bytes[i] = i * 37 + 10; ints[i] = i * 1234567 - 100000000; }
    int many[] = {0, 1, 2, 3, 4, 5, 7, 8, 9, 64, 299, 300};
    for (int k = 0; k < 12; k++) {
        int n = many[k];
        printf("%llu %llu %d %d %d\n", less(bytes, n), more(bytes, n), whole(ints, n), itself(ints, n), twice(n));
    }
    u64 v = 1;
    for (int i = 0; i < 20; i++) {
        printf("%llu %llu %llu %llu\n", v - 1, v, v + 1, v * 7 + 3);
        if (i < 19) v *= 10;
    }
    u64 sum = 0;
    for (int i = 0; i < 10001; i++) {
        u64 near = (u64)i * 10000;
        char text[64];
        sprintf(text, "%llu%llu", near, near + 9999);
        for (char *c = text; *c; c++) sum = sum * 31 + *c;
    }
    printf("%llu\n", sum);
    return 0;
}
