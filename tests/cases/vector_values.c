#include <stdio.h>
typedef unsigned int u32;
static u32 mix(u32 a, u32 b) { u32 y = (a & 0x80000000u) | (b & 0x7fffffffu); return (y >> 1) ^ ((0u - (y & 1u)) & 0x9908b0dfu); }
static int kept(int x, int low, int high) { int v = x; if (v < low) v = low; if (v > high) v = high; return v; }
static void fill(u32 *s, int n, u32 seed) { u32 x = seed; for (int i = 0; i < n; i++) { x = x * 1664525u + 1013904223u; s[i] = x ^ (x >> 15); } }
static void shown(const char *name, u32 *s, int n) { u32 sum = 17; for (int i = 0; i < n; i++) sum = sum * 31u + s[i]; printf("%s %d %u\n", name, n, sum); }
static void tempered(u32 *s, u32 *to, int n) {
    for (int i = 0; i < n; i++) { u32 y = s[i]; y ^= y >> 11; y ^= (y << 7) & 0x9d2c5680u; y ^= (y << 15) & 0xefc60000u; to[i] = y ^ (y >> 18); }
}
static void twisted(u32 *s, int n) { for (int i = 0; i < n; i++) s[i] = mix(s[i], s[i + 1]) ^ s[i + 40]; }
static void behind(u32 *s, int n) { for (int i = 1; i < n; i++) s[i] = s[i] ^ (s[i - 1] >> 1); }
static void further_behind(u32 *s, int n) { for (int i = 40; i < n; i++) { u32 a = s[i - 40], b = s[i] + a; s[i] = b ^ (a >> 7) ^ (b << 3); } }
static void both(u32 *s, u32 *to, int n) { for (int i = 0; i < n; i++) { to[i] = s[i]; to[i + 1] = s[i] ^ 5u; } }
/* (sums of ints wrap in Surf) */
#define W(x) ((int)(x))
static void chosen(int *a, int *b, int *to, int n) {
    for (int i = 0; i < n; i++) {
        int x = a[i], y = b[i];
        if (x > y) { x = W((u32)x - (u32)y); } else { y = W((u32)y - (u32)x); x = W((u32)y * 3u); }
        if ((x & 64) != 0) x ^= 0x5555;
        to[i] = W((u32)x + (u32)y);
    }
}
static void choices(int *a, int *b, int *to, int n) {
    for (int i = 0; i < n; i++) {
        int x = a[i], y = b[i], least = x < y ? x : y, most = x >= y ? x : y;
        to[i] = (x & 1) == 0 ? W((u32)most - (u32)least) : (y == 7 ? 0 : least);
    }
}
static void within(int *a, int *to, int n) { for (int i = 0; i < n; i++) to[i] = kept(a[i], -1000000, 77777777) + kept(i, 3, 20); }
static void signed_(int *a, int *to, int n) {
    for (int i = 0; i < n; i++) { int x = a[i]; to[i] = W((u32)((x >> 3) & 0x3fffffff) + (u32)((x >> 4) & 255) - (u32)(x >> 31) + ((u32)x >> 5)); }
}
static void many(u32 *a, u32 *b, u32 *to, int n) {
    for (int i = 0; i < n; i++) {
        u32 p = a[i] * 3u, q = b[i] ^ 0x12345678u, r = p + (q << 9);
        q ^= r >> 13; p -= q | 0x0f0f0f0fu; r ^= p << 17; q += r & 0x00ff00ffu; p = p ^ (q >> 5) ^ r; r = ~r + (p | q);
        to[i] = p * q + r;
    }
}
static int summed(int *a, int *b, int n) { u32 s = 5; for (int i = 0; i < n; i++) { int x = a[i] ^ b[i]; x = W((u32)x + (u32)(x >> 2)); s += x & 0xffff; } return W(s); }
static void maybe(int *a, int *b, int *to, int n) { for (int i = 0; i < n; i++) to[i] = a[i] > 3 ? b[i] : 9; }
int main(void) {
    static u32 s[800], t[800], u[800];
    int sizes[] = {0, 1, 3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33, 50, 100, 333, 624};
    for (int k = 0; k < 17; k++) {
        int n = sizes[k];
        fill(s, 800, 42u + n);
        fill(t, 800, 77u);
        tempered(s, t, n); shown("tempered", t, n + 3);
        twisted(s, n); shown("twisted", s, n + 3);
        behind(s, n); shown("behind", s, n + 3);
        further_behind(s, n); shown("further", s, n + 3);
        both(s, t, n); shown("both", t, n + 3);
        tempered(s, s + 1, n); shown("onto", s, n + 3);
        many(s, t, u, n); shown("many", u, n);
        for (int i = 0; i < 800; i++) s[i] = i % 5 == 0 ? t[i] & 15u : s[i];
        chosen((int *)s, (int *)t, (int *)u, n); shown("chosen", u, n);
        choices((int *)s, (int *)t, (int *)u, n); shown("choices", u, n);
        within((int *)s, (int *)u, n); shown("within", u, n);
        signed_((int *)s, (int *)u, n); shown("signed", u, n);
        printf("summed %d\n", summed((int *)s, (int *)t, n));
        for (int i = 0; i < n; i++) s[i] = 2u;
        maybe((int *)s, 0, (int *)u, n); shown("maybe", u, n);
    }
    return 0;
}
