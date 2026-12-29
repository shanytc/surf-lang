#include <stdint.h>
#include <stdio.h>
typedef uint64_t u64; typedef uint32_t u32; typedef unsigned char u8;
static int a[2100]; static u64 w[2100]; static u8 b[2100];
static u32 sum8(int f, int t) { u32 s = 7; for (int i = f; i < t; i++) s += b[i]; return s; }
static u32 sum32(int f, int t) { u32 s = 7; for (int i = f; i < t; i++) s += (u32)a[i]; return s; }
static u64 sum64(int f, int t) { u64 s = 7; for (int i = f; i < t; i++) s += w[i]; return s; }
static int largest(int f, int t) { int s = -5; for (int i = f; i < t; i++) if (a[i] > s) s = a[i]; return s; }
static int least(int f, int t) { int s = 5; for (int i = f; i < t; i++) if (a[i] < s) s = a[i]; return s; }
static int above(int f, int t, int k) { int s = 0; for (int i = f; i < t; i++) if (a[i] > k) s++; return s; }
static int there(int f, int t, int k) { int s = 0; for (int i = f; i < t; i++) if (a[i] == k) s = 1; return s; }
static u32 both(int f, int t) { u32 s = 0; int m = -9; for (int i = f; i < t; i++) { s += (u32)a[i] * 3; if (a[i] > m) m = a[i]; } return s ^ (u32)m; }
static u32 mixed(int f, int t, u32 k) { u32 s = 0; for (int i = f; i < t; i++) s ^= ((u32)a[i] + k) & 0xFFFF; return s; }
static u32 plain(int f, int t) { u32 s = 0; for (int i = f; i < t; i++) s += (u32)a[i]; return s; }
int main(void) {
    u32 x = 2463534242u;
    for (int i = 0; i < 2100; i++) {
        x ^= x << 13; x ^= x >> 17; x ^= x << 5;
        a[i] = (int)x / 4096; w[i] = (u64)x * 1000003 + (u64)i; b[i] = (u8)(x >> 11);
    }
    u64 all = 0;
    for (int from = 0; from < 4; from++) {
        u64 row = 0;
        for (int n = 0; n < 150; n++) {
            int to = from + n;
            row = row * 31 + sum8(from, to);
            row = row * 31 + sum32(from, to);
            row = row * 31 + sum64(from, to);
            row = row * 31 + (u32)largest(from, to);
            row = row * 31 + (u32)least(from, to);
            row = row * 31 + (u64)above(from, to, 1000);
            row = row * 31 + (u64)there(from, to, a[(n * 7) % 150]);
            row = row * 31 + both(from, to);
            row = row * 31 + mixed(from, to, 77);
            row = row * 31 + plain(from, from + n + 1);
            row = row * 31 + plain(0, to);
        }
        printf("%d %llu\n", from, (unsigned long long)row);
        all = all * 1000003 + row;
    }
    int counts[] = {1000, 1023, 1024, 1025, 1040, 1055, 1056, 1057, 2047, 2048, 2090};
    for (int k = 0; k < 11; k++) {
        int n = counts[k];
        all = all * 31 + sum8(1, n);
        all = all * 31 + sum32(1, n);
        all = all * 31 + sum64(3, n);
        all = all * 31 + (u32)largest(5, n);
        all = all * 31 + (u64)above(2, n, -1000);
    }
    printf("%llu\n", (unsigned long long)all);
    u64 t = 0;
    for (int n = 2100; n > 0; n -= n > 140 ? 97 : 1) {
        u64 s = 0; u32 e = 0;
        for (int i = 0; i < n; i++) { s += w[i]; e += b[i]; }
        t = t * 31 + s + e;
    }
    printf("%llu\n", (unsigned long long)t);
    return 0;
}
